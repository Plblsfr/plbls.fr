use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use axum::{extract::State, response::Response};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};

use crate::{
    etat::AppState,
    http::{bd, ok},
};

const FRAICHEUR: Duration = Duration::from_secs(10);

#[derive(Clone, Serialize)]
pub struct Jour {
    pub date: NaiveDate,
    pub total: i32,
    pub ok: i32,
    pub latency_ms: Option<i64>,
}

#[derive(FromRow)]
struct Publique {
    id: i64,
    nom: String,
    groupe: String,
    active: bool,
    en_ligne: Option<bool>,
    depuis: Option<DateTime<Utc>>,
    latence: Option<i32>,
}

#[derive(FromRow, Serialize)]
struct Incident {
    id: i64,
    monitor_id: i64,
    name: String,
    started_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
}

pub fn etat(active: bool, en_ligne: Option<bool>) -> &'static str {
    match (active, en_ligne) {
        (false, _) => "paused",
        (true, None) => "pending",
        (true, Some(true)) => "up",
        (true, Some(false)) => "down",
    }
}

pub async fn journees(
    pool: &PgPool,
    fuseau: &str,
    jours: i32,
) -> sqlx::Result<HashMap<i64, Vec<Jour>>> {
    let lignes: Vec<(i64, NaiveDate, i32, i32, i64)> = sqlx::query_as(
        "SELECT surveillance_id, jour, total, reussies, latence_somme FROM journees
         WHERE jour > (now() AT TIME ZONE $2)::date - $1 ORDER BY jour",
    )
    .bind(jours)
    .bind(fuseau)
    .fetch_all(pool)
    .await?;
    let mut par_id: HashMap<i64, Vec<Jour>> = HashMap::new();
    for (id, date, total, ok, somme) in lignes {
        par_id.entry(id).or_default().push(Jour {
            date,
            total,
            ok,
            latency_ms: (ok > 0).then(|| somme / i64::from(ok)),
        });
    }
    Ok(par_id)
}

async fn calculer(pool: &PgPool, fuseau: &str, periode: i32) -> sqlx::Result<Value> {
    let mut jours = journees(pool, fuseau, periode).await?;
    let liste: Vec<Publique> = sqlx::query_as(
        "SELECT id, nom, groupe, active, en_ligne, depuis, latence FROM surveillances
         WHERE publique ORDER BY groupe, nom, id",
    )
    .fetch_all(pool)
    .await?;
    let incidents: Vec<Incident> = sqlx::query_as(
        "SELECT i.id, s.id AS monitor_id, s.nom AS name, i.debut AS started_at, i.fin AS ended_at
         FROM incidents i JOIN surveillances s ON s.id = i.surveillance_id
         WHERE s.publique ORDER BY i.fin IS NOT NULL, i.debut DESC LIMIT 20",
    )
    .fetch_all(pool)
    .await?;
    let aujourdhui: NaiveDate = sqlx::query_scalar("SELECT (now() AT TIME ZONE $1)::date")
        .bind(fuseau)
        .fetch_one(pool)
        .await?;
    let surveillances: Vec<Value> = liste
        .into_iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.nom,
                "group": s.groupe,
                "state": etat(s.active, s.en_ligne),
                "since": s.depuis,
                "latency_ms": s.latence,
                "days": jours.remove(&s.id).unwrap_or_default(),
            })
        })
        .collect();
    Ok(json!({
        "today": aujourdhui,
        "history_days": periode,
        "updated_at": Utc::now(),
        "monitors": surveillances,
        "incidents": incidents,
    }))
}

pub async fn lire(State(state): State<AppState>) -> Response {
    let mut cache = state.statut().lock().await;
    if let Some((quand, v)) = cache.as_ref()
        && quand.elapsed() < FRAICHEUR
    {
        return ok(v);
    }
    match calculer(state.pool(), &state.config().fuseau, state.config().jours).await {
        Ok(v) => {
            let r = ok(&v);
            *cache = Some((Instant::now(), v));
            r
        }
        Err(e) => bd(e),
    }
}
