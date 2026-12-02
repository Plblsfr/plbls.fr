pub mod docker;
pub mod memoire;

use std::{collections::BTreeMap, future::Future, pin::Pin, time::Duration};

use futures_util::Stream;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const PREFIXE_LABEL: &str = "fr.plbls.quai.";
pub const LABEL_SERVICE: &str = "fr.plbls.quai.service";
pub const LABEL_EMPREINTE: &str = "fr.plbls.quai.empreinte";
pub const LABEL_GERE: &str = "fr.plbls.quai.gere";
pub const LABEL_COULEUR: &str = "fr.plbls.quai.couleur";
pub const LABEL_DEPLOIEMENT: &str = "fr.plbls.quai.deploiement";
pub const LABEL_PROJET_COMPOSE: &str = "com.docker.compose.project";
pub const LABEL_SERVICE_COMPOSE: &str = "com.docker.compose.service";
pub const LABEL_EPHEMERE: &str = "fr.plbls.quai.ephemere";

pub type Labels = BTreeMap<String, String>;

pub fn est_gere(labels: &Labels) -> bool {
    labels.keys().any(|k| k.starts_with(PREFIXE_LABEL))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Etat {
    #[serde(rename = "created")]
    Cree,
    #[serde(rename = "running")]
    EnCours,
    #[serde(rename = "paused")]
    EnPause,
    #[serde(rename = "restarting")]
    Redemarrage,
    #[serde(rename = "exited")]
    Arrete,
    #[serde(rename = "removing")]
    Suppression,
    #[serde(rename = "dead")]
    Mort,
    #[serde(rename = "unknown")]
    Inconnu,
}

impl Etat {
    pub fn tourne(self) -> bool {
        matches!(self, Etat::EnCours | Etat::Redemarrage)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Sante {
    #[serde(rename = "starting")]
    Demarrage,
    #[serde(rename = "healthy")]
    Saine,
    #[serde(rename = "unhealthy")]
    Malsaine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TypeMontage {
    #[serde(rename = "volume")]
    Volume,
    #[serde(rename = "bind")]
    Hote,
    #[serde(rename = "other")]
    Autre,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Montage {
    #[serde(rename = "type")]
    pub genre: TypeMontage,
    pub source: String,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "read_only")]
    pub lecture_seule: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PortPublie {
    pub ip: String,
    #[serde(rename = "host")]
    pub hote: u16,
    #[serde(rename = "container")]
    pub conteneur: u16,
    #[serde(rename = "protocol")]
    pub protocole: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conteneur {
    pub id: String,
    #[serde(rename = "name")]
    pub nom: String,
    pub image: String,
    #[serde(rename = "state")]
    pub etat: Etat,
    #[serde(rename = "status")]
    pub statut: String,
    #[serde(rename = "health")]
    pub sante: Option<Sante>,
    #[serde(rename = "created")]
    pub cree: i64,
    pub labels: Labels,
    #[serde(rename = "networks")]
    pub reseaux: Vec<String>,
    #[serde(rename = "mounts")]
    pub montages: Vec<Montage>,
    pub ports: Vec<PortPublie>,
}

impl Conteneur {
    pub fn gere(&self) -> bool {
        est_gere(&self.labels)
    }

    pub fn service(&self) -> Option<&str> {
        self.labels.get(LABEL_SERVICE).map(String::as_str)
    }

    pub fn ephemere(&self) -> bool {
        self.labels.contains_key(LABEL_EPHEMERE)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DetailConteneur {
    #[serde(flatten)]
    pub conteneur: Conteneur,
    #[serde(rename = "command")]
    pub commande: Vec<String>,
    #[serde(rename = "started_at")]
    pub demarre_le: Option<String>,
    #[serde(rename = "finished_at")]
    pub arrete_le: Option<String>,
    #[serde(rename = "exit_code")]
    pub code_sortie: Option<i64>,
    #[serde(rename = "restart_count")]
    pub redemarrages: i64,
    #[serde(rename = "oom_killed")]
    pub oom: bool,
    #[serde(rename = "restart_policy")]
    pub politique_redemarrage: String,
    #[serde(rename = "addresses")]
    pub adresses: BTreeMap<String, String>,
    #[serde(skip)]
    pub env: Environnement,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatsConteneur {
    pub cpu_total: u64,
    pub cpu_systeme: u64,
    pub cpus: u32,
    pub memoire: u64,
    pub memoire_cache: u64,
    pub memoire_limite: u64,
    pub reseau_rx: u64,
    pub reseau_tx: u64,
    pub bloc_lecture: u64,
    pub bloc_ecriture: u64,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Environnement(pub Vec<(String, String)>);

impl std::fmt::Debug for Environnement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(k, _)| k))
            .finish()
    }
}

impl Drop for Environnement {
    fn drop(&mut self) {
        for (_, v) in &mut self.0 {
            zeroize::Zeroize::zeroize(v);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Healthcheck {
    pub test: Vec<String>,
    pub intervalle: Duration,
    pub delai: Duration,
    pub essais: u32,
    pub demarrage: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Redemarrage {
    #[serde(rename = "no")]
    Jamais,
    #[serde(rename = "always")]
    Toujours,
    #[serde(rename = "unless-stopped")]
    SaufArret,
    #[serde(rename = "on-failure")]
    EnEchec,
}

impl Redemarrage {
    pub fn docker(self) -> &'static str {
        match self {
            Redemarrage::Jamais => "no",
            Redemarrage::Toujours => "always",
            Redemarrage::SaufArret => "unless-stopped",
            Redemarrage::EnEchec => "on-failure",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        [
            Redemarrage::Jamais,
            Redemarrage::Toujours,
            Redemarrage::SaufArret,
            Redemarrage::EnEchec,
        ]
        .into_iter()
        .find(|r| r.docker() == v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecConteneur {
    pub nom: String,
    pub image: String,
    pub commande: Option<Vec<String>>,
    pub env: Vec<(String, String)>,
    pub labels: Labels,
    pub montages: Vec<Montage>,
    pub reseaux: Vec<String>,
    pub alias: Vec<String>,
    pub ports: Vec<PortPublie>,
    pub healthcheck: Option<Healthcheck>,
    pub redemarrage: Redemarrage,
    pub delai_arret: Duration,
    pub utilisateur: Option<String>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
    pub sans_nouveaux_privileges: bool,
    pub racine_lecture_seule: bool,
    pub tmpfs: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SpecEphemere {
    pub nom: String,
    pub image: String,
    pub commande: Vec<String>,
    pub env: Vec<(String, String)>,
    pub labels: Labels,
    pub montages: Vec<Montage>,
    pub reseau: Option<String>,
    pub delai: Duration,
}

impl std::fmt::Debug for SpecEphemere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpecEphemere")
            .field("nom", &self.nom)
            .field("image", &self.image)
            .field("commande", &self.commande)
            .field("env", &self.env.iter().map(|(k, _)| k).collect::<Vec<_>>())
            .field("montages", &self.montages)
            .field("reseau", &self.reseau)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Flux {
    #[serde(rename = "stdout")]
    Sortie,
    #[serde(rename = "stderr")]
    Erreur,
}

impl Flux {
    pub fn cle(self) -> &'static str {
        match self {
            Flux::Sortie => "stdout",
            Flux::Erreur => "stderr",
        }
    }

    pub fn lire(v: &str) -> Self {
        if v == "stderr" {
            Flux::Erreur
        } else {
            Flux::Sortie
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LigneJournal {
    pub t: i64,
    pub flux: Flux,
    pub texte: String,
}

impl LigneJournal {
    pub fn horodatee(ligne: &str, flux: Flux) -> Option<Self> {
        let (t, texte) = ligne.split_once(' ').unwrap_or((ligne, ""));
        let t = chrono::DateTime::parse_from_rfc3339(t)
            .ok()?
            .timestamp_nanos_opt()?;
        Some(Self {
            t,
            flux,
            texte: texte.trim_end_matches(['\r', '\n']).to_string(),
        })
    }
}

pub type FluxJournal<'a> = Pin<Box<dyn Stream<Item = Resultat<LigneJournal>> + Send + 'a>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sortie {
    pub code: i64,
    pub journal: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Image {
    pub id: String,
    pub tags: Vec<String>,
    #[serde(rename = "size")]
    pub taille: i64,
    #[serde(rename = "created")]
    pub cree: i64,
    #[serde(rename = "containers")]
    pub conteneurs: i64,
    pub digests: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Volume {
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "driver")]
    pub pilote: String,
    #[serde(rename = "mountpoint")]
    pub point_montage: String,
    pub labels: Labels,
    #[serde(rename = "size")]
    pub taille: Option<i64>,
    #[serde(rename = "created")]
    pub cree: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reseau {
    pub id: String,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "driver")]
    pub pilote: String,
    #[serde(rename = "internal")]
    pub interne: bool,
    pub labels: Labels,
}

#[derive(Clone)]
pub struct Identifiants {
    pub serveur: String,
    pub utilisateur: String,
    pub jeton: Zeroizing<String>,
}

impl std::fmt::Debug for Identifiants {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identifiants")
            .field("serveur", &self.serveur)
            .field("utilisateur", &self.utilisateur)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurMoteur {
    Introuvable(String),
    Conflit(String),
    Invalide(String),
    Indisponible(String),
}

impl std::fmt::Display for ErreurMoteur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurMoteur::Introuvable(m) => write!(f, "introuvable : {m}"),
            ErreurMoteur::Conflit(m) => write!(f, "conflit : {m}"),
            ErreurMoteur::Invalide(m) => write!(f, "invalide : {m}"),
            ErreurMoteur::Indisponible(m) => write!(f, "Docker indisponible : {m}"),
        }
    }
}

pub type Resultat<T> = Result<T, ErreurMoteur>;
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = Resultat<T>> + Send + 'a>>;

pub trait Moteur: Send + Sync {
    fn conteneurs(&self) -> Fut<'_, Vec<Conteneur>>;
    fn inspecter<'a>(&'a self, id: &'a str) -> Fut<'a, DetailConteneur>;
    fn creer<'a>(&'a self, spec: &'a SpecConteneur) -> Fut<'a, String>;
    fn demarrer<'a>(&'a self, id: &'a str) -> Fut<'a, ()>;
    fn arreter<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()>;
    fn redemarrer<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()>;
    fn supprimer<'a>(&'a self, id: &'a str, forcer: bool) -> Fut<'a, ()>;
    fn tirer<'a>(
        &'a self,
        image: &'a str,
        tag: &'a str,
        auth: Option<&'a Identifiants>,
    ) -> Fut<'a, ()>;
    fn images(&self) -> Fut<'_, Vec<Image>>;
    fn supprimer_image<'a>(&'a self, reference: &'a str) -> Fut<'a, ()>;
    fn creer_volume<'a>(&'a self, nom: &'a str, labels: &'a Labels) -> Fut<'a, Volume>;
    fn volumes(&self) -> Fut<'_, Vec<Volume>>;
    fn supprimer_volume<'a>(&'a self, nom: &'a str) -> Fut<'a, ()>;
    fn creer_reseau<'a>(
        &'a self,
        nom: &'a str,
        interne: bool,
        labels: &'a Labels,
    ) -> Fut<'a, Reseau>;
    fn reseaux(&self) -> Fut<'_, Vec<Reseau>>;
    fn connecter<'a>(&'a self, reseau: &'a str, conteneur: &'a str) -> Fut<'a, ()>;
    fn epingler<'a>(&'a self, image: &'a str, tag: &'a str) -> Fut<'a, String>;
    fn journaux<'a>(&'a self, id: &'a str, depuis: i64) -> Fut<'a, Vec<String>>;
    fn suivre_journaux<'a>(&'a self, id: &'a str, depuis: i64) -> FluxJournal<'a>;
    fn executer<'a>(&'a self, spec: &'a SpecEphemere) -> Fut<'a, Sortie>;
    fn mettre_en_pause<'a>(&'a self, id: &'a str) -> Fut<'a, ()>;
    fn reprendre<'a>(&'a self, id: &'a str) -> Fut<'a, ()>;
    fn stats<'a>(&'a self, id: &'a str) -> Fut<'a, StatsConteneur>;
}

pub fn decouper_image(reference: &str) -> (&str, &str) {
    match reference.rsplit_once(':') {
        Some((image, tag)) if !tag.contains('/') => (image, tag),
        _ => (reference, "latest"),
    }
}

pub fn digest_de(reference: &str) -> &str {
    reference.rsplit_once('@').map_or(reference, |(_, d)| d)
}

pub fn reference(image: &str, tag: &str) -> String {
    format!("{image}:{tag}")
}

pub fn labels_quai() -> Labels {
    Labels::from([(LABEL_GERE.to_string(), "true".to_string())])
}
