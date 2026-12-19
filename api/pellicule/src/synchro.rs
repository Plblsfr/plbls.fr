use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, corps, invalide, json, ok},
    medias::{COLONNES, Media},
};

pub const SEUIL_CONFIRMATION: i64 = 50;
const PAGE: i64 = 1000;
const IDS_MAX: usize = 10_000;

#[derive(Deserialize)]
pub struct Depuis {
    #[serde(default)]
    since: i64,
}

pub async fn synchroniser(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<Depuis>,
) -> Response {
    let mut lignes = match sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m WHERE m.proprietaire = $1 AND m.revision > $2
         ORDER BY m.revision LIMIT $3"
    )))
    .bind(p.sub())
    .bind(q.since)
    .bind(PAGE + 1)
    .fetch_all(state.pool())
    .await
    {
        Ok(l) => l,
        Err(e) => return bd(e),
    };
    let suite = lignes.len() as i64 > PAGE;
    lignes.truncate(PAGE as usize);
    let revision = lignes.last().map_or(q.since, |m| m.revision);
    ok(&json!({ "media": lignes, "revision": revision, "more": suite }))
}

#[derive(Deserialize)]
struct Retraits {
    source_ids: Vec<String>,
    #[serde(default)]
    confirm: bool,
}

pub async fn retires(
    State(state): State<AppState>,
    p: Personne,
    Path(appareil): Path<String>,
    octets: Bytes,
) -> Response {
    let r: Retraits = match corps(&octets, "corps JSON attendu : {source_ids, confirm}") {
        Ok(r) => r,
        Err(r) => return r,
    };
    if r.source_ids.len() > IDS_MAX {
        return invalide("10 000 identifiants au plus par appel");
    }
    let compte: i64 = match sqlx::query_scalar(
        "SELECT count(*) FROM medias WHERE proprietaire = $1 AND source_appareil = $2
           AND source_id = ANY($3) AND supprime_le IS NULL",
    )
    .bind(p.sub())
    .bind(&appareil)
    .bind(&r.source_ids)
    .fetch_one(state.pool())
    .await
    {
        Ok(c) => c,
        Err(e) => return bd(e),
    };
    if compte > SEUIL_CONFIRMATION && !r.confirm {
        return json(
            StatusCode::CONFLICT,
            &json!({
                "error": "confirmation_required",
                "message": format!("{compte} photos et vidéos à mettre à la corbeille : confirmation requise"),
                "count": compte,
            }),
        );
    }
    match sqlx::query(
        "UPDATE medias SET supprime_le = now(), revision = nextval('revision')
         WHERE proprietaire = $1 AND source_appareil = $2 AND source_id = ANY($3) AND supprime_le IS NULL",
    )
    .bind(p.sub())
    .bind(&appareil)
    .bind(&r.source_ids)
    .execute(state.pool())
    .await
    {
        Ok(x) => ok(&json!({ "trashed": x.rows_affected() })),
        Err(e) => bd(e),
    }
}
