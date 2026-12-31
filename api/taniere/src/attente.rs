use std::time::Duration;

use axum::{extract::State, response::Response};
use commun::taniere::Admin;
use serde_json::{Value, json};

use crate::{entree::Entrant, etat::AppState, http::ok, signalements};

type Garder = fn(&Value) -> bool;

const SOURCES: [(&str, &str, &str, &str, Garder); 4] = [
    ("access", "aegis", "/v1/admin/access-requests", "", |_| true),
    (
        "requests",
        "entracte",
        "/admin/requests?state=en_attente",
        "/items",
        |_| true,
    ),
    ("monitors", "vigie", "/api/monitors", "", |m| {
        m["state"] == "down"
    }),
    (
        "alerts",
        "sentinelle",
        "/overview?period=24h",
        "/anomalies",
        |a| a["active"] == true,
    ),
];

async fn lire_source(
    state: &AppState,
    admin: &Admin,
    service: &str,
    chemin: &str,
) -> Option<Value> {
    let r = state
        .http()
        .get(format!("{}{chemin}", state.config().services[service]))
        .headers(commun::taniere::entetes(&state.config().jeton, admin))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    if !r.status().is_success() {
        tracing::warn!(service, statut = %r.status(), "attente illisible");
        return None;
    }
    r.json().await.ok()
}

async fn rassembler(state: &AppState, admin: &Admin) -> Value {
    let mut lues = futures_util::future::join_all(SOURCES.iter().map(
        |(cle, service, chemin, dans, garder)| async move {
            let v = lire_source(state, admin, service, chemin).await;
            let liste = v.and_then(|v| v.pointer(dans)?.as_array().cloned());
            (
                *cle,
                liste.map(|l| l.into_iter().filter(garder).collect::<Vec<_>>()),
            )
        },
    ))
    .await;
    let signalements = signalements::nouveaux(state).await;
    lues.push(("reports", signalements.and_then(|v| v.as_array().cloned())));
    let mut sortie = json!({
        "total": lues.iter().filter_map(|(_, l)| l.as_ref()).map(Vec::len).sum::<usize>(),
        "missing": lues.iter().filter(|(_, l)| l.is_none()).map(|(c, _)| c).collect::<Vec<_>>(),
    });
    for (cle, liste) in lues {
        sortie[cle] = json!(liste.unwrap_or_default());
    }
    sortie
}

pub async fn lire(State(state): State<AppState>, Entrant(admin): Entrant) -> Response {
    ok(&rassembler(&state, &admin).await)
}

pub async fn nombre(State(state): State<AppState>, Entrant(admin): Entrant) -> Response {
    let v = rassembler(&state, &admin).await;
    ok(&json!({ "total": v["total"] }))
}
