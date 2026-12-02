use std::net::IpAddr;

use axum::extract::{Path, State};
use serde_json::{Value, json};

use super::{EtatVoulu, Service, Strategie, actions, depot};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, ok},
    journal,
    moteur::{Conteneur, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Moteur, Resultat},
    proxy::{cibles, route},
};

pub fn est_d_origine(s: &Service, c: &Conteneur) -> bool {
    !c.gere()
        && s.definition.origine.as_ref().is_some_and(|o| {
            c.labels.get(LABEL_PROJET_COMPOSE) == Some(&o.projet)
                && c.labels.get(LABEL_SERVICE_COMPOSE) == Some(&o.service)
        })
}

pub fn d_origine<'a>(s: &Service, conteneurs: &'a [Conteneur]) -> Vec<&'a Conteneur> {
    conteneurs.iter().filter(|c| est_d_origine(s, c)).collect()
}

pub fn service_de<'a>(services: &'a [Service], c: &Conteneur) -> Option<&'a str> {
    services
        .iter()
        .find(|s| est_d_origine(s, c))
        .map(|s| s.nom.as_str())
}

pub async fn conteneurs(m: &dyn Moteur, s: &Service) -> Resultat<Vec<Conteneur>> {
    if s.definition.origine.is_none() {
        return Ok(vec![]);
    }
    Ok(m.conteneurs()
        .await?
        .into_iter()
        .filter(|c| est_d_origine(s, c))
        .collect())
}

pub fn resume(c: &Conteneur) -> Value {
    json!({
        "id": c.id,
        "name": c.nom,
        "image": c.image,
        "state": c.etat,
        "status": c.statut,
        "health": c.sante,
        "created": c.cree,
    })
}

pub fn sans_origine(s: &Service) -> Erreur {
    let quoi = s.definition.origine.as_ref().map_or_else(
        || "le service n'a pas d'origine Compose (origin)".to_string(),
        |o| format!("aucun conteneur Compose {}/{}", o.projet, o.service),
    );
    Erreur::conflit(
        "no_legacy_container",
        format!("{} : pas de conteneur d'origine ({quoi})", s.nom),
    )
}

pub async fn exiger(m: &dyn Moteur, s: &Service) -> Result<Vec<Conteneur>, Erreur> {
    let cs = conteneurs(m, s).await?;
    if cs.is_empty() {
        return Err(sans_origine(s));
    }
    Ok(cs)
}

async fn cible_origine(state: &AppState, s: &Service) -> Result<Option<IpAddr>, Erreur> {
    if !route::services_routes(state.base()).await?.contains(&s.nom) {
        return Ok(None);
    }
    let m = state.moteur();
    let Some(c) = conteneurs(m, s)
        .await?
        .into_iter()
        .find(|c| c.etat.tourne())
    else {
        return Ok(None);
    };
    let d = m.inspecter(&c.id).await?;
    let Some(ip) = cibles::adresse(&d, &s.definition.reseaux) else {
        return Ok(None);
    };
    match cibles::basculer(state, &s.nom, ip).await {
        Ok(()) => {}
        Err(e) if e.code == "proxy_unavailable" => {}
        Err(e) => return Err(e),
    }
    Ok(Some(ip))
}

async fn rendre_a_l_origine(state: &AppState, s: &Service) -> Result<Value, Erreur> {
    let m = state.moteur();
    let origine = exiger(m, s).await?;
    let quai = actions::conteneurs_du_service(m, &s.nom).await?;
    let delai = s.definition.delai_arret();
    let mut demarres = vec![];
    let mut arretes = vec![];
    let mut retires = vec![];
    let rendre_quai = async |arretes: &mut Vec<String>, retires: &mut Vec<String>| {
        for c in &quai {
            if c.etat.tourne() {
                m.arreter(&c.id, delai).await?;
                arretes.push(c.nom.clone());
            }
            if m.supprimer(&c.id, false).await.is_err() {
                m.supprimer(&c.id, true).await?;
            }
            retires.push(c.nom.clone());
        }
        Ok::<_, Erreur>(())
    };
    let demarrer_origine = async |demarres: &mut Vec<String>| {
        for c in origine.iter().filter(|c| !c.etat.tourne()) {
            m.demarrer(&c.id).await?;
            demarres.push(c.nom.clone());
        }
        Ok::<_, Erreur>(())
    };
    let cible = match s.definition.strategie {
        Strategie::BleuVert => {
            demarrer_origine(&mut demarres).await?;
            let cible = cible_origine(state, s).await?;
            rendre_quai(&mut arretes, &mut retires).await?;
            cible
        }
        Strategie::Recreation => {
            rendre_quai(&mut arretes, &mut retires).await?;
            demarrer_origine(&mut demarres).await?;
            cible_origine(state, s).await?
        }
    };
    depot::regler_etat_voulu(state.base(), &s.nom, EtatVoulu::Arrete).await?;
    Ok(json!({
        "stopped": arretes,
        "removed": retires,
        "legacy_started": demarres,
        "proxy_target": cible.map(|ip| ip.to_string()),
    }))
}

async fn liberer(state: &AppState, s: &Service) -> Result<Value, Erreur> {
    let m = state.moteur();
    let origine = exiger(m, s).await?;
    if let Some(c) = origine.iter().find(|c| c.etat.tourne()) {
        return Err(Erreur::conflit(
            "legacy_running",
            format!(
                "le conteneur d'origine {} tourne : reprendre le service d'abord (takeover)",
                c.nom
            ),
        ));
    }
    let mut retires = vec![];
    for c in &origine {
        m.supprimer(&c.id, false).await?;
        retires.push(c.nom.clone());
    }
    Ok(json!({ "legacy_removed": retires }))
}

async fn agir(state: AppState, p: Personne, nom: String, action: &'static str) -> Reponse {
    let r = async {
        let s = depot::exiger(state.base(), &nom).await?;
        let _garde = state
            .verrou(&nom)
            .try_lock_owned()
            .map_err(|_| crate::deploiement::occupe(&nom))?;
        match action {
            "service.handback" => rendre_a_l_origine(&state, &s).await,
            _ => liberer(&state, &s).await,
        }
    }
    .await;
    let details = r.as_ref().cloned().unwrap_or_else(|_| json!({}));
    journal::noter(
        state.base(),
        &p,
        action,
        &format!("service:{nom}"),
        details,
        &r,
    )
    .await;
    let detail = r?;
    let mut v = super::http::vue(&state, &nom).await?;
    v["action"] = detail;
    Ok(ok(&v))
}

pub async fn rendre(State(s): State<AppState>, p: Personne, Path(nom): Path<String>) -> Reponse {
    agir(s, p, nom, "service.handback").await
}

pub async fn liberer_origine(
    State(s): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    agir(s, p, nom, "service.release_origin").await
}
