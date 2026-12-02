pub mod depot;
pub mod execution;
pub mod http;
pub mod redeploiement;
pub mod sante;

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
};

use axum::http::StatusCode;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::{OwnedMutexGuard, broadcast};
use tokio_util::sync::CancellationToken;

use crate::{
    etat::AppState,
    garde::Personne,
    http::Erreur,
    services::{self, Strategie},
};

pub const LIGNES_MAX: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Resultat {
    #[serde(rename = "running")]
    EnCours,
    #[serde(rename = "succeeded")]
    Reussi,
    #[serde(rename = "failed")]
    Echec,
    #[serde(rename = "cancelled")]
    Annule,
}

impl Resultat {
    pub fn texte(self) -> &'static str {
        match self {
            Resultat::EnCours => "en_cours",
            Resultat::Reussi => "reussi",
            Resultat::Echec => "echec",
            Resultat::Annule => "annule",
        }
    }

    pub fn lire(v: &str) -> Self {
        match v {
            "reussi" => Resultat::Reussi,
            "echec" => Resultat::Echec,
            "annule" => Resultat::Annule,
            _ => Resultat::EnCours,
        }
    }

    pub fn anglais(self) -> &'static str {
        match self {
            Resultat::EnCours => "running",
            Resultat::Reussi => "succeeded",
            Resultat::Echec => "failed",
            Resultat::Annule => "cancelled",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Genre {
    #[default]
    #[serde(rename = "deployment")]
    Deploiement,
    #[serde(rename = "takeover")]
    Reprise,
}

impl Genre {
    pub fn texte(self) -> &'static str {
        match self {
            Genre::Deploiement => "deploiement",
            Genre::Reprise => "reprise",
        }
    }

    pub fn lire(v: &str) -> Self {
        if v == "reprise" {
            Genre::Reprise
        } else {
            Genre::Deploiement
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auteur {
    pub sub: String,
    #[serde(rename = "name")]
    pub nom: String,
}

impl From<&Personne> for Auteur {
    fn from(p: &Personne) -> Self {
        Self {
            sub: p.sub().into(),
            nom: p.identite.nom.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Deploiement {
    pub id: i64,
    #[serde(rename = "kind")]
    pub genre: Genre,
    pub service: String,
    pub image: String,
    pub tag: String,
    pub digest: Option<String>,
    #[serde(rename = "strategy")]
    pub strategie: Strategie,
    #[serde(rename = "author")]
    pub auteur: Auteur,
    #[serde(rename = "rollback_of")]
    pub retour_de: Option<i64>,
    #[serde(rename = "started_at")]
    pub debut: String,
    #[serde(rename = "finished_at")]
    pub fin: Option<String>,
    #[serde(rename = "result")]
    pub resultat: Resultat,
    pub message: Option<String>,
    #[serde(rename = "switched")]
    pub bascule: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evenement {
    pub seq: i64,
    #[serde(rename = "at")]
    pub le: String,
    #[serde(rename = "kind")]
    pub genre: String,
    #[serde(rename = "data")]
    pub donnees: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub image: String,
    pub tag: String,
    pub digest: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Avant,
    Basculee,
    Annulee,
}

pub struct EnCours {
    pub annulation: CancellationToken,
    phase: Mutex<Phase>,
    pub diffusion: broadcast::Sender<Evenement>,
    seq: AtomicI64,
    pub(crate) ecriture: tokio::sync::Mutex<()>,
}

impl EnCours {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            annulation: CancellationToken::new(),
            phase: Mutex::new(Phase::Avant),
            diffusion: broadcast::channel(256).0,
            seq: AtomicI64::new(0),
            ecriture: tokio::sync::Mutex::new(()),
        })
    }

    pub fn annuler(&self) -> Result<(), Erreur> {
        let mut p = self.phase.lock().unwrap();
        if *p == Phase::Basculee {
            return Err(Erreur::conflit(
                "cutover_done",
                "la bascule est faite : déployer la version précédente (rollback)",
            ));
        }
        *p = Phase::Annulee;
        self.annulation.cancel();
        Ok(())
    }

    pub fn basculer(&self) -> bool {
        let mut p = self.phase.lock().unwrap();
        if *p == Phase::Annulee {
            return false;
        }
        *p = Phase::Basculee;
        true
    }

    fn prochain(&self) -> i64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }
}

#[derive(Default)]
pub struct Registre(Mutex<HashMap<i64, Arc<EnCours>>>);

impl Registre {
    pub fn get(&self, id: i64) -> Option<Arc<EnCours>> {
        self.0.lock().unwrap().get(&id).cloned()
    }

    pub fn actifs(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    fn inscrire(&self, id: i64) -> Arc<EnCours> {
        let e = EnCours::new();
        self.0.lock().unwrap().insert(id, e.clone());
        e
    }

    fn retirer(&self, id: i64) {
        self.0.lock().unwrap().remove(&id);
    }
}

pub struct Demande {
    pub genre: Genre,
    pub service: String,
    pub version: Version,
    pub auteur: Auteur,
    pub retour_de: Option<i64>,
}

pub fn occupe(service: &str) -> Erreur {
    Erreur::conflit(
        "deployment_in_progress",
        format!("une opération est déjà en cours sur {service} (un déploiement à la fois)"),
    )
}

pub async fn lancer(
    state: &AppState,
    garde: OwnedMutexGuard<()>,
    d: Demande,
) -> Result<(Deploiement, tokio::task::JoinHandle<Deploiement>), Erreur> {
    let s = services::depot::exiger(state.base(), &d.service).await?;
    let mut cible = s.definition.clone();
    cible.image = d.version.image.clone();
    cible.tag = d.version.tag.clone();
    cible.valider().map_err(Erreur::invalide)?;
    let dep = depot::creer(state.base(), &d, cible.strategie).await?;
    let encours = state.deploiements().inscrire(dep.id);
    let etat = state.clone();
    let lance = dep.clone();
    let tache = tokio::spawn(async move {
        let fini = execution::executer(&etat, &lance, &encours).await;
        etat.deploiements().retirer(lance.id);
        drop(encours);
        drop(garde);
        fini
    });
    Ok((dep, tache))
}

pub fn introuvable(id: i64) -> Erreur {
    Erreur::new(
        StatusCode::NOT_FOUND,
        "not_found",
        format!("déploiement {id} inconnu"),
    )
}
