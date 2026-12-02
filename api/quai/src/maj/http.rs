use axum::{body::Bytes, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{depot, version::Version};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, json as reponse_json, lire_json, ok},
    journal,
};

const HISTORIQUE: i64 = 10;
const CIBLE: &str = "quai";

async fn vue(state: &AppState) -> Result<Value, Erreur> {
    let maj = state.maj();
    let disponibles = maj.disponibles();
    let publications = disponibles
        .as_ref()
        .map(|d| d.publications.clone())
        .unwrap_or_default();
    let indisponible = super::indisponible(state);
    Ok(json!({
        "current": Version::courante().to_string(),
        "target": super::cible(),
        "enabled": indisponible.is_none(),
        "disabled_reason": indisponible,
        "latest": publications.first(),
        "releases": publications,
        "checked_at": disponibles.as_ref().map(|d| d.checked_at.clone()),
        "check_error": disponibles.and_then(|d| d.error),
        "in_progress": maj.progression(),
        "history": depot::lister(state.base(), HISTORIQUE).await?,
    }))
}

pub async fn lire(State(state): State<AppState>) -> Reponse {
    Ok(ok(&vue(&state).await?))
}

pub async fn verifier(State(state): State<AppState>) -> Reponse {
    if let Some(m) = super::indisponible(&state) {
        return Err(Erreur::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "update_unavailable",
            m,
        ));
    }
    super::rafraichir(&state).await;
    Ok(ok(&vue(&state).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Demande {
    version: String,
    #[serde(default)]
    confirm: bool,
}

pub async fn lancer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let mut version = None;
    let r = async {
        let d: Demande = lire_json(&corps)?;
        version = Some(d.version.clone());
        if !d.confirm {
            return Err(Erreur::invalide(
                "confirm : true attendu (Quai redémarre à la fin de la mise à jour)",
            ));
        }
        super::lancer(&state, &p, &d.version).await
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "update.start",
        CIBLE,
        json!({"from": Version::courante().to_string(), "to": version}),
        &r,
    )
    .await;
    let prog = r?;
    Ok(reponse_json(
        StatusCode::ACCEPTED,
        &json!({ "in_progress": prog }),
    ))
}
