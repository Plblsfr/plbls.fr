pub mod cibles;
pub mod depot;
pub mod destination;
pub mod execution;
pub mod http;
pub mod index;
pub mod planification;
pub mod restauration;
pub mod retention;
pub mod sources;
pub mod stockage;

#[cfg(test)]
pub(crate) mod tests_api;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use tokio::sync::OwnedMutexGuard;

pub use depot::{
    Depot, Element, ElementEnvoye, ErreurDepot, Genre, Initialisation, Liberation, Manifeste,
    ManifesteElement, Resume, ResumeElement, Session, Verification, empreinte_cle, generer_cle,
    id_instantane,
};
pub use retention::{Retention, Tri, appliquer};
pub use stockage::{ConfigS3, ErreurStockage, Objet, Stockage, StockageMemoire, StockageS3};

use crate::{
    alertes::{Alerte, Alerteur, ParJournal},
    etat::AppState,
    http::Erreur,
};

pub(crate) fn hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

pub(crate) fn depuis_hex(texte: &str) -> Option<Vec<u8>> {
    if !texte.len().is_multiple_of(2) || !texte.bytes().all(|o| o.is_ascii_hexdigit()) {
        return None;
    }
    (0..texte.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(texte.get(i..i + 2)?, 16).ok())
        .collect()
}

pub type Fabrique =
    Arc<dyn Fn(ConfigS3) -> Result<Arc<dyn Stockage>, ErreurStockage> + Send + Sync>;

pub fn fabrique_s3() -> Fabrique {
    Arc::new(|c| Ok(Arc::new(StockageS3::new(c)?) as Arc<dyn Stockage>))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Activite {
    #[serde(rename = "kind")]
    pub genre: &'static str,
    pub id: Option<i64>,
    #[serde(rename = "target")]
    pub cible: Option<String>,
    #[serde(rename = "snapshot")]
    pub instantane: Option<String>,
    #[serde(rename = "started_at")]
    pub debut: String,
}

impl Activite {
    pub fn new(genre: &'static str, cible: Option<&str>, instantane: Option<&str>) -> Self {
        Self {
            genre,
            id: None,
            cible: cible.map(str::to_string),
            instantane: instantane.map(str::to_string),
            debut: chrono::Utc::now().to_rfc3339(),
        }
    }
}

pub struct Sauvegardes {
    verrou: Arc<tokio::sync::Mutex<()>>,
    fabrique: Fabrique,
    alerteur: Arc<dyn Alerteur>,
    activite: Arc<Mutex<Option<Activite>>>,
}

impl Default for Sauvegardes {
    fn default() -> Self {
        Self {
            verrou: Arc::default(),
            fabrique: fabrique_s3(),
            alerteur: Arc::new(ParJournal),
            activite: Arc::default(),
        }
    }
}

impl Sauvegardes {
    pub fn avec_fabrique(&mut self, f: Fabrique) {
        self.fabrique = f;
    }

    pub fn avec_alerteur(&mut self, a: Arc<dyn Alerteur>) {
        self.alerteur = a;
    }

    pub fn stockage(&self, c: ConfigS3) -> Result<Arc<dyn Stockage>, ErreurStockage> {
        (self.fabrique)(c)
    }

    pub fn alerter(&self, a: Alerte) {
        self.alerteur.signaler(a);
    }

    pub fn activite(&self) -> Option<Activite> {
        self.activite.lock().unwrap().clone()
    }

    fn occuper(&self, garde: OwnedMutexGuard<()>, a: Activite) -> Occupation {
        *self.activite.lock().unwrap() = Some(a);
        Occupation {
            _garde: garde,
            activite: self.activite.clone(),
        }
    }

    pub fn essayer(&self, a: Activite) -> Result<Occupation, Erreur> {
        let garde = self.verrou.clone().try_lock_owned().map_err(|_| occupe())?;
        Ok(self.occuper(garde, a))
    }

    pub async fn attendre(&self, a: Activite) -> Occupation {
        let garde = self.verrou.clone().lock_owned().await;
        self.occuper(garde, a)
    }
}

pub struct Occupation {
    _garde: OwnedMutexGuard<()>,
    activite: Arc<Mutex<Option<Activite>>>,
}

impl Occupation {
    pub fn regler_id(&self, id: i64) {
        if let Some(a) = self.activite.lock().unwrap().as_mut() {
            a.id = Some(id);
        }
    }
}

impl Drop for Occupation {
    fn drop(&mut self) {
        *self.activite.lock().unwrap() = None;
    }
}

pub fn occupe() -> Erreur {
    Erreur::conflit(
        "backup_in_progress",
        "une sauvegarde, une vérification ou une restauration est déjà en cours",
    )
}

pub async fn clore_interrompus(state: &AppState) -> Result<u64, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let mut n = 0;
    for requete in [
        "UPDATE sauvegarde_executions SET resultat = 'echec', message = 'interrompu par l''arrêt de Quai', fin = ? WHERE resultat = 'en_cours'",
        "UPDATE sauvegarde_restaurations SET resultat = 'echec', message = 'interrompu par l''arrêt de Quai', fin = ? WHERE resultat = 'en_cours'",
    ] {
        n += sqlx::query(requete)
            .bind(&maintenant)
            .execute(state.base())
            .await?
            .rows_affected();
    }
    let transit = state.config().dossier_sauvegardes.join(sources::EXECUTIONS);
    if let Err(e) = tokio::fs::remove_dir_all(&transit).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("dossier de transit {} non vidé : {e}", transit.display());
    }
    Ok(n)
}
