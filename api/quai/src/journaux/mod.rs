pub mod analyse;
pub mod depot;
pub mod http;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::Utc;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::{sync::broadcast, task::JoinHandle};

use self::{
    analyse::Niveau,
    depot::{JOUR, NS},
};
use crate::{
    coffre::masquage::Masque,
    etat::AppState,
    moteur::{Conteneur, Flux},
    services::{Service, origine},
};

pub const PLAGE_LIGNES: (i64, i64) = (1_000, 1_000_000);
pub const PLAGE_JOURS: (i64, i64) = (1, 90);
pub const PERIODE_COLLECTE: Duration = Duration::from_secs(5);
pub const PERIODE_PURGE: Duration = Duration::from_secs(300);
pub const LOT_MAX: usize = 500;
pub const LONGUEUR_MAX: usize = 16 * 1024;
const FRAICHEUR_MASQUE: Duration = Duration::from_secs(30);
const CAPACITE_DIFFUSION: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligne {
    pub id: i64,
    pub service: String,
    pub conteneur: String,
    pub nom: String,
    pub t: i64,
    pub flux: Flux,
    pub niveau: Option<Niveau>,
    pub texte: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cible {
    pub id: String,
    pub nom: String,
    pub service: String,
}

pub struct Journaux {
    diffusion: broadcast::Sender<Arc<Ligne>>,
    suivis: Mutex<HashMap<String, JoinHandle<()>>>,
    masque: Mutex<Option<(Instant, Arc<Masque>)>>,
}

impl Default for Journaux {
    fn default() -> Self {
        Self {
            diffusion: broadcast::channel(CAPACITE_DIFFUSION).0,
            suivis: Mutex::default(),
            masque: Mutex::default(),
        }
    }
}

impl Journaux {
    pub fn abonner(&self) -> broadcast::Receiver<Arc<Ligne>> {
        self.diffusion.subscribe()
    }

    pub fn invalider_masque(&self) {
        *self.masque.lock().unwrap() = None;
    }

    pub async fn masque(&self, state: &AppState) -> Arc<Masque> {
        if let Some((le, m)) = self.masque.lock().unwrap().as_ref()
            && le.elapsed() < FRAICHEUR_MASQUE
        {
            return m.clone();
        }
        let m = Arc::new(Masque::du_coffre(state).await.unwrap_or_default());
        *self.masque.lock().unwrap() = Some((Instant::now(), m.clone()));
        m
    }

    pub fn suivis(&self) -> Vec<String> {
        let mut g = self.suivis.lock().unwrap();
        g.retain(|_, h| !h.is_finished());
        g.keys().cloned().collect()
    }
}

pub fn rendre(l: &Ligne, m: &Masque) -> Value {
    let brut = m.appliquer(&l.texte);
    let a = analyse::analyser(&brut);
    let mut v = json!({
        "id": l.id,
        "t": chrono::DateTime::from_timestamp_nanos(l.t).to_rfc3339_opts(chrono::SecondsFormat::Nanos, true),
        "container": l.nom,
        "stream": l.flux,
        "message": a.message,
        "raw": brut,
    });
    if let Some(n) = a.level.or(l.niveau) {
        v["level"] = json!(n);
    }
    if let Some(f) = a.fields {
        v["fields"] = Value::Object(f);
    }
    v
}

pub fn preparer(texte: &str, m: &Masque) -> (String, Option<Niveau>) {
    let mut t = analyse::sans_ansi(texte);
    if t.len() > LONGUEUR_MAX {
        let mut fin = LONGUEUR_MAX;
        while !t.is_char_boundary(fin) {
            fin -= 1;
        }
        t.truncate(fin);
        t.push('…');
    }
    let t = m.appliquer(&t);
    let n = analyse::niveau(&t);
    (t, n)
}

pub fn cibles(services: &[Service], conteneurs: &[Conteneur]) -> Vec<Cible> {
    conteneurs
        .iter()
        .filter(|c| c.etat.tourne() && !c.ephemere())
        .filter_map(|c| {
            let service = if c.gere() {
                let nom = c.service()?;
                services.iter().find(|s| s.nom == nom)?.nom.clone()
            } else {
                origine::service_de(services, c)?.to_string()
            };
            Some(Cible {
                id: c.id.clone(),
                nom: c.nom.clone(),
                service,
            })
        })
        .collect()
}

fn defaut(state: &AppState) -> (i64, i64) {
    let c = state.config();
    (c.logs_lignes_max, c.logs_jours)
}

pub async fn collecter(state: &AppState, c: &Cible) {
    let base = state.base();
    let curseur = match depot::curseur(base, &c.id).await {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("journaux de {} : curseur illisible ({e})", c.nom);
            return;
        }
    };
    let jours = depot::retention(base, &c.service, defaut(state))
        .await
        .map_or(state.config().logs_jours, |r| r.jours);
    let plancher = (Utc::now().timestamp() - jours * JOUR) * NS;
    let (mut t, mut n) = curseur.unwrap_or((plancher, 0));
    let mut deja = n;
    let depuis = t.max(plancher).div_euclid(NS);
    let mut flux = state
        .moteur()
        .suivre_journaux(&c.id, depuis)
        .ready_chunks(LOT_MAX);
    while let Some(lot) = flux.next().await {
        let masque = state.journaux().masque(state).await;
        let mut nouvelles = vec![];
        for r in lot {
            let l = match r {
                Ok(l) => l,
                Err(e) => {
                    tracing::debug!("journaux de {} : {e}", c.nom);
                    continue;
                }
            };
            if l.t < t || l.t < plancher {
                continue;
            }
            if l.t == t {
                if deja > 0 {
                    deja -= 1;
                    continue;
                }
                n += 1;
            } else {
                (t, n, deja) = (l.t, 1, 0);
            }
            let (texte, niveau) = preparer(&l.texte, &masque);
            nouvelles.push(Ligne {
                id: 0,
                service: c.service.clone(),
                conteneur: c.id.clone(),
                nom: c.nom.clone(),
                t: l.t,
                flux: l.flux,
                niveau,
                texte,
            });
        }
        if nouvelles.is_empty() {
            continue;
        }
        if let Err(e) = depot::ajouter(base, &mut nouvelles, (&c.id, &c.service, t, n)).await {
            tracing::warn!("journaux de {} non enregistrés : {e}", c.nom);
            return;
        }
        for l in nouvelles {
            let _ = state.journaux().diffusion.send(Arc::new(l));
        }
    }
}

pub async fn tour(state: &AppState) {
    let services = crate::services::depot::lister(state.base())
        .await
        .unwrap_or_default();
    let conteneurs = match state.moteur().conteneurs().await {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!("journaux : conteneurs illisibles ({e})");
            return;
        }
    };
    let cibles = cibles(&services, &conteneurs);
    let voulus: HashSet<&str> = cibles.iter().map(|c| c.id.as_str()).collect();
    let mut g = state.journaux().suivis.lock().unwrap();
    g.retain(|id, h| {
        let garde = !h.is_finished() && voulus.contains(id.as_str());
        if !garde {
            h.abort();
        }
        garde
    });
    for c in cibles {
        if g.contains_key(&c.id) {
            continue;
        }
        let etat = state.clone();
        let id = c.id.clone();
        g.insert(id, tokio::spawn(async move { collecter(&etat, &c).await }));
    }
}

pub async fn purger(state: &AppState) {
    match depot::purger(state.base(), Utc::now().timestamp(), defaut(state)).await {
        Ok(n) if n > 0 => tracing::debug!("journaux : {n} lignes purgées"),
        Ok(_) => {}
        Err(e) => tracing::warn!("journaux : purge en échec ({e})"),
    }
}

pub async fn planifier(state: &AppState) {
    let mut t = tokio::time::interval(PERIODE_COLLECTE);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut purge = Instant::now();
    loop {
        t.tick().await;
        tour(state).await;
        if purge.elapsed() >= PERIODE_PURGE {
            purger(state).await;
            purge = Instant::now();
        }
    }
}
