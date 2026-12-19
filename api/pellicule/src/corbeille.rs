use axum::{extract::State, response::Response};
use serde_json::json;
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, ok},
    medias::effacer_definitivement,
};

pub async fn purger(state: &AppState) -> Result<usize, sqlx::Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM medias WHERE supprime_le < now() - make_interval(days => $1)",
    )
    .bind(state.config().corbeille_jours)
    .fetch_all(state.pool())
    .await?;
    effacer_definitivement(state, &ids).await
}

pub async fn vider(State(state): State<AppState>, p: Personne) -> Response {
    let ids: Vec<Uuid> = match sqlx::query_scalar(
        "SELECT id FROM medias WHERE proprietaire = $1 AND supprime_le IS NOT NULL",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await
    {
        Ok(i) => i,
        Err(e) => return bd(e),
    };
    match effacer_definitivement(&state, &ids).await {
        Ok(n) => ok(&json!({ "deleted": n })),
        Err(e) => bd(e),
    }
}
