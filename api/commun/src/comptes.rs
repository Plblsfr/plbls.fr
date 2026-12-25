use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::http::cause;

pub const COURRIEL_MAX: usize = 254;
pub const NOM_MAX: usize = 100;
const ADRESSES_INCONNUES_MAX: usize = 10;
const FENETRE: Duration = Duration::from_secs(3600);

#[derive(Debug, PartialEq, Eq)]
pub enum Refus {
    Invalide,
    SoiMeme,
    TropDeRecherches,
    AdresseInconnue,
    CompteInconnu,
    SansAcces,
    Injoignable,
}

pub fn courriel_valide(brut: &str) -> Option<String> {
    let c = brut.trim().to_lowercase();
    let (local, domaine) = c.split_once('@')?;
    (!local.is_empty()
        && domaine.contains('.')
        && !domaine.starts_with('.')
        && !domaine.ends_with('.')
        && !domaine.contains('@')
        && c.len() <= COURRIEL_MAX
        && !c.chars().any(|x| x.is_whitespace() || x.is_control()))
    .then_some(c)
}

pub fn nom_valide(brut: &str) -> Option<&str> {
    let n = brut.trim();
    (n.chars().count() <= NOM_MAX && !n.chars().any(char::is_control)).then_some(n)
}

pub struct Annuaire {
    http: reqwest::Client,
    url: String,
    jeton: String,
    service: &'static str,
    permission: String,
    inconnues: AdressesInconnues,
}

impl Annuaire {
    pub fn new(
        http: reqwest::Client,
        url: &str,
        jeton: &str,
        service: &'static str,
        permission: String,
    ) -> Self {
        Self {
            http,
            url: url.trim_end_matches('/').to_string(),
            jeton: jeton.to_string(),
            service,
            permission,
            inconnues: AdressesInconnues::default(),
        }
    }

    async fn demander(&self, chemin: &str, corps: Value) -> Result<Value, Refus> {
        let r = self
            .http
            .post(format!("{}{chemin}", self.url))
            .bearer_auth(&self.jeton)
            .json(&corps)
            .send()
            .await
            .map_err(|e| {
                tracing::warn!("aegis : {chemin} → {}", cause(&e));
                Refus::Injoignable
            })?;
        if !r.status().is_success() {
            tracing::warn!("aegis : {chemin} → HTTP {}", r.status().as_u16());
            return Err(Refus::Injoignable);
        }
        r.json().await.map_err(|_| Refus::Injoignable)
    }

    async fn presents(&self, demande: Value) -> Result<Vec<Value>, Refus> {
        let v = self.demander("/v1/accounts/lookup", demande).await?;
        let comptes = v["accounts"].as_array().ok_or(Refus::Injoignable)?;
        Ok(comptes
            .iter()
            .filter(|c| c["in_keycloak"] == json!(true))
            .cloned()
            .collect())
    }

    pub async fn destinataire(
        &self,
        moi: &str,
        compte: Option<&str>,
        adresse: Option<&str>,
    ) -> Result<String, Refus> {
        let (demande, inconnu) = match (compte, adresse) {
            (Some(sub), None) => (json!({ "subs": [sub] }), Refus::CompteInconnu),
            (None, Some(a)) => {
                let a = courriel_valide(a).ok_or(Refus::Invalide)?;
                if self.inconnues.trop(moi) {
                    return Err(Refus::TropDeRecherches);
                }
                (json!({ "emails": [a] }), Refus::AdresseInconnue)
            }
            _ => return Err(Refus::Invalide),
        };
        let presents = self.presents(demande).await?;
        let sub = match &presents[..] {
            [c] => c["sub"].as_str().map(str::to_string),
            _ => None,
        };
        if sub.as_deref() == Some(moi) {
            return Err(Refus::SoiMeme);
        }
        if let Some(sub) = sub {
            let v = self
                .demander(
                    "/v1/check",
                    json!({ "sub": sub, "permission": self.permission }),
                )
                .await?;
            if v["allowed"] == json!(true) {
                return Ok(sub);
            }
            if adresse.is_none() {
                return Err(Refus::SansAcces);
            }
        }
        if adresse.is_some() {
            self.inconnues.noter(moi);
        }
        Err(inconnu)
    }

    pub async fn par_courriel(&self, adresses: &[String]) -> Result<Vec<(String, String)>, Refus> {
        Ok(self
            .presents(json!({ "emails": adresses }))
            .await?
            .iter()
            .filter_map(|c| {
                Some((
                    c["email"].as_str()?.to_lowercase(),
                    c["sub"].as_str()?.to_string(),
                ))
            })
            .collect())
    }

    pub fn reponse(&self, refus: &Refus) -> (u16, &'static str, String) {
        let service = self.service;
        let (statut, code, message) = match refus {
            Refus::Invalide => (
                400,
                "invalid",
                "Choisis une personne, ou écris une adresse e-mail entière.".into(),
            ),
            Refus::SoiMeme => (
                400,
                "invalid",
                "Tu ne peux pas partager avec toi-même.".into(),
            ),
            Refus::TropDeRecherches => (
                429,
                "too_many_unknown",
                "Trop d’adresses inconnues. Réessaie dans une heure.".into(),
            ),
            Refus::AdresseInconnue => (
                404,
                "unknown_account",
                format!("Personne n’utilise {service} avec cette adresse."),
            ),
            Refus::CompteInconnu => (
                404,
                "unknown_account",
                "Cette personne n’a plus de compte.".into(),
            ),
            Refus::SansAcces => (
                409,
                "no_access",
                format!("Cette personne n’a pas encore accès à {service}."),
            ),
            Refus::Injoignable => (
                503,
                "aegis_unavailable",
                "Impossible de vérifier cette personne pour l’instant. Réessaie dans un moment."
                    .into(),
            ),
        };
        (statut, code, message)
    }
}

#[derive(Default)]
struct AdressesInconnues(Mutex<HashMap<String, Vec<Instant>>>);

impl AdressesInconnues {
    fn trop(&self, sub: &str) -> bool {
        let maintenant = Instant::now();
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, essais| {
            essais.retain(|t| maintenant.duration_since(*t) < FENETRE);
            !essais.is_empty()
        });
        m.get(sub)
            .is_some_and(|essais| essais.len() >= ADRESSES_INCONNUES_MAX)
    }

    fn noter(&self, sub: &str) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(sub.to_string())
            .or_default()
            .push(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courriels() {
        assert_eq!(
            courriel_valide(" Bruno@X.fr ").as_deref(),
            Some("bruno@x.fr")
        );
        for faux in [
            "", "bruno", "@x.fr", "b@x", "b@.fr", "b@x.", "b c@x.fr", "a@b@c.fr",
        ] {
            assert_eq!(courriel_valide(faux), None, "{faux}");
        }
    }

    #[test]
    fn noms() {
        assert_eq!(nom_valide("  Tante Odile "), Some("Tante Odile"));
        assert_eq!(nom_valide("a\nb"), None);
        assert_eq!(nom_valide(&"x".repeat(NOM_MAX + 1)), None);
    }

    #[test]
    fn adresses_inconnues_limitees_par_compte() {
        let a = AdressesInconnues::default();
        for _ in 0..ADRESSES_INCONNUES_MAX {
            assert!(!a.trop("alice"));
            a.noter("alice");
        }
        assert!(a.trop("alice"));
        assert!(!a.trop("bruno"));
    }
}
