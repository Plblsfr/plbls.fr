use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::etat::AppState;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PERIODE: Duration = Duration::from_secs(6 * 3600);
pub const PREFIXE: &str = "quai-v";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Etat {
    #[serde(rename = "enabled")]
    pub actif: bool,
    #[serde(rename = "repository")]
    pub depot: Option<String>,
    #[serde(rename = "current")]
    pub actuelle: String,
    #[serde(rename = "latest")]
    pub derniere: Option<String>,
    #[serde(rename = "release_url")]
    pub url: Option<String>,
    #[serde(rename = "checked_at")]
    pub verifie_le: Option<String>,
    #[serde(rename = "error")]
    pub erreur: Option<String>,
}

impl Default for Etat {
    fn default() -> Self {
        Self {
            actif: false,
            depot: None,
            actuelle: VERSION.into(),
            derniere: None,
            url: None,
            verifie_le: None,
            erreur: None,
        }
    }
}

pub fn version(v: &str) -> Option<(u64, u64, u64)> {
    let mut p = v.split('.');
    let mut n = || p.next()?.parse::<u64>().ok();
    let r = (n()?, n()?, n()?);
    p.next().is_none().then_some(r)
}

impl Etat {
    pub fn disponible(&self) -> Option<&str> {
        let d = self.derniere.as_deref()?;
        (self.actif && version(d)? > version(&self.actuelle)?).then_some(d)
    }

    pub fn vue(&self) -> Value {
        let mut v = json!(self);
        v["available"] = json!(self.disponible().is_some());
        v
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: Option<String>,
}

pub fn plus_recente(texte: &[u8]) -> Result<Option<(String, Option<String>)>, String> {
    let releases: Vec<Release> =
        serde_json::from_slice(texte).map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    Ok(releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let v = r.tag_name.strip_prefix(PREFIXE)?.to_string();
            Some((version(&v)?, v, r.html_url))
        })
        .max_by_key(|(n, _, _)| *n)
        .map(|(_, v, u)| (v, u)))
}

pub async fn verifier(state: &AppState) -> Etat {
    let cfg = state.config();
    let precedent = state.alertes().mise_a_jour();
    let Some(depot) = cfg.mise_a_jour.clone() else {
        return Etat::default();
    };
    let mut e = Etat {
        actif: true,
        depot: Some(depot.clone()),
        verifie_le: Some(chrono::Utc::now().to_rfc3339()),
        derniere: precedent.derniere,
        url: precedent.url,
        ..Etat::default()
    };
    let url = format!("{}/repos/{depot}/releases?per_page=50", cfg.github_api_url);
    let r = async {
        let r = state
            .http()
            .get(&url)
            .header("accept", "application/vnd.github+json")
            .header("user-agent", concat!("quai/", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .map_err(|e| format!("GitHub injoignable : {}", commun::http::cause(&e)))?;
        if !r.status().is_success() {
            return Err(format!("GitHub : HTTP {}", r.status().as_u16()));
        }
        let corps = r
            .bytes()
            .await
            .map_err(|e| format!("GitHub : {}", commun::http::cause(&e)))?;
        plus_recente(&corps)
    }
    .await;
    match r {
        Ok(Some((v, u))) => {
            e.derniere = Some(v);
            e.url = u;
        }
        Ok(None) => {
            e.derniere = None;
            e.url = None;
        }
        Err(m) => {
            tracing::warn!("vérification de mise à jour de Quai : {m}");
            e.erreur = Some(m);
        }
    }
    e
}

pub async fn planifier(state: &AppState) {
    if state.config().mise_a_jour.is_none() {
        return;
    }
    let mut t = tokio::time::interval(PERIODE);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        t.tick().await;
        let e = verifier(state).await;
        state.alertes().noter_mise_a_jour(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_comparees() {
        assert_eq!(version("1.10.2"), Some((1, 10, 2)));
        assert_eq!(version("1.2"), None);
        assert_eq!(version("1.2.3-rc1"), None);
        let corps = json!([
            {"tag_name": "quai-v0.3.0", "draft": false, "prerelease": true},
            {"tag_name": "quai-v0.2.10", "html_url": "https://github.com/x/r/releases/tag/quai-v0.2.10"},
            {"tag_name": "quai-v0.2.9"},
            {"tag_name": "estompe-api-v9.0.0"},
            {"tag_name": "quai-v1.0.0", "draft": true},
        ]);
        let (v, u) = plus_recente(corps.to_string().as_bytes()).unwrap().unwrap();
        assert_eq!(v, "0.2.10");
        assert!(u.unwrap().ends_with("quai-v0.2.10"));
        let mut e = Etat {
            actif: true,
            derniere: Some("0.2.10".into()),
            actuelle: "0.2.9".into(),
            ..Etat::default()
        };
        assert_eq!(e.disponible(), Some("0.2.10"));
        e.actuelle = "0.2.10".into();
        assert_eq!(e.disponible(), None);
        e.actuelle = "0.1.0".into();
        e.actif = false;
        assert_eq!(e.disponible(), None);
        assert!(plus_recente(b"{}").is_err());
    }
}
