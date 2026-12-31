use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use futures_util::{StreamExt, TryStreamExt, stream};
use regex::Regex;
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;

use crate::{config, deploiement::nom_court};

const ENSEMBLE: usize = 8;

#[derive(Debug, Deserialize)]
pub struct Fiche {
    pub role: String,
    pub services: Vec<String>,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub facultative: bool,
    #[serde(default)]
    pub externe: bool,
    pub perte: Option<String>,
    pub si_changee: Option<String>,
    pub rotation_jours: Option<u32>,
}

pub struct Reference {
    pub fiches: BTreeMap<String, Fiche>,
    pub valeurs: HashMap<String, String>,
}

pub struct Depot {
    reglage: config::Depot,
    http: reqwest::Client,
}

impl Depot {
    pub fn new(reglage: &config::Depot) -> Self {
        Self {
            reglage: reglage.clone(),
            http: commun::http::client(Duration::from_secs(15)),
        }
    }

    async fn fichier(&self, nom: &str) -> Result<String, String> {
        let requete = self
            .http
            .get(format!("{}/contents/{nom}", self.reglage.url))
            .query(&[("ref", &self.reglage.branche)]);
        self.lire_texte(requete, nom).await
    }

    async fn lire_texte(
        &self,
        requete: reqwest::RequestBuilder,
        nom: &str,
    ) -> Result<String, String> {
        let r = requete
            .bearer_auth(&self.reglage.jeton)
            .header("accept", "application/vnd.github.raw+json")
            .header("user-agent", "taniere")
            .send()
            .await
            .map_err(|_| "GitHub ne répond pas.".to_string())?;
        match r.status() {
            s if s.is_success() => r
                .text()
                .await
                .map_err(|_| format!("{nom} n'a pas pu être lu.")),
            StatusCode::UNAUTHORIZED => {
                Err("GitHub refuse le jeton TANIERE_DEPOT_TOKEN : il est faux ou expiré.".into())
            }
            StatusCode::NOT_FOUND => Err(format!(
                "{nom} est introuvable dans la branche {} : elle ne l'a pas encore, ou TANIERE_DEPOT_TOKEN ne peut pas lire le dépôt.",
                self.reglage.branche
            )),
            s => Err(format!("GitHub a répondu {}.", s.as_u16())),
        }
    }

    pub async fn chemins_composes(&self) -> Result<BTreeMap<String, String>, String> {
        let nom = "deploy";
        let requete = self
            .http
            .get(format!(
                "{}/git/trees/{}",
                self.reglage.url, self.reglage.branche
            ))
            .query(&[("recursive", "1")]);
        let arbre: Value = serde_json::from_str(&self.lire_texte(requete, nom).await?)
            .map_err(|_| format!("{nom} n'a pas pu être lu."))?;
        let motif = Regex::new(r"^deploy/(?:applis|medias|socle)/([^/]+)\.yml$").expect("motif");
        Ok(arbre["tree"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["path"].as_str())
            .filter_map(|p| Some((nom_court(&motif.captures(p)?[1]), p.to_string())))
            .collect())
    }

    pub async fn composes(
        &self,
        chemins: BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, (String, String)>, String> {
        stream::iter(chemins)
            .map(|(service, chemin)| async move {
                let texte = self.fichier(&chemin).await?;
                Ok((service, (chemin, texte)))
            })
            .buffered(ENSEMBLE)
            .try_collect()
            .await
    }

    pub async fn lire(&self) -> Result<Reference, String> {
        let (fiches, valeurs) =
            tokio::try_join!(self.fichier("variables.toml"), self.fichier("plbls.env"))?;
        Ok(Reference {
            fiches: toml::from_str(&fiches)
                .map_err(|e| format!("variables.toml est illisible : {}", e.message()))?,
            valeurs: commun::env::lire_fichier(&valeurs),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_fichier_du_depot_se_lit() {
        let f: BTreeMap<String, Fiche> =
            toml::from_str(include_str!("../../../variables.toml")).unwrap();
        assert!(f["TIRELIRE_CHIFFREMENT_CLE"].perte.is_some());
        assert!(f["TANIERE_TOKEN"].secret && f["TANIERE_TOKEN"].rotation_jours.is_some());
        assert!(f["DATABASE_PASSWORD"].si_changee.is_some());
    }
}
