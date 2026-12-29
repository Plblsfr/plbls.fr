use axum::{extract::State, http::StatusCode, response::Response};
use serde_json::json;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, erreur, ok},
    personnes,
};

pub async fn moi(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    personnes::noter(state.pool(), &p.identite, chrono::Utc::now())
        .await
        .map_err(bd)?;
    let mut permissions = json!(p.droits);
    permissions["admin"] = json!(state.administre(&p.identite.sub).await.unwrap_or_default());
    Ok(ok(&json!({
        "sub": p.identite.sub,
        "name": p.identite.nom,
        "email": p.identite.email,
        "permissions": permissions,
        "sections": p.droits.sections(),
        "heartbeat_seconds": state.config().battement.as_secs(),
    })))
}

pub async fn sante() -> Response {
    ok(&json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

pub async fn pret(State(state): State<AppState>) -> Response {
    match sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(state.pool())
        .await
    {
        Ok(_) => ok(&json!({ "status": "ready" })),
        Err(_) => erreur(
            StatusCode::SERVICE_UNAVAILABLE,
            "not_ready",
            "base injoignable",
        ),
    }
}
