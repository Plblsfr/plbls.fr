use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::identite::Identite;

pub const APPLICATION: &str = "quai";
const TTL_MAX: Duration = Duration::from_secs(30);
const CACHE_MAX: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Droit {
    Lire,
    Operer,
    Administrer,
}

impl Droit {
    pub const TOUS: [Droit; 3] = [Droit::Lire, Droit::Operer, Droit::Administrer];

    pub fn cle(self) -> &'static str {
        match self {
            Droit::Lire => "read",
            Droit::Operer => "operate",
            Droit::Administrer => "admin",
        }
    }

    pub fn nom(self) -> String {
        format!("{APPLICATION}:{}", self.cle())
    }

    fn libelle(self) -> (&'static str, &'static str) {
        match self {
            Droit::Lire => (
                "Voir l'état du serveur",
                "Voir les services, conteneurs, images, volumes, réseaux, écarts de réconciliation, métriques, journaux, sauvegardes et le journal d'audit",
            ),
            Droit::Operer => (
                "Piloter les services",
                "Démarrer, arrêter et redémarrer les services, les déployer et revenir à une version précédente, lancer et vérifier les sauvegardes",
            ),
            Droit::Administrer => (
                "Administrer le serveur",
                "Déclarer, modifier et supprimer les services, volumes et réseaux, gérer les secrets, les sauvegardes et leur restauration, mettre Quai à jour",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Droits {
    pub read: bool,
    pub operate: bool,
    pub admin: bool,
}

impl Droits {
    pub fn a(&self, d: Droit) -> bool {
        match d {
            Droit::Lire => self.read,
            Droit::Operer => self.operate,
            Droit::Administrer => self.admin,
        }
    }
}

pub fn manifeste() -> Value {
    json!({
        "app": APPLICATION,
        "name": "Quai",
        "description": "Orchestrateur du serveur",
        "permissions": Droit::TOUS.iter().map(|d| {
            let (label, description) = d.libelle();
            json!({
                "key": d.cle(),
                "category": "Quai",
                "label": label,
                "description": description,
                "open_default": false,
            })
        }).collect::<Vec<_>>(),
    })
}

pub fn lire_effectifs(v: &Value) -> Droits {
    let accorde = |d: Droit| {
        v["permissions"][d.nom()].as_object().is_some_and(|o| {
            let contient = |k: &str| {
                o.get(k)
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|x| x == "*"))
            };
            contient("allow") && !contient("deny")
        })
    };
    Droits {
        read: accorde(Droit::Lire),
        operate: accorde(Droit::Operer),
        admin: accorde(Droit::Administrer),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Injoignable;

pub struct Aegis {
    url: String,
    jeton: String,
    http: reqwest::Client,
    cache: Mutex<HashMap<String, (Droits, Instant)>>,
}

impl Aegis {
    pub fn new(url: &str, jeton: &str, http: reqwest::Client) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            jeton: jeton.to_string(),
            http,
            cache: Mutex::default(),
        }
    }

    pub async fn envoyer_manifeste(&self) -> Result<(), String> {
        commun::aegis::envoyer_manifeste(&self.http, &self.url, &self.jeton, &manifeste()).await
    }

    pub async fn droits(&self, id: &Identite) -> Result<Droits, Injoignable> {
        if let Some((d, exp)) = self.cache.lock().unwrap().get(&id.sub)
            && Instant::now() < *exp
        {
            return Ok(*d);
        }
        let r = self
            .http
            .post(format!("{}/v1/effective", self.url))
            .bearer_auth(&self.jeton)
            .json(&json!({ "sub": id.sub, "email": id.email, "display_name": id.nom }))
            .send()
            .await
            .map_err(|_| Injoignable)?;
        if !r.status().is_success() {
            tracing::warn!("aegis : /v1/effective → HTTP {}", r.status().as_u16());
            return Err(Injoignable);
        }
        let v: Value = r.json().await.map_err(|_| Injoignable)?;
        let d = lire_effectifs(&v);
        let ttl = v["valid_until"]
            .as_str()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .and_then(|t| {
                (t.with_timezone(&chrono::Utc) - chrono::Utc::now())
                    .to_std()
                    .ok()
            })
            .map_or(TTL_MAX, |t| t.min(TTL_MAX));
        let mut c = self.cache.lock().unwrap();
        if c.len() >= CACHE_MAX {
            c.clear();
        }
        c.insert(id.sub.clone(), (d, Instant::now() + ttl));
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifeste_ferme_par_defaut() {
        let m = manifeste();
        assert_eq!(m["app"], "quai");
        let p = m["permissions"].as_array().unwrap();
        let cles: Vec<&str> = p.iter().map(|x| x["key"].as_str().unwrap()).collect();
        assert_eq!(cles, ["read", "operate", "admin"]);
        assert!(p.iter().all(|x| x["open_default"] == false));
        assert!(p.iter().all(|x| !x["label"].as_str().unwrap().is_empty()
            && !x["description"].as_str().unwrap().is_empty()));
        assert_eq!(Droit::Operer.nom(), "quai:operate");
    }

    #[test]
    fn effectifs() {
        let v = json!({"permissions": {
            "quai:read": {"allow": ["*"], "deny": []},
            "quai:operate": {"allow": ["*"], "deny": ["*"]},
            "quai:admin": {"allow": [], "deny": []},
            "regie:admin": {"allow": ["*"], "deny": []},
        }});
        assert_eq!(
            lire_effectifs(&v),
            Droits {
                read: true,
                operate: false,
                admin: false
            }
        );
        assert_eq!(lire_effectifs(&json!({})), Droits::default());
    }
}
