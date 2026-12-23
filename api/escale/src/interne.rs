use axum::{extract::State, http::StatusCode, response::Response};
use serde_json::json;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{erreur, ok},
};

pub async fn moi(p: Personne) -> Response {
    ok(&json!({
        "sub": p.identite.sub,
        "name": p.identite.nom,
        "email": p.identite.email,
        "permissions": p.droits,
    }))
}

pub async fn invitation_virage(State(state): State<AppState>) -> Response {
    ok(&json!({ "url": state.config().invitation_virage }))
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
