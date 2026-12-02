use std::sync::Mutex;

use serde::Serialize;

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
