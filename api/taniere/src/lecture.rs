use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{Arc, RwLock},
    time::Instant,
};

use axum::{http::StatusCode, response::Response};
use chrono::{DateTime, Utc};
use futures_util::{StreamExt, TryStreamExt, stream};

use crate::{
    coolify::{Coolify, Ressource, Variable},
    deploiement::{indisponible, nom_court, sans_coolify},
    depot::{Depot, Reference},
    etat::AppState,
    http::erreur,
};

const ENSEMBLE: usize = 6;

#[derive(Clone)]
pub struct Pose {
    pub ressource: Ressource,
    pub variables: HashMap<String, Variable>,
    pub lue: Instant,
}

pub type Poses = BTreeMap<String, Pose>;

pub struct Lecture {
    pub poses: Poses,
    pub reference: Arc<Reference>,
    pub gardee: DateTime<Utc>,
    pub finie: Instant,
    debut: Instant,
}

#[derive(Default)]
pub struct Memoire {
    derniere: RwLock<Option<Arc<Lecture>>>,
    tour: tokio::sync::Mutex<()>,
}

impl Memoire {
    fn derniere(&self) -> Option<Arc<Lecture>> {
        self.derniere.read().unwrap().clone()
    }

    fn changer(&self, f: impl FnOnce(Option<&Lecture>) -> Option<Lecture>) -> Option<Arc<Lecture>> {
        let mut place = self.derniere.write().unwrap();
        *place = f(place.as_deref()).map(Arc::new);
        place.clone()
    }
}

fn sans_depot() -> Response {
    erreur(
        StatusCode::SERVICE_UNAVAILABLE,
        "depot_absent",
        "TANIERE_DEPOT_TOKEN n'est pas réglé",
    )
}

pub fn acces(state: &AppState) -> Result<(&Coolify, &Depot), Response> {
    Ok((
        state.coolify().ok_or_else(sans_coolify)?,
        state.depot().ok_or_else(sans_depot)?,
    ))
}

async fn poses(coolify: &Coolify, ressources: Vec<Ressource>) -> Result<Vec<Pose>, String> {
    stream::iter(ressources)
        .map(|ressource| async {
            let lue = Instant::now();
            let variables = coolify.variables(&ressource).await?;
            Ok(Pose {
                ressource,
                variables: variables.into_iter().map(|v| (v.nom.clone(), v)).collect(),
                lue,
            })
        })
        .buffered(ENSEMBLE)
        .try_collect()
        .await
}

fn fusionner(mut neuves: Poses, avant: Option<&Lecture>, debut: Instant) -> Poses {
    for (s, p) in &mut neuves {
        if let Some(a) = avant
            .and_then(|l| l.poses.get(s))
            .filter(|a| a.lue > debut && a.lue > p.lue)
        {
            *p = a.clone();
        }
    }
    neuves
}

async fn tout(state: &AppState) -> Result<Arc<Lecture>, Response> {
    let (coolify, depot) = acces(state)?;
    let debut = Instant::now();
    let ms = || u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX);
    let services = async {
        let liste = coolify.lister().await.map_err(|e| indisponible(&e))?;
        let (liste_ms, nombre) = (ms(), liste.len());
        let lues = poses(coolify, liste).await.map_err(|e| indisponible(&e))?;
        Ok((lues, nombre, liste_ms, ms()))
    };
    let reference = async {
        let r = depot.lire().await;
        r.map(|r| (r, ms()))
            .map_err(|e| erreur(StatusCode::BAD_GATEWAY, "depot", &e))
    };
    let ((lues, services, liste_ms, coolify_ms), (reference, depot_ms)) =
        tokio::try_join!(services, reference)?;
    tracing::info!(services, liste_ms, coolify_ms, depot_ms, "variables lues");
    let mut neuves = Poses::new();
    for p in lues {
        neuves.entry(nom_court(&p.ressource.nom)).or_insert(p);
    }
    let gardee = state.memoire().changer(|avant| {
        Some(Lecture {
            poses: fusionner(neuves, avant, debut),
            reference: Arc::new(reference),
            gardee: Utc::now(),
            finie: Instant::now(),
            debut,
        })
    });
    Ok(gardee.expect("lecture gardée"))
}

pub async fn fraiche(state: &AppState) -> Result<Arc<Lecture>, Response> {
    let demandee = Instant::now();
    let _tour = state.memoire().tour.lock().await;
    match state.memoire().derniere().filter(|l| l.debut >= demandee) {
        Some(l) => Ok(l),
        None => tout(state).await,
    }
}

pub async fn connue(state: &AppState) -> Result<Arc<Lecture>, Response> {
    acces(state)?;
    if let Some(l) = state.memoire().derniere() {
        return Ok(l);
    }
    let _tour = state.memoire().tour.lock().await;
    match state.memoire().derniere() {
        Some(l) => Ok(l),
        None => tout(state).await,
    }
}

pub async fn relire(state: &AppState, services: &BTreeSet<&str>) -> Result<Arc<Lecture>, Response> {
    let l = connue(state).await?;
    let (coolify, _) = acces(state)?;
    let ressources = services
        .iter()
        .filter_map(|s| l.poses.get(*s))
        .map(|p| p.ressource.clone())
        .collect();
    let lues = poses(coolify, ressources).await.map_err(|e| {
        state.memoire().changer(|_| None);
        indisponible(&e)
    })?;
    let gardee = state.memoire().changer(|avant| {
        let base = avant.unwrap_or(&l);
        let mut poses = base.poses.clone();
        for p in lues {
            let s = nom_court(&p.ressource.nom);
            if poses.get(&s).is_none_or(|a| a.lue <= p.lue) {
                poses.insert(s, p);
            }
        }
        Some(Lecture {
            poses,
            reference: base.reference.clone(),
            gardee: Utc::now(),
            finie: base.finie,
            debut: base.debut,
        })
    });
    Ok(gardee.expect("lecture gardée"))
}

pub async fn preparer(state: AppState) {
    if acces(&state).is_ok() && connue(&state).await.is_err() {
        tracing::warn!("variables non lues au démarrage, la page les lira à l'ouverture");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coolify::Genre;

    fn pose(valeur: &str, lue: Instant) -> Pose {
        Pose {
            ressource: Ressource {
                uuid: "u".into(),
                nom: "un".into(),
                genre: Genre::Service,
                statut: valeur.into(),
                compose: None,
            },
            variables: HashMap::new(),
            lue,
        }
    }

    #[test]
    fn une_lecture_en_cours_n_efface_pas_une_ecriture_plus_recente() {
        let t = |s| Instant::now() + std::time::Duration::from_secs(s);
        let (debut, tot, tard) = (t(10), t(11), t(20));
        let avant = |lue| Lecture {
            poses: [("un".to_string(), pose("ecrite", lue))].into(),
            reference: Arc::new(Reference {
                fiches: BTreeMap::new(),
                valeurs: HashMap::new(),
            }),
            gardee: Utc::now(),
            finie: debut,
            debut,
        };
        let lue = |a: &Lecture| {
            let neuves = [("un".to_string(), pose("lue", tot))].into();
            fusionner(neuves, Some(a), debut)["un"]
                .ressource
                .statut
                .clone()
        };
        assert_eq!(lue(&avant(tard)), "ecrite");
        assert_eq!(lue(&avant(t(0))), "lue");
    }
}
