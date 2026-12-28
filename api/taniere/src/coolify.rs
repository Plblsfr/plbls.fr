use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Service,
    Application,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ressource {
    pub uuid: String,
    pub nom: String,
    pub genre: Genre,
    pub statut: String,
}

pub struct Coolify {
    url: String,
    jeton: String,
    http: reqwest::Client,
}

fn refus(corps: &Value) -> String {
    let Some(message) = corps["message"].as_str() else {
        return "Accès bloqué avant Coolify (403) : une protection devant lui, par exemple Cloudflare, refuse Tanière.".into();
    };
    if message.contains("API is disabled") {
        return "L'API de Coolify est désactivée : dans Settings, Advanced, passe « API access » à Enabled, puis Save changes.".into();
    }
    if message.contains("not allowed to access the API") {
        return "Coolify refuse l'adresse IP du serveur : dans Settings, Advanced, ajoute-la à « Allowed IPs » ou vide ce champ, puis Save changes.".into();
    }
    let court: String = message.chars().take(300).collect();
    format!("Coolify refuse l'accès : {court}")
}

impl Coolify {
    pub fn new(c: &config::Coolify) -> Self {
        Self {
            url: c.url.clone(),
            jeton: c.jeton.clone(),
            http: commun::http::client(Duration::from_secs(20)),
        }
    }

    async fn appeler(&self, methode: Method, chemin: &str) -> Result<Value, String> {
        let r = self
            .http
            .request(methode, format!("{}/api/v1{chemin}", self.url))
            .bearer_auth(&self.jeton)
            .header("accept", "application/json")
            .send()
            .await
            .map_err(|_| "Coolify ne répond pas.".to_string())?;
        match r.status() {
            StatusCode::UNAUTHORIZED => {
                Err("Coolify refuse le jeton : il est faux ou expiré.".into())
            }
            StatusCode::FORBIDDEN => Err(refus(&r.json().await.unwrap_or_default())),
            s if s.is_success() => r
                .json()
                .await
                .map_err(|_| "Réponse de Coolify illisible.".into()),
            s => Err(format!("Coolify a répondu {}.", s.as_u16())),
        }
    }

    pub async fn lister(&self) -> Result<Vec<Ressource>, String> {
        let (services, applications) = tokio::try_join!(
            self.appeler(Method::GET, "/services"),
            self.appeler(Method::GET, "/applications")
        )?;
        let lire = |v: &Value, genre: Genre| -> Vec<Ressource> {
            let texte = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_string();
            v.as_array()
                .into_iter()
                .flatten()
                .map(|r| Ressource {
                    uuid: texte(r, "uuid"),
                    nom: texte(r, "name"),
                    genre,
                    statut: texte(r, "status"),
                })
                .filter(|r| {
                    !r.uuid.is_empty()
                        && r.uuid
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
                .collect()
        };
        let mut tout = lire(&services, Genre::Service);
        tout.extend(lire(&applications, Genre::Application));
        tout.sort_by_key(|r| r.nom.to_lowercase());
        Ok(tout)
    }

    pub async fn lancer(&self, uuid: &str, genre: Genre) -> Result<Option<String>, String> {
        if genre == Genre::Service {
            self.appeler(
                Method::POST,
                &format!("/services/{uuid}/restart?latest=true"),
            )
            .await?;
            return Ok(None);
        }
        let r = self
            .appeler(Method::POST, &format!("/deploy?uuid={uuid}"))
            .await?;
        Ok(r["deployments"][0]["deployment_uuid"]
            .as_str()
            .map(str::to_string))
    }

    pub async fn deploiement(&self, id: &str) -> Result<String, String> {
        let r = self
            .appeler(Method::GET, &format!("/deployments/{id}"))
            .await?;
        Ok(r["status"].as_str().unwrap_or_default().to_string())
    }
}
