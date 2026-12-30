use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::identite::Identite;

pub const APPLICATION: &str = "sablier";
pub const ENTRACTE: &str = "entracte:access";
pub const VIRAGE: &str = "virage:access";
const TTL_MAX: Duration = Duration::from_secs(30);
const CACHE_MAX: usize = 2000;
pub const COMPTES_MAX: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compte {
    pub nom: Option<String>,
    pub present: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Droit {
    Acces,
}

impl Droit {
    pub const TOUS: [Droit; 1] = [Droit::Acces];

    pub fn cle(self) -> &'static str {
        match self {
            Droit::Acces => "access",
        }
    }

    pub fn nom(self) -> String {
        format!("{APPLICATION}:{}", self.cle())
    }

    pub fn section(self) -> &'static str {
        match self {
            Droit::Acces => "stats",
        }
    }

    fn libelle(self) -> (&'static str, &'static str) {
        match self {
            Droit::Acces => (
                "Accès à Stats",
                "Voir ses statistiques, ses trophées, ses séries de jours et ses récaps, et choisir ce qui paraît sur son profil",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Droits {
    pub access: bool,
    pub entracte: bool,
    pub virage: bool,
}

impl Droits {
    pub fn a(&self, d: Droit) -> bool {
        match d {
            Droit::Acces => self.access,
        }
    }

    pub fn sections(&self) -> Vec<&'static str> {
        Droit::TOUS
            .iter()
            .filter(|d| self.a(**d))
            .map(|d| d.section())
            .collect()
    }
}

pub fn manifeste() -> Value {
    json!({
        "app": APPLICATION,
        "name": "Stats",
        "description": "Statistiques",
        "permissions": Droit::TOUS.iter().map(|d| {
            let (label, description) = d.libelle();
            json!({
                "key": d.cle(),
                "category": "Stats",
                "label": label,
                "description": description,
                "open_default": false,
            })
        }).collect::<Vec<_>>(),
    })
}

pub fn accordee(v: &Value, permission: &str) -> Option<bool> {
    v["permissions"][permission].as_object().map(|o| {
        let contient = |k: &str| {
            o.get(k)
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|x| x == "*"))
        };
        contient("allow") && !contient("deny")
    })
}

pub fn lire_effectifs(v: &Value) -> Droits {
    let oui = |p: &str| accordee(v, p).unwrap_or(false);
    Droits {
        access: oui(&Droit::Acces.nom()),
        entracte: oui(ENTRACTE),
        virage: oui(VIRAGE),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Injoignable;

pub struct Aegis {
    url: String,
    jeton: String,
    http: reqwest::Client,
    cache: Mutex<HashMap<String, (Droits, Instant)>>,
    admins: Mutex<HashMap<String, (bool, Instant)>>,
}

impl Aegis {
    pub fn new(url: &str, jeton: &str, http: reqwest::Client) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            jeton: jeton.to_string(),
            http,
            cache: Mutex::default(),
            admins: Mutex::default(),
        }
    }

    pub async fn envoyer_manifeste(&self) -> Result<(), String> {
        commun::aegis::envoyer_manifeste(&self.http, &self.url, &self.jeton, &manifeste()).await
    }

    async fn demander(&self, sub: &str, permission: &str) -> Result<bool, Injoignable> {
        let r = self
            .http
            .post(format!("{}/v1/check", self.url))
            .bearer_auth(&self.jeton)
            .json(&json!({ "sub": sub, "permission": permission }))
            .send()
            .await
            .map_err(|_| Injoignable)?;
        if !r.status().is_success() {
            tracing::warn!("aegis : /v1/check → HTTP {}", r.status().as_u16());
            return Err(Injoignable);
        }
        let v: Value = r.json().await.map_err(|_| Injoignable)?;
        Ok(v["allowed"] == json!(true))
    }

    async fn verifier(&self, sub: &str, permission: &str) -> bool {
        self.demander(sub, permission).await.unwrap_or(false)
    }

    pub async fn administre(&self, sub: &str) -> Result<bool, Injoignable> {
        if let Some((admin, exp)) = self.admins.lock().unwrap().get(sub)
            && Instant::now() < *exp
        {
            return Ok(*admin);
        }
        let mut url = reqwest::Url::parse(&self.url).map_err(|_| Injoignable)?;
        url.path_segments_mut()
            .map_err(|_| Injoignable)?
            .pop_if_empty()
            .extend(["v1", "administrators", sub]);
        let r = self
            .http
            .get(url)
            .bearer_auth(&self.jeton)
            .send()
            .await
            .map_err(|_| Injoignable)?;
        if !r.status().is_success() {
            tracing::warn!("aegis : /v1/administrators → HTTP {}", r.status().as_u16());
            return Err(Injoignable);
        }
        let v: Value = r.json().await.map_err(|_| Injoignable)?;
        let admin = v["admin"] == json!(true);
        let mut c = self.admins.lock().unwrap();
        if c.len() >= CACHE_MAX {
            c.clear();
        }
        c.insert(sub.to_string(), (admin, Instant::now() + TTL_MAX));
        Ok(admin)
    }

    pub async fn acces_services(&self, sub: &str) -> Result<Droits, Injoignable> {
        Ok(Droits {
            entracte: self.demander(sub, ENTRACTE).await?,
            virage: self.demander(sub, VIRAGE).await?,
            ..Droits::default()
        })
    }

    pub async fn comptes(&self, subs: &[String]) -> Result<HashMap<String, Compte>, Injoignable> {
        let mut comptes = HashMap::new();
        for lot in subs.chunks(COMPTES_MAX) {
            let r = self
                .http
                .post(format!("{}/v1/accounts/lookup", self.url))
                .bearer_auth(&self.jeton)
                .json(&json!({ "subs": lot }))
                .send()
                .await
                .map_err(|_| Injoignable)?;
            if !r.status().is_success() {
                tracing::warn!("aegis : /v1/accounts/lookup → HTTP {}", r.status().as_u16());
                return Err(Injoignable);
            }
            let v: Value = r.json().await.map_err(|_| Injoignable)?;
            for c in v["accounts"].as_array().ok_or(Injoignable)? {
                let Some(sub) = c["sub"].as_str() else {
                    continue;
                };
                let nom = c["display_name"]
                    .as_str()
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                let present = c["in_keycloak"] == json!(true);
                comptes.insert(sub.to_string(), Compte { nom, present });
            }
        }
        Ok(comptes)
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
        let mut d = lire_effectifs(&v);
        let ailleurs = |p: &'static str| {
            let connue = accordee(&v, p);
            async move {
                match connue {
                    Some(b) => b,
                    None => self.verifier(&id.sub, p).await,
                }
            }
        };
        d.entracte = ailleurs(ENTRACTE).await;
        d.virage = ailleurs(VIRAGE).await;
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
        assert_eq!(m["app"], "sablier");
        let p = m["permissions"].as_array().unwrap();
        let cles: Vec<&str> = p.iter().map(|x| x["key"].as_str().unwrap()).collect();
        assert_eq!(cles, ["access"]);
        assert!(p.iter().all(|x| x["open_default"] == false));
        assert!(p.iter().all(|x| !x["label"].as_str().unwrap().is_empty()
            && !x["description"].as_str().unwrap().is_empty()));
        let noms: Vec<String> = Droit::TOUS.iter().map(|d| d.nom()).collect();
        assert_eq!(noms, ["sablier:access"]);
    }

    #[test]
    fn effectifs() {
        let v = json!({"permissions": {
            "sablier:access": {"allow": ["*"], "deny": []},
            "entracte:access": {"allow": ["*"], "deny": []},
            "entracte:admin": {"allow": ["*"], "deny": []},
            "regie:access": {"allow": [], "deny": []}
        }});
        assert_eq!(
            lire_effectifs(&v),
            Droits {
                access: true,
                entracte: true,
                virage: false,
            }
        );
        assert_eq!(accordee(&v, "regie:access"), Some(false));
        assert_eq!(accordee(&v, "tirelire:access"), None);
        assert_eq!(lire_effectifs(&json!({})), Droits::default());
    }

    #[test]
    fn sections_selon_les_droits() {
        assert!(Droits::default().sections().is_empty());
        let d = Droits {
            access: true,
            entracte: true,
            ..Droits::default()
        };
        assert_eq!(d.sections(), ["stats"]);
        let tout = Droits {
            access: true,
            ..Droits::default()
        };
        assert_eq!(tout.sections(), ["stats"]);
    }
}
