pub mod cloudflare;
pub mod defi;
pub mod depot;
pub mod http;
pub mod ip;
pub mod memoire;
pub mod service;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::{coffre::modele::COMMUN, etat::AppState, http::Erreur};

pub const CLE_JETON: &str = "QUAI_CLOUDFLARE_API_TOKEN";
pub const ENTREE_JETON: &str = "commun/QUAI_CLOUDFLARE_API_TOKEN";
pub const MARQUEUR: &str = "géré par Quai";
pub const FOURNISSEUR: &str = "cloudflare";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    #[serde(rename = "name")]
    pub nom: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Genre {
    A,
    Aaaa,
    Cname,
    Txt,
    Autre(String),
}

impl Genre {
    pub fn texte(&self) -> &str {
        match self {
            Genre::A => "A",
            Genre::Aaaa => "AAAA",
            Genre::Cname => "CNAME",
            Genre::Txt => "TXT",
            Genre::Autre(s) => s,
        }
    }
}

impl From<String> for Genre {
    fn from(s: String) -> Self {
        match s.as_str() {
            "A" => Genre::A,
            "AAAA" => Genre::Aaaa,
            "CNAME" => Genre::Cname,
            "TXT" => Genre::Txt,
            _ => Genre::Autre(s),
        }
    }
}

impl From<Genre> for String {
    fn from(g: Genre) -> Self {
        g.texte().to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Enregistrement {
    pub id: String,
    #[serde(rename = "type")]
    pub genre: Genre,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "content")]
    pub contenu: String,
    #[serde(default)]
    pub proxied: Option<bool>,
    #[serde(default)]
    pub ttl: u32,
    #[serde(rename = "comment", default)]
    pub commentaire: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Nouveau {
    #[serde(rename = "type")]
    pub genre: Genre,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "content")]
    pub contenu: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxied: Option<bool>,
    pub ttl: u32,
    #[serde(rename = "comment", skip_serializing_if = "Option::is_none")]
    pub commentaire: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErreurDns(pub String);

impl std::fmt::Display for ErreurDns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<ErreurDns> for Erreur {
    fn from(e: ErreurDns) -> Self {
        tracing::warn!("fournisseur DNS : {}", e.0);
        Erreur::new(StatusCode::BAD_GATEWAY, "dns_provider_error", e.0)
    }
}

pub type ResultatDns<T> = Result<T, ErreurDns>;

pub type FutDns<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = ResultatDns<T>> + Send + 'a>>;

pub trait FournisseurDns: Send + Sync {
    fn zones<'a>(&'a self) -> FutDns<'a, Vec<Zone>>;
    fn enregistrements<'a>(&'a self, zone: &'a str) -> FutDns<'a, Vec<Enregistrement>>;
    fn creer<'a>(&'a self, zone: &'a str, n: &'a Nouveau) -> FutDns<'a, Enregistrement>;
    fn modifier<'a>(
        &'a self,
        zone: &'a str,
        id: &'a str,
        n: &'a Nouveau,
    ) -> FutDns<'a, Enregistrement>;
    fn supprimer<'a>(&'a self, zone: &'a str, id: &'a str) -> FutDns<'a, ()>;
}

pub fn couvre(zone: &str, nom: &str) -> bool {
    nom == zone
        || nom
            .strip_suffix(zone)
            .is_some_and(|reste| reste.ends_with('.') && reste.len() > 1)
}

pub fn zone_de<'a>(zones: &'a [Zone], nom: &str) -> Option<&'a Zone> {
    zones
        .iter()
        .filter(|z| couvre(&z.nom, nom))
        .max_by_key(|z| z.nom.split('.').count())
}

pub fn normaliser(domaine: &str) -> Result<String, Erreur> {
    let d = domaine.trim().trim_end_matches('.').to_ascii_lowercase();
    if !crate::proxy::route::domaine_valide(&d) {
        return Err(Erreur::invalide(format!(
            "domaine : nom d'hôte complet attendu, sans joker ni port ({d})"
        )));
    }
    Ok(d)
}

pub fn non_configure() -> Erreur {
    Erreur::conflit(
        "dns_not_configured",
        format!("fournisseur DNS non configuré : secret {ENTREE_JETON} absent du coffre"),
    )
}

pub async fn fournisseur(state: &AppState) -> Result<Option<Arc<dyn FournisseurDns>>, Erreur> {
    let Some(coffre) = state.coffre() else {
        return Ok(None);
    };
    let Some(e) =
        crate::coffre::depot::lire_entree(state.base(), coffre, COMMUN, CLE_JETON).await?
    else {
        return Ok(None);
    };
    if !e.secret {
        return Err(Erreur::conflit(
            "dns_token_not_secret",
            format!("{ENTREE_JETON} doit être un secret du coffre : jeton refusé"),
        ));
    }
    if e.valeur.texte().trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(Arc::new(cloudflare::Cloudflare::new(
        &state.config().cloudflare_api,
        e.valeur.texte().trim(),
    ))))
}

pub async fn exiger(state: &AppState) -> Result<Arc<dyn FournisseurDns>, Erreur> {
    state.fournisseur_dns().await?.ok_or_else(non_configure)
}
