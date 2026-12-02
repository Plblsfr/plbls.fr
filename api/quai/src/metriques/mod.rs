pub mod calcul;
pub mod depot;
pub mod evenements;
pub mod hote;
pub mod http;
pub mod prometheus;
pub mod sante;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde::Serialize;
use tokio::sync::broadcast;

pub use evenements::{Evenement, GenreEvenement, Seuils};

use self::{
    depot::Mesure,
    evenements::EtatSeuil,
    hote::{CompteursHote, LecteurHote},
};
use crate::{
    etat::AppState,
    moteur::{DetailConteneur, Moteur, StatsConteneur},
    services::{Service, origine},
};

pub const CIBLE_HOTE: &str = "host";
pub const CAPACITE_DIFFUSION: usize = 256;

pub fn cible_service(nom: &str) -> String {
    format!("service:{nom}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Origine {
    #[serde(rename = "quai")]
    Quai,
    #[serde(rename = "legacy")]
    Compose,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Occupation {
    pub total: u64,
    #[serde(rename = "used")]
    pub utilise: u64,
    #[serde(rename = "percent")]
    pub part: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OccupationDisque {
    #[serde(rename = "mount")]
    pub point: String,
    pub total: u64,
    #[serde(rename = "used")]
    pub utilise: u64,
    #[serde(rename = "available")]
    pub disponible: u64,
    #[serde(rename = "percent")]
    pub part: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Reseau {
    #[serde(rename = "rx_bytes")]
    pub rx: u64,
    #[serde(rename = "tx_bytes")]
    pub tx: u64,
    #[serde(rename = "rx_bytes_per_s")]
    pub debit_rx: Option<f64>,
    #[serde(rename = "tx_bytes_per_s")]
    pub debit_tx: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Bloc {
    #[serde(rename = "read_bytes")]
    pub lecture: u64,
    #[serde(rename = "write_bytes")]
    pub ecriture: u64,
    #[serde(rename = "read_bytes_per_s")]
    pub debit_lecture: Option<f64>,
    #[serde(rename = "write_bytes_per_s")]
    pub debit_ecriture: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InstantHote {
    #[serde(rename = "at")]
    pub le: DateTime<Utc>,
    #[serde(rename = "cpu_percent")]
    pub cpu: Option<f64>,
    #[serde(rename = "cpus")]
    pub coeurs: u32,
    #[serde(rename = "load")]
    pub charge: [f64; 3],
    #[serde(rename = "memory")]
    pub memoire: Occupation,
    pub swap: Occupation,
    #[serde(rename = "disks")]
    pub disques: Vec<OccupationDisque>,
    #[serde(rename = "network")]
    pub reseau: Reseau,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InstantConteneur {
    pub id: String,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "origin")]
    pub origine: Origine,
    #[serde(rename = "cpu_percent")]
    pub cpu: Option<f64>,
    #[serde(rename = "memory_used")]
    pub memoire: u64,
    #[serde(rename = "memory_limit")]
    pub limite: u64,
    #[serde(rename = "network")]
    pub reseau: Reseau,
    #[serde(rename = "block_io")]
    pub bloc: Bloc,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InstantService {
    #[serde(rename = "at")]
    pub le: DateTime<Utc>,
    #[serde(rename = "running")]
    pub en_cours: usize,
    #[serde(rename = "restart_count")]
    pub redemarrages: i64,
    #[serde(rename = "cpu_percent")]
    pub cpu: Option<f64>,
    #[serde(rename = "memory_used")]
    pub memoire: u64,
    #[serde(rename = "memory_limit")]
    pub limite: u64,
    #[serde(rename = "network")]
    pub reseau: Reseau,
    #[serde(rename = "block_io")]
    pub bloc: Bloc,
    #[serde(rename = "containers")]
    pub conteneurs: Vec<InstantConteneur>,
}

pub struct Releve {
    pub service: String,
    pub origine: Origine,
    pub detail: DetailConteneur,
    pub stats: Option<StatsConteneur>,
}

#[derive(Default)]
struct Interne {
    hote: Option<(DateTime<Utc>, CompteursHote)>,
    stats: HashMap<String, (DateTime<Utc>, StatsConteneur)>,
    suivi: HashMap<String, sante::Suivi>,
    seuils: HashMap<String, EtatSeuil>,
    dernier_hote: Option<InstantHote>,
    services: BTreeMap<String, InstantService>,
    statuts: BTreeMap<String, sante::Statut>,
    statuts_lus: bool,
}

pub struct Surveillance {
    lecteur: Arc<dyn LecteurHote>,
    interne: Mutex<Interne>,
    diffusion: broadcast::Sender<Evenement>,
}

impl Default for Surveillance {
    fn default() -> Self {
        Self::new(Arc::new(hote::Linux))
    }
}

fn secondes(avant: DateTime<Utc>, apres: DateTime<Utc>) -> f64 {
    (apres - avant).num_milliseconds() as f64 / 1000.0
}

fn instant_hote(
    le: DateTime<Utc>,
    avant: Option<&(DateTime<Utc>, CompteursHote)>,
    c: &CompteursHote,
) -> InstantHote {
    let dt = avant.map(|(t, _)| secondes(*t, le)).unwrap_or_default();
    let precedent = avant.map(|(_, p)| p);
    let m = &c.memoire;
    let utilisee = m.totale.saturating_sub(m.disponible);
    let swap = m.swap_total.saturating_sub(m.swap_libre);
    InstantHote {
        le,
        cpu: precedent.and_then(|p| calcul::cpu_hote(p.cpu, c.cpu)),
        coeurs: c.cpu.coeurs,
        charge: [c.charge.une, c.charge.cinq, c.charge.quinze],
        memoire: Occupation {
            total: m.totale,
            utilise: utilisee,
            part: calcul::part(utilisee, m.totale),
        },
        swap: Occupation {
            total: m.swap_total,
            utilise: swap,
            part: calcul::part(swap, m.swap_total),
        },
        disques: c
            .disques
            .iter()
            .map(|d| {
                let utilise = d.total.saturating_sub(d.libre);
                OccupationDisque {
                    point: d.point.clone(),
                    total: d.total,
                    utilise,
                    disponible: d.disponible,
                    part: calcul::part(utilise, utilise + d.disponible),
                }
            })
            .collect(),
        reseau: Reseau {
            rx: c.reseau.rx,
            tx: c.reseau.tx,
            debit_rx: precedent.and_then(|p| calcul::debit(p.reseau.rx, c.reseau.rx, dt)),
            debit_tx: precedent.and_then(|p| calcul::debit(p.reseau.tx, c.reseau.tx, dt)),
        },
    }
}

fn instant_conteneur(
    r: &Releve,
    s: &StatsConteneur,
    avant: Option<&(DateTime<Utc>, StatsConteneur)>,
    le: DateTime<Utc>,
) -> InstantConteneur {
    let dt = avant.map(|(t, _)| secondes(*t, le)).unwrap_or_default();
    let p = avant.map(|(_, p)| p);
    let debit = |f: fn(&StatsConteneur) -> u64| p.and_then(|p| calcul::debit(f(p), f(s), dt));
    InstantConteneur {
        id: r.detail.conteneur.id.clone(),
        nom: r.detail.conteneur.nom.clone(),
        origine: r.origine,
        cpu: p.and_then(|p| calcul::cpu_conteneur(p, s)),
        memoire: calcul::memoire_utilisee(s),
        limite: s.memoire_limite,
        reseau: Reseau {
            rx: s.reseau_rx,
            tx: s.reseau_tx,
            debit_rx: debit(|s| s.reseau_rx),
            debit_tx: debit(|s| s.reseau_tx),
        },
        bloc: Bloc {
            lecture: s.bloc_lecture,
            ecriture: s.bloc_ecriture,
            debit_lecture: debit(|s| s.bloc_lecture),
            debit_ecriture: debit(|s| s.bloc_ecriture),
        },
    }
}

fn instant_service(
    le: DateTime<Utc>,
    redemarrages: i64,
    conteneurs: Vec<InstantConteneur>,
) -> InstantService {
    let cs = &conteneurs;
    let somme = |f: fn(&InstantConteneur) -> Option<f64>| calcul::somme(cs.iter().map(f));
    InstantService {
        le,
        en_cours: cs.len(),
        redemarrages,
        cpu: somme(|c| c.cpu),
        memoire: cs.iter().map(|c| c.memoire).sum(),
        limite: cs.iter().map(|c| c.limite).sum(),
        reseau: Reseau {
            rx: cs.iter().map(|c| c.reseau.rx).sum(),
            tx: cs.iter().map(|c| c.reseau.tx).sum(),
            debit_rx: somme(|c| c.reseau.debit_rx),
            debit_tx: somme(|c| c.reseau.debit_tx),
        },
        bloc: Bloc {
            lecture: cs.iter().map(|c| c.bloc.lecture).sum(),
            ecriture: cs.iter().map(|c| c.bloc.ecriture).sum(),
            debit_lecture: somme(|c| c.bloc.debit_lecture),
            debit_ecriture: somme(|c| c.bloc.debit_ecriture),
        },
        conteneurs,
    }
}

fn mesures(cible: &str, paires: Vec<(String, Option<f64>)>) -> impl Iterator<Item = Mesure> {
    paires.into_iter().filter_map(move |(serie, v)| {
        Some(Mesure {
            cible: cible.to_string(),
            serie,
            valeur: v?,
        })
    })
}

fn mesures_hote(i: &InstantHote) -> Vec<Mesure> {
    let mut p = vec![
        ("cpu_percent".to_string(), i.cpu),
        ("load1".into(), Some(i.charge[0])),
        ("memory_used".into(), Some(i.memoire.utilise as f64)),
        ("swap_used".into(), Some(i.swap.utilise as f64)),
        ("net_rx".into(), i.reseau.debit_rx),
        ("net_tx".into(), i.reseau.debit_tx),
    ];
    p.extend(
        i.disques
            .iter()
            .map(|d| (format!("disk_percent:{}", d.point), Some(d.part))),
    );
    mesures(CIBLE_HOTE, p).collect()
}

fn mesures_service(nom: &str, i: &InstantService) -> Vec<Mesure> {
    mesures(
        &cible_service(nom),
        vec![
            ("cpu_percent".into(), i.cpu),
            ("memory_used".into(), Some(i.memoire as f64)),
            ("net_rx".into(), i.reseau.debit_rx),
            ("net_tx".into(), i.reseau.debit_tx),
            ("block_read".into(), i.bloc.debit_lecture),
            ("block_write".into(), i.bloc.debit_ecriture),
        ],
    )
    .collect()
}

fn seuils_hote(
    etats: &mut HashMap<String, EtatSeuil>,
    i: &InstantHote,
    s: &Seuils,
) -> Vec<Evenement> {
    let mut valeurs = vec![];
    if let Some(cpu) = i.cpu {
        valeurs.push(("cpu".to_string(), "CPU de l'hôte".to_string(), cpu, s.cpu));
    }
    valeurs.push((
        "memory".into(),
        "mémoire de l'hôte".into(),
        i.memoire.part,
        s.memoire,
    ));
    for d in &i.disques {
        valeurs.push((
            format!("disk:{}", d.point),
            format!("disque {}", d.point),
            d.part,
            s.disque,
        ));
    }
    let mut r = vec![];
    for (mesure, quoi, valeur, seuil) in valeurs {
        let etat = etats.entry(mesure.clone()).or_default();
        let Some(genre) = evenements::evaluer(etat, valeur, seuil, i.le.timestamp()) else {
            continue;
        };
        let message = match genre {
            GenreEvenement::Seuil => format!(
                "{quoi} à {valeur:.0} % depuis {} s (seuil {seuil:.0} %)",
                evenements::DUREE_SEUIL
            ),
            _ => format!("{quoi} revenu à {valeur:.0} % (seuil {seuil:.0} %)"),
        };
        r.push(Evenement {
            le: i.le,
            genre,
            cible: CIBLE_HOTE.into(),
            conteneur: None,
            mesure: Some(mesure),
            valeur: Some(valeur),
            seuil: Some(seuil),
            message,
        });
    }
    r
}

impl Surveillance {
    pub fn new(lecteur: Arc<dyn LecteurHote>) -> Self {
        Self {
            lecteur,
            interne: Mutex::default(),
            diffusion: broadcast::channel(CAPACITE_DIFFUSION).0,
        }
    }

    pub fn abonner(&self) -> broadcast::Receiver<Evenement> {
        self.diffusion.subscribe()
    }

    pub fn hote(&self) -> Option<InstantHote> {
        self.interne.lock().unwrap().dernier_hote.clone()
    }

    pub fn service(&self, nom: &str) -> Option<InstantService> {
        self.interne.lock().unwrap().services.get(nom).cloned()
    }

    pub fn services(&self) -> BTreeMap<String, InstantService> {
        self.interne.lock().unwrap().services.clone()
    }

    pub fn statuts_lus(&self) -> bool {
        self.interne.lock().unwrap().statuts_lus
    }

    pub fn statut(&self, nom: &str) -> Option<sante::Statut> {
        self.interne.lock().unwrap().statuts.get(nom).copied()
    }

    pub fn lire_hote(&self, disques: &[String]) -> Option<CompteursHote> {
        self.lecteur
            .lire(disques)
            .inspect_err(|e| tracing::warn!("métriques de l'hôte : {e}"))
            .ok()
    }

    pub fn integrer(
        &self,
        le: DateTime<Utc>,
        compteurs: Option<CompteursHote>,
        services: &[Service],
        releves: Option<Vec<Releve>>,
        seuils: &Seuils,
    ) -> (Vec<Mesure>, Vec<Evenement>) {
        let mut g = self.interne.lock().unwrap();
        let mut points = vec![];
        let mut evenements = vec![];
        if let Some(c) = compteurs {
            let i = instant_hote(le, g.hote.as_ref(), &c);
            g.hote = Some((le, c));
            points.extend(mesures_hote(&i));
            evenements.extend(seuils_hote(&mut g.seuils, &i, seuils));
            g.dernier_hote = Some(i);
        }
        let Some(releves) = releves else {
            return (points, evenements);
        };
        let mut vus = HashSet::new();
        let mut par_service: BTreeMap<String, (i64, Vec<InstantConteneur>)> = services
            .iter()
            .map(|s| (s.nom.clone(), (0, vec![])))
            .collect();
        for r in &releves {
            let id = r.detail.conteneur.id.clone();
            evenements.extend(sante::detecter(g.suivi.get(&id), &r.service, &r.detail, le));
            g.suivi.insert(id.clone(), sante::Suivi::de(&r.detail));
            let entree = par_service.entry(r.service.clone()).or_default();
            entree.0 += r.detail.redemarrages;
            if let Some(s) = &r.stats {
                let avant = g.stats.insert(id.clone(), (le, *s));
                entree.1.push(instant_conteneur(r, s, avant.as_ref(), le));
            }
            vus.insert(id);
        }
        g.suivi.retain(|id, _| vus.contains(id));
        g.stats.retain(|id, _| vus.contains(id));
        g.statuts = services
            .iter()
            .map(|s| {
                let details: Vec<&DetailConteneur> = releves
                    .iter()
                    .filter(|r| r.service == s.nom)
                    .map(|r| &r.detail)
                    .collect();
                (s.nom.clone(), sante::statut(&details))
            })
            .collect();
        g.statuts_lus = true;
        g.services = par_service
            .into_iter()
            .map(|(nom, (redemarrages, cs))| {
                let i = instant_service(le, redemarrages, cs);
                if i.en_cours > 0 {
                    points.extend(mesures_service(&nom, &i));
                }
                (nom, i)
            })
            .collect();
        (points, evenements)
    }

    pub fn diffuser(&self, e: &Evenement) {
        let _ = self.diffusion.send(e.clone());
    }
}

pub async fn releves(m: &dyn Moteur, services: &[Service]) -> Option<Vec<Releve>> {
    let conteneurs = m
        .conteneurs()
        .await
        .inspect_err(|e| tracing::warn!("métriques des conteneurs : {e}"))
        .ok()?;
    let a_relever: Vec<_> = conteneurs
        .into_iter()
        .filter(|c| !c.ephemere())
        .filter_map(|c| {
            if c.gere() {
                let nom = c.service()?.to_string();
                services
                    .iter()
                    .any(|s| s.nom == nom)
                    .then_some((nom, Origine::Quai, c))
            } else if c.etat.tourne() {
                let nom = origine::service_de(services, &c)?.to_string();
                Some((nom, Origine::Compose, c))
            } else {
                None
            }
        })
        .collect();
    let r = join_all(a_relever.into_iter().map(async |(service, origine, c)| {
        let detail = m.inspecter(&c.id).await.ok()?;
        let stats = if detail.conteneur.etat.tourne() {
            m.stats(&c.id)
                .await
                .inspect_err(|e| tracing::debug!("statistiques de {} : {e}", c.nom))
                .ok()
        } else {
            None
        };
        Some(Releve {
            service,
            origine,
            detail,
            stats,
        })
    }))
    .await;
    Some(r.into_iter().flatten().collect())
}

pub async fn tour(state: &AppState, le: DateTime<Utc>) -> Vec<Evenement> {
    let s = state.surveillance();
    let cfg = state.config();
    let compteurs = s.lire_hote(&cfg.metriques_disques);
    let services = crate::services::depot::lister(state.base())
        .await
        .inspect_err(|e| tracing::warn!("métriques : services illisibles ({})", e.message))
        .unwrap_or_default();
    let r = releves(state.moteur(), &services).await;
    let (mesures, evenements) = s.integrer(le, compteurs, &services, r, &cfg.seuils);
    if let Err(e) = depot::enregistrer(state.base(), le.timestamp(), &mesures, &evenements).await {
        tracing::warn!("métriques non enregistrées : {e}");
    }
    diffuser(state, &evenements);
    evenements
}

fn diffuser(state: &AppState, evenements: &[Evenement]) {
    for e in evenements {
        tracing::info!(
            genre = e.genre.cle(),
            cible = e.cible,
            "surveillance : {}",
            e.message
        );
        state.surveillance().diffuser(e);
        if let Some(a) = e.alerte() {
            state.alerter(a);
        }
    }
}

pub async fn publier(state: &AppState, evenements: &[Evenement]) {
    if evenements.is_empty() {
        return;
    }
    let le = evenements
        .iter()
        .map(|e| e.le.timestamp())
        .max()
        .unwrap_or_default();
    if let Err(e) = depot::enregistrer(state.base(), le, &[], evenements).await {
        tracing::warn!("évènements non enregistrés : {e}");
    }
    diffuser(state, evenements);
}

pub async fn planifier(state: &AppState) {
    let mut t = tokio::time::interval(state.config().metriques_periode);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        t.tick().await;
        tour(state, Utc::now()).await;
    }
}
