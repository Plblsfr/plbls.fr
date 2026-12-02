use std::{
    fmt,
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{
    envoi::{CanalOuvert, DELAI, Envoi, Expediteur, Fut, tronquer},
    modele::GenreCanal,
};
use crate::{
    etat::AppState,
    http::Erreur,
    moteur::LABEL_SERVICE_COMPOSE,
    proxy::{cibles, route},
    services::{depot, origine},
};

pub const CHEMIN: &str = "/internal/quai/notify";
pub const PERMISSION_DEFAUT: &str = "quai:read";
pub const TITRE_MAX: usize = 200;
pub const TEXTE_MAX: usize = 3000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Amont {
    Url(String),
    Service { nom: String, port: u16 },
}

#[derive(Clone)]
pub struct Estompe {
    pub amont: Amont,
    pub jeton: Zeroizing<String>,
}

impl fmt::Debug for Estompe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Estompe")
            .field("amont", &self.amont)
            .finish_non_exhaustive()
    }
}

impl Estompe {
    pub fn depuis_env(env: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let url = env("QUAI_ESTOMPE_URL");
        let service = env("QUAI_ESTOMPE_SERVICE");
        let Some(jeton) = env("QUAI_ESTOMPE_TOKEN") else {
            if url.is_some() || service.is_some() {
                return Err(
                    "QUAI_ESTOMPE_TOKEN requis avec QUAI_ESTOMPE_SERVICE ou QUAI_ESTOMPE_URL"
                        .into(),
                );
            }
            return Ok(None);
        };
        let amont = match (url, service) {
            (Some(url), _) => {
                let url = url.trim_end_matches('/').to_string();
                if !reqwest::Url::parse(&url)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
                {
                    return Err(format!(
                        "QUAI_ESTOMPE_URL : adresse http(s) de l'API d'Estompe attendue ({url})"
                    ));
                }
                Amont::Url(url)
            }
            (None, Some(nom)) => {
                if !crate::services::nom_valide(&nom) {
                    return Err(format!(
                        "QUAI_ESTOMPE_SERVICE : nom de service invalide ({nom})"
                    ));
                }
                let port =
                    match env("QUAI_ESTOMPE_PORT") {
                        None => 8080,
                        Some(p) => p.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| {
                            format!("QUAI_ESTOMPE_PORT invalide (1 à 65535) : {p}")
                        })?,
                    };
                Amont::Service { nom, port }
            }
            (None, None) => {
                return Err(
                    "QUAI_ESTOMPE_TOKEN posé sans QUAI_ESTOMPE_SERVICE ni QUAI_ESTOMPE_URL".into(),
                );
            }
        };
        Ok(Some(Self {
            amont,
            jeton: Zeroizing::new(jeton),
        }))
    }
}

async fn ip_du_service(state: &AppState, nom: &str) -> Result<Option<IpAddr>, Erreur> {
    if let Some(ip) = route::cible(state.base(), nom).await? {
        return Ok(Some(ip));
    }
    let m = state.moteur();
    if let Some(s) = depot::lire(state.base(), nom).await? {
        if let Some(ip) = cibles::adresse_du_service(state, &s).await? {
            return Ok(Some(ip));
        }
        for c in origine::conteneurs(m, &s).await? {
            if c.etat.tourne()
                && let Some(ip) = cibles::adresse(&m.inspecter(&c.id).await?, &s.definition.reseaux)
            {
                return Ok(Some(ip));
            }
        }
        return Ok(None);
    }
    for c in m.conteneurs().await? {
        if !c.gere()
            && c.etat.tourne()
            && c.labels.get(LABEL_SERVICE_COMPOSE).map(String::as_str) == Some(nom)
            && let Some(ip) = cibles::adresse(&m.inspecter(&c.id).await?, &c.reseaux)
        {
            return Ok(Some(ip));
        }
    }
    Ok(None)
}

pub async fn adresse(state: &AppState, amont: &Amont) -> Result<String, String> {
    match amont {
        Amont::Url(u) => Ok(u.clone()),
        Amont::Service { nom, port } => match ip_du_service(state, nom).await {
            Ok(Some(ip)) => Ok(format!("http://{}", SocketAddr::new(ip, *port))),
            Ok(None) => Err(format!(
                "Estompe injoignable : ni cible ni conteneur en cours pour le service {nom}"
            )),
            Err(e) => Err(format!("Estompe injoignable ({})", e.message)),
        },
    }
}

pub fn etiquette(envoi: &Envoi) -> String {
    if envoi.test {
        return "test".into();
    }
    let ids = envoi.alertes.iter().map(|a| a.id);
    match (ids.clone().min(), ids.max()) {
        (Some(a), Some(b)) if a == b => format!("alerte-{a}"),
        (Some(a), Some(b)) => format!("alertes-{a}-{b}"),
        _ => "alertes".into(),
    }
}

pub fn corps(envoi: &Envoi, permission: &str) -> Value {
    json!({
        "permission": permission,
        "title": tronquer(&envoi.titre(), TITRE_MAX),
        "body": tronquer(&envoi.texte(), TEXTE_MAX),
        "tag": etiquette(envoi),
    })
}

pub struct PushEstompe(pub Estompe);

impl Expediteur for PushEstompe {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a> {
        Box::pin(async move {
            let permission = canal.reglage("permission").unwrap_or(PERMISSION_DEFAUT);
            let base = adresse(state, &self.0.amont).await?;
            let r = commun::http::client(DELAI)
                .post(format!("{base}{CHEMIN}"))
                .bearer_auth(self.0.jeton.as_str())
                .header("user-agent", concat!("quai/", env!("CARGO_PKG_VERSION")))
                .json(&corps(envoi, permission))
                .send()
                .await
                .map_err(|e| commun::http::cause(&e.without_url()))?;
            let statut = r.status();
            let v: Value = r.json().await.unwrap_or(Value::Null);
            if !statut.is_success() {
                return Err(match v["error"].as_str() {
                    Some(code) => format!("Estompe : HTTP {} ({code})", statut.as_u16()),
                    None => format!("Estompe : HTTP {}", statut.as_u16()),
                });
            }
            match v["devices"].as_u64() {
                Some(0) => Err(format!(
                    "aucun appareil abonné aux notifications parmi les comptes qui ont {permission}"
                )),
                Some(_) => Ok(()),
                None => Err("Estompe : réponse inattendue".into()),
            }
        })
    }
}

pub fn brancher(state: &AppState) {
    if let Some(e) = &state.config().estompe {
        state
            .alertes()
            .enregistrer(GenreCanal::EstompePush, Arc::new(PushEstompe(e.clone())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alertes::{
        depot::Vue,
        modele::{GenreRegle, Severite},
    };

    fn charge(paires: &[(&str, &str)]) -> Result<Option<Estompe>, String> {
        Estompe::depuis_env(|k| {
            paires
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn configuration() {
        assert!(charge(&[]).unwrap().is_none());
        let jeton = ("QUAI_ESTOMPE_TOKEN", "jeton-secret");
        let e = charge(&[("QUAI_ESTOMPE_SERVICE", "estompe-api"), jeton])
            .unwrap()
            .unwrap();
        assert_eq!(
            e.amont,
            Amont::Service {
                nom: "estompe-api".into(),
                port: 8080
            }
        );
        assert!(!format!("{e:?}").contains("jeton-secret"));
        let e = charge(&[
            ("QUAI_ESTOMPE_SERVICE", "estompe-api"),
            ("QUAI_ESTOMPE_PORT", "9000"),
            ("QUAI_ESTOMPE_URL", "http://127.0.0.1:8080/"),
            jeton,
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            e.amont,
            Amont::Url("http://127.0.0.1:8080".into()),
            "forçage prioritaire"
        );
        for faux in [
            vec![("QUAI_ESTOMPE_SERVICE", "estompe-api")],
            vec![("QUAI_ESTOMPE_URL", "http://127.0.0.1:8080")],
            vec![jeton],
            vec![("QUAI_ESTOMPE_SERVICE", "Estompe API"), jeton],
            vec![
                ("QUAI_ESTOMPE_SERVICE", "estompe-api"),
                ("QUAI_ESTOMPE_PORT", "0"),
                jeton,
            ],
            vec![("QUAI_ESTOMPE_URL", "estompe-api:8080"), jeton],
            vec![("QUAI_ESTOMPE_URL", "file:///etc/passwd"), jeton],
        ] {
            let e = charge(&faux).unwrap_err();
            assert!(e.contains("QUAI_ESTOMPE_"), "{faux:?} : {e}");
            assert!(!e.contains("jeton-secret"), "{e}");
        }
    }

    fn vue(id: i64, status: &str) -> Vue {
        Vue {
            id,
            rule_id: Some(1),
            rule_name: "Disque".into(),
            kind: GenreRegle::Disque,
            severity: Severite::Critique,
            subject: "host:disk:/".into(),
            service: None,
            message: "disque à 95 %".into(),
            value: Some(95.0),
            threshold: Some(90.0),
            status: status.into(),
            started_at: "2026-12-02T10:00:00Z".into(),
            resolved_at: None,
            last_seen_at: "2026-12-02T10:00:00Z".into(),
            occurrences: 1,
            silenced: false,
            acknowledged_at: None,
            acknowledged_by: None,
        }
    }

    #[test]
    fn corps_envoye_a_estompe() {
        assert_eq!(
            corps(&Envoi::test(), "quai:admin"),
            json!({"permission": "quai:admin", "title": "Quai : notification de test",
                "body": "Ce canal reçoit bien les alertes de Quai.", "tag": "test"})
        );
        let un = Envoi {
            test: false,
            alertes: vec![vue(7, "firing")],
        };
        let c = corps(&un, "quai:read");
        assert_eq!(c["tag"], "alerte-7");
        assert_eq!(c["title"], "Quai : Disque");
        assert_eq!(c["body"], "[critique] Disque : disque à 95 %");
        let beaucoup = Envoi {
            test: false,
            alertes: (3..200).map(|i| vue(i, "firing")).collect(),
        };
        let c = corps(&beaucoup, "quai:read");
        assert_eq!(c["tag"], "alertes-3-199");
        assert_eq!(c["body"].as_str().unwrap().chars().count(), TEXTE_MAX);
        assert!(c["title"].as_str().unwrap().chars().count() <= TITRE_MAX);
    }
}
