use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use commun::identite as identity;

use crate::{AppState, error::ApiError};

#[derive(Debug, Clone)]
pub enum Caller {
    User(String),
    Service(String),
    Admin(commun::taniere::Admin),
}

fn entete<'a>(h: &'a HeaderMap, nom: &str) -> Option<&'a str> {
    h.get(nom).and_then(|v| v.to_str().ok())
}

pub fn bearer(h: &HeaderMap) -> Option<&str> {
    entete(h, header::AUTHORIZATION.as_str())
        .and_then(|v| v.split_once(' '))
        .filter(|(s, _)| s.eq_ignore_ascii_case("bearer"))
        .map(|(_, t)| t.trim())
}

impl FromRequestParts<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let h = &parts.headers;
        if let Some(a) = commun::taniere::admin(h, &state.settings.server.taniere_token) {
            return Ok(Caller::Admin(a));
        }
        if let Some(jeton) = bearer(h) {
            return state
                .settings
                .services
                .trouver(jeton)
                .map(|n| {
                    commun::journal::personne(&format!("service:{n}"));
                    Caller::Service(n.to_string())
                })
                .ok_or(ApiError::Unauthorized);
        }
        let sub = entete(h, "x-user-id").ok_or(ApiError::Unauthorized)?;
        let roles = entete(h, "x-user-roles").unwrap_or_default();
        let client = entete(h, "x-client-id").unwrap_or_default();
        let name = entete(h, "x-user-name").unwrap_or_default();
        let email = entete(h, "x-user-email").unwrap_or_default();
        let ts = entete(h, "x-identity-ts")
            .and_then(|v| v.parse().ok())
            .ok_or(ApiError::Unauthorized)?;
        let sig = entete(h, "x-identity-sig").ok_or(ApiError::Unauthorized)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let champs = identity::Champs {
            id: sub,
            roles,
            client,
            ts,
            name,
            email,
        };
        if !identity::verify(&state.settings.identity.secret, &champs, sig, now) {
            return Err(ApiError::Unauthorized);
        }
        commun::journal::personne(sub);
        Ok(Caller::User(sub.to_string()))
    }
}

impl Caller {
    pub fn actor(&self) -> String {
        match self {
            Caller::User(sub) => sub.clone(),
            Caller::Service(n) => format!("service:{n}"),
            Caller::Admin(a) => a.sub.clone(),
        }
    }

    pub fn service(&self) -> Result<&str, ApiError> {
        match self {
            Caller::Service(n) => Ok(n),
            Caller::User(_) | Caller::Admin(_) => Err(ApiError::Forbidden),
        }
    }

    pub fn service_estompe(&self) -> Result<(), ApiError> {
        if self.service()? == "estompe" {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }

    pub async fn exiger_admin(&self, state: &AppState) -> Result<String, ApiError> {
        let Caller::Admin(a) = self else {
            return Err(ApiError::Forbidden);
        };
        let nom = Some(a.nom.as_str()).filter(|n| !n.is_empty());
        let _ = crate::annuaire::vu(&state.db, &a.sub, None, nom).await;
        Ok(a.sub.clone())
    }
}
