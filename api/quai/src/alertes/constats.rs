use std::collections::BTreeSet;

use super::{Alerte, Genre, evaluation::Constat, modele::GenreRegle};
use crate::{
    etat::AppState,
    metriques::{InstantHote, sante::Statut},
    services::{EtatVoulu, Service},
    sondes::{EtatSonde, Sonde},
};

pub const SUJET_MEMOIRE: &str = "host:memory";
pub const SUJET_QUAI: &str = "quai";

fn constat(genre: GenreRegle, sujet: String, service: Option<String>, message: String) -> Constat {
    Constat {
        genre,
        sujet,
        service,
        valeur: None,
        message,
    }
}

pub fn de_l_hote(h: &InstantHote) -> Vec<Constat> {
    let mut v = vec![Constat {
        valeur: Some(h.memoire.part),
        ..constat(
            GenreRegle::Memoire,
            SUJET_MEMOIRE.into(),
            None,
            format!("mémoire de l'hôte occupée à {:.0} %", h.memoire.part),
        )
    }];
    v.extend(h.disques.iter().map(|d| Constat {
        valeur: Some(d.part),
        ..constat(
            GenreRegle::Disque,
            format!("host:disk:{}", d.point),
            None,
            format!("disque {} occupé à {:.0} %", d.point, d.part),
        )
    }));
    v
}

pub fn des_services(services: &[Service], statut: impl Fn(&str) -> Option<Statut>) -> Vec<Constat> {
    services
        .iter()
        .filter(|s| s.etat_voulu == EtatVoulu::Demarre)
        .filter_map(|s| {
            let n = &s.nom;
            let (genre, message) = match statut(n)? {
                Statut::Arrete => (
                    GenreRegle::ServiceTombe,
                    format!("service {n} arrêté alors qu'il doit tourner"),
                ),
                Statut::Absent => (
                    GenreRegle::ServiceTombe,
                    format!("service {n} sans conteneur alors qu'il doit tourner"),
                ),
                Statut::Redemarrage => (
                    GenreRegle::ServiceTombe,
                    format!("service {n} en boucle de redémarrage"),
                ),
                Statut::Malsain => (
                    GenreRegle::Healthcheck,
                    format!("healthcheck du service {n} en échec"),
                ),
                Statut::EnCours | Statut::Demarrage => return None,
            };
            Some(constat(
                genre,
                crate::metriques::cible_service(n),
                Some(n.clone()),
                message,
            ))
        })
        .collect()
}

pub fn des_sondes(sondes: &[Sonde]) -> Vec<Constat> {
    let mut v = vec![];
    for s in sondes.iter().filter(|s| s.definition.enabled) {
        let url = &s.definition.url;
        let sujet = format!("probe:{}", s.id);
        let service = s.definition.service.clone();
        if s.etat == EtatSonde::EnEchec {
            v.push(constat(
                GenreRegle::Sonde,
                sujet.clone(),
                service.clone(),
                format!(
                    "{url} indisponible ({} contrôles en échec de suite)",
                    s.echecs
                ),
            ));
        }
        if let Some(j) = s.cert_jours {
            let hote = reqwest::Url::parse(url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| url.clone());
            v.push(Constat {
                valeur: Some(j as f64),
                ..constat(
                    GenreRegle::Certificat,
                    sujet,
                    service,
                    format!("certificat de {hote} : expire dans {j} jours"),
                )
            });
        }
    }
    v
}

pub async fn observer(state: &AppState) -> (Vec<Constat>, BTreeSet<GenreRegle>) {
    let mut v = vec![];
    let mut evalues = BTreeSet::new();
    let surveillance = state.surveillance();
    if let Some(h) = surveillance.hote() {
        v.extend(de_l_hote(&h));
        evalues.extend([GenreRegle::Disque, GenreRegle::Memoire]);
    }
    match crate::services::depot::lister(state.base()).await {
        Ok(s) if surveillance.statuts_lus() => {
            v.extend(des_services(&s, |n| surveillance.statut(n)));
            evalues.extend([GenreRegle::ServiceTombe, GenreRegle::Healthcheck]);
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("alertes : services illisibles ({})", e.message),
    }
    match crate::sondes::depot::lister(state.base()).await {
        Ok(s) => {
            v.extend(des_sondes(&s));
            evalues.extend([GenreRegle::Sonde, GenreRegle::Certificat]);
        }
        Err(e) => tracing::warn!("alertes : sondes illisibles ({})", e.message),
    }
    let m = state.alertes().mise_a_jour();
    if !m.actif || m.verifie_le.is_some() {
        evalues.insert(GenreRegle::MiseAJour);
    }
    if let Some(derniere) = m.disponible() {
        v.push(constat(
            GenreRegle::MiseAJour,
            SUJET_QUAI.into(),
            None,
            format!(
                "Quai {derniere} disponible (version installée : {})",
                m.actuelle
            ),
        ));
    }
    (v, evalues)
}

pub fn signal(a: &Alerte) -> Option<Constat> {
    let service = a.sujet.strip_prefix("service:").map(str::to_string);
    let genre = match a.genre {
        Genre::Sauvegarde | Genre::Verification | Genre::Restauration => GenreRegle::Sauvegarde,
        Genre::Oom | Genre::Redemarrage => GenreRegle::Redemarrage,
        Genre::Deploiement => GenreRegle::Deploiement,
        Genre::Seuil | Genre::SondeEnEchec | Genre::SondeRetablie | Genre::Certificat => {
            return None;
        }
    };
    Some(constat(genre, a.sujet.clone(), service, a.message.clone()))
}
