use axum::{
    body::Bytes,
    extract::{Path, State},
    http::Method,
    response::Response,
    routing::{get, patch, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::{
    categories,
    chiffrement::Coffre,
    classement,
    droits::Droit,
    etat::AppState,
    garde::{Garde, Personne},
    http::{bd, corps, facultatif, identifiant, introuvable, invalide, ok},
    naf, personnes, releves,
    routes::{Entree, entree},
};

pub fn routes_classement() -> Vec<Entree> {
    vec![
        entree(
            Method::GET,
            "/questions",
            Garde::Droit(Droit::Acces),
            get(lister),
        ),
        entree(
            Method::POST,
            "/questions/{id}",
            Garde::Droit(Droit::Acces),
            post(repondre),
        ),
        entree(
            Method::PUT,
            "/operations/{id}/category",
            Garde::Droit(Droit::Acces),
            put(corriger),
        ),
        entree(
            Method::PATCH,
            "/merchants/{id}",
            Garde::Droit(Droit::Acces),
            patch(commercant),
        ),
    ]
}

pub async fn nombre<'e, E: sqlx::PgExecutor<'e>>(e: E, sub: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM operations WHERE sub = $1 AND categorie IS NULL")
        .bind(sub)
        .fetch_one(e)
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raison {
    SansCommercant,
    Ambigu,
    NafAmbigu,
    Introuvable,
}

impl Raison {
    pub fn cle(self) -> &'static str {
        match self {
            Raison::SansCommercant => "sans_commercant",
            Raison::Ambigu => "ambigu",
            Raison::NafAmbigu => "naf_ambigu",
            Raison::Introuvable => "introuvable",
        }
    }
}

pub fn raison(commercant: bool, ambigu: bool, naf: Option<&str>) -> Raison {
    match (commercant, ambigu, naf) {
        (false, _, _) => Raison::SansCommercant,
        (true, true, _) => Raison::Ambigu,
        (true, false, Some(_)) => Raison::NafAmbigu,
        (true, false, None) => Raison::Introuvable,
    }
}

#[derive(sqlx::FromRow)]
struct Groupe {
    commercant_id: Option<i64>,
    nom: Option<String>,
    ambigu: Option<bool>,
    naf: Option<String>,
    suggestion: Option<String>,
    categorie: Option<String>,
    operations: Value,
}

pub async fn lister(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    let groupes: Vec<Groupe> = sqlx::query_as(
        "SELECT o.commercant_id, m.nom, m.ambigu, m.naf, m.suggestion, m.categorie,
                jsonb_agg(jsonb_build_object(
                    'id', o.id, 'date', o.date_comptee, 'amount', o.montant, 'direction', o.sens,
                    'type', o.type, 'label', o.libelle) ORDER BY o.date_comptee DESC, o.id DESC) AS operations
         FROM operations o LEFT JOIN commercants m ON m.id = o.commercant_id AND m.sub = o.sub
         WHERE o.sub = $1 AND o.categorie IS NULL
         GROUP BY o.commercant_id, m.nom, m.ambigu, m.naf, m.suggestion, m.categorie,
                  CASE WHEN o.commercant_id IS NULL THEN o.id END
         ORDER BY max(o.date_comptee) DESC, max(o.id) DESC",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let mut total = 0;
    let questions: Vec<Value> = groupes
        .into_iter()
        .map(|g| {
            let ambigu = g.ambigu.unwrap_or(false);
            let raison = raison(g.commercant_id.is_some(), ambigu, g.naf.as_deref());
            let suggestion = match raison {
                Raison::Ambigu => g.categorie.or(g.suggestion),
                Raison::NafAmbigu => g.suggestion.or_else(|| {
                    g.naf
                        .as_deref()
                        .and_then(naf::suggestion)
                        .map(str::to_string)
                }),
                _ => None,
            };
            let n = g.operations.as_array().map_or(0, Vec::len);
            total += n;
            json!({
                "merchant_id": g.commercant_id,
                "merchant_name": g.nom,
                "reason": raison.cle(),
                "suggestion": suggestion,
                "count": n,
                "operations": g.operations,
            })
        })
        .collect();
    Ok(ok(&json!({ "questions": questions, "total": total })))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Portee {
    Operation,
    Commercant,
}

fn portee(scope: Option<&str>) -> Result<Portee, Response> {
    match scope {
        None | Some("operation") => Ok(Portee::Operation),
        Some("merchant") => Ok(Portee::Commercant),
        Some(_) => Err(invalide("scope : « operation » ou « merchant »")),
    }
}

fn categorie(cle: &str) -> Result<&'static str, Response> {
    categories::categorie(cle)
        .map(|c| c.cle)
        .ok_or_else(|| invalide("category : catégorie inconnue"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Correction {
    #[serde(default, deserialize_with = "facultatif")]
    category: Option<Option<String>>,
    scope: Option<String>,
}

async fn appliquer(
    c: &mut PgConnection,
    coffre: &Coffre,
    sub: &str,
    id: i64,
    cat: Option<&'static str>,
    portee: Portee,
) -> Result<(), Response> {
    let commercant: Option<Option<i64>> = sqlx::query_scalar(
        "SELECT commercant_id FROM operations WHERE id = $1 AND sub = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(sub)
    .fetch_optional(&mut *c)
    .await
    .map_err(bd)?;
    let Some(commercant) = commercant else {
        return Err(introuvable());
    };
    match (portee, cat) {
        (Portee::Operation, Some(cat)) => {
            sqlx::query(
                "UPDATE operations SET categorie = $3, origine = 'manuelle' WHERE id = $1 AND sub = $2",
            )
            .bind(id)
            .bind(sub)
            .bind(cat)
            .execute(&mut *c)
            .await
            .map_err(bd)?;
        }
        (Portee::Operation, None) => remettre(c, sub, id).await?,
        (Portee::Commercant, cat) => {
            let Some(m) = commercant else {
                return Err(invalide(
                    "scope « merchant » : l'opération n'a pas de commerçant",
                ));
            };
            sqlx::query(
                "UPDATE commercants SET categorie = $3, ambigu = ambigu AND $3::text IS NULL
                 WHERE id = $1 AND sub = $2",
            )
            .bind(m)
            .bind(sub)
            .bind(cat)
            .execute(&mut *c)
            .await
            .map_err(bd)?;
            remettre(c, sub, id).await?;
        }
    }
    classement::classer_personne(c, coffre, sub)
        .await
        .map_err(bd)
}

async fn remettre(c: &mut PgConnection, sub: &str, id: i64) -> Result<(), Response> {
    sqlx::query(
        "UPDATE operations SET categorie = NULL, origine = NULL WHERE id = $1 AND sub = $2",
    )
    .bind(id)
    .bind(sub)
    .execute(&mut *c)
    .await
    .map_err(bd)?;
    Ok(())
}

async fn corriger_et_rendre(
    state: &AppState,
    sub: &str,
    id: i64,
    cat: Option<&'static str>,
    portee: Portee,
) -> Result<Response, Response> {
    let avant = releves::une(state.pool(), sub, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    personnes::verrouiller(&mut tx, sub).await.map_err(bd)?;
    appliquer(&mut tx, state.coffre(), sub, id, cat, portee).await?;
    tx.commit().await.map_err(bd)?;
    let operation = releves::une(state.pool(), sub, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let questions = nombre(state.pool(), sub).await.map_err(bd)?;
    Ok(ok(
        &json!({ "operation": operation, "before": avant, "questions": questions }),
    ))
}

pub async fn repondre(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let c: Correction = corps(&octets, "corps attendu : {category, scope}")?;
    let Some(Some(cle)) = c.category else {
        return Err(invalide("category : catégorie attendue"));
    };
    let cat = categorie(&cle)?;
    let portee = portee(c.scope.as_deref())?;
    corriger_et_rendre(&state, p.sub(), id, Some(cat), portee).await
}

pub async fn corriger(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let c: Correction = corps(&octets, "corps attendu : {category, scope}")?;
    let Some(cle) = c.category else {
        return Err(invalide("category : catégorie ou null attendue"));
    };
    let cat = cle.as_deref().map(categorie).transpose()?;
    let portee = portee(c.scope.as_deref())?;
    corriger_et_rendre(&state, p.sub(), id, cat, portee).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reglage {
    ambiguous: Option<bool>,
    #[serde(default, deserialize_with = "facultatif")]
    category: Option<Option<String>>,
}

const COMMERCANT: &str = "SELECT jsonb_build_object(
        'id', m.id, 'name', m.nom, 'category', m.categorie, 'ambiguous', m.ambigu,
        'suggestion', m.suggestion, 'naf', m.naf,
        'operations', (SELECT count(*) FROM operations o WHERE o.commercant_id = m.id AND o.sub = m.sub))
    FROM commercants m WHERE m.id = $1 AND m.sub = $2";

pub async fn commercant(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let r: Reglage = corps(&octets, "corps attendu : {ambiguous, category}")?;
    if r.ambiguous.is_none() && r.category.is_none() {
        return Err(invalide("ambiguous ou category attendu"));
    }
    let cat = match &r.category {
        Some(Some(cle)) => Some(categorie(cle)?),
        _ => None,
    };
    let sub = p.sub();
    let mut tx = state.pool().begin().await.map_err(bd)?;
    personnes::verrouiller(&mut tx, sub).await.map_err(bd)?;
    let fait = sqlx::query(
        "UPDATE commercants
         SET ambigu = COALESCE($3, ambigu),
             categorie = CASE WHEN $4 THEN $5 ELSE categorie END
         WHERE id = $1 AND sub = $2",
    )
    .bind(id)
    .bind(sub)
    .bind(r.ambiguous)
    .bind(r.category.is_some())
    .bind(cat)
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    if fait.rows_affected() == 0 {
        return Err(introuvable());
    }
    classement::classer_personne(&mut tx, state.coffre(), sub)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    let merchant: Value = sqlx::query_scalar(COMMERCANT)
        .bind(id)
        .bind(sub)
        .fetch_one(state.pool())
        .await
        .map_err(bd)?;
    let questions = nombre(state.pool(), sub).await.map_err(bd)?;
    Ok(ok(&json!({ "merchant": merchant, "questions": questions })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raisons() {
        assert_eq!(raison(false, false, None), Raison::SansCommercant);
        assert_eq!(raison(true, true, Some("56.10A")), Raison::Ambigu);
        assert_eq!(raison(true, false, Some("47.30Z")), Raison::NafAmbigu);
        assert_eq!(raison(true, false, None), Raison::Introuvable);
        assert_eq!(Raison::NafAmbigu.cle(), "naf_ambigu");
    }

    #[test]
    fn portees() {
        assert_eq!(portee(None).unwrap(), Portee::Operation);
        assert_eq!(portee(Some("operation")).unwrap(), Portee::Operation);
        assert_eq!(portee(Some("merchant")).unwrap(), Portee::Commercant);
        assert!(portee(Some("tout")).is_err());
        assert_eq!(categorie("sante").unwrap(), "sante");
        assert!(categorie("Santé").is_err());
    }
}
