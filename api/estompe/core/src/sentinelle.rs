use std::collections::HashMap;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::json;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    http::{write_err, write_json},
    servers,
    state::AppState,
};

const CHEMIN: &str = "/internal/sentinelle/alertes";
const TEXTE_MAX: usize = 3500;

pub fn router() -> OpenApiRouter<AppState> {
    let op = crate::openapi::operation(
        "interne",
        "Message de Plbls, avec notification, aux comptes qui administrent les accès : `{text, accounts}`, chaque `sub` de `accounts` est remplacé par son pseudo dans `text` ; répond `{sent}`. Jeton `SENTINELLE_TOKEN`, réseau interne ; 404 sans ce jeton",
        &[
            ("200", "ok"),
            ("400", "`text` vide ou de plus de 3500 caractères"),
            ("401", "jeton de Sentinelle attendu"),
            ("404", "jeton non configuré"),
            ("503", "aucun administrateur prévenu"),
        ],
        CHEMIN,
    );
    crate::openapi::documenter(
        OpenApiRouter::new().route(CHEMIN, post(alerter)),
        CHEMIN,
        utoipa::openapi::HttpMethod::Post,
        op,
    )
}

#[derive(Deserialize)]
struct Alerte {
    text: String,
    #[serde(default)]
    accounts: Vec<String>,
}

async fn alerter(State(state): State<AppState>, h: HeaderMap, Json(a): Json<Alerte>) -> Response {
    let attendu = &state.config().sentinelle_token;
    if attendu.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let donne = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !crate::api::jetons_egaux(attendu, donne) {
        return write_err(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "jeton de Sentinelle attendu",
        );
    }
    if a.text.trim().is_empty() || a.text.chars().count() > TEXTE_MAX {
        return write_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "text : 1 à 3500 caractères",
        );
    }
    let pool = match servers::pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let noms: HashMap<String, String> =
        match sqlx::query_as("SELECT keycloak_sub, pseudo FROM users WHERE keycloak_sub = ANY($1)")
            .bind(&a.accounts)
            .fetch_all(pool)
            .await
        {
            Ok(l) => l.into_iter().collect::<HashMap<_, _>>(),
            Err(e) => return servers::bd(e),
        };
    let texte = noms
        .iter()
        .fold(a.text, |t, (sub, pseudo)| t.replace(sub.as_str(), pseudo));
    match crate::arrivee::prevenir(&state, &texte).await {
        0 => write_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "no_admin",
            "aucun administrateur prévenu",
        ),
        n => write_json(StatusCode::OK, &json!({ "sent": n })),
    }
}
