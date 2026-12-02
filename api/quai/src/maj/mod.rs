pub mod depot;
pub mod http;
pub mod installation;
pub mod paquet;
pub mod publications;
pub mod version;

#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use serde::Serialize;

use crate::{etat::AppState, garde::Personne, http::Erreur};
use installation::{Demarrage, Essai};
use publications::Publication;
use version::Version;

pub const CODE_SORTIE: i32 = 75;
pub const PERIODE_VERIFICATION: Duration = Duration::from_secs(6 * 3600);
pub const DELAI_PROXY: Duration = Duration::from_secs(60);
const DELAI_TELECHARGEMENT: Duration = Duration::from_secs(300);
const DELAI_CONTROLE: Duration = Duration::from_secs(15);
const TAILLE_ARCHIVE_MAX: u64 = 256 * 1024 * 1024;
const COPIES_GARDEES: usize = 3;

pub fn cible() -> Option<&'static str> {
    if cfg!(target_arch = "x86_64") {
        Some("x86_64-unknown-linux-musl")
    } else if cfg!(target_arch = "aarch64") {
        Some("aarch64-unknown-linux-musl")
    } else {
        None
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Disponibles {
    pub checked_at: String,
    pub error: Option<String>,
    #[serde(skip)]
    pub publications: Vec<Publication>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progression {
    pub id: i64,
    #[serde(rename = "to")]
    pub vers: String,
    #[serde(rename = "step")]
    pub etape: &'static str,
    #[serde(rename = "started_at")]
    pub debut: String,
}

pub type Sortie = Arc<dyn Fn() + Send + Sync>;

pub fn sortie_processus() -> Sortie {
    Arc::new(|| {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            tracing::info!("arrêt pour la mise à jour, systemd relance Quai");
            std::process::exit(CODE_SORTIE);
        });
    })
}

pub struct Etat {
    disponibles: Mutex<Option<Disponibles>>,
    progression: Mutex<Option<Progression>>,
    verrou: Arc<tokio::sync::Mutex<()>>,
    sortie: Sortie,
    cible: Option<&'static str>,
    delai_proxy: Duration,
}

impl Default for Etat {
    fn default() -> Self {
        Self {
            disponibles: Mutex::default(),
            progression: Mutex::default(),
            verrou: Arc::default(),
            sortie: sortie_processus(),
            cible: cible(),
            delai_proxy: DELAI_PROXY,
        }
    }
}

impl Etat {
    pub fn avec_sortie(&mut self, s: Sortie) {
        self.sortie = s;
    }

    pub fn avec_cible(&mut self, c: Option<&'static str>) {
        self.cible = c;
    }

    pub fn avec_delai_proxy(&mut self, d: Duration) {
        self.delai_proxy = d;
    }

    pub fn disponibles(&self) -> Option<Disponibles> {
        self.disponibles.lock().unwrap().clone()
    }

    pub fn progression(&self) -> Option<Progression> {
        self.progression.lock().unwrap().clone()
    }

    fn avancer(&self, etape: &'static str) {
        if let Some(p) = self.progression.lock().unwrap().as_mut() {
            p.etape = etape;
        }
    }
}

fn bin(state: &AppState) -> PathBuf {
    installation::bin(&state.config().installation)
}

pub fn indisponible(state: &AppState) -> Option<String> {
    if state.config().mise_a_jour.is_none() {
        return Some("vérification des versions désactivée (QUAI_MISE_A_JOUR=false)".into());
    }
    if state.maj().cible.is_none() {
        return Some("architecture sans binaire publié (x86_64 ou aarch64 seulement)".into());
    }
    let b = bin(state);
    if !b.join("quai").is_file() {
        return Some(format!(
            "{} absent : Quai n'est pas installé dans {} (voir docs/quai/installation.md)",
            b.join("quai").display(),
            state.config().installation.display()
        ));
    }
    paquet::cle_publique(&state.config().cle_publique).err()
}

pub async fn rafraichir(state: &AppState) -> Disponibles {
    let cfg = state.config();
    let r = match &cfg.mise_a_jour {
        Some(depot) => {
            publications::lister(
                state.http(),
                &cfg.github_api_url,
                depot,
                Version::courante(),
            )
            .await
        }
        None => Err("vérification des versions désactivée (QUAI_MISE_A_JOUR=false)".into()),
    };
    let d = Disponibles {
        checked_at: chrono::Utc::now().to_rfc3339(),
        error: r.as_ref().err().cloned(),
        publications: r.unwrap_or_else(|e| {
            tracing::warn!("versions de Quai : {e}");
            state
                .maj()
                .disponibles()
                .map(|d| d.publications)
                .unwrap_or_default()
        }),
    };
    *state.maj().disponibles.lock().unwrap() = Some(d.clone());
    d
}

fn refus(code: &'static str, message: impl Into<String>) -> Erreur {
    Erreur::conflit(code, message)
}

pub async fn lancer(state: &AppState, p: &Personne, version: &str) -> Result<Progression, Erreur> {
    if let Some(m) = indisponible(state) {
        return Err(Erreur::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "update_unavailable",
            m,
        ));
    }
    let voulue = Version::lire(version)
        .ok_or_else(|| Erreur::invalide(format!("version X.Y.Z attendue ({version})")))?;
    let courante = Version::courante();
    if voulue <= courante {
        return Err(refus(
            "update_not_newer",
            format!("Quai est déjà en {courante} : {voulue} n'est pas plus récente"),
        ));
    }
    let publication = state
        .maj()
        .disponibles()
        .and_then(|d| d.publications.into_iter().find(|x| x.version == voulue))
        .ok_or_else(|| {
            refus(
                "update_unknown",
                format!(
                    "{} absente des versions publiées connues : vérifier d'abord",
                    voulue.tag()
                ),
            )
        })?;
    let garde = state.maj().verrou.clone().try_lock_owned().map_err(|_| {
        refus(
            "update_in_progress",
            "une mise à jour de Quai est déjà en cours",
        )
    })?;
    if state.deploiements().actifs() > 0 {
        return Err(refus(
            "deployment_in_progress",
            "un déploiement est en cours : attendre sa fin avant de mettre Quai à jour",
        ));
    }
    let occupation = state
        .sauvegardes()
        .essayer(crate::sauvegarde::Activite::new("mise_a_jour", None, None))?;
    let id = depot::creer(
        state.base(),
        &courante.to_string(),
        &voulue.to_string(),
        p.sub(),
        &p.identite.nom,
    )
    .await?;
    let prog = Progression {
        id,
        vers: voulue.to_string(),
        etape: "telechargement",
        debut: chrono::Utc::now().to_rfc3339(),
    };
    *state.maj().progression.lock().unwrap() = Some(prog.clone());
    let etat = state.clone();
    tokio::spawn(async move {
        let r = executer(&etat, id, &publication).await;
        drop(occupation);
        match r {
            Ok(()) => {
                tracing::info!("Quai {voulue} installé, redémarrage");
                (etat.maj().sortie)();
            }
            Err(e) => {
                tracing::warn!("mise à jour vers {voulue} : {e}");
                paquet::effacer_nouveaux(&bin(&etat));
                installation::effacer_essai(&etat.config().installation);
                depot::terminer(etat.base(), id, "echec", Some(&e)).await;
                *etat.maj().progression.lock().unwrap() = None;
            }
        }
        drop(garde);
    });
    Ok(prog)
}

async fn telecharger(url: &str, max: u64) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(DELAI_TELECHARGEMENT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;
    let rep = client
        .get(url)
        .header("user-agent", "quai")
        .send()
        .await
        .map_err(|e| format!("téléchargement de {url} : {e}"))?;
    if !rep.status().is_success() {
        return Err(format!("téléchargement de {url} : {}", rep.status()));
    }
    if rep.content_length().is_some_and(|n| n > max) {
        return Err(format!("{url} trop gros"));
    }
    let octets = rep
        .bytes()
        .await
        .map_err(|e| format!("téléchargement de {url} interrompu : {e}"))?;
    if octets.len() as u64 > max {
        return Err(format!("{url} trop gros"));
    }
    Ok(octets.to_vec())
}

async fn executer(state: &AppState, id: i64, p: &Publication) -> Result<(), String> {
    let base = state.base();
    let maj = state.maj();
    let cible = maj.cible.ok_or("architecture non prise en charge")?;
    let b = bin(state);
    let cle = paquet::cle_publique(&state.config().cle_publique)?;
    let nom_archive = paquet::archive(p.version, cible);
    let url = |nom: &str| {
        p.fichier(nom)
            .map(|f| f.browser_download_url.clone())
            .ok_or_else(|| format!("{nom} absent de la release {}", p.tag))
    };
    let sommes = telecharger(&url(paquet::SOMMES)?, 1024 * 1024).await?;
    let signature = telecharger(&url(&format!("{}.minisig", paquet::SOMMES))?, 4096).await?;
    maj.avancer("verification");
    depot::etape(base, id, "verification").await;
    paquet::verifier_sommes(
        &cle,
        &sommes,
        std::str::from_utf8(&signature).map_err(|_| "signature illisible")?,
        p.version,
    )?;
    let attendue = paquet::empreinte_attendue(
        std::str::from_utf8(&sommes).map_err(|_| "SHA256SUMS illisible")?,
        &nom_archive,
    )
    .ok_or_else(|| format!("{nom_archive} absent de SHA256SUMS"))?;
    maj.avancer("telechargement");
    depot::etape(base, id, "telechargement").await;
    let archive = telecharger(&url(&nom_archive)?, TAILLE_ARCHIVE_MAX).await?;
    maj.avancer("verification");
    depot::etape(base, id, "verification").await;
    paquet::verifier_archive(&archive, &attendue)?;
    maj.avancer("extraction");
    depot::etape(base, id, "extraction").await;
    let (version, b2) = (p.version, b.clone());
    tokio::task::spawn_blocking(move || paquet::extraire(&archive, version, cible, &b2))
        .await
        .map_err(|e| e.to_string())??;
    maj.avancer("controle");
    depot::etape(base, id, "controle").await;
    for nom in paquet::BINAIRES {
        controler(&paquet::nouveau(&b, nom), nom, p.version).await?;
    }
    maj.avancer("copie_etat");
    depot::etape(base, id, "copie_etat").await;
    let copie = copier_etat(state, id, p.version).await?;
    depot::copie(base, id, &copie.to_string_lossy()).await;
    if state.deploiements().actifs() > 0 {
        return Err(
            "un déploiement a démarré pendant la mise à jour : la relancer après lui".into(),
        );
    }
    maj.avancer("remplacement");
    depot::etape(base, id, "remplacement").await;
    let essai = Essai {
        id,
        de: Version::courante().to_string(),
        vers: p.version.to_string(),
    };
    installation::ecrire_essai(&state.config().installation, &essai)
        .map_err(|e| format!("marqueur d'essai : {e}"))?;
    installation::basculer(&b, "quai").map_err(|e| format!("remplacement de quai : {e}"))?;
    if let Err(e) = depot::redemarrage(base, id).await {
        tracing::warn!("mise à jour {id} : redémarrage non noté ({e})");
    }
    maj.avancer("redemarrage");
    Ok(())
}

async fn controler(chemin: &Path, nom: &str, version: Version) -> Result<(), String> {
    let sortie = tokio::time::timeout(
        DELAI_CONTROLE,
        tokio::process::Command::new(chemin)
            .arg("version")
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| format!("{nom} ne répond pas à « version »"))?
    .map_err(|e| format!("{nom} ne s'exécute pas sur ce serveur : {e}"))?;
    let attendu = format!("{nom} {version}");
    let lu = String::from_utf8_lossy(&sortie.stdout).trim().to_string();
    if !sortie.status.success() || lu != attendu {
        return Err(format!("{nom} annonce « {lu} », « {attendu} » attendu"));
    }
    Ok(())
}

fn dossier_copies(state: &AppState) -> PathBuf {
    state.config().base.with_file_name("maj")
}

async fn copier_etat(state: &AppState, id: i64, vers: Version) -> Result<PathBuf, String> {
    let d = dossier_copies(state);
    crate::sauvegarde::sources::creer_dossier(&d).map_err(|e| format!("{} : {e}", d.display()))?;
    let chemin = d.join(format!(
        "{id:06}-quai-{}-avant-{vers}.db",
        Version::courante()
    ));
    let _ = std::fs::remove_file(&chemin);
    sqlx::query("VACUUM INTO ?")
        .bind(chemin.to_string_lossy().into_owned())
        .execute(state.base())
        .await
        .map_err(|e| format!("copie de l'état : {e}"))?;
    if !chemin.is_file() {
        return Err(format!("copie de l'état {} absente", chemin.display()));
    }
    let mut copies: Vec<PathBuf> = std::fs::read_dir(&d)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "db"))
                .collect()
        })
        .unwrap_or_default();
    copies.sort();
    let trop = copies.len().saturating_sub(COPIES_GARDEES);
    for vieille in copies.into_iter().take(trop) {
        let _ = std::fs::remove_file(vieille);
    }
    Ok(chemin)
}

pub async fn au_demarrage(state: &AppState) -> Option<Essai> {
    let base = state.base();
    let d = installation::au_demarrage(&state.config().installation);
    let essai = match d {
        Demarrage::Normal => None,
        Demarrage::Retour(e) => {
            let m = format!(
                "Quai {} ne s'est pas déclaré sain dans le délai : retour automatique à {}",
                e.vers,
                Version::courante()
            );
            tracing::error!("{m}");
            paquet::effacer_nouveaux(&bin(state));
            depot::terminer(base, e.id, "annulee", Some(&m)).await;
            None
        }
        Demarrage::Essai { essai, sans_retour } => {
            if sans_retour {
                tracing::warn!(
                    "quai.service sans ExecStartPre : pas de retour automatique si cette version échoue (installer l'unité de la release)"
                );
            }
            (essai.vers == Version::courante().to_string()).then_some(essai)
        }
    };
    match depot::clore_interrompues(base, essai.as_ref().map(|e| e.id)).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!("{n} mise(s) à jour interrompue(s), marquée(s) en échec"),
        Err(e) => tracing::warn!("mises à jour interrompues : {e}"),
    }
    if essai.is_none() {
        installation::effacer_essai(&state.config().installation);
    }
    essai
}

pub async fn sante(state: &AppState) -> Result<(), String> {
    tokio::time::timeout(Duration::from_secs(20), state.moteur().conteneurs())
        .await
        .map_err(|_| "Docker ne répond pas".to_string())?
        .map(|_| ())
        .map_err(|e| format!("Docker : {e:?}"))
}

pub async fn confirmer(state: &AppState, e: &Essai) {
    installation::effacer_essai(&state.config().installation);
    depot::terminer(state.base(), e.id, "reussie", None).await;
    tracing::info!("mise à jour {} → {} confirmée", e.de, e.vers);
    promouvoir_proxy(state, e.id, &e.vers).await;
}

pub async fn promouvoir_proxy(state: &AppState, id: i64, version: &str) {
    let b = bin(state);
    let base = state.base();
    if !paquet::nouveau(&b, "quai-proxy").exists() {
        depot::proxy(base, id, "inchange", None).await;
        return;
    }
    if let Err(e) = installation::basculer(&b, "quai-proxy") {
        let m = format!("remplacement de quai-proxy : {e}");
        tracing::error!("{m}");
        depot::proxy(base, id, "echec", Some(&m)).await;
        return;
    }
    let a = state.aiguillage();
    if a.redemarrer().await.is_err() {
        depot::proxy(base, id, "non_demarre", None).await;
        return;
    }
    let fin = tokio::time::Instant::now() + state.maj().delai_proxy;
    while tokio::time::Instant::now() < fin {
        if a.version().await.ok().as_deref() == Some(version) {
            depot::proxy(base, id, "reussi", None).await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let restaure = installation::restaurer(&b, "quai-proxy").unwrap_or(false);
    let _ = a.redemarrer().await;
    let m = format!(
        "quai-proxy {version} ne répond pas dans le délai : {}",
        if restaure {
            "ancien binaire remis"
        } else {
            "aucun binaire précédent à remettre"
        }
    );
    tracing::error!("{m}");
    depot::proxy(base, id, "annule", Some(&m)).await;
}

pub fn planifier(state: &AppState) {
    let etat = state.clone();
    tokio::spawn(async move {
        let mut t = tokio::time::interval(PERIODE_VERIFICATION);
        t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            t.tick().await;
            if indisponible(&etat).is_none() {
                rafraichir(&etat).await;
            }
        }
    });
}
