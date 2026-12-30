use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::Response,
};
use commun::taniere::Admin;
use serde_json::Value;

use crate::{
    entree::{self, Empreinte, Entrant},
    etat::AppState,
    http::{erreur, json, ok, sans_contenu},
};

struct Ouvert {
    sub: String,
    vu: Instant,
    preuve: Instant,
}

#[derive(Default)]
pub struct Verrous(Mutex<HashMap<Empreinte, Ouvert>>);

fn minutes(n: u64) -> Duration {
    Duration::from_secs(n.saturating_mul(60))
}

fn duree(state: &AppState) -> Duration {
    minutes(state.config().verrou_minutes)
}

pub fn ouvert(state: &AppState, entetes: &HeaderMap, admin: &Admin) -> bool {
    let Some(session) = entree::empreinte(state, entetes) else {
        return false;
    };
    let mut verrous = state.verrous().0.lock().unwrap();
    match verrous.get_mut(&session) {
        Some(o) if o.sub == admin.sub && o.vu.elapsed() < duree(state) => {
            o.vu = Instant::now();
            true
        }
        _ => false,
    }
}

pub fn prouve(state: &AppState, entetes: &HeaderMap) -> bool {
    entree::empreinte(state, entetes).is_some_and(|session| {
        let verrous = state.verrous().0.lock().unwrap();
        verrous
            .get(&session)
            .is_some_and(|o| o.preuve.elapsed() < minutes(state.config().preuve_minutes))
    })
}

pub fn reste_ouvert(state: &AppState, entetes: &HeaderMap, admin: &Admin) -> bool {
    entree::empreinte(state, entetes).is_some_and(|session| {
        let verrous = state.verrous().0.lock().unwrap();
        verrous
            .get(&session)
            .is_some_and(|o| o.sub == admin.sub && o.vu.elapsed() < duree(state))
    })
}

pub fn deverrouiller(state: &AppState, entetes: &HeaderMap, admin: &Admin) {
    let Some(session) = entree::empreinte(state, entetes) else {
        return;
    };
    let mut verrous = state.verrous().0.lock().unwrap();
    verrous.retain(|_, o| o.vu.elapsed() < duree(state));
    verrous.insert(
        session,
        Ouvert {
            sub: admin.sub.clone(),
            vu: Instant::now(),
            preuve: Instant::now(),
        },
    );
}

async fn demander(
    state: &AppState,
    admin: &Admin,
    suite: &str,
    corps: Bytes,
) -> Result<Value, Response> {
    let cfg = state.config();
    let panne = |e: &dyn std::fmt::Display| {
        tracing::warn!("vérification du second facteur : {e}");
        erreur(
            StatusCode::BAD_GATEWAY,
            "gateway_unavailable",
            "Le service de connexion ne répond pas. Réessaie dans un moment.",
        )
    };
    let r = state
        .http()
        .post(format!(
            "{}/internal/users/{}/proof{suite}",
            cfg.gateway_url, admin.sub
        ))
        .bearer_auth(&cfg.jeton_gateway)
        .header(header::CONTENT_TYPE, "application/json")
        .body(corps)
        .send()
        .await
        .map_err(|e| panne(&e))?;
    match r.status() {
        StatusCode::NO_CONTENT => Ok(Value::Null),
        StatusCode::OK => r.json().await.map_err(|e| panne(&e)),
        s @ (StatusCode::FORBIDDEN | StatusCode::GONE | StatusCode::TOO_MANY_REQUESTS) => {
            Err(json(s, &r.json::<Value>().await.map_err(|e| panne(&e))?))
        }
        s => Err(panne(&s)),
    }
}

pub async fn defier(State(state): State<AppState>, Entrant(admin): Entrant) -> Response {
    demander(&state, &admin, "/challenge", Bytes::new())
        .await
        .map_or_else(|r| r, |v| ok(&v))
}

pub async fn ouvrir(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    entetes: HeaderMap,
    corps: Bytes,
) -> Response {
    if let Err(r) = demander(&state, &admin, "", corps).await {
        tracing::warn!(statut = %r.status(), "déverrouillage de Tanière refusé");
        return r;
    }
    deverrouiller(&state, &entetes, &admin);
    tracing::info!("Tanière déverrouillée");
    sans_contenu()
}

pub async fn fermer(State(state): State<AppState>, entetes: HeaderMap) -> Response {
    if let Some(session) = entree::empreinte(&state, &entetes) {
        state.verrous().0.lock().unwrap().remove(&session);
    }
    sans_contenu()
}
