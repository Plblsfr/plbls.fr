use std::{collections::BTreeMap, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config;

const TACHE: &str = "Commande de Tanière";
const SANS_PROGRAMME: &str = "Storage backup schedule not found.";
const REFUS: &str = "Coolify refuse : ";
const COPIES_LUES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Genre {
    #[serde(rename = "services")]
    Service,
    #[serde(rename = "applications")]
    Application,
}

impl Genre {
    fn racine(self, uuid: &str) -> String {
        match self {
            Genre::Service => format!("/services/{uuid}"),
            Genre::Application => format!("/applications/{uuid}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Geste {
    Start,
    Stop,
    Restart,
}

#[derive(Clone, Debug, Serialize)]
pub struct Conteneur {
    #[serde(skip)]
    chemin: String,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "status")]
    pub statut: String,
}

pub enum Programme {
    Inconnu,
    Absent,
    Present(Vec<Value>),
}

pub struct Fiche {
    pub nom: String,
    pub statut: String,
    pub conteneurs: Vec<Conteneur>,
}

#[derive(Debug, Serialize)]
pub struct Sortie {
    pub state: &'static str,
    pub output: String,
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
        self.genre.racine(&self.uuid)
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
    if message.contains("token is limited to") {
        return "Le jeton de Coolify est limité à certains projets, ce qui bloque les serveurs et les stockages S3 : crée-en un qui couvre toute l'équipe (« All resources in the team »), puis mets-le dans COOLIFY_TOKEN.".into();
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
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND => {
                let v: Value = r.json().await.unwrap_or_default();
                let raison: String = v["message"]
                    .as_str()
                    .unwrap_or("sans raison")
                    .chars()
                    .take(300)
                    .collect();
                Err(format!("{REFUS}{raison}"))
            }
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

    pub async fn fiche(&self, genre: Genre, uuid: &str) -> Result<Fiche, String> {
        let r = self.appeler(Method::GET, &genre.racine(uuid)).await?;
        let texte = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let conteneurs = ["applications", "databases"]
            .into_iter()
            .flat_map(|sorte| {
                r[sorte]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(move |c| Conteneur {
                        chemin: format!("/{sorte}/{}", c["uuid"].as_str().unwrap_or_default()),
                        nom: texte(c, "name"),
                        statut: texte(c, "status"),
                    })
            })
            .collect();
        Ok(Fiche {
            nom: texte(&r, "name"),
            statut: texte(&r, "status"),
            conteneurs,
        })
    }

    pub async fn journal(
        &self,
        genre: Genre,
        uuid: &str,
        conteneur: &str,
        lignes: u32,
    ) -> Result<String, String> {
        let nom = utf8_percent_encode(conteneur, NON_ALPHANUMERIC);
        let chemin = format!(
            "{}/logs?lines={lignes}&show_timestamps=true&sub_service_name={nom}",
            genre.racine(uuid)
        );
        let r = self.appeler(Method::GET, &chemin).await?;
        Ok(r["logs"].as_str().unwrap_or_default().to_string())
    }

    pub async fn agir(
        &self,
        genre: Genre,
        uuid: &str,
        conteneur: Option<&Conteneur>,
        geste: Geste,
    ) -> Result<(), String> {
        let verbe = match geste {
            Geste::Start => "start",
            Geste::Stop => "stop?docker_cleanup=false",
            Geste::Restart => "restart",
        };
        let chemin = conteneur.map_or("", |c| c.chemin.as_str());
        self.appeler(
            Method::POST,
            &format!("{}{chemin}/{verbe}", genre.racine(uuid)),
        )
        .await?;
        Ok(())
    }

    pub async fn commander(
        &self,
        genre: Genre,
        uuid: &str,
        conteneur: &str,
        commande: &str,
        secondes: u32,
    ) -> Result<String, String> {
        let taches = format!("{}/scheduled-tasks", genre.racine(uuid));
        let anciennes = self.appeler(Method::GET, &taches).await?;
        for t in anciennes.as_array().into_iter().flatten() {
            if t["name"] == TACHE
                && let Some(id) = t["uuid"].as_str()
            {
                self.appeler(Method::DELETE, &format!("{taches}/{id}"))
                    .await?;
            }
        }
        let mut corps = json!({
            "name": TACHE, "command": commande, "frequency": "yearly", "timeout": secondes, "enabled": false,
        });
        if !conteneur.is_empty() {
            corps["container"] = json!(conteneur);
        }
        let r = self.envoyer(Method::POST, &taches, &corps).await?;
        let id = r["uuid"]
            .as_str()
            .ok_or("Réponse de Coolify illisible.")?
            .to_string();
        let lancee = self
            .appeler(Method::POST, &format!("{taches}/{id}/execute"))
            .await;
        if let Err(e) = lancee {
            self.appeler(Method::DELETE, &format!("{taches}/{id}"))
                .await
                .ok();
            return Err(e);
        }
        Ok(id)
    }

    pub async fn resultat(&self, genre: Genre, uuid: &str, tache: &str) -> Result<Sortie, String> {
        let chemin = format!("{}/scheduled-tasks/{tache}", genre.racine(uuid));
        let r = self
            .appeler(Method::GET, &format!("{chemin}/executions"))
            .await?;
        let state = match r[0]["status"].as_str() {
            Some("success") => "success",
            Some("failed") => "failed",
            Some("skipped") => "skipped",
            _ => "running",
        };
        if state != "running"
            && let Err(e) = self.appeler(Method::DELETE, &chemin).await
        {
            tracing::warn!("tâche de Coolify non retirée : {e}");
        }
        Ok(Sortie {
            state,
            output: r[0]["message"].as_str().unwrap_or_default().to_string(),
        })
    }

    pub async fn volumes(&self, genre: Genre, uuid: &str) -> Result<Vec<Value>, String> {
        let chemin = format!("{}/storages", genre.racine(uuid));
        let r = self.appeler(Method::GET, &chemin).await?;
        let nommes = r["persistent_storages"].as_array().into_iter().flatten();
        Ok(nommes
            .filter(|v| v["host_path"].as_str().is_none_or(str::is_empty))
            .cloned()
            .collect())
    }

    pub async fn stockages(&self) -> Result<Vec<Value>, String> {
        let r = self.appeler(Method::GET, "/s3-storages").await?;
        let tous = r.as_array().into_iter().flatten();
        Ok(tous.filter(|s| s["is_usable"] == true).cloned().collect())
    }

    pub async fn copies(
        &self,
        genre: Genre,
        uuid: &str,
        volume: &str,
    ) -> Result<Programme, String> {
        let chemin = format!(
            "{}/storages/{volume}/backups/executions?per_page={COPIES_LUES}",
            genre.racine(uuid)
        );
        match self.appeler(Method::GET, &chemin).await {
            Ok(r) => Ok(r["executions"]
                .as_array()
                .map_or(Programme::Inconnu, |l| Programme::Present(l.clone()))),
            Err(e) if e.ends_with(SANS_PROGRAMME) => Ok(Programme::Absent),
            Err(e) if e.starts_with(REFUS) => Ok(Programme::Inconnu),
            Err(e) => Err(e),
        }
    }

    pub async fn programmer(
        &self,
        genre: Genre,
        uuid: &str,
        volume: &str,
        reglages: &Value,
    ) -> Result<(), String> {
        let chemin = format!("{}/storages/{volume}/backups", genre.racine(uuid));
        self.envoyer(Method::PUT, &chemin, reglages).await?;
        Ok(())
    }

    pub async fn copier(&self, genre: Genre, uuid: &str, volume: &str) -> Result<(), String> {
        let chemin = format!("{}/storages/{volume}/backups/run", genre.racine(uuid));
        self.appeler(Method::POST, &chemin).await?;
        Ok(())
    }

    pub async fn lire_base(&self, chemin: &str) -> Result<Value, String> {
        self.appeler(Method::GET, &format!("/databases{chemin}"))
            .await
    }

    pub async fn projet(&self, nom: &str) -> Result<String, String> {
        let projets = self.appeler(Method::GET, "/projects").await?;
        let connu = projets.as_array().into_iter().flatten();
        let projet = match connu.into_iter().find(|p| p["name"] == nom) {
            Some(p) => p.clone(),
            None => {
                self.envoyer(Method::POST, "/projects", &json!({ "name": nom }))
                    .await?
            }
        };
        Ok(projet["uuid"].as_str().unwrap_or_default().to_string())
    }

    pub async fn environnement(&self, projet: &str) -> Result<String, String> {
        let p = self
            .appeler(Method::GET, &format!("/projects/{projet}"))
            .await?;
        p["environments"][0]["uuid"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "Ce projet de Coolify n'a pas d'environnement.".into())
    }

    pub async fn creer_postgres(&self, reglages: &Value) -> Result<String, String> {
        let r = self
            .envoyer(Method::POST, "/databases/postgresql", reglages)
            .await?;
        r["uuid"]
            .as_str()
            .filter(|u| u.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !u.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "Réponse de Coolify illisible.".into())
    }

    pub async fn importer(&self, base: &str, source: &Value) -> Result<i64, String> {
        let r = self
            .envoyer(Method::POST, &format!("/databases/{base}/imports"), source)
            .await?;
        r["id"]
            .as_i64()
            .ok_or_else(|| "Réponse de Coolify illisible.".into())
    }

    pub async fn supprimer_base(&self, base: &str) -> Result<(), String> {
        let chemin = format!(
            "/databases/{base}?delete_volumes=true&delete_configurations=true&delete_connected_networks=false&docker_cleanup=false"
        );
        self.appeler(Method::DELETE, &chemin).await?;
        Ok(())
    }

    pub async fn serveurs(&self) -> Result<Vec<Value>, String> {
        let r = self.appeler(Method::GET, "/servers").await?;
        Ok(r.as_array().cloned().unwrap_or_default())
    }

    pub async fn serveur(&self, uuid: &str, partie: &str) -> Result<Value, String> {
        self.appeler(Method::GET, &format!("/servers/{uuid}{partie}"))
            .await
    }

    pub async fn regler_menage(&self, uuid: &str, reglages: &Value) -> Result<(), String> {
        let chemin = format!("/servers/{uuid}/docker-cleanup");
        self.envoyer(Method::PATCH, &chemin, reglages).await?;
        Ok(())
    }

    pub async fn faire_menage(&self, uuid: &str) -> Result<(), String> {
        let chemin = format!("/servers/{uuid}/docker-cleanup/run");
        let corps = json!({ "delete_unused_volumes": false, "delete_unused_networks": false });
        self.envoyer(Method::POST, &chemin, &corps).await?;
        Ok(())
    }

    pub async fn ecrire_proxy(&self, uuid: &str, configuration: &str) -> Result<(), String> {
        let chemin = format!("/servers/{uuid}/proxy/configuration");
        let corps = json!({ "configuration": STANDARD.encode(configuration) });
        self.envoyer(Method::PUT, &chemin, &corps).await?;
        Ok(())
    }

    pub async fn redemarrer_proxy(&self, uuid: &str) -> Result<(), String> {
        self.appeler(Method::POST, &format!("/servers/{uuid}/proxy/restart"))
            .await?;
        Ok(())
    }

    pub async fn deploiement(&self, id: &str) -> Result<String, String> {
        let r = self
            .appeler(Method::GET, &format!("/deployments/{id}"))
            .await?;
        Ok(r["status"].as_str().unwrap_or_default().to_string())
    }
}
