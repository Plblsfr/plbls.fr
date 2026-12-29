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
    Service(&'static str),
    Analyse(&'static str),
    Public(&'static str),
}

impl Garde {
    pub fn motif(self) -> Option<&'static str> {
        match self {
            Garde::Taniere => None,
            Garde::Service(m) | Garde::Analyse(m) | Garde::Public(m) => Some(m),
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
        Garde::Service(_) | Garde::Analyse(_) => {
            let interne = matches!(garde, Garde::Service(_));
            let attendu = if interne {
                &state.config().jeton_journaux
            } else {
                &state.config().jeton_analyse
            };
            let relayee = ["x-forwarded-for", "cf-connecting-ip"]
                .iter()
                .any(|h| req.headers().contains_key(*h));
            if attendu.is_empty() || (interne && relayee) {
                return introuvable();
            }
            if !jeton_exact(attendu, req.headers()) {
                return erreur(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "jeton de service attendu",
                );
            }
        }
        Garde::Public(_) => {}
    }
    next.run(req).await
}
