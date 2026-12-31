use std::{collections::BTreeMap, sync::LazyLock, time::Duration};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use regex::Regex;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{
    ConnectOptions, Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};

use crate::{
    config::ServeurPostgres,
    coolify::Coolify,
    deploiement::{indisponible, sans_coolify},
    etat::AppState,
    http::{bd, corps, erreur, introuvable, invalide, json as rendre, ok},
    postgres::BASES,
};

const COMPTE: &str = "taniere_essai";
const ERREURS_MONTREES: usize = 5;
const GIO: u64 = 1 << 30;
const PERMIS: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');
const TABLES: &str = "
FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE c.relkind = 'r' AND n.nspname !~ '^pg_' AND n.nspname <> 'information_schema'";
const LIGNES: &str = "
coalesce(sum((xpath('/row/n/text()', query_to_xml(
  format('SELECT count(*) AS n FROM ONLY %I.%I', n.nspname, c.relname), false, true, '')))[1]::text::bigint), 0)::bigint";

static OBJETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<Contents>.*?</Contents>|<NextContinuationToken>(?P<suite>[^<]+)<")
        .expect("motif")
});
static CLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<Key>(?P<cle>(?P<source>[^<&]+)/pg-dump-all-(?P<le>\d+)-[^/<&]+\.gz)</Key>")
        .expect("motif")
});
static TAILLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<Size>(\d+)</Size>").expect("motif"));

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Copie {
    source: String,
    size: u64,
    made_at: DateTime<Utc>,
    #[serde(skip)]
    cle: String,
    #[serde(skip)]
    stockage: String,
}

fn lire_page(xml: &str, dossier: &str, stockage: &str) -> (Vec<Copie>, Option<String>) {
    let (mut copies, mut suite) = (vec![], None);
    for o in OBJETS.captures_iter(xml) {
        if let Some(s) = o.name("suite") {
            suite = Some(s.as_str().to_string());
            continue;
        }
        let (Some(c), Some(t)) = (CLE.captures(&o[0]), TAILLE.captures(&o[0])) else {
            continue;
        };
        let (Ok(size), Some(made_at)) = (
            t[1].parse(),
            c["le"]
                .parse()
                .ok()
                .and_then(|s| DateTime::from_timestamp(s, 0)),
        ) else {
            continue;
        };
        copies.push(Copie {
            source: c["source"]
                .strip_prefix(dossier)
                .unwrap_or(&c["source"])
                .to_string(),
            size,
            made_at,
            cle: c["cle"].to_string(),
            stockage: stockage.to_string(),
        });
    }
    (copies, suite)
}

async fn lister_s3(state: &AppState, s3: &Value) -> Result<Vec<Copie>, String> {
    let texte = |k: &str| s3[k].as_str().unwrap_or_default();
    let nom = texte("name");
    let (Some(acces), Some(secret)) = (s3["key"].as_str(), s3["secret"].as_str()) else {
        return Err("Le jeton de Coolify ne peut pas lire l'accès au S3 : il lui faut le droit « read:sensitive ».".into());
    };
    let dossier = &state.config().essai.dossier;
    let adresse = texte("endpoint").trim_end_matches('/');
    let hote = adresse.split_once("://").map_or(adresse, |(_, h)| h);
    let chemin = format!("/{}", texte("bucket"));
    let encoder = |t: &str| utf8_percent_encode(t, PERMIS).to_string();
    let (mut copies, mut suite) = (vec![], None::<String>);
    loop {
        let requete = format!(
            "{}list-type=2&prefix={}",
            suite.map_or_else(String::new, |s| format!(
                "continuation-token={}&",
                encoder(&s)
            )),
            encoder(dossier)
        );
        let horodatage = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let vide = commun::s3::VIDE;
        let entetes = [
            ("host", hote),
            ("x-amz-content-sha256", vide),
            ("x-amz-date", horodatage.as_str()),
        ];
        let autorisation = commun::s3::Signature {
            acces,
            secret,
            region: texte("region"),
            horodatage: &horodatage,
        }
        .autorisation("GET", &chemin, &requete, &entetes, vide);
        let r = state
            .http()
            .get(format!("{adresse}{chemin}?{requete}"))
            .header("authorization", autorisation)
            .header("x-amz-content-sha256", vide)
            .header("x-amz-date", &horodatage)
            .send()
            .await
            .map_err(|_| format!("Le stockage « {nom} » ne répond pas."))?;
        if !r.status().is_success() {
            return Err(format!(
                "Le stockage « {nom} » a répondu {}.",
                r.status().as_u16()
            ));
        }
        let xml = r
            .text()
            .await
            .map_err(|_| format!("Réponse du stockage « {nom} » illisible."))?;
        let (lues, apres) = lire_page(&xml, dossier, texte("uuid"));
        copies.extend(lues);
        if apres.is_none() {
            return Ok(copies);
        }
        suite = apres;
    }
}

async fn copies(state: &AppState, c: &Coolify) -> Result<Vec<Copie>, String> {
    let mut dernieres = BTreeMap::<String, Copie>::new();
    for s3 in c.stockages().await? {
        if s3["type"].as_str().is_some_and(|t| t != "s3") {
            continue;
        }
        for copie in lister_s3(state, &s3).await? {
            if dernieres
                .get(&copie.source)
                .is_none_or(|d| d.made_at < copie.made_at)
            {
                dernieres.insert(copie.source.clone(), copie);
            }
        }
    }
    Ok(dernieres.into_values().collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mesure {
    nom: String,
    octets: u64,
    tables: Option<i64>,
    lignes: Option<i64>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Verdict {
    name: String,
    state: &'static str,
    tables: Option<i64>,
    rows: Option<i64>,
    live_tables: Option<i64>,
}

fn comparer(vivantes: &[Mesure], restaurees: &[Mesure]) -> Vec<Verdict> {
    let mut verdicts: Vec<Verdict> = restaurees
        .iter()
        .map(|r| {
            let vivante = vivantes.iter().find(|v| v.nom == r.nom);
            let live_tables = vivante.and_then(|v| v.tables);
            Verdict {
                name: r.nom.clone(),
                state: match (r.tables, live_tables) {
                    (None, _) => "unreadable",
                    (Some(0), Some(1..)) => "empty",
                    _ => "ok",
                },
                tables: r.tables,
                rows: r.lignes,
                live_tables,
            }
        })
        .collect();
    let absentes = vivantes
        .iter()
        .filter(|v| !restaurees.iter().any(|r| r.nom == v.nom));
    verdicts.extend(absentes.map(|v| Verdict {
        name: v.nom.clone(),
        state: "missing",
        tables: None,
        rows: None,
        live_tables: v.tables,
    }));
    verdicts.sort_by(|a, b| a.name.cmp(&b.name));
    verdicts
}

fn erreurs_sql(sortie: &str) -> Option<String> {
    let lignes: Vec<String> = sortie
        .lines()
        .filter(|l| l.contains("ERROR:") || l.contains("FATAL:"))
        .map(|l| l.chars().take(200).collect())
        .collect();
    let reste = lignes.len().checked_sub(ERREURS_MONTREES);
    let mut montrees = lignes[..lignes.len().min(ERREURS_MONTREES)].join("\n");
    if let Some(n @ 1..) = reste {
        montrees.push_str(&format!("\net {n} de plus"));
    }
    (!montrees.is_empty()).then_some(montrees)
}

async fn mesurer(c: &mut PgConnection, avec_lignes: bool) -> sqlx::Result<(i64, Option<i64>)> {
    let lignes = if avec_lignes { LIGNES } else { "NULL::bigint" };
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*), {lignes} {TABLES}"
    )))
    .fetch_one(c)
    .await
}

async fn ouvrir(options: &PgConnectOptions, base: &str) -> sqlx::Result<PgConnection> {
    options
        .clone()
        .database(base)
        .application_name("taniere")
        .disable_statement_logging()
        .options([("default_transaction_read_only", "on")])
        .connect()
        .await
}

async fn mesures(
    options: &PgConnectOptions,
    base: &str,
    avec_lignes: bool,
) -> sqlx::Result<Vec<Mesure>> {
    let mut c = ouvrir(options, base).await?;
    let bases: Value = sqlx::query_scalar(BASES).fetch_one(&mut c).await?;
    c.close().await.ok();
    let mut mesures = vec![];
    for b in bases.as_array().into_iter().flatten() {
        let nom = b["name"].as_str().unwrap_or_default();
        let lue = async {
            let mut c = ouvrir(options, nom).await?;
            let m = mesurer(&mut c, avec_lignes).await;
            c.close().await.ok();
            m
        }
        .await
        .inspect_err(|e| tracing::warn!(base = nom, "essai de sauvegarde : {e}"))
        .ok();
        mesures.push(Mesure {
            nom: nom.to_string(),
            octets: b["size"].as_u64().unwrap_or_default(),
            tables: lue.map(|l| l.0),
            lignes: lue.and_then(|l| l.1),
        });
    }
    Ok(mesures)
}

async fn place_libre(c: &mut PgConnection) -> sqlx::Result<u64> {
    sqlx::raw_sql(
        "CREATE TEMP TABLE disque (ligne text);
         COPY disque FROM PROGRAM 'df -Pk /var/lib/postgresql | tail -n 1'",
    )
    .execute(&mut *c)
    .await?;
    let ko: i64 = sqlx::query_scalar(
        "SELECT (regexp_split_to_array(ligne, '\\s+'))[4]::bigint FROM disque LIMIT 1",
    )
    .fetch_one(c)
    .await?;
    Ok(ko.unsigned_abs() * 1024)
}

fn hasard() -> String {
    let mut o = [0u8; 32];
    SystemRandom::new().fill(&mut o).expect("aléa");
    o.iter().map(|b| format!("{b:02x}")).collect()
}

struct Essai<'a> {
    state: &'a AppState,
    coolify: &'a Coolify,
    id: String,
    serveur: &'a ServeurPostgres,
    copie: &'a Copie,
}

impl Essai<'_> {
    async fn etape(&self, etape: &str) {
        let r = sqlx::query("UPDATE essais_sauvegarde SET etape = $2 WHERE id = $1::uuid")
            .bind(&self.id)
            .bind(etape)
            .execute(self.state.pool())
            .await;
        if let Err(e) = r {
            tracing::warn!("essai de sauvegarde : {e}");
        }
    }

    async fn creer(&self, version: i32, mot_de_passe: &str) -> Result<String, String> {
        let (c, r) = (self.coolify, &self.state.config().essai);
        let serveurs = c.serveurs().await?;
        let serveur = serveurs
            .iter()
            .find(|s| s["is_coolify_host"] == true)
            .or(serveurs.first())
            .and_then(|s| s["uuid"].as_str())
            .ok_or("Coolify ne donne aucun serveur.")?;
        let destinations = c.serveur(serveur, "/destinations").await?;
        let destination = destinations
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["network"] == r.reseau.as_str())
            .and_then(|d| d["uuid"].as_str())
            .ok_or_else(|| {
                format!(
                    "Coolify n'a pas de destination sur le réseau « {} ».",
                    r.reseau
                )
            })?;
        let projet = c.projet(&r.projet).await?;
        c.creer_postgres(&json!({
            "name": nom_temporaire(&self.id),
            "description": "Essai d'une sauvegarde par Tanière, supprimé tout seul",
            "image": format!("{}:{}", r.image, version / 10_000),
            "project_uuid": projet,
            "environment_uuid": c.environnement(&projet).await?,
            "server_uuid": serveur,
            "destination_uuid": destination,
            "postgres_user": COMPTE,
            "postgres_password": mot_de_passe,
            "postgres_db": COMPTE,
            "limits_memory": r.memoire,
            "is_public": false,
            "instant_deploy": true,
        }))
        .await
    }

    async fn derouler(&self) -> Result<(Vec<Verdict>, Option<String>), String> {
        let (state, c) = (self.state, self.coolify);
        let pause = || tokio::time::sleep(state.delais().sante * 5);
        let sql = |e: sqlx::Error| format!("PostgreSQL : {e}");

        let vrai = &self.serveur.options;
        let vivantes = mesures(vrai, self.serveur.base(), false)
            .await
            .map_err(sql)?;
        let mut vraie = ouvrir(vrai, self.serveur.base()).await.map_err(sql)?;
        let version: i32 =
            sqlx::query_scalar("SELECT current_setting('server_version_num')::integer")
                .fetch_one(&mut vraie)
                .await
                .map_err(sql)?;
        vraie.close().await.ok();

        let mot_de_passe = hasard();
        let base = self.creer(version, &mot_de_passe).await?;
        let options = PgConnectOptions::new_without_pgpass()
            .host(&base)
            .port(state.config().essai.port)
            .username(COMPTE)
            .password(&mot_de_passe)
            .database(COMPTE)
            .ssl_mode(PgSslMode::Prefer)
            .disable_statement_logging();

        while !c.lire_base(&format!("/{base}")).await?["status"]
            .as_str()
            .is_some_and(|s| s.starts_with("running"))
        {
            pause().await;
        }
        let mut t = loop {
            match options.connect().await {
                Ok(t) => break t,
                Err(e) => tracing::debug!("essai de sauvegarde : {e}"),
            }
            pause().await;
        };
        let libre = place_libre(&mut t).await.map_err(sql)?;
        t.close().await.ok();
        let vraie_taille: u64 = vivantes.iter().map(|v| v.octets).sum();
        let besoin = vraie_taille.max(self.copie.size * 10)
            + self.copie.size * 3
            + state.config().essai.disque_go * GIO;
        if libre < besoin {
            return Err(format!(
                "Pas assez de place sur le disque : {} Gio libres, il en faut {}. Rien n'a été restauré.",
                libre / GIO,
                besoin.div_ceil(GIO)
            ));
        }

        self.etape("restauration").await;
        let source = json!({
            "source": "s3",
            "s3_storage_uuid": self.copie.stockage,
            "path": self.copie.cle,
            "dump_all": true,
        });
        let import = c.importer(&base, &source).await?;
        let fin = loop {
            let r = c.lire_base(&format!("/{base}/imports/{import}")).await?;
            if !r["finished_at"].is_null() {
                break r;
            }
            pause().await;
        };
        let sortie = fin["output"].as_str().unwrap_or_default();
        if fin["status"] != "finished" {
            let raison = erreurs_sql(sortie).unwrap_or_else(|| {
                let lignes: Vec<&str> = sortie.lines().filter(|l| !l.trim().is_empty()).collect();
                lignes[lignes.len().saturating_sub(ERREURS_MONTREES)..].join("\n")
            });
            return Err(format!("La restauration a échoué.\n{raison}"));
        }

        self.etape("verification").await;
        let mut restaurees = mesures(&options, COMPTE, true).await.map_err(sql)?;
        restaurees.retain(|m| m.nom != COMPTE);
        Ok((comparer(&vivantes, &restaurees), erreurs_sql(sortie)))
    }
}

fn nom_temporaire(id: &str) -> String {
    format!("taniere-essai-{id}")
}

async fn nettoyer(state: &AppState, c: &Coolify, id: &str) -> Result<(), String> {
    let nom = nom_temporaire(id);
    let bases = c.lire_base("").await?;
    let temporaires = bases.as_array().into_iter().flatten();
    for b in temporaires.filter(|b| b["name"] == nom.as_str()) {
        c.supprimer_base(b["uuid"].as_str().unwrap_or_default())
            .await?;
    }
    sqlx::query("UPDATE essais_sauvegarde SET nettoye = true WHERE id = $1::uuid")
        .bind(id)
        .execute(state.pool())
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn nettoyer_restes(state: &AppState, c: &Coolify) -> Result<(), String> {
    let restes: Vec<String> = sqlx::query_scalar(
        "SELECT id::text FROM essais_sauvegarde WHERE NOT nettoye AND fini_a IS NOT NULL",
    )
    .fetch_all(state.pool())
    .await
    .map_err(|e| e.to_string())?;
    for id in restes {
        nettoyer(state, c, &id).await?;
    }
    Ok(())
}

pub async fn reprendre(state: AppState) {
    let coupe = sqlx::query("UPDATE essais_sauvegarde SET fini_a = now(), erreur = 'Tanière a redémarré pendant l''essai. Relance-le.' WHERE fini_a IS NULL")
        .execute(state.pool())
        .await;
    if let Err(e) = coupe {
        tracing::warn!("essai de sauvegarde : {e}");
    }
    if let Some(c) = state.coolify()
        && let Err(e) = nettoyer_restes(&state, c).await
    {
        tracing::warn!("base d'essai non supprimée : {e}");
    }
}

async fn mener(state: AppState, id: String, serveur: ServeurPostgres, copie: Copie) {
    let Some(coolify) = state.coolify() else {
        return;
    };
    let essai = Essai {
        state: &state,
        coolify,
        id,
        serveur: &serveur,
        copie: &copie,
    };
    let minutes = state.config().essai.minutes;
    let (bases, erreur) =
        match tokio::time::timeout(Duration::from_secs(minutes * 60), essai.derouler()).await {
            Ok(Ok((bases, erreur))) => (bases, erreur),
            Ok(Err(e)) => (vec![], Some(e)),
            Err(_) => (
                vec![],
                Some(format!("Trop long : arrêté après {minutes} minutes.")),
            ),
        };
    essai.etape("menage").await;
    if let Err(e) = nettoyer(&state, coolify, &essai.id).await {
        tracing::warn!("base d'essai non supprimée : {e}");
    }
    let r = sqlx::query(
        "UPDATE essais_sauvegarde SET fini_a = now(), erreur = $2, bases = $3 WHERE id = $1::uuid",
    )
    .bind(&essai.id)
    .bind(&erreur)
    .bind(json!(bases))
    .execute(state.pool())
    .await;
    match r {
        Ok(_) => {
            tracing::info!(serveur = %serveur.nom, reussi = erreur.is_none(), "essai de sauvegarde fini")
        }
        Err(e) => tracing::warn!("essai de sauvegarde : {e}"),
    }
}

fn serveur<'a>(state: &'a AppState, nom: &str) -> Result<&'a ServeurPostgres, Response> {
    let mut serveurs = state.config().postgres.iter();
    serveurs.find(|s| s.nom == nom).ok_or_else(introuvable)
}

pub async fn lire(
    State(state): State<AppState>,
    Path(nom): Path<String>,
) -> Result<Response, Response> {
    let c = state.coolify().ok_or_else(sans_coolify)?;
    serveur(&state, &nom)?;
    let dernier: Option<Value> = sqlx::query_scalar(
        "SELECT json_build_object('source', source, 'copy_made_at', copie_du, 'started_at', commence_a, 'finished_at', fini_a,
           'step', etape, 'error', erreur, 'databases', bases, 'cleaned', nettoye)
         FROM essais_sauvegarde WHERE serveur = $1 ORDER BY commence_a DESC LIMIT 1",
    )
    .bind(&nom)
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    let en_cours = dernier.as_ref().is_some_and(|d| d["finished_at"].is_null());
    let copies = if en_cours {
        vec![]
    } else {
        copies(&state, c).await.map_err(|e| indisponible(&e))?
    };
    Ok(ok(&json!({ "copies": copies, "last": dernier })))
}

#[derive(Deserialize)]
struct Demande {
    source: String,
}

pub async fn lancer(
    State(state): State<AppState>,
    Path(nom): Path<String>,
    octets: axum::body::Bytes,
) -> Result<Response, Response> {
    let d: Demande = corps(&octets, "copie attendue")?;
    let c = state.coolify().ok_or_else(sans_coolify)?;
    let serveur = serveur(&state, &nom)?.clone();
    let copie = copies(&state, c)
        .await
        .map_err(|e| indisponible(&e))?
        .into_iter()
        .find(|c| c.source == d.source)
        .ok_or_else(|| invalide("copie inconnue"))?;
    nettoyer_restes(&state, c)
        .await
        .map_err(|e| indisponible(&e))?;
    let id: Option<String> = sqlx::query_scalar(
        "INSERT INTO essais_sauvegarde (serveur, source, copie_du) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING RETURNING id::text",
    )
    .bind(&nom)
    .bind(&copie.source)
    .bind(copie.made_at)
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    let id = id.ok_or_else(|| {
        erreur(
            StatusCode::CONFLICT,
            "running",
            "Un essai est déjà en cours.",
        )
    })?;
    tracing::info!(serveur = %nom, source = %copie.source, "essai de sauvegarde lancé");
    tokio::spawn(mener(state.clone(), id, serveur, copie));
    Ok(rendre(StatusCode::ACCEPTED, &json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_lues_dans_la_liste_du_s3() {
        let xml = "<R><Contents><Key>d/e-0/pg-x/pg-dump-all-1700000000-abc.gz</Key><Size>42</Size></Contents>\
            <Contents><Key>d/e-0/pg-x/pg-dump-carnet-1700000000-abc.dmp</Key><Size>1</Size></Contents>\
            <Contents><Key>d/e-0/my/mysql-dump-all-1700000000-abc.gz</Key><Size>1</Size></Contents>\
            <NextContinuationToken>a+b=</NextContinuationToken></R>";
        let (copies, suite) = lire_page(xml, "d/", "s3");
        assert_eq!(suite.as_deref(), Some("a+b="));
        assert_eq!(copies.len(), 1);
        assert_eq!(
            (copies[0].source.as_str(), copies[0].size),
            ("e-0/pg-x", 42)
        );
        assert_eq!(copies[0].made_at.timestamp(), 1_700_000_000);
    }

    #[test]
    fn une_base_absente_ou_vide_se_voit() {
        let m = |nom: &str, tables, lignes| Mesure {
            nom: nom.into(),
            octets: 0,
            tables,
            lignes,
        };
        let v = comparer(
            &[
                m("absente", Some(3), None),
                m("bonne", Some(2), None),
                m("neuve", Some(0), None),
                m("vide", Some(4), None),
            ],
            &[
                m("ancienne", Some(1), Some(1)),
                m("bonne", Some(1), Some(9)),
                m("cassee", None, None),
                m("neuve", Some(0), Some(0)),
                m("vide", Some(0), Some(0)),
            ],
        );
        let etats: Vec<_> = v.iter().map(|v| (v.name.as_str(), v.state)).collect();
        assert_eq!(
            etats,
            [
                ("absente", "missing"),
                ("ancienne", "ok"),
                ("bonne", "ok"),
                ("cassee", "unreadable"),
                ("neuve", "ok"),
                ("vide", "empty")
            ]
        );
    }

    #[test]
    fn erreurs_de_restauration_montrees_sans_tout_recopier() {
        assert_eq!(erreurs_sql("CREATE TABLE\nCOPY 12\n"), None);
        let e = erreurs_sql(&"ERROR:  extension absente\nCOPY 1\n".repeat(7)).unwrap();
        assert_eq!(e.lines().count(), 6);
        assert!(e.ends_with("et 2 de plus"));
    }
}
