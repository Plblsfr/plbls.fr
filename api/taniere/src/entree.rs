use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use commun::taniere::Admin;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    etat::AppState,
    http::{erreur, json},
    verrou,
};

const FRAICHE: Duration = Duration::from_secs(30);
const SECOURS: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garde {
    Admin,
    AdminProuve,
    AdminVerrouille,
    Connecte,
    AdminDepuisPlbls,
    Public(&'static str),
}

impl Garde {
    pub fn motif(self) -> Option<&'static str> {
        match self {
            Garde::Admin
            | Garde::AdminProuve
            | Garde::AdminVerrouille
            | Garde::Connecte
            | Garde::AdminDepuisPlbls => None,
            Garde::Public(m) => Some(m),
        }
    }
}

pub type Empreinte = [u8; 32];

struct Entree {
    admin: Admin,
    vue: Instant,
}

#[derive(Default)]
pub struct Entrees(Mutex<HashMap<Empreinte, Entree>>);

enum Refus {
    NonConnecte,
    PasAdministrateur(String),
    SansDoubleAuthentification(String),
    Verrouille(String),
    PreuveAncienne(String),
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

fn session<'a>(state: &AppState, entetes: &'a HeaderMap) -> Option<&'a str> {
    entetes
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|l| l.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(nom, _)| *nom == state.config().cookie)
        .map(|(_, v)| v.trim_matches('"'))
        .filter(|v| !v.is_empty())
}

pub fn empreinte(state: &AppState, entetes: &HeaderMap) -> Option<Empreinte> {
    session(state, entetes).map(|s| Sha256::digest(s.as_bytes()).into())
}

fn indisponible(e: reqwest::Error) -> Refus {
    tracing::warn!("gateway injoignable : {e}");
    Refus::Indisponible
}

async fn personne(state: &AppState, nom: HeaderName, valeur: &str) -> Result<Moi, Refus> {
    let r = state
        .http()
        .get(format!("{}/auth/me", state.config().gateway_url))
        .header(nom, valeur)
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
    Ok(moi)
}

async fn verifier(state: &AppState, session: &str) -> Result<Admin, Refus> {
    let moi = personne(
        state,
        header::COOKIE,
        &format!("{}={session}", state.config().cookie),
    )
    .await?;
    habiliter(state, moi.id, moi.name).await
}

async fn habiliter(state: &AppState, sub: String, nom: String) -> Result<Admin, Refus> {
    let cfg = state.config();
    let r = state
        .http()
        .get(format!("{}/internal/users/{sub}/roles", cfg.gateway_url))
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
        return Err(Refus::PasAdministrateur(nom));
    }
    if !roles.second_factor {
        return Err(Refus::SansDoubleAuthentification(nom));
    }
    Ok(Admin { sub, nom })
}

async fn entrer(state: &AppState, entetes: &HeaderMap) -> Result<Admin, Refus> {
    let session = session(state, entetes).ok_or(Refus::NonConnecte)?;
    let cle: Empreinte = Sha256::digest(session.as_bytes()).into();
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

pub async fn toujours_admin(state: &AppState, entetes: &HeaderMap) -> bool {
    entrer(state, entetes).await.is_ok()
}

fn refuser(state: &AppState, r: Refus) -> Response {
    let refus = |statut, code: &str, message: &str, nom: String| {
        json(
            statut,
            &json!({ "error": code, "message": message, "name": nom, "plbls": state.config().plbls_url, "gateway": state.config().gateway_publique }),
        )
    };
    match r {
        Refus::NonConnecte => json(
            StatusCode::UNAUTHORIZED,
            &json!({ "error": "unauthorized", "message": "connexion requise", "gateway": state.config().gateway_publique }),
        ),
        Refus::Verrouille(nom) => refus(
            StatusCode::UNAUTHORIZED,
            "locked",
            "Tanière est verrouillée.",
            nom,
        ),
        Refus::PreuveAncienne(nom) => refus(
            StatusCode::FORBIDDEN,
            "proof_required",
            "Confirme que c'est bien toi pour continuer.",
            nom,
        ),
        Refus::PasAdministrateur(nom) => refus(
            StatusCode::FORBIDDEN,
            "not_admin",
            "il faut le rôle administrateur dans Keycloak",
            nom,
        ),
        Refus::SansDoubleAuthentification(nom) => refus(
            StatusCode::FORBIDDEN,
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

async fn auteur(state: &AppState, entetes: &HeaderMap) -> Result<Auteur, Refus> {
    let porteur = entetes
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.starts_with("Bearer "));
    let moi = match (porteur, session(state, entetes)) {
        (Some(p), _) => personne(state, header::AUTHORIZATION, p).await?,
        (None, Some(s)) => {
            personne(
                state,
                header::COOKIE,
                &format!("{}={s}", state.config().cookie),
            )
            .await?
        }
        (None, None) => return Err(Refus::NonConnecte),
    };
    Ok(Auteur {
        sub: moi.id,
        nom: moi.name,
    })
}

pub async fn garder(
    State((state, garde)): State<(AppState, Garde)>,
    mut req: Request,
    next: Next,
) -> Response {
    let origine = req.headers().get(header::ORIGIN);
    let lecture = matches!(*req.method(), Method::GET | Method::HEAD);
    let refusee = !lecture
        && match garde {
            Garde::Public(_) => false,
            Garde::Connecte | Garde::AdminDepuisPlbls => {
                !req.headers().contains_key(header::AUTHORIZATION)
                    && origine.is_none_or(|o| !autorisee(&state, o))
            }
            Garde::Admin | Garde::AdminProuve | Garde::AdminVerrouille => {
                origine.is_none_or(|o| o != state.config().url.as_str())
            }
        };
    if refusee {
        return erreur(StatusCode::FORBIDDEN, "bad_origin", "origine non autorisée");
    }
    let entrant = match garde {
        Garde::Public(_) => return next.run(req).await,
        Garde::Connecte => match auteur(&state, req.headers()).await {
            Ok(a) => {
                commun::journal::personne(&a.sub);
                req.extensions_mut().insert(a);
                return next.run(req).await;
            }
            Err(r) => Err(r),
        },
        Garde::AdminDepuisPlbls => match auteur(&state, req.headers()).await {
            Ok(a) => habiliter(&state, a.sub, a.nom).await,
            Err(r) => Err(r),
        },
        Garde::AdminVerrouille => entrer(&state, req.headers()).await,
        Garde::Admin | Garde::AdminProuve => match entrer(&state, req.headers()).await {
            Ok(a) if !verrou::ouvert(&state, req.headers(), &a) => Err(Refus::Verrouille(a.nom)),
            Ok(a) if garde == Garde::AdminProuve && !verrou::prouve(&state, req.headers()) => {
                Err(Refus::PreuveAncienne(a.nom))
            }
            r => r,
        },
    };
    match entrant {
        Ok(a) => {
            commun::journal::personne(&a.sub);
            req.extensions_mut().insert(Entrant(a));
            next.run(req).await
        }
        Err(r) => refuser(&state, r),
    }
}

fn autorisee(state: &AppState, origine: &HeaderValue) -> bool {
    state
        .config()
        .origines
        .iter()
        .any(|o| origine == o.as_str())
}

pub async fn cors(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let origine = req
        .headers()
        .get(header::ORIGIN)
        .filter(|o| autorisee(&state, o))
        .cloned();
    let Some(origine) = origine else {
        return next.run(req).await;
    };
    let mut r = if req.method() == Method::OPTIONS {
        let mut r = StatusCode::NO_CONTENT.into_response();
        let h = r.headers_mut();
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static(
                "Authorization, Content-Type, X-Estompe-Platform, X-Estompe-Version",
            ),
        );
        h.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("600"),
        );
        r
    } else {
        next.run(req).await
    };
    let h = r.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origine);
    h.insert(
        header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    h.append(header::VARY, HeaderValue::from_static("Origin"));
    r
}

#[derive(Clone)]
pub struct Auteur {
    pub sub: String,
    pub nom: String,
}

impl<S: Send + Sync> FromRequestParts<S> for Auteur {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
        parts
            .extensions
            .get::<Auteur>()
            .cloned()
            .ok_or_else(crate::http::interne)
    }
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
