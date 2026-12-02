use axum::extract::{Path, State};
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde::Serialize;
use serde_json::json;

use super::{
    Origine, cible_service, depot,
    evenements::{Evenement, GenreEvenement},
};
use crate::{
    etat::AppState,
    http::{Reponse, ok},
    moteur::{DetailConteneur, Etat, Sante},
    services::{self, origine},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suivi {
    pub redemarrages: i64,
    pub oom: bool,
    pub arrete_le: Option<String>,
}

impl Suivi {
    pub fn de(d: &DetailConteneur) -> Self {
        Self {
            redemarrages: d.redemarrages,
            oom: d.oom,
            arrete_le: d.arrete_le.clone(),
        }
    }
}

pub fn detecter(
    avant: Option<&Suivi>,
    service: &str,
    d: &DetailConteneur,
    le: DateTime<Utc>,
) -> Vec<Evenement> {
    let Some(a) = avant else {
        return vec![];
    };
    let nom = &d.conteneur.nom;
    let evenement = |genre, message: String| Evenement {
        le,
        genre,
        cible: cible_service(service),
        conteneur: Some(nom.clone()),
        mesure: None,
        valeur: None,
        seuil: None,
        message,
    };
    let mut r = vec![];
    if d.oom && (!a.oom || d.arrete_le != a.arrete_le) {
        r.push(evenement(
            GenreEvenement::Oom,
            format!("{nom} ({service}) tué faute de mémoire (OOM)"),
        ));
    }
    if d.redemarrages > a.redemarrages {
        let mut e = evenement(
            GenreEvenement::Redemarrage,
            format!(
                "{nom} ({service}) relancé par Docker : {} redémarrage(s) depuis sa création",
                d.redemarrages
            ),
        );
        e.valeur = Some(d.redemarrages as f64);
        r.push(e);
    }
    r
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Statut {
    #[serde(rename = "running")]
    EnCours,
    #[serde(rename = "starting")]
    Demarrage,
    #[serde(rename = "unhealthy")]
    Malsain,
    #[serde(rename = "restarting")]
    Redemarrage,
    #[serde(rename = "stopped")]
    Arrete,
    #[serde(rename = "missing")]
    Absent,
}

pub fn statut(details: &[&DetailConteneur]) -> Statut {
    let en_cours: Vec<_> = details
        .iter()
        .filter(|d| d.conteneur.etat == Etat::EnCours)
        .collect();
    if !en_cours.is_empty() {
        let sante = |s| en_cours.iter().any(|d| d.conteneur.sante == Some(s));
        return if sante(Sante::Malsaine) {
            Statut::Malsain
        } else if sante(Sante::Demarrage) {
            Statut::Demarrage
        } else {
            Statut::EnCours
        };
    }
    if details
        .iter()
        .any(|d| d.conteneur.etat == Etat::Redemarrage)
    {
        Statut::Redemarrage
    } else if details.is_empty() {
        Statut::Absent
    } else {
        Statut::Arrete
    }
}

pub async fn lire(State(state): State<AppState>, Path(nom): Path<String>) -> Reponse {
    let s = services::depot::exiger(state.base(), &nom).await?;
    let m = state.moteur();
    let conteneurs = m.conteneurs().await?;
    let a_lire: Vec<_> = conteneurs
        .iter()
        .filter(|c| !c.ephemere())
        .filter_map(|c| {
            if c.gere() {
                (c.service() == Some(nom.as_str())).then_some((Origine::Quai, c))
            } else {
                origine::est_d_origine(&s, c).then_some((Origine::Compose, c))
            }
        })
        .collect();
    let details: Vec<(Origine, DetailConteneur)> = join_all(
        a_lire
            .into_iter()
            .map(async |(o, c)| m.inspecter(&c.id).await.ok().map(|d| (o, d))),
    )
    .await
    .into_iter()
    .flatten()
    .collect();
    let cible = cible_service(&nom);
    let base = state.base();
    let dernier_arret = details
        .iter()
        .filter(|(_, d)| d.code_sortie.is_some())
        .max_by(|(_, a), (_, b)| a.arrete_le.cmp(&b.arrete_le));
    Ok(ok(&json!({
        "service": nom,
        "status": statut(&details.iter().map(|(_, d)| d).collect::<Vec<_>>()),
        "restart_count": details.iter().map(|(_, d)| d.redemarrages).sum::<i64>(),
        "oom_killed": details.iter().any(|(_, d)| d.oom),
        "last_exit_code": dernier_arret.and_then(|(_, d)| d.code_sortie),
        "last_oom_at": depot::dernier(base, &cible, GenreEvenement::Oom).await?,
        "last_restart_at": depot::dernier(base, &cible, GenreEvenement::Redemarrage).await?,
        "containers": details.iter().map(|(o, d)| json!({
            "id": d.conteneur.id,
            "name": d.conteneur.nom,
            "origin": o,
            "state": d.conteneur.etat,
            "health": d.conteneur.sante,
            "restart_count": d.redemarrages,
            "oom_killed": d.oom,
            "exit_code": d.code_sortie,
            "started_at": d.demarre_le,
            "finished_at": d.arrete_le,
        })).collect::<Vec<_>>(),
        "events": depot::evenements(base, &cible, 20).await?,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moteur::{Conteneur, Environnement, Labels};

    fn detail(
        etat: Etat,
        sante: Option<Sante>,
        redemarrages: i64,
        oom: bool,
        arrete_le: Option<&str>,
    ) -> DetailConteneur {
        DetailConteneur {
            conteneur: Conteneur {
                id: "c1".into(),
                nom: "quai-web".into(),
                image: "web:1".into(),
                etat,
                statut: String::new(),
                sante,
                cree: 0,
                labels: Labels::new(),
                reseaux: vec![],
                montages: vec![],
                ports: vec![],
            },
            commande: vec![],
            demarre_le: None,
            arrete_le: arrete_le.map(str::to_string),
            code_sortie: arrete_le.map(|_| 137),
            redemarrages,
            oom,
            politique_redemarrage: "always".into(),
            adresses: Default::default(),
            env: Environnement::default(),
        }
    }

    #[test]
    fn redemarrages_et_oom_detectes_par_difference() {
        let le = Utc::now();
        let d0 = detail(Etat::EnCours, None, 2, false, None);
        assert!(detecter(None, "web", &d0, le).is_empty());
        let s0 = Suivi::de(&d0);
        assert!(detecter(Some(&s0), "web", &d0, le).is_empty());
        let d1 = detail(Etat::EnCours, None, 3, false, None);
        let e = detecter(Some(&s0), "web", &d1, le);
        assert_eq!(e.len(), 1);
        assert_eq!(
            (e[0].genre, e[0].cible.as_str(), e[0].valeur),
            (GenreEvenement::Redemarrage, "service:web", Some(3.0))
        );
        let d2 = detail(Etat::Arrete, None, 3, true, Some("2026-12-02T10:00:00Z"));
        let e = detecter(Some(&Suivi::de(&d1)), "web", &d2, le);
        assert_eq!(
            e.iter().map(|e| e.genre).collect::<Vec<_>>(),
            [GenreEvenement::Oom]
        );
        assert_eq!(e[0].conteneur.as_deref(), Some("quai-web"));
        assert!(detecter(Some(&Suivi::de(&d2)), "web", &d2, le).is_empty());
        let d3 = detail(Etat::Arrete, None, 4, true, Some("2026-12-02T10:05:00Z"));
        let e = detecter(Some(&Suivi::de(&d2)), "web", &d3, le);
        assert_eq!(
            e.iter().map(|e| e.genre).collect::<Vec<_>>(),
            [GenreEvenement::Oom, GenreEvenement::Redemarrage]
        );
    }

    #[test]
    fn statut_d_un_service() {
        let d = |e, s| detail(e, s, 0, false, None);
        assert_eq!(statut(&[]), Statut::Absent);
        assert_eq!(statut(&[&d(Etat::Arrete, None)]), Statut::Arrete);
        assert_eq!(
            statut(&[&d(Etat::Arrete, None), &d(Etat::Redemarrage, None)]),
            Statut::Redemarrage
        );
        assert_eq!(
            statut(&[
                &d(Etat::EnCours, Some(Sante::Saine)),
                &d(Etat::Arrete, None)
            ]),
            Statut::EnCours
        );
        assert_eq!(
            statut(&[&d(Etat::EnCours, Some(Sante::Demarrage))]),
            Statut::Demarrage
        );
        assert_eq!(
            statut(&[
                &d(Etat::EnCours, Some(Sante::Saine)),
                &d(Etat::EnCours, Some(Sante::Malsaine))
            ]),
            Statut::Malsain
        );
    }
}
