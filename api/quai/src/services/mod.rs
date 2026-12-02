pub mod actions;
pub mod depot;
pub mod http;

use std::{collections::BTreeMap, net::IpAddr, time::Duration};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::moteur::{
    self, Healthcheck, Labels, Montage, PortPublie, Redemarrage, SpecConteneur, TypeMontage,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strategie {
    #[serde(rename = "bleu-vert")]
    BleuVert,
    #[default]
    #[serde(rename = "recreation")]
    Recreation,
}

impl Strategie {
    pub fn texte(self) -> &'static str {
        match self {
            Strategie::BleuVert => "bleu-vert",
            Strategie::Recreation => "recreation",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        [Strategie::BleuVert, Strategie::Recreation]
            .into_iter()
            .find(|s| s.texte() == v)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum EtatVoulu {
    #[serde(rename = "running")]
    Demarre,
    #[serde(rename = "stopped")]
    Arrete,
}

impl EtatVoulu {
    pub fn texte(self) -> &'static str {
        match self {
            EtatVoulu::Demarre => "demarre",
            EtatVoulu::Arrete => "arrete",
        }
    }

    pub fn lire(v: &str) -> Self {
        if v == "demarre" {
            EtatVoulu::Demarre
        } else {
            EtatVoulu::Arrete
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VolumeService {
    pub source: String,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "read_only", default)]
    pub lecture_seule: bool,
}

impl VolumeService {
    pub fn nomme(&self) -> bool {
        !self.source.starts_with('/')
    }
}

fn tcp() -> String {
    "tcp".into()
}

fn boucle() -> String {
    "127.0.0.1".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortService {
    #[serde(rename = "host")]
    pub hote: u16,
    #[serde(rename = "container")]
    pub conteneur: u16,
    #[serde(rename = "protocol", default = "tcp")]
    pub protocole: String,
    #[serde(default = "boucle")]
    pub ip: String,
}

fn dix() -> u32 {
    10
}

fn cinq() -> u32 {
    5
}

fn trois() -> u32 {
    3
}

fn trente() -> u32 {
    30
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthcheckService {
    pub test: Vec<String>,
    #[serde(rename = "interval_s", default = "dix")]
    pub intervalle_s: u32,
    #[serde(rename = "timeout_s", default = "cinq")]
    pub delai_s: u32,
    #[serde(rename = "retries", default = "trois")]
    pub essais: u32,
    #[serde(rename = "start_period_s", default)]
    pub demarrage_s: u32,
}

fn sauf_arret() -> Redemarrage {
    Redemarrage::SaufArret
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub image: String,
    pub tag: String,
    #[serde(rename = "command", default)]
    pub commande: Option<Vec<String>>,
    #[serde(rename = "env", default)]
    pub variables: BTreeMap<String, String>,
    #[serde(default)]
    pub volumes: Vec<VolumeService>,
    #[serde(rename = "networks", default)]
    pub reseaux: Vec<String>,
    #[serde(default)]
    pub ports: Vec<PortService>,
    #[serde(default)]
    pub healthcheck: Option<HealthcheckService>,
    #[serde(rename = "strategy", default)]
    pub strategie: Strategie,
    #[serde(rename = "restart", default = "sauf_arret")]
    pub redemarrage: Redemarrage,
    #[serde(rename = "stop_timeout_s", default = "dix")]
    pub delai_arret_s: u32,
    #[serde(rename = "drain_timeout_s", default = "trente")]
    pub delai_drainage_s: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Service {
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(flatten)]
    pub definition: Definition,
    #[serde(rename = "desired_state")]
    pub etat_voulu: EtatVoulu,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

pub const DELAI_ARRET_MAX: u32 = 600;
pub const DELAI_DRAINAGE_MAX: u32 = 3600;

fn nom_simple(v: &str, max: usize) -> bool {
    let mut c = v.chars();
    c.next().is_some_and(|p| p.is_ascii_alphanumeric())
        && v.len() <= max
        && v.chars()
            .all(|x| x.is_ascii_alphanumeric() || matches!(x, '_' | '.' | '-'))
}

pub fn nom_valide(nom: &str) -> bool {
    (1..=48).contains(&nom.len())
        && nom
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !nom.starts_with('-')
        && !nom.ends_with('-')
        && nom != crate::coffre::modele::COMMUN
}

fn chemin_absolu(c: &str) -> bool {
    c.starts_with('/') && !c.split('/').any(|s| s == "..") && !c.contains('\0')
}

const SOCKETS_DOCKER: [&str; 2] = ["/var/run/docker.sock", "/run/docker.sock"];

fn image_valide(image: &str) -> bool {
    let dernier = image.rsplit('/').next().unwrap_or_default();
    !image.is_empty()
        && image.len() <= 255
        && !dernier.contains(':')
        && image.split('/').all(|s| !s.is_empty())
        && image.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-' | '/' | ':')
        })
}

pub fn tag_valide(tag: &str) -> bool {
    let mut c = tag.chars();
    c.next()
        .is_some_and(|p| p.is_ascii_alphanumeric() || p == '_')
        && tag.len() <= 128
        && tag
            .chars()
            .all(|x| x.is_ascii_alphanumeric() || matches!(x, '_' | '.' | '-'))
}

pub fn cle_variable_valide(k: &str) -> bool {
    k.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Definition {
    pub fn valider(&self) -> Result<(), String> {
        if !image_valide(&self.image) {
            return Err(format!("image invalide : {}", self.image));
        }
        if !tag_valide(&self.tag) {
            return Err(format!("tag invalide : {}", self.tag));
        }
        if let Some(c) = &self.commande
            && (c.is_empty() || c.iter().any(|a| a.contains('\0')))
        {
            return Err("command : liste non vide attendue".into());
        }
        for (k, v) in &self.variables {
            if !cle_variable_valide(k) {
                return Err(format!("env : nom de variable invalide : {k}"));
            }
            if v.contains('\0') {
                return Err(format!("env : valeur invalide pour {k}"));
            }
        }
        let mut cibles = std::collections::HashSet::new();
        for v in &self.volumes {
            if !chemin_absolu(&v.cible) || v.cible == "/" {
                return Err(format!("volumes : cible absolue attendue ({})", v.cible));
            }
            if !cibles.insert(v.cible.as_str()) {
                return Err(format!("volumes : cible en double ({})", v.cible));
            }
            let source_ok = if v.nomme() {
                nom_simple(&v.source, 128) && v.source.len() >= 2
            } else {
                chemin_absolu(&v.source)
                    && v.source != "/"
                    && !SOCKETS_DOCKER.contains(&v.source.trim_end_matches('/'))
            };
            if !source_ok {
                return Err(format!("volumes : source refusée ({})", v.source));
            }
        }
        let mut reseaux = std::collections::HashSet::new();
        for r in &self.reseaux {
            if !nom_simple(r, 64) || matches!(r.as_str(), "host" | "none") {
                return Err(format!("networks : réseau refusé ({r})"));
            }
            if !reseaux.insert(r.as_str()) {
                return Err(format!("networks : réseau en double ({r})"));
            }
        }
        let mut ports = std::collections::HashSet::new();
        for p in &self.ports {
            if p.hote == 0 || p.conteneur == 0 {
                return Err("ports : numéro de port de 1 à 65535 attendu".into());
            }
            if !matches!(p.protocole.as_str(), "tcp" | "udp") {
                return Err(format!("ports : protocole tcp ou udp ({})", p.protocole));
            }
            if p.ip.parse::<IpAddr>().is_err() {
                return Err(format!("ports : adresse IP invalide ({})", p.ip));
            }
            if !ports.insert((p.ip.as_str(), p.hote, p.protocole.as_str())) {
                return Err(format!("ports : port {} publié deux fois", p.hote));
            }
        }
        if let Some(h) = &self.healthcheck {
            h.sonde()?;
            if h.intervalle_s == 0 || h.delai_s == 0 || !(1..=100).contains(&h.essais) {
                return Err("healthcheck : intervalle, délai et essais positifs".into());
            }
        }
        if self.delai_arret_s > DELAI_ARRET_MAX {
            return Err(format!("stop_timeout_s : {DELAI_ARRET_MAX} au plus"));
        }
        if self.delai_drainage_s > DELAI_DRAINAGE_MAX {
            return Err(format!("drain_timeout_s : {DELAI_DRAINAGE_MAX} au plus"));
        }
        if self.strategie == Strategie::BleuVert && !self.ports.is_empty() {
            return Err(
                "strategy bleu-vert : pas de port publié sur l'hôte (deux conteneurs tournent pendant la bascule), passer par le proxy"
                    .into(),
            );
        }
        Ok(())
    }

    pub fn reference(&self) -> String {
        moteur::reference(&self.image, &self.tag)
    }

    pub fn empreinte(&self) -> String {
        self.empreinte_avec(None)
    }

    pub fn empreinte_avec(&self, coffre: Option<&str>) -> String {
        let mut d = self.clone();
        d.strategie = Strategie::Recreation;
        d.delai_drainage_s = trente();
        let mut texte = serde_json::to_string(&d).unwrap_or_default();
        if let Some(c) = coffre {
            texte.push('\n');
            texte.push_str(c);
        }
        let h = Sha256::digest(texte.as_bytes());
        h.iter().take(8).map(|o| format!("{o:02x}")).collect()
    }

    pub fn delai_drainage(&self) -> Duration {
        Duration::from_secs(self.delai_drainage_s.into())
    }

    pub fn delai_arret(&self) -> Duration {
        Duration::from_secs(self.delai_arret_s.into())
    }
}

pub fn nom_conteneur(service: &str) -> String {
    format!("quai-{service}")
}

pub fn labels_service(nom: &str, d: &Definition, coffre: Option<&str>) -> Labels {
    let mut l = moteur::labels_quai();
    l.insert(moteur::LABEL_SERVICE.into(), nom.into());
    l.insert(moteur::LABEL_EMPREINTE.into(), d.empreinte_avec(coffre));
    l
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sonde {
    Commande,
    Http { port: u16, chemin: String },
    Tcp { port: u16 },
}

impl HealthcheckService {
    pub fn sonde(&self) -> Result<Sonde, String> {
        let port = |p: Option<&String>| {
            p.and_then(|p| p.parse::<u16>().ok())
                .filter(|p| *p > 0)
                .ok_or_else(|| "healthcheck : port de 1 à 65535 attendu".to_string())
        };
        let t: Vec<&String> = self.test.iter().collect();
        match t.as_slice() {
            [c, _, ..] if matches!(c.as_str(), "CMD" | "CMD-SHELL") => Ok(Sonde::Commande),
            [h, p, rest @ ..] if h.as_str() == "HTTP" && rest.len() <= 1 => {
                let chemin = rest.first().map_or("/", |c| c.as_str());
                if !chemin.starts_with('/') || chemin.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err("healthcheck : chemin HTTP absolu attendu".into());
                }
                Ok(Sonde::Http {
                    port: port(Some(p))?,
                    chemin: chemin.into(),
                })
            }
            [h, p] if h.as_str() == "TCP" => Ok(Sonde::Tcp {
                port: port(Some(p))?,
            }),
            _ => Err(
                "healthcheck : test [\"CMD\", …], [\"CMD-SHELL\", …], [\"HTTP\", port, chemin] ou [\"TCP\", port]"
                    .into(),
            ),
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Ajouts {
    pub env: Vec<(String, String)>,
    pub montages: Vec<Montage>,
    pub empreinte: Option<String>,
}

impl std::fmt::Debug for Ajouts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ajouts")
            .field("env", &self.env.iter().map(|(k, _)| k).collect::<Vec<_>>())
            .field("montages", &self.montages)
            .finish()
    }
}

impl Drop for Ajouts {
    fn drop(&mut self) {
        for (_, v) in &mut self.env {
            zeroize::Zeroize::zeroize(v);
        }
    }
}

impl Service {
    pub fn spec(&self, nom_conteneur: &str, ajouts: &Ajouts) -> SpecConteneur {
        let d = &self.definition;
        let mut env: BTreeMap<String, String> = d.variables.clone();
        env.extend(ajouts.env.iter().cloned());
        SpecConteneur {
            nom: nom_conteneur.into(),
            image: d.reference(),
            commande: d.commande.clone(),
            env: env.into_iter().collect(),
            labels: labels_service(&self.nom, d, ajouts.empreinte.as_deref()),
            montages: d
                .volumes
                .iter()
                .map(|v| Montage {
                    genre: if v.nomme() {
                        TypeMontage::Volume
                    } else {
                        TypeMontage::Hote
                    },
                    source: v.source.clone(),
                    cible: v.cible.clone(),
                    lecture_seule: v.lecture_seule,
                })
                .chain(ajouts.montages.iter().cloned())
                .collect(),
            reseaux: d.reseaux.clone(),
            ports: d
                .ports
                .iter()
                .map(|p| PortPublie {
                    ip: p.ip.clone(),
                    hote: p.hote,
                    conteneur: p.conteneur,
                    protocole: p.protocole.clone(),
                })
                .collect(),
            healthcheck: d
                .healthcheck
                .as_ref()
                .filter(|h| h.sonde() == Ok(Sonde::Commande))
                .map(|h| Healthcheck {
                    test: h.test.clone(),
                    intervalle: Duration::from_secs(h.intervalle_s.into()),
                    delai: Duration::from_secs(h.delai_s.into()),
                    essais: h.essais,
                    demarrage: Duration::from_secs(h.demarrage_s.into()),
                }),
            redemarrage: d.redemarrage,
            delai_arret: d.delai_arret(),
        }
    }
}

#[cfg(test)]
pub fn exemple() -> Definition {
    serde_json::from_value(serde_json::json!({
        "image": "ghcr.io/plblsfr/web",
        "tag": "1.2.0",
        "env": {"RUST_LOG": "info"},
        "volumes": [{"source": "web-donnees", "target": "/data"}],
        "networks": ["plbls"],
        "ports": [{"host": 8080, "container": 80}],
        "healthcheck": {"test": ["CMD", "true"]},
    }))
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_par_defaut() {
        let d = exemple();
        assert_eq!(d.strategie, Strategie::Recreation);
        assert_eq!(d.redemarrage, Redemarrage::SaufArret);
        assert_eq!(d.delai_arret_s, 10);
        assert_eq!(d.ports[0].ip, "127.0.0.1");
        assert_eq!(d.ports[0].protocole, "tcp");
        let h = d.healthcheck.as_ref().unwrap();
        assert_eq!((h.intervalle_s, h.delai_s, h.essais), (10, 5, 3));
        assert!(d.valider().is_ok());
    }

    #[test]
    fn champ_inconnu_refuse() {
        let r: Result<Definition, _> = serde_json::from_value(
            serde_json::json!({"image": "a", "tag": "b", "privileged": true}),
        );
        assert!(r.is_err());
    }

    #[test]
    fn validation() {
        let refuse = |f: &dyn Fn(&mut Definition)| {
            let mut d = exemple();
            f(&mut d);
            d.valider().unwrap_err()
        };
        assert!(refuse(&|d| d.image = "Nginx".into()).contains("image"));
        assert!(refuse(&|d| d.image = "nginx:1".into()).contains("image"));
        assert!(refuse(&|d| d.tag = "-x".into()).contains("tag"));
        assert!(refuse(&|d| d.commande = Some(vec![])).contains("command"));
        assert!(
            refuse(&|d| {
                d.variables.insert("A-B".into(), "x".into());
            })
            .contains("A-B")
        );
        assert!(refuse(&|d| d.volumes[0].cible = "data".into()).contains("cible"));
        assert!(
            refuse(&|d| d.volumes[0].source = "/var/run/docker.sock".into()).contains("source")
        );
        assert!(refuse(&|d| d.volumes[0].source = "/srv/../etc".into()).contains("source"));
        assert!(refuse(&|d| d.reseaux.push("host".into())).contains("host"));
        assert!(refuse(&|d| d.reseaux.push("plbls".into())).contains("double"));
        assert!(refuse(&|d| d.ports[0].protocole = "sctp".into()).contains("protocole"));
        assert!(refuse(&|d| d.ports[0].ip = "x".into()).contains("IP"));
        assert!(refuse(&|d| d.ports.push(d.ports[0].clone())).contains("deux fois"));
        assert!(
            refuse(&|d| d.healthcheck.as_mut().unwrap().test = vec!["true".into()])
                .contains("healthcheck")
        );
        assert!(refuse(&|d| d.delai_arret_s = 601).contains("stop_timeout_s"));
        assert!(refuse(&|d| d.delai_drainage_s = 3601).contains("drain_timeout_s"));
        assert!(refuse(&|d| d.strategie = Strategie::BleuVert).contains("bleu-vert"));
        assert!(
            refuse(&|d| d.healthcheck.as_mut().unwrap().test = vec!["HTTP".into(), "0".into()])
                .contains("port")
        );
        assert!(
            refuse(&|d| d.healthcheck.as_mut().unwrap().test =
                vec!["HTTP".into(), "80".into(), "sante".into()])
            .contains("chemin")
        );
        let mut d = exemple();
        let h = d.healthcheck.as_mut().unwrap();
        h.test = vec!["HTTP".into(), "8080".into(), "/sante".into()];
        assert_eq!(
            h.sonde(),
            Ok(Sonde::Http {
                port: 8080,
                chemin: "/sante".into()
            })
        );
        h.test = vec!["TCP".into(), "5432".into()];
        assert_eq!(h.sonde(), Ok(Sonde::Tcp { port: 5432 }));
        assert!(d.valider().is_ok());
        let s = Service {
            nom: "web".into(),
            definition: d.clone(),
            etat_voulu: EtatVoulu::Arrete,
            cree_le: String::new(),
            modifie_le: String::new(),
        };
        assert!(s.spec("quai-web", &Ajouts::default()).healthcheck.is_none());
        d.image = "registre.plbls.fr:5000/equipe/web".into();
        d.volumes[0].source = "/srv/medias".into();
        assert!(d.valider().is_ok());
    }

    #[test]
    fn noms() {
        assert!(nom_valide("estompe-api"));
        for faux in ["", "-a", "a-", "A", "a_b", "commun", &"a".repeat(49)] {
            assert!(!nom_valide(faux), "{faux}");
        }
    }

    #[test]
    fn empreinte_ignore_la_strategie() {
        let a = exemple();
        let mut b = a.clone();
        b.strategie = Strategie::BleuVert;
        assert_eq!(a.empreinte(), b.empreinte());
        b.delai_drainage_s = 120;
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), a.empreinte_avec(Some("abc")));
        assert_ne!(a.empreinte_avec(Some("abc")), a.empreinte_avec(Some("abd")));
        b.tag = "1.3.0".into();
        assert_ne!(a.empreinte(), b.empreinte());
        assert_eq!(a.empreinte().len(), 16);
    }

    #[test]
    fn spec_du_conteneur() {
        let s = Service {
            nom: "web".into(),
            definition: exemple(),
            etat_voulu: EtatVoulu::Arrete,
            cree_le: String::new(),
            modifie_le: String::new(),
        };
        let spec = s.spec(
            "quai-web",
            &Ajouts {
                env: vec![("SECRET".into(), "x".into())],
                montages: vec![Montage {
                    genre: TypeMontage::Hote,
                    source: "/run/quai/secrets/web/CLE".into(),
                    cible: "/run/secrets/CLE".into(),
                    lecture_seule: true,
                }],
                empreinte: None,
            },
        );
        assert!(
            !format!(
                "{:?}",
                Ajouts {
                    env: vec![("SECRET".into(), "x".into())],
                    montages: vec![],
                    empreinte: None,
                }
            )
            .contains("\"x\"")
        );
        assert_eq!(spec.image, "ghcr.io/plblsfr/web:1.2.0");
        assert_eq!(spec.labels[moteur::LABEL_SERVICE], "web");
        assert_eq!(spec.labels[moteur::LABEL_GERE], "true");
        assert_eq!(
            spec.labels[moteur::LABEL_EMPREINTE],
            s.definition.empreinte()
        );
        assert_eq!(
            spec.env,
            vec![
                ("RUST_LOG".to_string(), "info".to_string()),
                ("SECRET".to_string(), "x".to_string())
            ]
        );
        assert_eq!(spec.montages[0].genre, TypeMontage::Volume);
        assert_eq!(spec.montages[1].cible, "/run/secrets/CLE");
        assert_eq!(spec.delai_arret, Duration::from_secs(10));
    }
}
