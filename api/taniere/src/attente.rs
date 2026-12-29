use std::time::Duration;

use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::Response,
};
use commun::taniere::Admin;
use serde_json::{Value, json};

use crate::{entree::Entrant, etat::AppState, http::ok};

type Garder = fn(&Value) -> bool;

const SOURCES: [(&str, &str, &str, &str, Garder); 4] = [
    ("access", "estompe", "/admin/acces/requests", "", |_| true),
    (
        "reports",
        "estompe",
        "/admin/reports?status=new",
        "",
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
    let lues = futures_util::future::join_all(SOURCES.iter().map(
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
    let mut r = ok(&json!({ "total": v["total"] }));
    if let Ok(o) = HeaderValue::from_str(&state.config().plbls_url) {
        let h = r.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
        h.insert(
            header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
    }
    r
}
