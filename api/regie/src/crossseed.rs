use axum::{body::Bytes, extract::State, response::Response};
use serde_json::json;

use crate::{
    etat::AppState,
    http::{conflit, indisponible, invalide, sans_contenu},
    qbittorrent::hash_valide,
    telechargements::corps,
};

pub async fn chercher(State(state): State<AppState>, octets: Bytes) -> Response {
    let v = match corps(&octets) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (chemin, envoi) = match v.get("hash") {
        None => ("/api/job", json!({ "name": "search" })),
        Some(h) => match h.as_str().filter(|h| hash_valide(h)) {
            Some(h) => (
                "/api/webhook",
                json!({
                    "infoHash": h.to_ascii_lowercase(),
                    "ignoreExcludeRecentSearch": true,
                    "ignoreExcludeOlder": true,
                    "includeSingleEpisodes": true,
                }),
            ),
            None => return invalide("hash : identifiant de torrent attendu"),
        },
    };
    let Some(acces) = state.outils().acces("cross-seed") else {
        return indisponible("not_configured", "cross-seed n'est pas configuré");
    };
    let rep = state
        .http()
        .post(format!("{}{chemin}", acces.url))
        .header("X-Api-Key", &acces.cle)
        .json(&envoi)
        .send()
        .await;
    let amont = |m: &str| indisponible("upstream", &format!("cross-seed : {m}"));
    match rep.map(|r| r.status().as_u16()) {
        Ok(200..=299) => sans_contenu(),
        Ok(401 | 403) => amont("clé d'API refusée"),
        Ok(404) if chemin == "/api/job" => conflit(
            "search_disabled",
            "La recherche est désactivée dans les réglages de cross-seed.",
        ),
        Ok(409) => conflit(
            "search_running",
            "Une recherche est déjà en cours, ou la dernière est trop récente.",
        ),
        Ok(s) => amont(&format!("HTTP {s}")),
        Err(e) => amont(&format!(
            "injoignable ({})",
            commun::http::cause(&e.without_url())
        )),
    }
}
