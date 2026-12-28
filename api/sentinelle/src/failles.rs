use axum::{Json, extract::State, response::Response};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

use crate::{
    etat::AppState,
    http::{bd, invalide, ok, sans_contenu},
};

const FAILLES_MAX: usize = 5000;
const GRAVITES: [&str; 2] = ["CRITICAL", "HIGH"];

#[derive(Deserialize)]
pub struct Faille {
    id: String,
    package: String,
    version: String,
    #[serde(default)]
    fixed: String,
    severity: String,
    #[serde(default)]
    title: String,
}

#[derive(Deserialize)]
pub struct Analyse {
    element: String,
    flaws: Vec<Faille>,
}

pub async fn recevoir(
    State(state): State<AppState>,
    Json(a): Json<Analyse>,
) -> Result<Response, Response> {
    let court = |t: &str, max: usize| {
        t.chars()
            .filter(|c| *c != '\0')
            .take(max)
            .collect::<String>()
    };
    let element = court(a.element.trim(), 100);
    if element.is_empty() || a.flaws.len() > FAILLES_MAX {
        return Err(invalide("element et au plus 5000 flaws attendus"));
    }
    if a.flaws
        .iter()
        .any(|f| !GRAVITES.contains(&f.severity.as_str()))
    {
        return Err(invalide("severity : CRITICAL ou HIGH"));
    }
    let colonne = |lire: fn(&Faille) -> &str, max: usize| -> Vec<String> {
        a.flaws.iter().map(|f| court(lire(f), max)).collect()
    };
    let mut t = state.pool().begin().await.map_err(bd)?;
    sqlx::query("INSERT INTO analyses (element, le) VALUES ($1, now()) ON CONFLICT (element) DO UPDATE SET le = now()")
        .bind(&element)
        .execute(&mut *t)
        .await
        .map_err(bd)?;
    let (references, paquets, versions) = (
        colonne(|f| &f.id, 100),
        colonne(|f| &f.package, 200),
        colonne(|f| &f.version, 100),
    );
    sqlx::query(
        "DELETE FROM failles WHERE element = $1
           AND (reference, paquet, version) NOT IN (SELECT * FROM unnest($2::text[], $3::text[], $4::text[]))",
    )
    .bind(&element)
    .bind(&references)
    .bind(&paquets)
    .bind(&versions)
    .execute(&mut *t)
    .await
    .map_err(bd)?;
    sqlx::query(
        "INSERT INTO failles (element, reference, paquet, version, corrigee, gravite, titre)
         SELECT DISTINCT ON (r, p, v) $1, r, p, v, c, g, d
         FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[]) AS x(r, p, v, c, g, d)
         ON CONFLICT (element, reference, paquet, version)
         DO UPDATE SET corrigee = EXCLUDED.corrigee, gravite = EXCLUDED.gravite, titre = EXCLUDED.titre",
    )
    .bind(&element)
    .bind(&references)
    .bind(&paquets)
    .bind(&versions)
    .bind(colonne(|f| &f.fixed, 200))
    .bind(colonne(|f| &f.severity, 10))
    .bind(colonne(|f| &f.title, 300))
    .execute(&mut *t)
    .await
    .map_err(bd)?;
    t.commit().await.map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn lister(State(state): State<AppState>) -> Result<Response, Response> {
    let analyses = sqlx::query(
        "SELECT element, le, le < now() - interval '3 days' FROM analyses ORDER BY element",
    )
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let failles = sqlx::query(
        "SELECT reference, paquet, version, corrigee, gravite, titre, min(premiere), array_agg(element ORDER BY element)
         FROM failles GROUP BY 1, 2, 3, 4, 5, 6 ORDER BY gravite, corrigee = '', min(premiere) DESC, paquet LIMIT 300",
    )
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let texte = |l: &sqlx::postgres::PgRow, i: usize| l.get::<String, _>(i);
    Ok(ok(&json!({
        "elements": analyses.iter().map(|l| json!({
            "name": texte(l, 0), "at": l.get::<DateTime<Utc>, _>(1), "stale": l.get::<bool, _>(2),
        })).collect::<Vec<Value>>(),
        "flaws": failles.iter().map(|l| json!({
            "id": texte(l, 0), "package": texte(l, 1), "version": texte(l, 2), "fixed": texte(l, 3), "severity": texte(l, 4),
            "title": texte(l, 5), "since": l.get::<DateTime<Utc>, _>(6), "elements": l.get::<Vec<String>, _>(7),
        })).collect::<Vec<Value>>(),
    })))
}
