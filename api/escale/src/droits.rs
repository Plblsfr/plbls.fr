use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::identite::Identite;

const TTL_MAX: Duration = Duration::from_secs(30);
const CACHE_MAX: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Droit {
    Escale,
    Virage,
}

impl Droit {
    pub fn application(self) -> &'static str {
        match self {
            Droit::Escale => "escale",
            Droit::Virage => "virage",
        }
    }

    pub fn nom(self) -> String {
        format!("{}:access", self.application())
    }

    fn textes(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Droit::Escale => (
                "Voyages",
                "Voyages en voiture",
                "Préparer ses voyages en voiture (étapes, nuits, coûts) et ouvrir ceux qu'on lui partage par message",
            ),
            Droit::Virage => (
                "Virage",
                "GPS sur le téléphone et dans la voiture",
                "Calculer un trajet, être guidé, voir les alertes routières et les lieux proches",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Droits {
    pub access: bool,
}

pub fn manifeste(droit: Droit) -> Value {
    let (nom, description, ouvre) = droit.textes();
    json!({
        "app": droit.application(),
        "name": nom,
        "description": description,
        "permissions": [{
            "key": "access",
            "category": nom,
            "label": format!("Accès à {nom}"),
            "description": ouvre,
            "open_default": false,
        }],
    })
}

pub fn lire_effectifs(v: &Value, droit: Droit) -> Droits {
    let access = v["permissions"][droit.nom()].as_object().is_some_and(|o| {
        let contient = |k: &str| {
            o.get(k)
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|x| x == "*"))
        };
        contient("allow") && !contient("deny")
    });
    Droits { access }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Injoignable;

pub struct Aegis {
    droit: Droit,
    url: String,
    jeton: String,
    http: reqwest::Client,
    cache: Mutex<HashMap<String, (Droits, Instant)>>,
}

impl Aegis {
    pub fn new(droit: Droit, url: &str, jeton: &str, http: reqwest::Client) -> Self {
        Self {
            droit,
            url: url.trim_end_matches('/').to_string(),
            jeton: jeton.to_string(),
            http,
            cache: Mutex::default(),
        }
    }

    pub async fn envoyer_manifeste(&self) -> Result<(), String> {
        commun::aegis::envoyer_manifeste(&self.http, &self.url, &self.jeton, &manifeste(self.droit))
            .await
            .map_err(|e| format!("{} : {e}", self.droit.application()))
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
        let d = lire_effectifs(&v, self.droit);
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
    fn manifestes_separes_et_fermes_par_defaut() {
        for (droit, app, nom) in [
            (Droit::Escale, "escale", "escale:access"),
            (Droit::Virage, "virage", "virage:access"),
        ] {
            let m = manifeste(droit);
            assert_eq!(m["app"], app);
            assert_eq!(droit.nom(), nom);
            let p = m["permissions"].as_array().unwrap();
            assert_eq!(p.len(), 1);
            assert_eq!(p[0]["key"], "access");
            assert_eq!(p[0]["open_default"], false);
        }
    }

    #[test]
    fn effectifs() {
        let accorde = |allow: Value, deny: Value| {
            let v = json!({"permissions": {"escale:access": {"allow": allow, "deny": deny}}});
            assert!(!lire_effectifs(&v, Droit::Virage).access);
            lire_effectifs(&v, Droit::Escale).access
        };
        assert!(accorde(json!(["*"]), json!([])));
        assert!(!accorde(json!(["*"]), json!(["*"])));
        assert!(!accorde(json!([]), json!([])));
        assert!(!lire_effectifs(&json!({}), Droit::Escale).access);
    }
}
