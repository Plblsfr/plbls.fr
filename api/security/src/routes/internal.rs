//! Routes internes (jamais exposées par le reverse proxy public), protégées par un token statique
//! (`GATEWAY_INTERNE_TOKEN`, 404 si vide) pour les micro-services du réseau Docker.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use crate::{
    AppState,
    routes::{cles::CLE, compte::OTP},
};

const DEFAULT_MAX: u32 = 20;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/internal/users", get(users))
        .route("/internal/users/{id}/roles", get(roles))
        .route(
            "/internal/users/{id}/suspension",
            put(suspendre).delete(retablir),
        )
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

fn refus(state: &AppState, headers: &HeaderMap) -> Option<Response> {
    let token = state.settings.internal.token.as_bytes();
    if token.is_empty() {
        return Some(StatusCode::NOT_FOUND.into_response());
    }
    if !bearer_matches(headers, token) {
        return Some(
            (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Bearer")],
            )
                .into_response(),
        );
    }
    None
}

fn id_valide(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn protege(moyen: &Value) -> bool {
    [OTP, CLE].iter().any(|t| moyen["type"] == *t)
}

async fn roles(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
    }
    if !id_valide(&id) {
        return (StatusCode::BAD_REQUEST, "id invalide").into_response();
    }
    let (roles, moyens) = tokio::join!(state.oidc.realm_roles(&id), state.oidc.moyens(&id));
    match roles {
        Ok(Some(roles)) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({
                "roles": roles,
                "second_factor": moyens.is_ok_and(|m| m.iter().any(protege)),
            })),
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::warn!("rôles d'un compte: {e:#}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

async fn suspendre(state: State<AppState>, headers: HeaderMap, id: Path<String>) -> Response {
    activer(state, headers, id, false).await
}

async fn retablir(state: State<AppState>, headers: HeaderMap, id: Path<String>) -> Response {
    activer(state, headers, id, true).await
}

async fn activer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    actif: bool,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
    }
    if !id_valide(&id) {
        return (StatusCode::BAD_REQUEST, "id invalide").into_response();
    }
    match changer_etat(&state, &id, actif).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::warn!("suspension d'un compte: {e:#}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

async fn changer_etat(state: &AppState, id: &str, actif: bool) -> anyhow::Result<bool> {
    if !state.oidc.activer(id, actif).await? {
        return Ok(false);
    }
    if actif {
        state.store.retablir(id).await?;
    } else {
        state.store.suspendre(id).await?;
        if let Err(e) = state.oidc.fermer_autres_sessions(id, None).await {
            tracing::warn!("sessions d'un compte suspendu: {e:#}");
        }
    }
    Ok(true)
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

/// `GET /internal/users?email=jean&first=0&max=20` → `{users: [{id, email, name, enabled}], first, max, next}`.
/// `next` = valeur de `first` de la page suivante, `null` en dernière page. Une page peut contenir moins de
/// `max` comptes (ceux dont seul le nom correspond sont écartés) : on s'arrête quand `next` est `null`.
async fn users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(p): Query<Params>,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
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
        .map(|u| json!({"id": u.id, "email": u.email, "name": u.nom(), "enabled": u.enabled.unwrap_or(true)}))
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
    use crate::testutil::etat;
    use axum::{body::to_bytes, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn roles_d_un_compte_a_jour_et_reserves_au_jeton() {
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        let mut reglages = (*state.settings).clone();
        let lire = |state: AppState, id: &'static str, jeton: &'static str| async move {
            let r = Request::get(format!("/internal/users/{id}/roles"))
                .header("authorization", format!("Bearer {jeton}"))
                .body(axum::body::Body::empty())
                .unwrap();
            let rep = router().with_state(state).oneshot(r).await.unwrap();
            let statut = rep.status().as_u16();
            let corps = to_bytes(rep.into_body(), 1 << 16).await.unwrap();
            (statut, String::from_utf8(corps.to_vec()).unwrap())
        };
        assert_eq!(lire(state.clone(), "admin-1", "interne").await.0, 404);
        reglages.internal.token = "interne".into();
        state.settings = std::sync::Arc::new(reglages);
        assert_eq!(lire(state.clone(), "admin-1", "autre").await.0, 401);
        assert_eq!(
            lire(state.clone(), "admin-1", "interne").await,
            (
                200,
                r#"{"roles":["user","administrateur"],"second_factor":false}"#.into()
            )
        );
        kc.compte().otp = Some("123456".into());
        assert_eq!(
            lire(state.clone(), "admin-1", "interne").await,
            (
                200,
                r#"{"roles":["user","administrateur"],"second_factor":true}"#.into()
            )
        );
        assert_eq!(lire(state.clone(), "desactive", "interne").await.0, 404);
        assert_eq!(lire(state.clone(), "inconnu", "interne").await.0, 404);
        assert_eq!(lire(state, "a%2Fb", "interne").await.0, 400);
    }

    #[tokio::test]
    async fn suspension_coupe_keycloak_les_sessions_et_redis() {
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        let mut reglages = (*state.settings).clone();
        reglages.internal.token = "interne".into();
        state.settings = std::sync::Arc::new(reglages);
        let appeler = |methode: &'static str, id: &'static str, jeton: &'static str| {
            let r = Request::builder()
                .method(methode)
                .uri(format!("/internal/users/{id}/suspension"))
                .header("authorization", format!("Bearer {jeton}"))
                .body(axum::body::Body::empty())
                .unwrap();
            let app = router().with_state(state.clone());
            async move { app.oneshot(r).await.unwrap().status().as_u16() }
        };
        assert_eq!(appeler("PUT", "a-suspendre", "autre").await, 401);
        assert_eq!(appeler("PUT", "inconnu", "interne").await, 404);
        assert_eq!(appeler("PUT", "a-suspendre", "interne").await, 204);
        assert!(kc.compte().desactive);
        assert!(kc.compte().sessions.is_empty());
        let suspendu = state.store.suspendu("a-suspendre").await.unwrap();
        assert_eq!(appeler("DELETE", "a-suspendre", "interne").await, 204);
        assert!(suspendu);
        assert!(!kc.compte().desactive);
        assert!(!state.store.suspendu("a-suspendre").await.unwrap());
    }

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
