//! Routes internes (jamais exposées par le reverse proxy public), protégées par un token statique
//! (`GATEWAY_INTERNE_TOKEN`, 404 si vide) pour les micro-services du réseau Docker.

use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::json;
use subtle::ConstantTimeEq;

use crate::AppState;

const DEFAULT_MAX: u32 = 20;

pub fn router() -> Router<AppState> {
    Router::new().route("/internal/users", get(users))
}

/// Compare le Bearer reçu au token statique, à temps constant.
fn bearer_matches(headers: &HeaderMap, token: &[u8]) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split_once(' '))
        .filter(|(s, _)| s.eq_ignore_ascii_case("bearer"))
        .is_some_and(|(_, t)| bool::from(t.trim().as_bytes().ct_eq(token)))
}

fn page_suivante(trouves: usize, first: u32, max: u32) -> Option<u32> {
    (trouves == max as usize)
        .then(|| first.checked_add(max))
        .flatten()
}

fn commence_par(email: Option<&str>, prefix: &str) -> bool {
    prefix.is_empty() || email.is_some_and(|e| e.to_lowercase().starts_with(prefix))
}

#[derive(Deserialize)]
struct Params {
    /// Début d'e-mail. Vide : tous les comptes, seulement si `GATEWAY__INTERNAL__LIST_ALL=true` (synchronisation d'aegis).
    #[serde(default)]
    email: String,
    #[serde(default)]
    first: u32,
    max: Option<u32>,
}

/// `GET /internal/users?email=jean&first=0&max=20` → `{users: [{id, email, name}], first, max, next}`.
/// `next` = valeur de `first` de la page suivante, `null` en dernière page. Une page peut contenir moins de
/// `max` comptes (ceux dont seul le nom correspond sont écartés) : on s'arrête quand `next` est `null`.
async fn users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(p): Query<Params>,
) -> Response {
    let token = state.settings.internal.token.as_bytes();
    if token.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !bearer_matches(&headers, token) {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
        )
            .into_response();
    }
    let prefix = p.email.trim().to_lowercase();
    if prefix.is_empty() && !state.settings.internal.list_all {
        return (StatusCode::BAD_REQUEST, "email requis").into_response();
    }
    let max = p
        .max
        .unwrap_or(DEFAULT_MAX)
        .clamp(1, state.settings.internal.max_page_size.max(1));
    let found = match state.oidc.search_users(&prefix, p.first, max).await {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("recherche de comptes: {e:#}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let next = page_suivante(found.len(), p.first, max);
    let users: Vec<_> = found
        .into_iter()
        .filter(|u| commence_par(u.email.as_deref(), &prefix))
        .map(|u| json!({"id": u.id, "email": u.email, "name": u.nom()}))
        .collect();
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"users": users, "first": p.first, "max": max, "next": next})),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compte_sans_email_seulement_dans_la_liste_complete() {
        assert!(commence_par(None, ""));
        assert!(!commence_par(None, "jean"));
        assert!(commence_par(Some("Jean@plbls.fr"), "jean"));
        assert!(!commence_par(Some("anne@plbls.fr"), "jean"));
    }

    #[test]
    fn next_page_without_overflow() {
        assert_eq!(page_suivante(20, 0, 20), Some(20));
        assert_eq!(page_suivante(19, 0, 20), None);
        assert_eq!(page_suivante(20, u32::MAX - 10, 20), None);
    }
}
