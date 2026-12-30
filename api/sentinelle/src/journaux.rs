use std::collections::{BTreeSet, HashMap};

use axum::{
    body::Bytes,
    extract::{Query, State},
    response::Response,
};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::{
    etat::AppState,
    http::{bd, invalide, ok, sans_contenu},
};

const LIGNES_MAX: usize = 2000;
const MESSAGE_MAX: usize = 2000;
const CHAMP_MAX: usize = 300;
const DETAILS_MAX: usize = 4000;
const PAGE: i64 = 100;
const SUIVIES: [&str; 4] = ["connexion", "action", "consultation", "vps"];
const NIVEAUX: [&str; 5] = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR"];
const TEXTES: [&str; 7] = [
    "request_id",
    "method",
    "path",
    "route",
    "ip",
    "agent",
    "user",
];

type Habitude = (i64, DateTime<Utc>, Option<DateTime<Utc>>);

const PENDANT: &str = " AND cible = 'vps' AND cible IN ('connexion', 'action', 'consultation', 'vps') AND EXISTS (
    SELECT FROM lignes c WHERE c.cible = 'vps' AND c.details->>'genre' = 'ssh' AND lignes.le >= c.le
      AND lignes.le <= COALESCE((SELECT min(f.le) FROM lignes f WHERE f.cible = 'vps' AND f.details->>'genre' = 'ssh_fin'
        AND f.details->>'session' = c.details->>'session' AND f.details->>'objet' = c.details->>'objet' AND f.le >= c.le) + interval '2 minutes', now())
      AND c.id = ";

const HABITUDES: &str = "WITH entrees AS (
    SELECT id, le, cible, details, count(*) OVER passe - 1 AS avant, min(le) OVER passe AS depuis FROM lignes
    WHERE cible IN ('connexion', 'vps') AND details->>'genre' IN ('LOGIN', 'ssh') AND ip IS NOT NULL
    WINDOW passe AS (PARTITION BY cible, ip, compte ORDER BY le, id))
  SELECT e.id, e.avant, e.depuis, fin.le FROM entrees e LEFT JOIN LATERAL (
    SELECT f.le FROM lignes f WHERE f.cible = 'vps' AND e.cible = 'vps' AND f.details->>'genre' = 'ssh_fin'
      AND f.details->>'session' = e.details->>'session' AND f.details->>'objet' = e.details->>'objet' AND f.le >= e.le
    ORDER BY f.le LIMIT 1) fin ON true
  WHERE e.id = ANY($1)";

fn propre(texte: &str, max: usize) -> String {
    texte.chars().filter(|c| *c != '\0').take(max).collect()
}

fn normaliser(ligne: Value, maintenant: DateTime<Utc>) -> Option<Value> {
    let Value::Object(mut champs) = ligne else {
        return None;
    };
    let prendre = |champs: &mut Map<String, Value>, nom: &str, max: usize| {
        champs
            .remove(nom)
            .and_then(|v| v.as_str().map(|t| propre(t, max)))
            .filter(|t| !t.is_empty())
    };
    let source = prendre(&mut champs, "source", CHAMP_MAX)?;
    let niveau = prendre(&mut champs, "level", CHAMP_MAX)
        .filter(|n| NIVEAUX.contains(&n.as_str()))
        .unwrap_or_else(|| "INFO".into());
    let le = prendre(&mut champs, "timestamp", CHAMP_MAX)
        .and_then(|t| DateTime::parse_from_rfc3339(&t).ok())
        .map(|t| t.with_timezone(&Utc))
        .filter(|t| *t > maintenant - TimeDelta::days(2) && *t < maintenant + TimeDelta::minutes(5))
        .unwrap_or(maintenant);
    let mut sortie = json!({
        "source": source,
        "level": niveau,
        "timestamp": le,
        "target": prendre(&mut champs, "target", CHAMP_MAX).unwrap_or_default(),
        "message": prendre(&mut champs, "message", MESSAGE_MAX).unwrap_or_default(),
        "status": champs.remove("status").and_then(|v| v.as_u64()).filter(|s| *s < 1000),
        "duration_ms": champs.remove("duration_ms").and_then(|v| v.as_f64()),
    });
    for nom in TEXTES {
        sortie[nom] = json!(prendre(&mut champs, nom, CHAMP_MAX));
    }
    let details = Value::Object(champs).to_string();
    if details != "{}" && details.len() <= DETAILS_MAX && !details.contains("\\u0000") {
        sortie["details"] = serde_json::from_str(&details).unwrap_or_default();
    }
    Some(sortie)
}

pub async fn recevoir(State(state): State<AppState>, corps: Bytes) -> Result<Response, Response> {
    let lignes: Vec<Value> =
        serde_json::from_slice(&corps).map_err(|_| invalide("liste de lignes JSON attendue"))?;
    if lignes.len() > LIGNES_MAX {
        return Err(invalide("trop de lignes dans un lot"));
    }
    let maintenant = Utc::now();
    let lignes: Vec<Value> = lignes
        .into_iter()
        .filter_map(|l| normaliser(l, maintenant))
        .collect();
    let sources: BTreeSet<String> = lignes
        .iter()
        .filter_map(|l| l["source"].as_str().map(String::from))
        .collect();
    let lignes: Vec<Value> = lignes
        .into_iter()
        .filter(|l| l["target"] != commun::journal::BATTEMENT)
        .collect();
    sqlx::query(
        "INSERT INTO services (source, vu) SELECT s, now() FROM unnest($1::text[]) s ON CONFLICT (source) DO UPDATE SET vu = now()",
    )
    .bind(sources.into_iter().collect::<Vec<_>>())
    .execute(state.pool())
    .await
    .map_err(bd)?;
    sqlx::query(
        "INSERT INTO lignes (le, source, niveau, cible, message, requete, methode, chemin, route, statut, duree_ms, ip, agent, compte, details)
         SELECT (l->>'timestamp')::timestamptz, l->>'source', l->>'level', l->>'target', l->>'message', l->>'request_id', l->>'method',
                l->>'path', l->>'route', (l->>'status')::smallint, (l->>'duration_ms')::real, l->>'ip', l->>'agent', l->>'user', l->'details'
         FROM jsonb_array_elements($1) WITH ORDINALITY AS t(l, rang) ORDER BY rang",
    )
    .bind(Value::Array(lignes))
    .execute(state.pool())
    .await
    .map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn lister(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let lu = |k: &str| q.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
    let mut r = QueryBuilder::<Postgres>::new(
        "SELECT id, le, source, niveau, cible, message, requete, methode, chemin, route, statut, duree_ms, ip, agent, compte, details
         FROM lignes WHERE true",
    );
    match lu("level") {
        None => {}
        Some("WARN") => {
            r.push(" AND niveau IN ('WARN', 'ERROR')");
        }
        Some("ERROR") => {
            r.push(" AND niveau IN ('WARN', 'ERROR') AND niveau = 'ERROR'");
        }
        Some(_) => return Err(invalide("level : WARN ou ERROR")),
    }
    if let Some(genre) = lu("kind") {
        if !SUIVIES.contains(&genre) && genre != "requete" {
            return Err(invalide(
                "kind : requete, connexion, action, consultation ou vps",
            ));
        }
        r.push(" AND cible = ").push_bind(genre.to_string());
        if genre != "requete" {
            r.push(" AND cible IN ('connexion', 'action', 'consultation', 'vps')");
        }
    }
    if lu("before").is_none() {
        let filtres: Vec<String> = [
            "source", "level", "kind", "q", "ip", "user", "request", "during",
        ]
        .into_iter()
        .filter_map(|k| lu(k).map(|v| format!("{k}={}", propre(v, CHAMP_MAX))))
        .collect();
        tracing::info!(target: "consultation", filtres = filtres.join(" "), "consultation du journal");
    }
    for (nom, colonne) in [
        ("source", "source"),
        ("request", "requete"),
        ("ip", "ip"),
        ("user", "compte"),
    ] {
        if let Some(v) = lu(nom) {
            r.push(format!(" AND {colonne} = "))
                .push_bind(v.to_string());
        }
    }
    if let Some(connexion) = lu("during") {
        let connexion: i64 = connexion
            .parse()
            .map_err(|_| invalide("during : identifiant d'une connexion SSH"))?;
        r.push(PENDANT).push_bind(connexion).push(")");
    }
    if let Some(mot) = lu("q") {
        let motif = format!("%{}%", commun::sql::echapper_like(&propre(mot, CHAMP_MAX)));
        r.push(" AND (message ILIKE ")
            .push_bind(motif.clone())
            .push(" OR chemin ILIKE ")
            .push_bind(motif)
            .push(")");
    }
    if let Some(avant) = lu("before") {
        let avant: i64 = avant
            .parse()
            .map_err(|_| invalide("before : identifiant de ligne"))?;
        r.push(" AND (le, id) < (SELECT le, id FROM lignes WHERE id = ")
            .push_bind(avant)
            .push(")");
    }
    r.push(" ORDER BY le DESC, id DESC LIMIT ").push_bind(PAGE);
    let lignes = r.build().fetch_all(state.pool()).await.map_err(bd)?;
    let ids: Vec<i64> = lignes
        .iter()
        .filter(|l| {
            SUIVIES.contains(&l.get::<&str, _>("cible")) && l.get::<Option<&str>, _>("ip").is_some()
        })
        .map(|l| l.get("id"))
        .collect();
    let habitudes: HashMap<i64, Habitude> = if ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as::<_, (i64, i64, DateTime<Utc>, Option<DateTime<Utc>>)>(HABITUDES)
            .bind(&ids)
            .fetch_all(state.pool())
            .await
            .map_err(bd)?
            .into_iter()
            .map(|(id, avant, depuis, fin)| (id, (avant, depuis, fin)))
            .collect()
    };
    let lignes: Vec<Value> = lignes
        .iter()
        .map(|l| {
            let habitude = habitudes.get(&l.get("id"));
            json!({
                "id": l.get::<i64, _>("id"),
                "at": l.get::<DateTime<Utc>, _>("le"),
                "source": l.get::<String, _>("source"),
                "level": l.get::<String, _>("niveau"),
                "target": l.get::<String, _>("cible"),
                "message": l.get::<String, _>("message"),
                "request": l.get::<Option<String>, _>("requete"),
                "method": l.get::<Option<String>, _>("methode"),
                "path": l.get::<Option<String>, _>("chemin"),
                "route": l.get::<Option<String>, _>("route"),
                "status": l.get::<Option<i16>, _>("statut"),
                "duration_ms": l.get::<Option<f32>, _>("duree_ms"),
                "ip": l.get::<Option<String>, _>("ip"),
                "agent": l.get::<Option<String>, _>("agent"),
                "user": l.get::<Option<String>, _>("compte"),
                "details": l.get::<Option<Value>, _>("details"),
                "seen": habitude.map(|(avant, depuis, _)| json!({"before": avant, "since": depuis})),
                "ended_at": habitude.and_then(|h| h.2),
            })
        })
        .collect();
    Ok(ok(&json!({
        "more": lignes.len() as i64 == PAGE,
        "logs": lignes,
        "retention": {
            "routine_days": state.config().conservation_courante_jours,
            "days": state.config().conservation_jours,
        },
    })))
}

pub async fn purger(pool: &PgPool, jours: i32, courante: i32) -> Result<u64, sqlx::Error> {
    let lignes = sqlx::query(
        "DELETE FROM lignes WHERE le < now() - make_interval(days => $1)
           AND (niveau NOT IN ('WARN', 'ERROR') AND cible NOT IN ('connexion', 'action', 'consultation', 'vps') OR le < now() - make_interval(days => $2))",
    )
    .bind(courante)
    .bind(jours)
    .execute(pool)
    .await?
    .rows_affected();
    sqlx::query("DELETE FROM services WHERE vu < now() - interval '7 days'")
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM analyses WHERE le < now() - make_interval(days => $1)")
        .bind(jours)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM anomalies WHERE derniere < now() - make_interval(days => $1)")
        .bind(jours)
        .execute(pool)
        .await?;
    Ok(lignes)
}
