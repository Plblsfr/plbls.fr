use axum::{
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

use crate::moteur::ErreurMoteur;

pub fn json<T: Serialize + ?Sized>(statut: StatusCode, corps: &T) -> Response {
    let mut r = (statut, serde_json::to_vec(corps).unwrap_or_default()).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub fn ok<T: Serialize + ?Sized>(corps: &T) -> Response {
    json(StatusCode::OK, corps)
}

pub fn cree<T: Serialize + ?Sized>(corps: &T) -> Response {
    json(StatusCode::CREATED, corps)
}

pub fn sans_contenu() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

pub fn erreur(statut: StatusCode, code: &str, message: &str) -> Response {
    json(statut, &json!({ "error": code, "message": message }))
}

pub fn introuvable() -> Response {
    Erreur::introuvable("introuvable").into_response()
}

pub fn interne() -> Response {
    Erreur::interne().into_response()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Erreur {
    pub statut: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl Erreur {
    pub fn new(statut: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            statut,
            code,
            message: message.into(),
        }
    }

    pub fn invalide(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid", message)
    }

    pub fn introuvable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn conflit(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    pub fn interne() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "erreur interne",
        )
    }
}

impl IntoResponse for Erreur {
    fn into_response(self) -> Response {
        erreur(self.statut, self.code, &self.message)
    }
}

impl From<ErreurMoteur> for Erreur {
    fn from(e: ErreurMoteur) -> Self {
        match e {
            ErreurMoteur::Introuvable(m) => Self::introuvable(m),
            ErreurMoteur::Conflit(m) => Self::conflit("docker_conflict", m),
            ErreurMoteur::Invalide(m) => Self::new(StatusCode::BAD_REQUEST, "docker_invalid", m),
            ErreurMoteur::Indisponible(m) => {
                tracing::warn!("Docker : {m}");
                Self::new(
                    StatusCode::BAD_GATEWAY,
                    "docker_unavailable",
                    "Docker injoignable",
                )
            }
        }
    }
}

impl From<sqlx::Error> for Erreur {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!("base : {e}");
        Self::interne()
    }
}

pub type Reponse = Result<Response, Erreur>;

pub fn lire_json<T: DeserializeOwned>(corps: &[u8]) -> Result<T, Erreur> {
    serde_json::from_slice(corps).map_err(|e| Erreur::invalide(format!("JSON invalide : {e}")))
}
