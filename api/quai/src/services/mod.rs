pub mod actions;
pub mod dependances;
pub mod depot;
pub mod dump;
pub mod fichiers;
pub mod http;
pub mod origine;

#[cfg(test)]
mod tests_reprise;

use std::{
    collections::{BTreeMap, HashSet},
    net::IpAddr,
    time::Duration,
};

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
    #[serde(rename = "shared", default, skip_serializing_if = "std::ops::Not::not")]
    pub partage: bool,
}

impl VolumeService {
    pub fn nomme(&self) -> bool {
        !self.source.starts_with('/')
    }

    pub fn ecrit_par_deux_versions(&self) -> bool {
        !self.lecture_seule && !self.partage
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
    #[serde(rename = "host_end", default, skip_serializing_if = "Option::is_none")]
    pub hote_fin: Option<u16>,
    #[serde(
        rename = "container_end",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub conteneur_fin: Option<u16>,
}

pub const PLAGE_MAX: u32 = 1000;

impl PortService {
    pub fn liaisons(&self) -> Vec<(u16, u16)> {
        let fin = self.hote_fin.unwrap_or(self.hote);
        (self.hote..=fin)
            .zip(self.conteneur..=self.conteneur_fin.unwrap_or(self.conteneur))
            .collect()
    }

    fn valider_plage(&self) -> Result<(), String> {
        let longueur = |debut: u16, fin: Option<u16>| match fin {
            None => Ok(1),
            Some(f) if f >= debut => Ok(u32::from(f - debut) + 1),
            Some(f) => Err(format!("ports : fin de plage {f} avant le début {debut}")),
        };
        match (self.hote_fin, self.conteneur_fin) {
            (None, None) => Ok(()),
            (Some(_), None) | (None, Some(_)) => {
                Err("ports : host_end et container_end vont ensemble".into())
            }
            _ => {
                let h = longueur(self.hote, self.hote_fin)?;
                if h != longueur(self.conteneur, self.conteneur_fin)? {
                    return Err(format!(
                        "ports : plages de longueurs différentes ({}-{} et {}-{})",
                        self.hote,
                        self.hote_fin.unwrap_or_default(),
                        self.conteneur,
                        self.conteneur_fin.unwrap_or_default()
                    ));
                }
                if h > PLAGE_MAX {
                    return Err(format!("ports : plage de {PLAGE_MAX} ports au plus"));
                }
                Ok(())
            }
        }
    }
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

fn faux(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierService {
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "content")]
    pub contenu: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<u32>,
}

pub const FICHIER_MAX: usize = 1 << 20;
pub const FICHIERS_MAX: usize = 32;
pub const MODE_FICHIER: u32 = 0o444;

impl FichierService {
    pub fn mode(&self) -> u32 {
        self.mode.unwrap_or(MODE_FICHIER)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    #[default]
    #[serde(rename = "started")]
    Demarre,
    #[serde(rename = "healthy")]
    Sain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependance {
    pub service: String,
    #[serde(default)]
    pub condition: Condition,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origine {
    #[serde(rename = "project")]
    pub projet: String,
    pub service: String,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cap_drop: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cap_add: Vec<String>,
    #[serde(rename = "no_new_privileges", default, skip_serializing_if = "faux")]
    pub sans_nouveaux_privileges: bool,
    #[serde(rename = "read_only", default, skip_serializing_if = "faux")]
    pub racine_lecture_seule: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tmpfs: Vec<String>,
    #[serde(rename = "user", default, skip_serializing_if = "Option::is_none")]
    pub utilisateur: Option<String>,
    #[serde(rename = "files", default, skip_serializing_if = "Vec::is_empty")]
    pub fichiers: Vec<FichierService>,
    #[serde(rename = "depends_on", default, skip_serializing_if = "Vec::is_empty")]
    pub dependances: Vec<Dependance>,
    #[serde(rename = "origin", default, skip_serializing_if = "Option::is_none")]
    pub origine: Option<Origine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Complements {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cap_drop: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cap_add: Vec<String>,
    #[serde(default, skip_serializing_if = "faux")]
    pub no_new_privileges: bool,
    #[serde(default, skip_serializing_if = "faux")]
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tmpfs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FichierService>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<Dependance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origine>,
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

fn capacite_valide(c: &str) -> bool {
    (1..=64).contains(&c.len())
        && c.chars()
            .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '_')
        && c.starts_with(|x: char| x.is_ascii_uppercase())
}

fn utilisateur_valide(u: &str) -> bool {
    let partie = |p: &str| {
        (1..=64).contains(&p.len())
            && p.chars().all(|x| {
                x.is_ascii_lowercase() || x.is_ascii_digit() || matches!(x, '_' | '.' | '-')
            })
            && !p.starts_with('-')
    };
    match u.split_once(':') {
        Some((a, b)) => partie(a) && partie(b),
        None => partie(u),
    }
}

fn option_tmpfs_valide(o: &str) -> bool {
    !o.is_empty()
        && o.len() <= 128
        && o.chars()
            .all(|x| x.is_ascii_alphanumeric() || matches!(x, '=' | ',' | '_' | '.' | '-'))
}

pub fn decouper_tmpfs(t: &str) -> (&str, &str) {
    t.split_once(':').unwrap_or((t, ""))
}

#[derive(Debug, PartialEq, Eq)]
enum Morceau<'a> {
    Texte(&'a str),
    Variable(&'a str),
}

fn morceaux(t: &str) -> Result<Vec<Morceau<'_>>, String> {
    let mut sortie = vec![];
    let mut reste = t;
    while let Some(i) = reste.find('$') {
        let apres = &reste[i + 1..];
        if let Some(suite) = apres.strip_prefix('$') {
            sortie.push(Morceau::Texte(&reste[..=i]));
            reste = suite;
        } else if let Some(corps) = apres.strip_prefix('{') {
            let fin = corps
                .find('}')
                .ok_or("interpolation : « } » manquante après « ${ »")?;
            let nom = &corps[..fin];
            if !cle_variable_valide(nom) {
                return Err(format!(
                    "interpolation : ${{NOM}} attendu, « ${{{nom}}} » refusé (ni défaut ni opérateur ; « $$ » pour un « $ »)"
                ));
            }
            sortie.push(Morceau::Texte(&reste[..i]));
            sortie.push(Morceau::Variable(nom));
            reste = &corps[fin + 1..];
        } else {
            sortie.push(Morceau::Texte(&reste[..=i]));
            reste = apres;
        }
    }
    sortie.push(Morceau::Texte(reste));
    Ok(sortie)
}

pub fn variables_interpolees(t: &str) -> Result<Vec<&str>, String> {
    Ok(morceaux(t)?
        .into_iter()
        .filter_map(|m| match m {
            Morceau::Variable(v) => Some(v),
            Morceau::Texte(_) => None,
        })
        .collect())
}

pub fn interpoler<'a>(t: &str, valeur: impl Fn(&str) -> Option<&'a str>) -> Result<String, String> {
    let mut sortie = String::with_capacity(t.len());
    for m in morceaux(t)? {
        match m {
            Morceau::Texte(x) => sortie.push_str(x),
            Morceau::Variable(v) => sortie.push_str(valeur(v).ok_or_else(|| v.to_string())?),
        }
    }
    Ok(sortie)
}

impl Definition {
    pub fn complements(&self) -> Complements {
        Complements {
            cap_drop: self.cap_drop.clone(),
            cap_add: self.cap_add.clone(),
            no_new_privileges: self.sans_nouveaux_privileges,
            read_only: self.racine_lecture_seule,
            tmpfs: self.tmpfs.clone(),
            user: self.utilisateur.clone(),
            files: self.fichiers.clone(),
            depends_on: self.dependances.clone(),
            origin: self.origine.clone(),
        }
    }

    pub fn regler_complements(&mut self, c: Complements) {
        self.cap_drop = c.cap_drop;
        self.cap_add = c.cap_add;
        self.sans_nouveaux_privileges = c.no_new_privileges;
        self.racine_lecture_seule = c.read_only;
        self.tmpfs = c.tmpfs;
        self.utilisateur = c.user;
        self.fichiers = c.files;
        self.dependances = c.depends_on;
        self.origine = c.origin;
    }

    fn valider_complements(&self, cibles: &mut HashSet<String>) -> Result<(), String> {
        for (champ, liste) in [("cap_drop", &self.cap_drop), ("cap_add", &self.cap_add)] {
            let mut vues = HashSet::new();
            for c in liste {
                if !capacite_valide(c) {
                    return Err(format!("{champ} : capacité invalide ({c})"));
                }
                if !vues.insert(c.trim_start_matches("CAP_")) {
                    return Err(format!("{champ} : capacité en double ({c})"));
                }
            }
        }
        for t in &self.tmpfs {
            let (chemin, options) = decouper_tmpfs(t);
            if !chemin_absolu(chemin) || chemin == "/" || chemin.contains(',') {
                return Err(format!("tmpfs : chemin absolu attendu ({chemin})"));
            }
            if t.contains(':') && !option_tmpfs_valide(options) {
                return Err(format!("tmpfs : options refusées ({options})"));
            }
            if !cibles.insert(chemin.trim_end_matches('/').to_string()) {
                return Err(format!("tmpfs : cible déjà montée ({chemin})"));
            }
        }
        if let Some(u) = &self.utilisateur
            && !utilisateur_valide(u)
        {
            return Err(format!("user : « uid », « uid:gid » ou nom attendu ({u})"));
        }
        if self.fichiers.len() > FICHIERS_MAX {
            return Err(format!("files : {FICHIERS_MAX} fichiers au plus"));
        }
        for f in &self.fichiers {
            if !chemin_absolu(&f.cible) || f.cible == "/" || f.cible.ends_with('/') {
                return Err(format!("files : cible absolue attendue ({})", f.cible));
            }
            if !cibles.insert(f.cible.clone()) {
                return Err(format!("files : cible déjà montée ({})", f.cible));
            }
            if f.contenu.len() > FICHIER_MAX {
                return Err(format!("files : {} dépasse 1 Mio", f.cible));
            }
            if f.mode() > 0o777 {
                return Err(format!(
                    "files : mode de 0 à 511 (0o777) attendu pour {}",
                    f.cible
                ));
            }
        }
        let mut deps = HashSet::new();
        for d in &self.dependances {
            if !nom_valide(&d.service) {
                return Err(format!(
                    "depends_on : nom de service invalide ({})",
                    d.service
                ));
            }
            if !deps.insert(d.service.as_str()) {
                return Err(format!("depends_on : service en double ({})", d.service));
            }
        }
        if let Some(o) = &self.origine
            && !(nom_simple(&o.projet, 128) && nom_simple(&o.service, 128))
        {
            return Err("origin : project et service, noms Compose attendus".into());
        }
        if let Some(c) = &self.commande {
            for a in c {
                morceaux(a).map_err(|e| format!("command : {e}"))?;
            }
        }
        for (k, v) in &self.variables {
            morceaux(v).map_err(|e| format!("env {k} : {e}"))?;
        }
        Ok(())
    }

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
        let mut cibles = HashSet::new();
        for v in &self.volumes {
            if !chemin_absolu(&v.cible) || v.cible == "/" {
                return Err(format!("volumes : cible absolue attendue ({})", v.cible));
            }
            if !cibles.insert(v.cible.trim_end_matches('/').to_string()) {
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
            p.valider_plage()?;
            for (hote, _) in p.liaisons() {
                if !ports.insert((p.ip.as_str(), hote, p.protocole.as_str())) {
                    return Err(format!("ports : port {hote} publié deux fois"));
                }
            }
        }
        if let Some(h) = &self.healthcheck {
            h.sonde()?;
            if h.intervalle_s == 0 || h.delai_s == 0 || !(1..=100).contains(&h.essais) {
                return Err("healthcheck : intervalle, délai et essais positifs".into());
            }
        }
        self.valider_complements(&mut cibles)?;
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
        if self.strategie == Strategie::BleuVert
            && let Some(v) = self.volume_non_partageable()
        {
            return Err(format!(
                "strategy bleu-vert : volume {} monté en écriture, que deux conteneurs monteraient pendant la bascule (une base de données s'y corrompt) : le monter en lecture seule, le marquer shared s'il supporte deux versions à la fois (cache, fichiers temporaires, SQLite), ou passer en recreation",
                v.source
            ));
        }
        Ok(())
    }

    pub fn volume_non_partageable(&self) -> Option<&VolumeService> {
        self.volumes.iter().find(|v| v.ecrit_par_deux_versions())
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
        d.dependances.clear();
        d.origine = None;
        for v in &mut d.volumes {
            v.partage = false;
        }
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
    pub valeurs: Vec<(String, String)>,
}

impl std::fmt::Debug for Ajouts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ajouts")
            .field("env", &self.env.iter().map(|(k, _)| k).collect::<Vec<_>>())
            .field("montages", &self.montages)
            .field(
                "valeurs",
                &self.valeurs.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Drop for Ajouts {
    fn drop(&mut self) {
        for (_, v) in self.env.iter_mut().chain(self.valeurs.iter_mut()) {
            zeroize::Zeroize::zeroize(v);
        }
    }
}

impl Service {
    pub fn spec(&self, nom_conteneur: &str, ajouts: &Ajouts) -> Result<SpecConteneur, String> {
        let d = &self.definition;
        let valeurs: BTreeMap<&str, &str> = ajouts
            .valeurs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let remplacer = |t: &str, ou: &str| {
            interpoler(t, |k| valeurs.get(k).copied()).map_err(|e| {
                if cle_variable_valide(&e) {
                    format!(
                        "{ou} : variable {e} absente du coffre de {} (ni env ni file)",
                        self.nom
                    )
                } else {
                    format!("{ou} : {e}")
                }
            })
        };
        let commande = d
            .commande
            .as_ref()
            .map(|c| c.iter().map(|a| remplacer(a, "command")).collect())
            .transpose()?;
        let mut env = BTreeMap::new();
        for (k, v) in &d.variables {
            env.insert(k.clone(), remplacer(v, &format!("env {k}"))?);
        }
        env.extend(ajouts.env.iter().cloned());
        Ok(SpecConteneur {
            nom: nom_conteneur.into(),
            image: d.reference(),
            commande,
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
            alias: std::iter::once(self.nom.clone())
                .chain(
                    d.origine
                        .as_ref()
                        .map(|o| o.service.clone())
                        .filter(|o| o != &self.nom),
                )
                .collect(),
            ports: d
                .ports
                .iter()
                .flat_map(|p| {
                    p.liaisons()
                        .into_iter()
                        .map(|(hote, conteneur)| PortPublie {
                            ip: p.ip.clone(),
                            hote,
                            conteneur,
                            protocole: p.protocole.clone(),
                        })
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
            utilisateur: d.utilisateur.clone(),
            cap_add: d.cap_add.clone(),
            cap_drop: d.cap_drop.clone(),
            sans_nouveaux_privileges: d.sans_nouveaux_privileges,
            racine_lecture_seule: d.racine_lecture_seule,
            tmpfs: d
                .tmpfs
                .iter()
                .map(|t| {
                    let (c, o) = decouper_tmpfs(t);
                    (c.to_string(), o.to_string())
                })
                .collect(),
        })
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
pub fn exemple_complet() -> Definition {
    serde_json::from_value(serde_json::json!({
        "image": "livekit/livekit-server",
        "tag": "v1.8",
        "command": ["--config", "/etc/livekit.yaml", "--requirepass", "${REDIS_PASSWORD}", "$$HOME"],
        "env": {"LIVEKIT_KEYS": "estompe: ${LIVEKIT_API_SECRET}", "PRIX": "5$"},
        "volumes": [{"source": "donnees", "target": "/data"}],
        "ports": [
            {"host": 7881, "container": 7881, "ip": "0.0.0.0"},
            {"host": 50000, "host_end": 50002, "container": 50000, "container_end": 50002, "protocol": "udp", "ip": "0.0.0.0"}
        ],
        "cap_drop": ["ALL"],
        "cap_add": ["NET_BIND_SERVICE"],
        "no_new_privileges": true,
        "read_only": true,
        "tmpfs": ["/tmp:size=64m,mode=1777", "/run"],
        "user": "1000:1000",
        "files": [{"target": "/etc/livekit.yaml", "content": "port: 7880\n", "mode": 292}],
        "depends_on": [{"service": "redis", "condition": "healthy"}, {"service": "base"}],
        "origin": {"project": "plbls", "service": "livekit"},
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
        assert!(
            s.spec("quai-web", &Ajouts::default())
                .unwrap()
                .healthcheck
                .is_none()
        );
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
    fn bleu_vert_refuse_un_volume_ecrit_par_deux_versions() {
        let mut d = exemple();
        d.ports.clear();
        d.strategie = Strategie::BleuVert;
        let e = d.valider().unwrap_err();
        assert!(
            e.contains("volume web-donnees") && e.contains("shared"),
            "{e}"
        );
        d.volumes[0].lecture_seule = true;
        assert!(d.valider().is_ok());
        d.volumes[0].lecture_seule = false;
        d.volumes[0].partage = true;
        assert!(d.valider().is_ok());
        d.strategie = Strategie::Recreation;
        d.volumes[0].partage = false;
        assert!(d.valider().is_ok());
        let v: VolumeService = serde_json::from_value(
            serde_json::json!({"source": "cache", "target": "/tmp/c", "shared": true}),
        )
        .unwrap();
        assert!(v.partage);
        let defaut: VolumeService =
            serde_json::from_value(serde_json::json!({"source": "cache", "target": "/tmp/c"}))
                .unwrap();
        assert!(
            serde_json::to_value(&defaut)
                .unwrap()
                .get("shared")
                .is_none()
        );
    }

    #[test]
    fn empreinte_ignore_la_strategie() {
        let a = exemple();
        let mut b = a.clone();
        b.strategie = Strategie::BleuVert;
        assert_eq!(a.empreinte(), b.empreinte());
        let mut c = a.clone();
        c.volumes[0].partage = true;
        assert_eq!(a.empreinte(), c.empreinte());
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
        let spec = s
            .spec(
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
                    valeurs: vec![("SECRET".into(), "x".into())],
                },
            )
            .unwrap();
        assert!(
            !format!(
                "{:?}",
                Ajouts {
                    env: vec![("SECRET".into(), "x".into())],
                    montages: vec![],
                    empreinte: None,
                    valeurs: vec![("SECRET".into(), "x".into())],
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
        assert_eq!(spec.utilisateur, None);
        assert!(spec.cap_add.is_empty() && spec.cap_drop.is_empty() && spec.tmpfs.is_empty());
        assert!(!spec.sans_nouveaux_privileges && !spec.racine_lecture_seule);
    }

    #[test]
    fn champs_etendus_lus_et_valides() {
        let d = exemple_complet();
        assert!(d.valider().is_ok(), "{:?}", d.valider());
        assert!(d.sans_nouveaux_privileges && d.racine_lecture_seule);
        assert_eq!(d.dependances[0].condition, Condition::Sain);
        assert_eq!(d.dependances[1].condition, Condition::Demarre);
        assert_eq!(d.fichiers[0].mode(), 0o444);
        assert_eq!(
            d.ports[1].liaisons(),
            [(50000, 50000), (50001, 50001), (50002, 50002)]
        );
        assert_eq!(d.origine.as_ref().unwrap().projet, "plbls");
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(v["depends_on"][1]["condition"], "started");
        assert_eq!(v["origin"]["service"], "livekit");
        assert_eq!(v["ports"][1]["host_end"], 50002);
        assert!(v["ports"][0].get("host_end").is_none());
        assert_eq!(serde_json::from_value::<Definition>(v).unwrap(), d);
        let mut sans = d.clone();
        sans.regler_complements(Complements::default());
        assert!(sans.cap_drop.is_empty() && sans.origine.is_none());
        sans.regler_complements(d.complements());
        assert_eq!(sans, d);
        let ex = serde_json::to_value(exemple()).unwrap();
        for absent in [
            "cap_drop",
            "cap_add",
            "no_new_privileges",
            "read_only",
            "tmpfs",
            "user",
            "files",
            "depends_on",
            "origin",
        ] {
            assert!(ex.get(absent).is_none(), "{absent}");
        }
        assert!(serde_json::from_value::<Definition>(serde_json::json!({"image": "a", "tag": "b", "files": [{"target": "/a", "content": "", "owner": 0}]})).is_err());
        assert!(serde_json::from_value::<Definition>(serde_json::json!({"image": "a", "tag": "b", "depends_on": [{"service": "a", "condition": "completed"}]})).is_err());
    }

    #[test]
    fn validation_des_champs_etendus() {
        let refuse = |f: &dyn Fn(&mut Definition)| {
            let mut d = exemple_complet();
            f(&mut d);
            d.valider().unwrap_err()
        };
        assert!(refuse(&|d| d.cap_drop.push("all".into())).contains("cap_drop"));
        assert!(refuse(&|d| d.cap_add.push("CAP_NET_BIND_SERVICE".into())).contains("double"));
        assert!(refuse(&|d| d.cap_add.push("SYS ADMIN".into())).contains("cap_add"));
        assert!(refuse(&|d| d.tmpfs.push("tmp".into())).contains("tmpfs"));
        assert!(refuse(&|d| d.tmpfs.push("/".into())).contains("tmpfs"));
        assert!(refuse(&|d| d.tmpfs.push("/var:size=1m;rm".into())).contains("options"));
        assert!(refuse(&|d| d.tmpfs.push("/tmp/".into())).contains("déjà montée"));
        assert!(refuse(&|d| d.tmpfs.push("/data".into())).contains("déjà montée"));
        for u in ["", "a:b:c", "Root", ":1", "-x", "a b"] {
            assert!(
                refuse(&|d| d.utilisateur = Some(u.into())).contains("user"),
                "{u}"
            );
        }
        assert!(refuse(&|d| d.fichiers[0].cible = "etc/a".into()).contains("files"));
        assert!(refuse(&|d| d.fichiers[0].cible = "/etc/../a".into()).contains("files"));
        assert!(refuse(&|d| d.fichiers[0].cible = "/data".into()).contains("déjà montée"));
        assert!(refuse(&|d| d.fichiers.push(d.fichiers[0].clone())).contains("déjà montée"));
        assert!(refuse(&|d| d.fichiers[0].contenu = "x".repeat(FICHIER_MAX + 1)).contains("1 Mio"));
        assert!(refuse(&|d| d.fichiers[0].mode = Some(0o4755)).contains("mode"));
        assert!(refuse(&|d| d.dependances[0].service = "Redis".into()).contains("depends_on"));
        assert!(refuse(&|d| d.dependances.push(d.dependances[0].clone())).contains("double"));
        assert!(
            refuse(&|d| d.origine = Some(Origine {
                projet: "".into(),
                service: "x".into()
            }))
            .contains("origin")
        );
        assert!(refuse(&|d| d.commande = Some(vec!["${A:-b}".into()])).contains("command"));
        assert!(refuse(&|d| d.commande = Some(vec!["${A".into()])).contains("command"));
        assert!(
            refuse(&|d| {
                d.variables.insert("X".into(), "${}".into());
            })
            .contains("env X")
        );
        assert!(refuse(&|d| d.ports[1].conteneur_fin = None).contains("ensemble"));
        assert!(refuse(&|d| d.ports[1].conteneur_fin = Some(50003)).contains("longueurs"));
        assert!(refuse(&|d| d.ports[1].hote_fin = Some(49999)).contains("avant"));
        assert!(
            refuse(&|d| {
                d.ports[1].hote_fin = Some(51000);
                d.ports[1].conteneur_fin = Some(51000);
            })
            .contains("1000")
        );
        assert!(
            refuse(&|d| {
                let mut p = d.ports[1].clone();
                p.hote = 50002;
                p.hote_fin = Some(50002);
                p.conteneur = 1;
                p.conteneur_fin = Some(1);
                d.ports.push(p);
            })
            .contains("50002 publié deux fois")
        );
        let mut d = exemple_complet();
        d.ports[1].hote_fin = Some(50999);
        d.ports[1].conteneur_fin = Some(50999);
        assert!(d.valider().is_ok());
        d.utilisateur = Some("root".into());
        assert!(d.valider().is_ok());
        d.utilisateur = Some("0".into());
        assert!(d.valider().is_ok());
    }

    #[test]
    fn interpolation() {
        let v = |k: &str| match k {
            "A" => Some("1"),
            "B" => Some("$x"),
            _ => None,
        };
        assert_eq!(
            interpoler("a ${A} $${A} $$ $ ${B}$", v).unwrap(),
            "a 1 ${A} $ $ $x$"
        );
        assert_eq!(interpoler("${C}", v).unwrap_err(), "C");
        assert_eq!(variables_interpolees("${A}-${B} $$").unwrap(), ["A", "B"]);
        assert!(variables_interpolees("${A").is_err());
    }

    fn service_exemple_complet() -> Service {
        Service {
            nom: "livekit".into(),
            definition: exemple_complet(),
            etat_voulu: EtatVoulu::Arrete,
            cree_le: String::new(),
            modifie_le: String::new(),
        }
    }

    #[test]
    fn spec_etendue() {
        let s = service_exemple_complet();
        let mut ajouts = Ajouts::default();
        ajouts.env = vec![("REDIS_PASSWORD".into(), "r3dis".into())];
        ajouts.valeurs = vec![
            ("REDIS_PASSWORD".into(), "r3dis".into()),
            ("LIVEKIT_API_SECRET".into(), "s3cret".into()),
        ];
        let spec = s.spec("quai-livekit", &ajouts).unwrap();
        assert_eq!(
            spec.commande.unwrap(),
            [
                "--config",
                "/etc/livekit.yaml",
                "--requirepass",
                "r3dis",
                "$HOME"
            ]
        );
        let env: BTreeMap<_, _> = spec.env.into_iter().collect();
        assert_eq!(env["LIVEKIT_KEYS"], "estompe: s3cret");
        assert_eq!(env["PRIX"], "5$");
        assert_eq!(env["REDIS_PASSWORD"], "r3dis");
        assert_eq!(spec.utilisateur.as_deref(), Some("1000:1000"));
        assert_eq!(spec.cap_drop, ["ALL"]);
        assert_eq!(spec.cap_add, ["NET_BIND_SERVICE"]);
        assert!(spec.sans_nouveaux_privileges && spec.racine_lecture_seule);
        assert_eq!(spec.tmpfs["/tmp"], "size=64m,mode=1777");
        assert_eq!(spec.tmpfs["/run"], "");
        assert_eq!(spec.ports.len(), 4);
        assert_eq!(
            spec.ports
                .iter()
                .map(|p| (p.hote, p.conteneur, p.protocole.as_str()))
                .collect::<Vec<_>>(),
            [
                (7881, 7881, "tcp"),
                (50000, 50000, "udp"),
                (50001, 50001, "udp"),
                (50002, 50002, "udp")
            ]
        );
        ajouts.valeurs.pop();
        let partiel = ajouts;
        let e = s.spec("quai-livekit", &partiel).unwrap_err();
        assert!(
            e.contains("LIVEKIT_API_SECRET") && e.contains("env LIVEKIT_KEYS"),
            "{e}"
        );
        assert!(!e.contains("r3dis"));
        let e = s.spec("quai-livekit", &Ajouts::default()).unwrap_err();
        assert!(e.contains("command") && e.contains("REDIS_PASSWORD"), "{e}");
    }

    #[test]
    fn empreinte_des_definitions_existantes_inchangee() {
        assert_eq!(exemple().empreinte(), "127a74bb626f6c89");
        let mut d = exemple();
        d.ports.push(serde_json::from_value(serde_json::json!({"host": 9000, "container": 9000, "protocol": "udp", "ip": "0.0.0.0"})).unwrap());
        d.commande = Some(vec!["a".into()]);
        assert_eq!(d.empreinte(), "9bc63b56d0ae23e9");
    }

    #[test]
    fn empreinte_des_champs_etendus() {
        let base = exemple_complet();
        let meme = |f: &dyn Fn(&mut Definition)| {
            let mut d = base.clone();
            f(&mut d);
            d.empreinte() == base.empreinte()
        };
        assert!(meme(&|d| d.dependances.clear()));
        assert!(meme(&|d| d.dependances[0].condition = Condition::Demarre));
        assert!(meme(&|d| d.origine = None));
        assert!(!meme(&|d| d.cap_drop.clear()));
        assert!(!meme(&|d| d.cap_add.clear()));
        assert!(!meme(&|d| d.sans_nouveaux_privileges = false));
        assert!(!meme(&|d| d.racine_lecture_seule = false));
        assert!(!meme(&|d| d.tmpfs.pop().map(drop).unwrap_or_default()));
        assert!(!meme(&|d| d.utilisateur = None));
        assert!(!meme(&|d| d.fichiers[0].contenu = "port: 7881\n".into()));
        assert!(!meme(&|d| d.fichiers[0].mode = None));
        assert!(!meme(&|d| d.ports[1].hote_fin = Some(50001)));
        assert!(!meme(&|d| d.commande = Some(vec!["${AUTRE}".into()])));
    }
}
