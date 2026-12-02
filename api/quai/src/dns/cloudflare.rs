use std::time::Duration;

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{Enregistrement, ErreurDns, FournisseurDns, FutDns, Nouveau, ResultatDns, Zone};

pub const API: &str = "https://api.cloudflare.com/client/v4";
pub const PAR_PAGE_ZONES: u32 = 50;
pub const PAR_PAGE: u32 = 100;
const PAGES_MAX: u32 = 1000;

pub struct Cloudflare {
    base: String,
    jeton: Zeroizing<String>,
    http: reqwest::Client,
}

impl Cloudflare {
    pub fn new(base: &str, jeton: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').to_string(),
            jeton: Zeroizing::new(jeton.to_string()),
            http: commun::http::client(Duration::from_secs(20)),
        }
    }

    fn erreur(&self, m: String) -> ErreurDns {
        if self.jeton.is_empty() {
            return ErreurDns(m);
        }
        ErreurDns(m.replace(self.jeton.as_str(), "***"))
    }

    async fn appel(&self, m: Method, chemin: &str, corps: Option<&Nouveau>) -> ResultatDns<Value> {
        let mut r = self
            .http
            .request(m, format!("{}{chemin}", self.base))
            .bearer_auth(self.jeton.as_str());
        if let Some(c) = corps {
            r = r.json(c);
        }
        let rep = r.send().await.map_err(|e| {
            self.erreur(format!(
                "Cloudflare injoignable : {}",
                commun::http::cause(&e)
            ))
        })?;
        let statut = rep.status();
        let v: Value = rep.json().await.unwrap_or(Value::Null);
        if statut.is_success() && v["success"] == json!(true) {
            return Ok(v);
        }
        let erreurs: Vec<String> = v["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                format!(
                    "{} {}",
                    e["code"],
                    e["message"].as_str().unwrap_or_default()
                )
                .trim()
                .to_string()
            })
            .collect();
        Err(self.erreur(if erreurs.is_empty() {
            format!("Cloudflare : HTTP {}", statut.as_u16())
        } else {
            format!(
                "Cloudflare : {} (HTTP {})",
                erreurs.join(" ; "),
                statut.as_u16()
            )
        }))
    }

    fn lire<T: DeserializeOwned>(&self, v: Value) -> ResultatDns<T> {
        serde_json::from_value(v)
            .map_err(|e| self.erreur(format!("Cloudflare : réponse illisible ({e})")))
    }

    async fn pages<T: DeserializeOwned>(&self, chemin: &str, par_page: u32) -> ResultatDns<Vec<T>> {
        let mut tout = vec![];
        let mut page = 1u32;
        loop {
            let v = self
                .appel(
                    Method::GET,
                    &format!("{chemin}?per_page={par_page}&page={page}"),
                    None,
                )
                .await?;
            let total = v["result_info"]["total_pages"].as_u64().unwrap_or(1);
            let lot: Vec<T> = self.lire(v["result"].clone())?;
            tout.extend(lot);
            if u64::from(page) >= total || page >= PAGES_MAX {
                return Ok(tout);
            }
            page += 1;
        }
    }
}

fn segment(s: &str) -> ResultatDns<&str> {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        Ok(s)
    } else {
        Err(ErreurDns(format!("identifiant Cloudflare invalide : {s}")))
    }
}

impl FournisseurDns for Cloudflare {
    fn zones<'a>(&'a self) -> FutDns<'a, Vec<Zone>> {
        Box::pin(async move { self.pages("/zones", PAR_PAGE_ZONES).await })
    }

    fn enregistrements<'a>(&'a self, zone: &'a str) -> FutDns<'a, Vec<Enregistrement>> {
        Box::pin(async move {
            self.pages(&format!("/zones/{}/dns_records", segment(zone)?), PAR_PAGE)
                .await
        })
    }

    fn creer<'a>(&'a self, zone: &'a str, n: &'a Nouveau) -> FutDns<'a, Enregistrement> {
        Box::pin(async move {
            let v = self
                .appel(
                    Method::POST,
                    &format!("/zones/{}/dns_records", segment(zone)?),
                    Some(n),
                )
                .await?;
            self.lire(v["result"].clone())
        })
    }

    fn modifier<'a>(
        &'a self,
        zone: &'a str,
        id: &'a str,
        n: &'a Nouveau,
    ) -> FutDns<'a, Enregistrement> {
        Box::pin(async move {
            let v = self
                .appel(
                    Method::PUT,
                    &format!("/zones/{}/dns_records/{}", segment(zone)?, segment(id)?),
                    Some(n),
                )
                .await?;
            self.lire(v["result"].clone())
        })
    }

    fn supprimer<'a>(&'a self, zone: &'a str, id: &'a str) -> FutDns<'a, ()> {
        Box::pin(async move {
            self.appel(
                Method::DELETE,
                &format!("/zones/{}/dns_records/{}", segment(zone)?, segment(id)?),
                None,
            )
            .await?;
            Ok(())
        })
    }
}
