use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::Response,
};

use crate::{etat::AppState, http::erreur};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garde {
    Taniere,
    Public(&'static str),
}

impl Garde {
    pub fn motif(self) -> Option<&'static str> {
        match self {
            Garde::Taniere => None,
            Garde::Public(m) => Some(m),
        }
    }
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
        Garde::Public(_) => {}
    }
    next.run(req).await
}
