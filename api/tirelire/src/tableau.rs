use std::collections::HashMap;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::Method,
    response::Response,
    routing::{get, put},
};
use chrono::{Days, NaiveDate};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    abonnements::{self, Paiement},
    categories::{self, Genre},
    depenses::{self, A_CONFIRMER, Bilan, Mouvement},
    droits::Droit,
    etat::AppState,
    garde::{Garde, Personne},
    http::{bd, corps, introuvable, invalide, ok},
    normalisation,
    periodes::{self, Periode, Reglage},
    personnes,
    releves::{OPERATION, OPERATIONS},
    routes::{Entree, entree},
};

pub const HISTORIQUE: usize = 12;
pub const MOYENNE: usize = 3;
pub const FENETRE_ABONNEMENTS: u64 = 800;
pub const RECHERCHE_MAX: usize = 100;
pub const RESULTATS_MAX: i64 = 50;

pub fn routes_stats() -> Vec<Entree> {
    let acces = || Garde::Droit(Droit::Acces);
    vec![
        entree(Method::GET, "/operations", acces(), get(chercher)),
        entree(Method::GET, "/settings", acces(), get(lire_reglage)),
        entree(Method::PUT, "/settings", acces(), put(ecrire_reglage)),
        entree(Method::GET, "/periods", acces(), get(lister_periodes)),
        entree(Method::GET, "/summary", acces(), get(resume)),
        entree(
            Method::GET,
            "/summary/categories/{key}",
            acces(),
            get(detail_categorie),
        ),
        entree(Method::GET, "/history", acces(), get(historique)),
        entree(
            Method::GET,
            "/subscriptions",
            acces(),
            get(lister_abonnements),
        ),
    ]
}

struct Contexte {
    periodes: Vec<Periode>,
    releves: Vec<(NaiveDate, NaiveDate)>,
    arrete: Option<NaiveDate>,
}

impl Contexte {
    fn json(&self, p: &Periode) -> Value {
        let arrete = self.arrete.unwrap_or(NaiveDate::MAX);
        p.json(periodes::etat(*p, &self.releves, arrete))
    }

    fn complete(&self, p: &Periode) -> bool {
        self.arrete
            .is_some_and(|a| periodes::etat(*p, &self.releves, a).complete)
    }

    fn choisir(&self, q: &HashMap<String, String>) -> Result<Option<usize>, Response> {
        let Some(texte) = q.get("period") else {
            return Ok(self.periodes.len().checked_sub(1));
        };
        let date = NaiveDate::parse_from_str(texte, "%Y-%m-%d")
            .map_err(|_| invalide("period : date AAAA-MM-JJ attendue"))?;
        self.periodes
            .iter()
            .position(|p| p.contient(date))
            .map(Some)
            .ok_or_else(introuvable)
    }
}

async fn contexte(pool: &PgPool, sub: &str) -> Result<Contexte, sqlx::Error> {
    let reglage = personnes::reglage(pool, sub).await?;
    let releves: Vec<(NaiveDate, NaiveDate)> =
        sqlx::query_as("SELECT debut, fin FROM couvertures WHERE sub = $1")
            .bind(sub)
            .fetch_all(pool)
            .await?;
    let Some(arrete) = releves.iter().map(|r| r.1).max() else {
        return Ok(Contexte {
            periodes: Vec::new(),
            releves,
            arrete: None,
        });
    };
    let premiere: Option<NaiveDate> =
        sqlx::query_scalar("SELECT min(date_comptee) FROM operations WHERE sub = $1")
            .bind(sub)
            .fetch_one(pool)
            .await?;
    let de = premiere
        .into_iter()
        .chain(releves.iter().filter_map(|r| r.0.succ_opt()))
        .min()
        .unwrap_or(arrete)
        .min(arrete);
    let paies: Vec<(NaiveDate, i64)> = if reglage == Reglage::Paie {
        sqlx::query_as(
            "SELECT date_comptee, montant FROM operations
             WHERE sub = $1 AND categorie = 'revenus' AND sens = 'credit'",
        )
        .bind(sub)
        .fetch_all(pool)
        .await?
    } else {
        Vec::new()
    };
    Ok(Contexte {
        periodes: periodes::decouper(reglage, &paies, de, arrete),
        releves,
        arrete: Some(arrete),
    })
}

async fn mouvements(
    pool: &PgPool,
    sub: &str,
    de: NaiveDate,
    a: NaiveDate,
) -> Result<Vec<Mouvement>, sqlx::Error> {
    let lignes: Vec<(NaiveDate, bool, Option<String>, i64, i64)> = sqlx::query_as(
        "SELECT date_comptee, sens = 'credit', categorie, sum(montant)::bigint, count(*)
         FROM operations WHERE sub = $1 AND date_comptee BETWEEN $2 AND $3
         GROUP BY 1, 2, 3",
    )
    .bind(sub)
    .bind(de)
    .bind(a)
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(date, credit, categorie, montant, nombre)| Mouvement {
            date,
            credit,
            categorie,
            montant,
            nombre,
        })
        .collect())
}

pub async fn lire_reglage(
    State(state): State<AppState>,
    p: Personne,
) -> Result<Response, Response> {
    let r = personnes::reglage(state.pool(), p.sub())
        .await
        .map_err(bd)?;
    Ok(ok(&r.json()))
}

#[derive(Deserialize)]
struct CorpsReglage {
    period: String,
    #[serde(default)]
    start_day: Option<i64>,
}

pub async fn ecrire_reglage(
    State(state): State<AppState>,
    p: Personne,
    octets: Bytes,
) -> Result<Response, Response> {
    let c: CorpsReglage = corps(&octets, "corps JSON {period, start_day} attendu")?;
    let r = Reglage::lire(&c.period, c.start_day).map_err(invalide)?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    personnes::regler(&mut tx, p.sub(), r).await.map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&r.json()))
}

pub async fn lister_periodes(
    State(state): State<AppState>,
    p: Personne,
) -> Result<Response, Response> {
    let ctx = contexte(state.pool(), p.sub()).await.map_err(bd)?;
    let liste: Vec<Value> = ctx.periodes.iter().rev().map(|p| ctx.json(p)).collect();
    Ok(ok(
        &json!({ "periods": liste, "known_through": ctx.arrete }),
    ))
}

pub async fn resume(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let pool = state.pool();
    let ctx = contexte(pool, p.sub()).await.map_err(bd)?;
    let choix = ctx.choisir(&q)?;
    let questions = crate::questions::nombre(pool, p.sub()).await.map_err(bd)?;
    let Some(i) = choix else {
        let (categories, a_confirmer) = Bilan::default().repartition().json();
        return Ok(ok(&json!({
            "period": null, "known_through": null, "questions": questions, "total": 0,
            "previous": null, "average": null, "categories": categories,
            "to_confirm": a_confirmer, "income": 0, "savings": 0,
        })));
    };
    let ps = &ctx.periodes[..=i];
    let mvts = mouvements(pool, p.sub(), ps[0].debut, ps[i].fin)
        .await
        .map_err(bd)?;
    let bilans = depenses::bilans(ps, &mvts);
    let b = &bilans[i];
    let total = b.total();
    let en_cours = ctx.arrete.filter(|a| ps[i].fin > *a);
    let precedente = i.checked_sub(1).map(|j| {
        let (difference, rapport) = depenses::ecart(total, bilans[j].total());
        let mut v = json!({
            "period": ctx.json(&ps[j]), "total": bilans[j].total(),
            "difference": difference, "change_bp": rapport,
        });
        if let Some(arrete) = en_cours {
            v["same_day"] = au_meme_jour(ps[j], ps[i], arrete, &mvts, total);
        }
        v
    });
    let completes: Vec<usize> = (0..i)
        .rev()
        .filter(|&j| ctx.complete(&ps[j]))
        .take(MOYENNE)
        .collect();
    let totaux: Vec<i64> = completes.iter().map(|&j| bilans[j].total()).collect();
    let moyenne = depenses::moyenne(&totaux).map(|m| {
        let (difference, rapport) = depenses::ecart(total, m);
        let ids: Vec<String> = completes.iter().rev().map(|&j| ps[j].id()).collect();
        json!({ "periods": ids, "total": m, "difference": difference, "change_bp": rapport })
    });
    let (categories, a_confirmer) = b.repartition().json();
    Ok(ok(&json!({
        "period": ctx.json(&ps[i]),
        "known_through": ctx.arrete,
        "questions": questions,
        "total": total,
        "previous": precedente,
        "average": moyenne,
        "categories": categories,
        "to_confirm": a_confirmer,
        "income": b.revenus,
        "savings": b.epargne,
    })))
}

fn au_meme_jour(
    avant: Periode,
    courante: Periode,
    arrete: NaiveDate,
    mvts: &[Mouvement],
    total: i64,
) -> Value {
    let ecoules = u64::try_from((arrete - courante.debut).num_days()).unwrap_or(0);
    let date = avant
        .debut
        .checked_add_days(Days::new(ecoules))
        .map_or(avant.fin, |d| d.min(avant.fin));
    let bilan = depenses::bilan(
        mvts.iter()
            .filter(|m| m.date >= avant.debut && m.date <= date),
    );
    let (difference, rapport) = depenses::ecart(total, bilan.total());
    let (categories, a_confirmer) = bilan.repartition().json();
    json!({
        "date": date, "total": bilan.total(), "difference": difference, "change_bp": rapport,
        "categories": categories, "to_confirm": a_confirmer,
    })
}

pub async fn chercher(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let texte = q.get("q").map(String::as_str).unwrap_or_default();
    if texte.chars().count() > RECHERCHE_MAX {
        return Err(invalide("q : 100 caractères au plus"));
    }
    let mots: Vec<String> = normalisation::mots(texte)
        .iter()
        .map(|m| commun::sql::contient(m))
        .collect();
    if mots.is_empty() {
        return Err(invalide("q : un mot attendu"));
    }
    let operations: Vec<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {OPERATION} FROM {OPERATIONS}
         WHERE o.sub = $1
           AND translate(upper(concat_ws(' ', o.libelle, o.commercant_brut, m.nom)),
                         'ÀÂÄÁÃÇÉÈÊËÎÏÍÑÔÖÓÕÙÛÜÚŸàâäáãçéèêëîïíñôöóõùûüúÿ',
                         'AAAAACEEEEIIINOOOOUUUUYAAAAACEEEEIIINOOOOUUUUY') LIKE ALL($2)
         ORDER BY o.date_comptee DESC, o.id DESC LIMIT {RESULTATS_MAX}"
    )))
    .bind(p.sub())
    .bind(mots)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&json!({ "operations": operations })))
}

pub async fn detail_categorie(
    State(state): State<AppState>,
    p: Personne,
    Path(cle): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let (categorie, genre) = if cle == A_CONFIRMER {
        (
            json!({"key": A_CONFIRMER, "name": "À classer", "kind": null}),
            None,
        )
    } else {
        let c = categories::categorie(&cle).ok_or_else(introuvable)?;
        (json!(c), Some(c.genre))
    };
    let pool = state.pool();
    let ctx = contexte(pool, p.sub()).await.map_err(bd)?;
    let i = ctx.choisir(&q)?.ok_or_else(introuvable)?;
    let periode = ctx.periodes[i];
    let operations: Vec<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {OPERATION} FROM {OPERATIONS}
         WHERE o.sub = $1 AND o.date_comptee BETWEEN $2 AND $3
           AND o.categorie IS NOT DISTINCT FROM $4::text AND ($4::text IS NOT NULL OR o.sens = 'debit')
         ORDER BY o.date_comptee DESC, o.id DESC"
    )))
    .bind(p.sub())
    .bind(periode.debut)
    .bind(periode.fin)
    .bind(genre.map(|_| cle.as_str()))
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let signe_credit = if genre == Some(Genre::Revenus) { 1 } else { -1 };
    let total: i64 = operations
        .iter()
        .map(|o| {
            let montant = o["amount"].as_i64().unwrap_or(0);
            if o["direction"] == "credit" {
                signe_credit * montant
            } else {
                -signe_credit * montant
            }
        })
        .sum();
    Ok(ok(&json!({
        "category": categorie,
        "period": ctx.json(&periode),
        "total": total,
        "operations": operations,
    })))
}

pub async fn historique(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    let pool = state.pool();
    let ctx = contexte(pool, p.sub()).await.map_err(bd)?;
    let ps = &ctx.periodes[ctx.periodes.len().saturating_sub(HISTORIQUE)..];
    let (Some(premiere), Some(derniere)) = (ps.first(), ps.last()) else {
        return Ok(ok(&json!({ "periods": [], "known_through": ctx.arrete })));
    };
    let mvts = mouvements(pool, p.sub(), premiere.debut, derniere.fin)
        .await
        .map_err(bd)?;
    let liste: Vec<Value> = ps
        .iter()
        .zip(depenses::bilans(ps, &mvts))
        .map(|(periode, b)| {
            let mut v = ctx.json(periode);
            v["total"] = json!(b.total());
            v["categories"] = b
                .categories
                .iter()
                .map(|l| json!({ "key": l.cle, "amount": l.montant }))
                .collect();
            v["to_confirm"] = json!(b.a_confirmer.montant);
            v["income"] = json!(b.revenus);
            v["savings"] = json!(b.epargne);
            v
        })
        .collect();
    Ok(ok(
        &json!({ "periods": liste, "known_through": ctx.arrete }),
    ))
}

pub async fn lister_abonnements(
    State(state): State<AppState>,
    p: Personne,
) -> Result<Response, Response> {
    let pool = state.pool();
    let arrete: Option<NaiveDate> =
        sqlx::query_scalar("SELECT max(fin) FROM couvertures WHERE sub = $1")
            .bind(p.sub())
            .fetch_one(pool)
            .await
            .map_err(bd)?;
    let Some(arrete) = arrete else {
        return Ok(ok(
            &json!({ "subscriptions": [], "monthly_total": 0, "known_through": null }),
        ));
    };
    let depuis = arrete
        .checked_sub_days(Days::new(FENETRE_ABONNEMENTS))
        .unwrap_or(NaiveDate::MIN);
    let lignes: Vec<(i64, String, Option<String>, NaiveDate, i64, String)> = sqlx::query_as(
        "SELECT o.commercant_id, m.nom, o.categorie, o.date_comptee, o.montant, o.type
         FROM operations o JOIN commercants m ON m.id = o.commercant_id AND m.sub = o.sub
         WHERE o.sub = $1 AND o.sens = 'debit' AND o.categorie IS DISTINCT FROM 'epargne'
           AND o.date_comptee BETWEEN $2 AND $3",
    )
    .bind(p.sub())
    .bind(depuis)
    .bind(arrete)
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let paiements: Vec<Paiement> = lignes
        .into_iter()
        .map(
            |(commercant, nom, categorie, date, montant, genre)| Paiement {
                commercant,
                nom,
                categorie,
                date,
                montant,
                carte: genre == "carte",
            },
        )
        .collect();
    let trouves = abonnements::detecter(&paiements, arrete);
    Ok(ok(&json!({
        "subscriptions": trouves.iter().map(abonnements::Abonnement::json).collect::<Vec<_>>(),
        "monthly_total": abonnements::total_mensuel(&trouves),
        "known_through": arrete,
    })))
}
