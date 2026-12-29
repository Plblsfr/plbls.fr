use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::Response,
};
use commun::taniere::Admin;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    etat::AppState,
    http::{erreur, json},
};

pub const COOKIE: &str = "__Secure-plbls_sid";
const FRAICHE: Duration = Duration::from_secs(30);
const SECOURS: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garde {
    Admin,
    Public(&'static str),
}

impl Garde {
    pub fn motif(self) -> Option<&'static str> {
        match self {
            Garde::Admin => None,
            Garde::Public(m) => Some(m),
        }
    }
}

struct Entree {
    admin: Admin,
    vue: Instant,
}

#[derive(Default)]
pub struct Entrees(Mutex<HashMap<[u8; 32], Entree>>);

enum Refus {
    NonConnecte,
    PasAdministrateur(String),
    SansDoubleAuthentification(String),
    Indisponible,
}

#[derive(Deserialize)]
struct Moi {
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Roles {
    roles: Vec<String>,
    second_factor: bool,
}

fn session(entetes: &HeaderMap) -> Option<&str> {
    entetes
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|l| l.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(nom, _)| *nom == COOKIE)
        .map(|(_, v)| v.trim_matches('"'))
        .filter(|v| !v.is_empty())
}

async fn verifier(state: &AppState, session: &str) -> Result<Admin, Refus> {
    let cfg = state.config();
    let indisponible = |e: reqwest::Error| {
        tracing::warn!("gateway injoignable : {e}");
        Refus::Indisponible
    };
    let r = state
        .http()
        .get(format!("{}/auth/me", cfg.gateway_url))
        .header(header::COOKIE, format!("{COOKIE}={session}"))
        .send()
        .await
        .map_err(indisponible)?;
    let moi: Moi = match r.status().as_u16() {
        200 => r.json().await.map_err(indisponible)?,
        401 | 403 => return Err(Refus::NonConnecte),
        _ => return Err(Refus::Indisponible),
    };
    if moi.id.is_empty()
        || !moi
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(Refus::Indisponible);
    }
    let r = state
        .http()
        .get(format!(
            "{}/internal/users/{}/roles",
            cfg.gateway_url, moi.id
        ))
        .bearer_auth(&cfg.jeton_gateway)
        .send()
        .await
        .map_err(indisponible)?;
    if !r.status().is_success() {
        tracing::warn!(statut = %r.status(), "rôles refusés par le gateway");
        return Err(Refus::Indisponible);
    }
    let roles: Roles = r.json().await.map_err(indisponible)?;
    if !roles.roles.contains(&cfg.role) {
        return Err(Refus::PasAdministrateur(moi.name));
    }
    if !roles.second_factor {
        return Err(Refus::SansDoubleAuthentification(moi.name));
    }
    Ok(Admin {
        sub: moi.id,
        nom: moi.name,
    })
}

async fn entrer(state: &AppState, entetes: &HeaderMap) -> Result<Admin, Refus> {
    let session = session(entetes).ok_or(Refus::NonConnecte)?;
    let cle: [u8; 32] = Sha256::digest(session.as_bytes()).into();
    let connue = |age: Duration| {
        let cache = state.entrees().0.lock().unwrap();
        cache
            .get(&cle)
            .filter(|e| e.vue.elapsed() < age)
            .map(|e| e.admin.clone())
    };
    if let Some(a) = connue(FRAICHE) {
        return Ok(a);
    }
    match verifier(state, session).await {
        Ok(admin) => {
            let mut cache = state.entrees().0.lock().unwrap();
            cache.retain(|_, e| e.vue.elapsed() < SECOURS);
            cache.insert(
                cle,
                Entree {
                    admin: admin.clone(),
                    vue: Instant::now(),
                },
            );
            Ok(admin)
        }
        Err(Refus::Indisponible) => connue(SECOURS).ok_or(Refus::Indisponible),
        Err(r) => {
            state.entrees().0.lock().unwrap().remove(&cle);
            Err(r)
        }
    }
}

fn refuser(state: &AppState, r: Refus) -> Response {
    let interdit = |code: &str, message: &str, nom: String| {
        json(
            StatusCode::FORBIDDEN,
            &json!({ "error": code, "message": message, "name": nom, "plbls": state.config().plbls_url, "gateway": state.config().gateway_publique }),
        )
    };
    match r {
        Refus::NonConnecte => json(
            StatusCode::UNAUTHORIZED,
            &json!({ "error": "unauthorized", "message": "connexion requise", "gateway": state.config().gateway_publique }),
        ),
        Refus::PasAdministrateur(nom) => interdit(
            "not_admin",
            "il faut le rôle administrateur dans Keycloak",
            nom,
        ),
        Refus::SansDoubleAuthentification(nom) => interdit(
            "second_factor",
            "la double authentification est obligatoire pour administrer",
            nom,
        ),
        Refus::Indisponible => erreur(
            StatusCode::BAD_GATEWAY,
            "gateway_unavailable",
            "service de connexion injoignable",
        ),
    }
}

pub async fn garder(
    State((state, garde)): State<(AppState, Garde)>,
    mut req: Request,
    next: Next,
) -> Response {
    if !matches!(garde, Garde::Public(_)) {
        let lecture = matches!(*req.method(), Method::GET | Method::HEAD);
        let origine = req.headers().get(header::ORIGIN);
        if !lecture && origine.is_none_or(|o| o != state.config().url.as_str()) {
            return erreur(StatusCode::FORBIDDEN, "bad_origin", "origine non autorisée");
        }
        match entrer(&state, req.headers()).await {
            Ok(a) => {
                commun::journal::personne(&a.sub);
                req.extensions_mut().insert(Entrant(a));
            }
            Err(r) => return refuser(&state, r),
        }
    }
    next.run(req).await
}

#[derive(Clone)]
pub struct Entrant(pub Admin);

impl<S: Send + Sync> FromRequestParts<S> for Entrant {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
        parts
            .extensions
            .get::<Entrant>()
            .cloned()
            .ok_or_else(crate::http::interne)
    }
}
