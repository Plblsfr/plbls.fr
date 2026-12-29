use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;

use crate::{
    etat::AppState,
    http::{erreur, introuvable},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garde {
    Taniere,
    Nas(&'static str),
    Public(&'static str),
}

impl Garde {
    pub fn motif(self) -> Option<&'static str> {
        match self {
            Garde::Taniere => None,
            Garde::Nas(m) | Garde::Public(m) => Some(m),
        }
    }
}

fn jeton_exact(attendu: &str, entetes: &HeaderMap) -> bool {
    entetes
        .get(header::AUTHORIZATION)
        .and_then(|v| v.as_bytes().strip_prefix(b"Bearer "))
        .is_some_and(|donne| attendu.as_bytes().ct_eq(donne).into())
}

pub async fn garder(
    State((state, garde)): State<(AppState, Garde)>,
    req: Request,
    next: Next,
) -> Response {
    match garde {
        Garde::Taniere => {
            if commun::taniere::admin(req.headers(), &state.config().jeton_taniere).is_none() {
                return erreur(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "réservé à Tanière",
                );
            }
        }
        Garde::Nas(_) => {
            let attendu = &state.config().jeton_nas;
            if attendu.is_empty() {
                return introuvable();
            }
            if !jeton_exact(attendu, req.headers()) {
                return erreur(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "jeton du NAS attendu",
                );
            }
        }
        Garde::Public(_) => {}
    }
    next.run(req).await
}
