pub mod constats;
pub mod depot;
pub mod envoi;
pub mod estompe;
pub mod evaluation;
pub mod http;
pub mod mise_a_jour;
pub mod modele;
pub mod smtp;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use chrono::{DateTime, Utc};
use serde::Serialize;

use self::{
    envoi::{Expediteur, Notification},
    modele::GenreCanal,
};
use crate::etat::AppState;

pub const HISTORIQUE_MAX: i64 = 2000;
pub const HISTORIQUE_JOURS: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Genre {
    #[serde(rename = "backup_run")]
    Sauvegarde,
    #[serde(rename = "backup_verify")]
    Verification,
    #[serde(rename = "backup_restore")]
    Restauration,
    #[serde(rename = "oom")]
    Oom,
    #[serde(rename = "restart")]
    Redemarrage,
    #[serde(rename = "threshold")]
    Seuil,
    #[serde(rename = "probe_down")]
    SondeEnEchec,
    #[serde(rename = "probe_up")]
    SondeRetablie,
    #[serde(rename = "certificate_expiring")]
    Certificat,
    #[serde(rename = "deploy_failed")]
    Deploiement,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Alerte {
    #[serde(rename = "kind")]
    pub genre: Genre,
    #[serde(rename = "subject")]
    pub sujet: String,
    pub message: String,
}

pub trait Alerteur: Send + Sync {
    fn signaler(&self, alerte: Alerte);
}

pub struct ParJournal;

impl Alerteur for ParJournal {
    fn signaler(&self, a: Alerte) {
        tracing::error!(genre = ?a.genre, sujet = a.sujet, "alerte : {}", a.message);
    }
}

#[derive(Default)]
pub struct Memoire(Mutex<Vec<Alerte>>);

impl Memoire {
    pub fn alertes(&self) -> Vec<Alerte> {
        self.0.lock().unwrap().clone()
    }
}

impl Alerteur for Memoire {
    fn signaler(&self, a: Alerte) {
        self.0.lock().unwrap().push(a);
    }
}

#[derive(Default)]
struct Regroupement {
    depuis: Option<i64>,
    notifications: Vec<Notification>,
}

pub struct Alertes {
    file: Mutex<Vec<Alerte>>,
    reveil: tokio::sync::Notify,
    attentes: Mutex<HashMap<(i64, String), i64>>,
    regroupement: Mutex<Regroupement>,
    expediteurs: Mutex<HashMap<GenreCanal, Arc<dyn Expediteur>>>,
    mise_a_jour: Mutex<mise_a_jour::Etat>,
    tour: tokio::sync::Mutex<()>,
}

impl Default for Alertes {
    fn default() -> Self {
        let expediteurs: HashMap<GenreCanal, Arc<dyn Expediteur>> = HashMap::from([
            (
                GenreCanal::Webhook,
                Arc::new(envoi::Webhook) as Arc<dyn Expediteur>,
            ),
            (GenreCanal::Discord, Arc::new(envoi::Discord)),
            (GenreCanal::Ntfy, Arc::new(envoi::Ntfy)),
            (GenreCanal::Courriel, Arc::new(envoi::Courriel)),
        ]);
        Self {
            file: Mutex::default(),
            reveil: tokio::sync::Notify::new(),
            attentes: Mutex::default(),
            regroupement: Mutex::default(),
            expediteurs: Mutex::new(expediteurs),
            mise_a_jour: Mutex::default(),
            tour: tokio::sync::Mutex::new(()),
        }
    }
}

impl Alerteur for Alertes {
    fn signaler(&self, a: Alerte) {
        self.file.lock().unwrap().push(a);
        self.reveil.notify_one();
    }
}

impl Alertes {
    pub fn enregistrer(&self, genre: GenreCanal, e: Arc<dyn Expediteur>) {
        self.expediteurs.lock().unwrap().insert(genre, e);
    }

    pub fn expediteur(&self, genre: GenreCanal) -> Option<Arc<dyn Expediteur>> {
        self.expediteurs.lock().unwrap().get(&genre).cloned()
    }

    pub fn mise_a_jour(&self) -> mise_a_jour::Etat {
        self.mise_a_jour.lock().unwrap().clone()
    }

    pub fn noter_mise_a_jour(&self, e: mise_a_jour::Etat) {
        *self.mise_a_jour.lock().unwrap() = e;
    }

    pub fn en_attente(&self) -> Vec<(i64, String, i64)> {
        let mut v: Vec<_> = self
            .attentes
            .lock()
            .unwrap()
            .iter()
            .map(|((r, s), d)| (*r, s.clone(), *d))
            .collect();
        v.sort();
        v
    }

    fn prendre_signaux(&self) -> Vec<Alerte> {
        std::mem::take(&mut *self.file.lock().unwrap())
    }

    fn mettre_en_attente(&self, n: Vec<Notification>, maintenant: i64) {
        if n.is_empty() {
            return;
        }
        let mut g = self.regroupement.lock().unwrap();
        g.depuis.get_or_insert(maintenant);
        g.notifications.extend(n);
    }

    fn prendre_groupe(&self, maintenant: i64, fenetre: i64) -> Vec<Notification> {
        let mut g = self.regroupement.lock().unwrap();
        match g.depuis {
            Some(d) if maintenant - d >= fenetre => {
                g.depuis = None;
                std::mem::take(&mut g.notifications)
            }
            _ => vec![],
        }
    }
}

fn date(t: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(t, 0).unwrap_or_default()
}

pub async fn tour(state: &AppState, maintenant: i64) {
    let a = state.alertes();
    let _seul = a.tour.lock().await;
    let signaux = a.prendre_signaux();
    let r = async {
        let regles = depot::regles(state.base()).await?;
        let en_cours = depot::en_cours(state.base()).await?;
        let silences = depot::silences_actifs(state.base(), maintenant).await?;
        let (constats, evalues) = constats::observer(state).await;
        let signaux: Vec<_> = signaux.iter().filter_map(constats::signal).collect();
        let actions = {
            let mut attentes = a.attentes.lock().unwrap();
            evaluation::evaluer(
                &mut attentes,
                &evaluation::Entrees {
                    regles: &regles,
                    constats: &constats,
                    signaux: &signaux,
                    en_cours: &en_cours,
                    silences: &silences,
                    evalues: &evalues,
                    maintenant,
                },
            )
        };
        let notifications = depot::appliquer(state.base(), &regles, actions, maintenant).await?;
        a.mettre_en_attente(notifications, maintenant);
        depot::purger(state.base(), maintenant).await?;
        Ok::<_, crate::http::Erreur>(())
    }
    .await;
    if let Err(e) = r {
        tracing::warn!("alertes : tour en échec ({})", e.message);
        let mut file = a.file.lock().unwrap();
        let recents = std::mem::take(&mut *file);
        *file = signaux;
        file.extend(recents);
    }
    let groupe = a.prendre_groupe(maintenant, state.config().alertes_regroupement);
    envoi::distribuer(state, groupe, maintenant).await;
}

pub async fn planifier(state: &AppState) {
    let mut t = tokio::time::interval(state.config().alertes_periode);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = t.tick() => {}
            _ = state.alertes().reveil.notified() => {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
        tour(state, Utc::now().timestamp()).await;
    }
}
