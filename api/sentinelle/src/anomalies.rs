use std::collections::HashMap;

use axum::{
    extract::{Query, State},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    etat::AppState,
    http::{bd, invalide, ok},
    regles::{REGLES, phrase, regle_de, sujet_est_un_compte},
};

const ACTIVE_MINUTES: i32 = 15;
const REPRISE_MINUTES: i32 = 60;

pub async fn detecter(pool: &PgPool) -> Result<(), sqlx::Error> {
    for r in &REGLES {
        for l in sqlx::query(r.sql).fetch_all(pool).await? {
            let (sujet, precision): (String, String) = (l.get(0), l.get(1));
            let (debut, derniere): (DateTime<Utc>, DateTime<Utc>) = (l.get(2), l.get(3));
            let nombre: i64 = l.get(4);
            let connue = sqlx::query(
                "UPDATE anomalies SET derniere = GREATEST(derniere, $4), nombre = GREATEST(nombre, $5)
                 WHERE regle = $1 AND sujet = $2 AND precision = $3 AND derniere > $6 - make_interval(mins => $7)",
            )
            .bind(r.cle)
            .bind(&sujet)
            .bind(&precision)
            .bind(derniere)
            .bind(nombre)
            .bind(debut)
            .bind(REPRISE_MINUTES)
            .execute(pool)
            .await?
            .rows_affected();
            if connue == 0 {
                tracing::info!(regle = r.cle, sujet, nombre, "anomalie repérée");
                sqlx::query(
                    "INSERT INTO anomalies (regle, sujet, precision, debut, derniere, nombre, prevenue) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(r.cle)
                .bind(&sujet)
                .bind(&precision)
                .bind(debut)
                .bind(derniere)
                .bind(nombre)
                .bind(!r.alerte)
                .execute(pool)
                .await?;
            }
        }
    }
    Ok(())
}

pub async fn apercu(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let periode = q.get("period").map_or("24h", String::as_str);
    let (heures, pas) = match periode {
        "24h" => (24, 900),
        "7d" => (168, 7200),
        _ => return Err(invalide("period : 24h ou 7d")),
    };
    let pool = state.pool();
    let anomalies = sqlx::query(
        "SELECT id, regle, sujet, debut, derniere, nombre, derniere > now() - make_interval(mins => $2), precision FROM anomalies
         WHERE derniere > now() - make_interval(hours => $1) ORDER BY derniere DESC LIMIT 50",
    )
    .bind(heures)
    .bind(ACTIVE_MINUTES)
    .fetch_all(pool);
    let services = sqlx::query(
        "SELECT source, count(*) FILTER (WHERE cible = 'requete'), count(*) FILTER (WHERE niveau = 'ERROR'),
                count(*) FILTER (WHERE cible = 'requete' AND statut IN (401, 403, 429)),
                percentile_cont(0.95) WITHIN GROUP (ORDER BY duree_ms) FILTER (WHERE cible = 'requete'), max(le)
         FROM lignes WHERE le > now() - make_interval(hours => $1) GROUP BY source ORDER BY 3 DESC, 2 DESC, source",
    )
    .bind(heures)
    .fetch_all(pool);
    let points = sqlx::query(
        "SELECT to_timestamp(t), COALESCE(e, 0), COALESCE(r, 0)
         FROM generate_series((floor(extract(epoch FROM now() - make_interval(hours => $1)) / $2) * $2)::bigint, extract(epoch FROM now())::bigint, $2) t
         LEFT JOIN (
           SELECT (floor(extract(epoch FROM le) / $2) * $2)::bigint AS t, count(*) FILTER (WHERE niveau = 'ERROR') AS e,
                  count(*) FILTER (WHERE statut IN (401, 403, 429)) AS r
           FROM lignes WHERE niveau IN ('WARN', 'ERROR') AND le > now() - make_interval(hours => $1) GROUP BY 1
         ) l USING (t) ORDER BY t",
    )
    .bind(heures)
    .bind(pas)
    .fetch_all(pool);
    let erreurs = sqlx::query(
        "SELECT source, CASE WHEN cible = 'requete' THEN concat_ws(' ', methode, COALESCE(route, chemin), statut) ELSE message END AS texte,
                count(*), max(le)
         FROM lignes WHERE niveau = 'ERROR' AND le > now() - make_interval(hours => $1) GROUP BY 1, 2 ORDER BY 3 DESC, 4 DESC LIMIT 10",
    )
    .bind(heures)
    .fetch_all(pool);
    let (anomalies, services, points, erreurs) =
        tokio::try_join!(anomalies, services, points, erreurs).map_err(bd)?;
    let date = |l: &sqlx::postgres::PgRow, i: usize| l.get::<DateTime<Utc>, _>(i);
    let anomalies: Vec<Value> = anomalies
        .iter()
        .map(|l| {
            let (regle, sujet, nombre): (String, String, i64) = (l.get(1), l.get(2), l.get(5));
            let (titre, detail) = phrase(&regle, &sujet, &l.get::<String, _>(7), nombre);
            let ponctuelle = regle_de(&regle).is_some_and(|r| r.ponctuelle);
            json!({
                "id": l.get::<i64, _>(0),
                "rule": regle,
                "subject": sujet,
                "account": sujet_est_un_compte(&regle),
                "title": titre,
                "detail": detail,
                "since": date(l, 3),
                "last": date(l, 4),
                "count": nombre,
                "once": ponctuelle,
                "active": l.get::<bool, _>(6),
            })
        })
        .collect();
    let services: Vec<Value> = services
        .iter()
        .map(|l| {
            json!({
                "source": l.get::<String, _>(0),
                "requests": l.get::<i64, _>(1),
                "errors": l.get::<i64, _>(2),
                "refused": l.get::<i64, _>(3),
                "p95_ms": l.get::<Option<f64>, _>(4),
                "last": date(l, 5),
            })
        })
        .collect();
    let points: Vec<Value> = points
        .iter()
        .map(|l| json!({"at": date(l, 0), "errors": l.get::<i64, _>(1), "refused": l.get::<i64, _>(2)}))
        .collect();
    let erreurs: Vec<Value> = erreurs
        .iter()
        .map(|l| {
            json!({
                "source": l.get::<String, _>(0),
                "text": l.get::<String, _>(1),
                "count": l.get::<i64, _>(2),
                "last": date(l, 3),
            })
        })
        .collect();
    Ok(ok(&json!({
        "period": periode,
        "step": pas,
        "anomalies": anomalies,
        "services": services,
        "points": points,
        "errors": erreurs,
    })))
}
