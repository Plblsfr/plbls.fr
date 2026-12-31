use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::identite::Identite;

const TTL_MAX: Duration = Duration::from_secs(30);
const TOLERANCE: Duration = Duration::from_secs(600);
const ATTENTE_FLUX: Duration = Duration::from_secs(3);
const REESSAI: Duration = Duration::from_secs(5);
const CACHE_MAX: usize = 2000;
const COMPTES_MAX: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Droit {
    Acces,
    Demande,
    Admin,
    Telechargement,
}

impl Droit {
    pub const TOUS: [Droit; 4] = [
        Droit::Acces,
        Droit::Demande,
        Droit::Admin,
        Droit::Telechargement,
    ];

    pub fn cle(self) -> &'static str {
        match self {
            Droit::Acces => "access",
            Droit::Demande => "request",
            Droit::Admin => "admin",
            Droit::Telechargement => "download",
        }
    }

    pub fn nom(self) -> String {
        format!("entracte:{}", self.cle())
    }

    fn libelle(self) -> (&'static str, &'static str) {
        match self {
            Droit::Acces => (
                "Accès à Entracte",
                "Voir la bibliothèque de films et séries, les regarder et retrouver son historique",
            ),
            Droit::Demande => (
                "Demander des titres",
                "Demander un film, une série ou des saisons absents du serveur",
            ),
            Droit::Admin => (
                "Être prévenu des demandes",
                "Recevoir une notification à chaque nouvelle demande, et demander sans limite. Les demandes se traitent dans Tanière",
            ),
            Droit::Telechargement => (
                "Télécharger des titres",
                "Récupérer le fichier original d'un film ou d'un épisode sur son appareil",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Droits {
    pub access: bool,
    pub request: bool,
    pub admin: bool,
    pub download: bool,
}

impl Droits {
    pub fn a(&self, d: Droit) -> bool {
        match d {
            Droit::Acces => self.access,
            Droit::Demande => self.request,
            Droit::Admin => self.admin,
            Droit::Telechargement => self.download && self.access,
        }
    }
}

pub fn manifeste() -> Value {
    json!({
        "app": "entracte",
        "name": "Entracte",
        "description": "Films et séries",
        "permissions": Droit::TOUS.iter().map(|d| {
            let (label, description) = d.libelle();
            json!({
                "key": d.cle(),
                "category": "Entracte",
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
        access: accorde(Droit::Acces),
        request: accorde(Droit::Demande),
        admin: accorde(Droit::Admin),
        download: accorde(Droit::Telechargement),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Injoignable;

struct Connus {
    droits: Droits,
    lus: Instant,
    expire: Instant,
    reessai: Instant,
}

pub struct Aegis {
    url: String,
    jeton: String,
    http: reqwest::Client,
    cache: Mutex<HashMap<String, Connus>>,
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

    pub async fn administrateurs(&self, subs: &[String]) -> Result<Vec<String>, Injoignable> {
        let mut confirmes = Vec::new();
        for lot in subs.chunks(COMPTES_MAX) {
            let r = self
                .http
                .post(format!("{}/v1/check/batch", self.url))
                .bearer_auth(&self.jeton)
                .json(&json!({ "subs": lot, "permission": Droit::Admin.nom() }))
                .send()
                .await
                .map_err(|_| Injoignable)?;
            if !r.status().is_success() {
                tracing::warn!("aegis : /v1/check/batch → HTTP {}", r.status().as_u16());
                return Err(Injoignable);
            }
            let v: Value = r.json().await.map_err(|_| Injoignable)?;
            let autorises = v["allowed"].as_array().ok_or(Injoignable)?;
            confirmes.extend(
                lot.iter()
                    .filter(|s| autorises.iter().any(|a| a == s.as_str()))
                    .cloned(),
            );
        }
        Ok(confirmes)
    }

    pub async fn droits(&self, id: &Identite) -> Result<Droits, Injoignable> {
        if let Some(c) = self.cache.lock().unwrap().get(&id.sub)
            && Instant::now() < c.expire
        {
            return Ok(c.droits);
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
        let lus = Instant::now();
        c.insert(
            id.sub.clone(),
            Connus {
                droits: d,
                lus,
                expire: lus + ttl,
                reessai: lus,
            },
        );
        Ok(d)
    }

    fn connus(&self, sub: &str, garder: impl Fn(&Connus) -> bool) -> Option<Droits> {
        let c = self.cache.lock().unwrap();
        let connus = c.get(sub)?;
        (connus.lus.elapsed() < TOLERANCE && garder(connus)).then_some(connus.droits)
    }

    #[cfg(test)]
    pub fn vieillir(&self, duree: Duration) {
        for c in self.cache.lock().unwrap().values_mut() {
            c.lus -= duree;
            c.expire -= duree;
            c.reessai -= duree;
        }
    }

    pub async fn droits_de_flux(&self, id: &Identite) -> Result<Droits, Injoignable> {
        if let Some(d) = self.connus(&id.sub, |c| Instant::now() < c.reessai) {
            return Ok(d);
        }
        let Some(connus) = self.connus(&id.sub, |_| true) else {
            return self.droits(id).await;
        };
        if let Ok(Ok(d)) = tokio::time::timeout(ATTENTE_FLUX, self.droits(id)).await {
            return Ok(d);
        }
        if let Some(c) = self.cache.lock().unwrap().get_mut(&id.sub) {
            c.reessai = Instant::now() + REESSAI;
        }
        Ok(connus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifeste_ferme_par_defaut() {
        let m = manifeste();
        assert_eq!(m["app"], "entracte");
        let p = m["permissions"].as_array().unwrap();
        let cles: Vec<&str> = p.iter().map(|x| x["key"].as_str().unwrap()).collect();
        assert_eq!(cles, ["access", "request", "admin", "download"]);
        assert!(p.iter().all(|x| x["open_default"] == false));
    }

    #[test]
    fn effectifs() {
        let v = json!({"permissions": {
            "entracte:access": {"allow": ["*"], "deny": []},
            "entracte:request": {"allow": ["*"], "deny": ["*"]},
            "entracte:admin": {"allow": [], "deny": []},
            "entracte:download": {"allow": ["*"], "deny": []},
            "estompe:access": {"allow": ["*"], "deny": []}
        }});
        assert_eq!(
            lire_effectifs(&v),
            Droits {
                access: true,
                request: false,
                admin: false,
                download: true
            }
        );
        assert_eq!(lire_effectifs(&json!({})), Droits::default());
        let sans_acces = Droits {
            download: true,
            ..Droits::default()
        };
        assert!(!sans_acces.a(Droit::Telechargement));
    }
}
