use std::{collections::BTreeMap, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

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
    pub compose: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Variable {
    pub uuid: String,
    pub nom: String,
    pub valeur: Option<String>,
    pub verrouillee: bool,
    pub changee: Option<DateTime<Utc>>,
}

impl Ressource {
    fn racine(&self) -> String {
        let genre = match self.genre {
            Genre::Service => "services",
            Genre::Application => "applications",
        };
        format!("/{genre}/{}", self.uuid)
    }

    fn chemin(&self) -> String {
        format!("{}/envs", self.racine())
    }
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

fn invalide(corps: &Value) -> String {
    let raisons: Vec<&str> = corps["errors"]
        .as_object()
        .into_iter()
        .flat_map(|e| e.values())
        .flat_map(|l| l.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if raisons.is_empty() {
        return "Coolify a répondu 422.".into();
    }
    let court: String = raisons.join(" ").chars().take(300).collect();
    format!("Coolify refuse : {court}")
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
        self.envoyer(methode, chemin, &Value::Null).await
    }

    async fn envoyer(&self, methode: Method, chemin: &str, corps: &Value) -> Result<Value, String> {
        let mut requete = self
            .http
            .request(methode, format!("{}/api/v1{chemin}", self.url))
            .bearer_auth(&self.jeton)
            .header("accept", "application/json");
        if !corps.is_null() {
            requete = requete.json(corps);
        }
        let r = requete
            .send()
            .await
            .map_err(|_| "Coolify ne répond pas.".to_string())?;
        match r.status() {
            StatusCode::UNAUTHORIZED => {
                Err("Coolify refuse le jeton : il est faux ou expiré.".into())
            }
            StatusCode::FORBIDDEN => Err(refus(&r.json().await.unwrap_or_default())),
            StatusCode::UNPROCESSABLE_ENTITY => Err(invalide(&r.json().await.unwrap_or_default())),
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
                    compose: r["docker_compose_raw"].as_str().map(str::to_string),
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

    pub async fn variables(&self, r: &Ressource) -> Result<Vec<Variable>, String> {
        let lues = self.appeler(Method::GET, &r.chemin()).await?;
        lues.as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["is_preview"] != json!(true))
            .map(|v| {
                let verrouillee = v["is_shown_once"] == json!(true);
                if !verrouillee && v.get("value").is_none() {
                    return Err("Le jeton de Coolify ne peut pas lire les valeurs : il lui faut le droit « read:sensitive ».".to_string());
                }
                let texte = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                Ok(Variable {
                    uuid: texte("uuid"),
                    nom: texte("key"),
                    valeur: (!verrouillee).then(|| texte("value")),
                    verrouillee,
                    changee: v["updated_at"].as_str().and_then(|d| d.parse().ok()),
                })
            })
            .collect()
    }

    pub async fn ecrire(
        &self,
        r: &Ressource,
        valeurs: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let data: Vec<Value> = valeurs
            .iter()
            .map(|(k, v)| {
                let mut e = json!({ "key": k, "value": v });
                if v.contains('$') && !v.contains("{{") {
                    e["is_literal"] = json!(true);
                }
                if v.contains('\n') {
                    e["is_multiline"] = json!(true);
                }
                e
            })
            .collect();
        self.envoyer(
            Method::PATCH,
            &format!("{}/bulk", r.chemin()),
            &json!({ "data": data }),
        )
        .await?;
        Ok(())
    }

    pub async fn ecrire_compose(&self, r: &Ressource, compose: &str) -> Result<(), String> {
        let corps = json!({ "docker_compose_raw": STANDARD.encode(compose) });
        self.envoyer(Method::PATCH, &r.racine(), &corps).await?;
        Ok(())
    }

    pub async fn retirer(&self, r: &Ressource, uuid: &str) -> Result<(), String> {
        self.appeler(Method::DELETE, &format!("{}/{uuid}", r.chemin()))
            .await?;
        Ok(())
    }

    pub async fn lancer(
        &self,
        uuid: &str,
        genre: Genre,
        derniere_image: bool,
    ) -> Result<Option<String>, String> {
        if genre == Genre::Service {
            self.appeler(
                Method::POST,
                &format!("/services/{uuid}/restart?latest={derniere_image}"),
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
