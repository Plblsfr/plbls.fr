use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use chrono::Utc;
use serde_json::json;

use super::{CIBLE_HOTE, cible_service, depot};
use crate::{
    etat::AppState,
    http::{Reponse, ok},
    services,
};

type Parametres = Query<HashMap<String, String>>;

pub async fn hote(State(state): State<AppState>, Query(q): Parametres) -> Reponse {
    let p = depot::plage(q.get("range").map(String::as_str))?;
    let base = state.base();
    let s = state.config().seuils;
    Ok(ok(&json!({
        "range": p.nom,
        "step": p.pas,
        "current": state.surveillance().hote(),
        "series": depot::series(base, CIBLE_HOTE, p, Utc::now().timestamp()).await?,
        "events": depot::evenements(base, CIBLE_HOTE, 20).await?,
        "recent_events": depot::recents(base, 20).await?,
        "thresholds": {"cpu_percent": s.cpu, "memory_percent": s.memoire, "disk_percent": s.disque},
    })))
}

pub async fn service(
    State(state): State<AppState>,
    Path(nom): Path<String>,
    Query(q): Parametres,
) -> Reponse {
    let p = depot::plage(q.get("range").map(String::as_str))?;
    services::depot::exiger(state.base(), &nom).await?;
    let series = depot::series(
        state.base(),
        &cible_service(&nom),
        p,
        Utc::now().timestamp(),
    )
    .await?;
    Ok(ok(&json!({
        "service": nom,
        "range": p.nom,
        "step": p.pas,
        "current": state.surveillance().service(&nom),
        "series": series,
    })))
}
