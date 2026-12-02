use std::collections::BTreeMap;

use axum::extract::State;
use serde::Serialize;

use crate::{
    etat::AppState,
    http::{Reponse, ok},
    moteur::{Conteneur, Sante},
    services::{EtatVoulu, Service, actions::a_jour, depot, origine},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Genre {
    #[serde(rename = "missing")]
    Absent,
    #[serde(rename = "stopped")]
    Arrete,
    #[serde(rename = "unexpected_running")]
    InattenduEnCours,
    #[serde(rename = "outdated")]
    Divergent,
    #[serde(rename = "unhealthy")]
    Malsain,
    #[serde(rename = "duplicate")]
    Plusieurs,
    #[serde(rename = "orphan")]
    Orphelin,
    #[serde(rename = "legacy_running")]
    Origine,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ecart {
    #[serde(rename = "kind")]
    pub genre: Genre,
    pub service: Option<String>,
    #[serde(rename = "container")]
    pub conteneur: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rapport {
    #[serde(rename = "checked_at")]
    pub le: String,
    pub services: usize,
    #[serde(rename = "managed_containers")]
    pub geres: usize,
    #[serde(rename = "ignored_containers")]
    pub ignores: usize,
    #[serde(rename = "legacy_containers")]
    pub origine: usize,
    #[serde(rename = "drifts")]
    pub ecarts: Vec<Ecart>,
}

fn ecart(genre: Genre, service: Option<&str>, conteneur: Option<&str>, message: String) -> Ecart {
    Ecart {
        genre,
        service: service.map(str::to_string),
        conteneur: conteneur.map(str::to_string),
        message,
    }
}

pub fn comparer(
    services: &[Service],
    conteneurs: &[Conteneur],
    empreintes: &BTreeMap<String, String>,
) -> Rapport {
    let geres: Vec<&Conteneur> = conteneurs
        .iter()
        .filter(|c| c.gere() && !c.ephemere())
        .collect();
    let mut par_service: BTreeMap<&str, Vec<&Conteneur>> = BTreeMap::new();
    let mut ecarts = vec![];
    let d_origine = conteneurs
        .iter()
        .filter(|c| origine::service_de(services, c).is_some())
        .count();
    for c in &geres {
        match c.service() {
            Some(s) if services.iter().any(|x| x.nom == s) => {
                par_service.entry(s).or_default().push(c);
            }
            s => ecarts.push(ecart(
                Genre::Orphelin,
                s,
                Some(&c.nom),
                format!("conteneur {} étiqueté Quai sans service en base", c.nom),
            )),
        }
    }
    for s in services {
        let nom = s.nom.as_str();
        let cs = par_service.get(nom).cloned().unwrap_or_default();
        let en_cours: Vec<&&Conteneur> = cs.iter().filter(|c| c.etat.tourne()).collect();
        let anciens = origine::d_origine(s, conteneurs);
        for c in anciens.iter().filter(|c| c.etat.tourne()) {
            let message = match (s.etat_voulu, en_cours.is_empty()) {
                (EtatVoulu::Arrete, true) => format!(
                    "{nom} est encore servi par son conteneur d'origine {} (Compose), Quai à l'arrêt",
                    c.nom
                ),
                (EtatVoulu::Demarre, true) => format!(
                    "{nom} est servi par son conteneur d'origine {} (Compose), aucun conteneur Quai ne tourne",
                    c.nom
                ),
                (_, false) => format!(
                    "le conteneur d'origine {} (Compose) tourne à côté de celui de Quai pour {nom}",
                    c.nom
                ),
            };
            ecarts.push(ecart(Genre::Origine, Some(nom), Some(&c.nom), message));
        }
        let servi_ailleurs = anciens.iter().any(|c| c.etat.tourne());
        match s.etat_voulu {
            EtatVoulu::Demarre if cs.is_empty() && servi_ailleurs => {}
            EtatVoulu::Demarre if cs.is_empty() => ecarts.push(ecart(
                Genre::Absent,
                Some(nom),
                None,
                format!("aucun conteneur pour {nom}, censé tourner"),
            )),
            EtatVoulu::Demarre if en_cours.is_empty() => ecarts.push(ecart(
                Genre::Arrete,
                Some(nom),
                None,
                format!("{nom} est arrêté, censé tourner"),
            )),
            EtatVoulu::Arrete => {
                for c in &en_cours {
                    ecarts.push(ecart(
                        Genre::InattenduEnCours,
                        Some(nom),
                        Some(&c.nom),
                        format!("{} tourne alors que {nom} est censé être arrêté", c.nom),
                    ));
                }
            }
            EtatVoulu::Demarre => {}
        }
        if en_cours.len() > 1 {
            ecarts.push(ecart(
                Genre::Plusieurs,
                Some(nom),
                None,
                format!("{} conteneurs de {nom} tournent", en_cours.len()),
            ));
        }
        for c in &cs {
            if !a_jour(s, c, empreintes.get(nom).map(String::as_str)) {
                ecarts.push(ecart(
                    Genre::Divergent,
                    Some(nom),
                    Some(&c.nom),
                    format!("{} ne correspond plus à la définition de {nom}", c.nom),
                ));
            }
            if c.etat.tourne() && c.sante == Some(Sante::Malsaine) {
                ecarts.push(ecart(
                    Genre::Malsain,
                    Some(nom),
                    Some(&c.nom),
                    format!("{} est en échec de healthcheck", c.nom),
                ));
            }
        }
    }
    Rapport {
        le: chrono::Utc::now().to_rfc3339(),
        services: services.len(),
        geres: geres.len(),
        ignores: conteneurs.len() - geres.len() - d_origine,
        origine: d_origine,
        ecarts,
    }
}

pub async fn calculer(state: &AppState) -> Result<Rapport, crate::http::Erreur> {
    let services = depot::lister(state.base()).await?;
    let conteneurs = state.moteur().conteneurs().await?;
    let empreintes = crate::services::http::empreintes(state).await;
    let r = comparer(&services, &conteneurs, &empreintes);
    state.garder_rapport(r.clone());
    Ok(r)
}

pub async fn tour(state: &AppState) {
    let avant = state.dernier_rapport().map(|r| r.ecarts);
    match calculer(state).await {
        Ok(r) if avant.as_ref() != Some(&r.ecarts) => {
            for e in &r.ecarts {
                tracing::warn!("écart : {}", e.message);
            }
            if r.ecarts.is_empty() {
                tracing::info!("aucun écart entre la base et Docker");
            }
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("réconciliation impossible : {}", e.message),
    }
    crate::proxy::cibles::rafraichir_tout(state).await;
}

pub async fn relancer_apres_demarrage(
    state: &AppState,
) -> Result<Vec<String>, crate::http::Erreur> {
    let m = state.moteur();
    let conteneurs = m.conteneurs().await?;
    let mut relances = vec![];
    let mut services = depot::lister(state.base()).await?;
    let ordre = crate::services::dependances::ordre_global(&services);
    services.sort_by_key(|s| ordre.iter().position(|n| n == &s.nom));
    for s in services {
        if s.etat_voulu != EtatVoulu::Demarre {
            continue;
        }
        let cs: Vec<&Conteneur> = conteneurs
            .iter()
            .filter(|c| c.gere() && !c.ephemere() && c.service() == Some(s.nom.as_str()))
            .collect();
        if cs.iter().any(|c| c.etat.tourne()) {
            continue;
        }
        let Some(c) = cs.iter().max_by_key(|c| c.cree) else {
            continue;
        };
        if let Err(e) = crate::services::dependances::assurer(state, &s).await {
            tracing::warn!("{} non relancé : {}", c.nom, e.message);
            continue;
        }
        match m.demarrer(&c.id).await {
            Ok(()) => {
                tracing::info!("{} relancé : {} était arrêté, censé tourner", c.nom, s.nom);
                crate::proxy::cibles::signaler(state, &s.nom).await;
                relances.push(c.nom.clone());
            }
            Err(e) => tracing::warn!("{} non relancé : {e}", c.nom),
        }
    }
    Ok(relances)
}

pub async fn lire(State(state): State<AppState>) -> Reponse {
    Ok(ok(&calculer(&state).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        moteur::{Etat, LABEL_EPHEMERE, LABEL_SERVICE, Labels},
        services::{exemple, labels_service},
    };

    fn service(nom: &str, voulu: EtatVoulu) -> Service {
        Service {
            nom: nom.into(),
            definition: exemple(),
            etat_voulu: voulu,
            cree_le: String::new(),
            modifie_le: String::new(),
        }
    }

    fn conteneur(nom: &str, labels: Labels, etat: Etat) -> Conteneur {
        Conteneur {
            id: format!("id-{nom}"),
            nom: nom.into(),
            image: "x".into(),
            etat,
            statut: String::new(),
            sante: None,
            cree: 0,
            labels,
            reseaux: vec![],
            montages: vec![],
            ports: vec![],
        }
    }

    fn genres(r: &Rapport) -> Vec<(Genre, Option<&str>, Option<&str>)> {
        r.ecarts
            .iter()
            .map(|e| (e.genre, e.service.as_deref(), e.conteneur.as_deref()))
            .collect()
    }

    #[test]
    fn aucun_ecart_quand_tout_correspond() {
        let s = service("web", EtatVoulu::Demarre);
        let c = conteneur(
            "quai-web",
            labels_service("web", &s.definition, None),
            Etat::EnCours,
        );
        let externe = conteneur("traefik", Labels::new(), Etat::EnCours);
        let r = comparer(
            &[s, service("cron", EtatVoulu::Arrete)],
            &[c, externe],
            &BTreeMap::new(),
        );
        assert!(r.ecarts.is_empty(), "{:?}", r.ecarts);
        assert_eq!((r.services, r.geres, r.ignores), (2, 1, 1));
    }

    #[test]
    fn ecarts_detectes() {
        let web = service("web", EtatVoulu::Demarre);
        let api = service("api", EtatVoulu::Demarre);
        let cron = service("cron", EtatVoulu::Arrete);
        let base = service("base", EtatVoulu::Demarre);
        let mut ancien = base.definition.clone();
        ancien.tag = "0.9".into();
        let mut malade = conteneur(
            "quai-base",
            labels_service("base", &ancien, None),
            Etat::EnCours,
        );
        malade.sante = Some(Sante::Malsaine);
        let mut double = conteneur(
            "quai-base-vert",
            labels_service("base", &base.definition, None),
            Etat::EnCours,
        );
        double.sante = Some(Sante::Saine);
        let conteneurs = [
            conteneur(
                "quai-api",
                labels_service("api", &api.definition, None),
                Etat::Arrete,
            ),
            conteneur(
                "quai-cron",
                labels_service("cron", &cron.definition, None),
                Etat::EnCours,
            ),
            malade,
            double,
            conteneur(
                "quai-perdu",
                Labels::from([(LABEL_SERVICE.to_string(), "perdu".to_string())]),
                Etat::Arrete,
            ),
            conteneur("postgres", Labels::new(), Etat::Arrete),
        ];
        let r = comparer(&[web, api, cron, base], &conteneurs, &BTreeMap::new());
        assert_eq!(
            genres(&r),
            [
                (Genre::Orphelin, Some("perdu"), Some("quai-perdu")),
                (Genre::Absent, Some("web"), None),
                (Genre::Arrete, Some("api"), None),
                (Genre::InattenduEnCours, Some("cron"), Some("quai-cron")),
                (Genre::Plusieurs, Some("base"), None),
                (Genre::Divergent, Some("base"), Some("quai-base")),
                (Genre::Malsain, Some("base"), Some("quai-base")),
            ]
        );
        assert_eq!(r.ignores, 1);
        assert!(
            !r.ecarts
                .iter()
                .any(|e| e.conteneur.as_deref() == Some("postgres"))
        );
    }

    #[test]
    fn conteneur_ephemere_de_sauvegarde_ignore() {
        let ephemere = conteneur(
            "quai-sauvegarde-1a2b",
            Labels::from([(LABEL_EPHEMERE.to_string(), "sauvegarde".to_string())]),
            Etat::EnCours,
        );
        let r = comparer(&[], &[ephemere], &BTreeMap::new());
        assert!(r.ecarts.is_empty(), "{:?}", r.ecarts);
        assert_eq!((r.geres, r.ignores), (0, 1));
    }
}
