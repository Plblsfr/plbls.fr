pub mod depot;
pub mod github;
pub mod http;
pub mod nettoyage;

#[cfg(test)]
mod tests;

use axum::http::StatusCode;
use serde::Serialize;

use crate::{etat::AppState, http::Erreur, moteur::Identifiants};

pub const HOTE: &str = "ghcr.io";
pub const ORGANISATION_DEFAUT: &str = "Plblsfr";
pub const DOMAINE: &[u8] = b"quai:registre:v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Connexion {
    #[serde(rename = "host")]
    pub hote: String,
    #[serde(rename = "organization")]
    pub organisation: String,
    #[serde(rename = "username")]
    pub utilisateur: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
    #[serde(rename = "updated_by")]
    pub modifie_par: String,
    #[serde(rename = "checked_at")]
    pub verifie_le: String,
}

pub fn organisation_valide(o: &str) -> bool {
    (1..=39).contains(&o.len()) && o.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn jeton_valide(j: &str) -> bool {
    (1..=255).contains(&j.len()) && j.chars().all(|c| c.is_ascii_graphic())
}

pub fn image_du_paquet(organisation: &str, paquet: &str) -> String {
    format!(
        "{HOTE}/{}/{}",
        organisation.to_lowercase(),
        paquet.to_lowercase()
    )
}

pub fn paquet_de<'a>(image: &'a str, organisation: &str) -> Option<&'a str> {
    let reste = image.strip_prefix(HOTE)?.strip_prefix('/')?;
    let (org, paquet) = reste.split_once('/')?;
    (org.eq_ignore_ascii_case(organisation) && !paquet.is_empty()).then_some(paquet)
}

pub fn sur_le_registre(image: &str) -> bool {
    image.strip_prefix(HOTE).is_some_and(|r| r.starts_with('/'))
}

pub fn non_configure() -> Erreur {
    Erreur::conflit(
        "registry_not_configured",
        "aucune connexion au registre : enregistrer un jeton GitHub d'abord",
    )
}

pub fn indechiffrable() -> Erreur {
    tracing::error!("registre : jeton illisible avec la clé maîtresse actuelle");
    Erreur::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "jeton du registre illisible : l'enregistrer de nouveau",
    )
}

pub async fn identifiants_pour(state: &AppState, image: &str) -> Option<Identifiants> {
    if !sur_le_registre(image) {
        return None;
    }
    let coffre = state.coffre()?;
    match depot::lire_jeton(state.base(), coffre).await {
        Ok(Some((c, jeton))) => Some(Identifiants {
            serveur: c.hote,
            utilisateur: c.utilisateur,
            jeton,
        }),
        Ok(None) => None,
        Err(e) => {
            tracing::warn!("registre : identifiants indisponibles ({})", e.message);
            None
        }
    }
}
