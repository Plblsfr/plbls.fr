use axum::http::StatusCode;
use serde::Deserialize;

use crate::http::Erreur;

const PAGE: usize = 100;
const PAGES_MAX: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub enum ErreurGithub {
    Refus(u16),
    Injoignable(String),
}

impl From<ErreurGithub> for Erreur {
    fn from(e: ErreurGithub) -> Self {
        match e {
            ErreurGithub::Refus(401) => Erreur::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "registry_refused",
                "jeton refusé par GitHub : invalide, expiré ou révoqué",
            ),
            ErreurGithub::Refus(403) => Erreur::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "registry_refused",
                "accès refusé par GitHub : le jeton doit avoir la portée read:packages",
            ),
            ErreurGithub::Refus(_) => Erreur::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "registry_refused",
                "introuvable sur GitHub : organisation ou image inexistante, ou invisible avec ce jeton",
            ),
            ErreurGithub::Injoignable(m) => {
                tracing::warn!("GitHub : {m}");
                Erreur::new(
                    StatusCode::BAD_GATEWAY,
                    "github_unavailable",
                    "GitHub injoignable",
                )
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Paquet {
    pub name: String,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
struct Conteneur {
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
struct Metadonnees {
    #[serde(default)]
    container: Conteneur,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct VersionPaquet {
    pub name: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    metadata: Metadonnees,
}

impl VersionPaquet {
    pub fn tags(&self) -> &[String] {
        &self.metadata.container.tags
    }
}

#[derive(Deserialize)]
struct Utilisateur {
    login: String,
}

pub struct Github<'a> {
    pub http: &'a reqwest::Client,
    pub url: &'a str,
    pub jeton: &'a str,
}

pub fn encoder_paquet(paquet: &str) -> String {
    paquet.replace('/', "%2F")
}

impl Github<'_> {
    async fn obtenir<T: serde::de::DeserializeOwned>(
        &self,
        chemin: &str,
    ) -> Result<T, ErreurGithub> {
        let r = self
            .http
            .get(format!("{}{chemin}", self.url))
            .header("accept", "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28")
            .header("user-agent", "quai")
            .bearer_auth(self.jeton)
            .send()
            .await
            .map_err(|e| ErreurGithub::Injoignable(e.without_url().to_string()))?;
        let statut = r.status().as_u16();
        if matches!(statut, 401 | 403 | 404) {
            return Err(ErreurGithub::Refus(statut));
        }
        if !r.status().is_success() {
            return Err(ErreurGithub::Injoignable(format!(
                "HTTP {statut} sur {}",
                chemin.split('?').next().unwrap_or_default()
            )));
        }
        r.json().await.map_err(|e| {
            ErreurGithub::Injoignable(format!("réponse illisible : {}", e.without_url()))
        })
    }

    pub async fn utilisateur(&self) -> Result<String, ErreurGithub> {
        Ok(self.obtenir::<Utilisateur>("/user").await?.login)
    }

    pub async fn verifier_organisation(&self, organisation: &str) -> Result<(), ErreurGithub> {
        self.obtenir::<Vec<Paquet>>(&format!(
            "/orgs/{organisation}/packages?package_type=container&per_page=1"
        ))
        .await
        .map(|_| ())
    }

    pub async fn paquets(&self, organisation: &str) -> Result<Vec<Paquet>, ErreurGithub> {
        let mut tous = vec![];
        for page in 1..=PAGES_MAX {
            let lot: Vec<Paquet> = self
                .obtenir(&format!(
                    "/orgs/{organisation}/packages?package_type=container&per_page={PAGE}&page={page}"
                ))
                .await?;
            let plein = lot.len() >= PAGE;
            tous.extend(lot);
            if !plein {
                break;
            }
        }
        Ok(tous)
    }

    pub async fn versions(
        &self,
        organisation: &str,
        paquet: &str,
    ) -> Result<Vec<VersionPaquet>, ErreurGithub> {
        self.obtenir(&format!(
            "/orgs/{organisation}/packages/container/{}/versions?per_page={PAGE}",
            encoder_paquet(paquet)
        ))
        .await
    }
}
