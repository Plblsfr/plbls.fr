use serde_json::json;

use super::{Auteur, Demande, Genre, Resultat, Version, lancer};
use crate::{
    coffre::redeploiement::{Fut, ParRecreation, Redeployeur},
    etat::AppState,
    garde::Personne,
    http::Erreur,
    moteur::digest_de,
    services::{EtatVoulu, Strategie, actions, depot},
};

pub struct ParStrategie;

async fn version_en_place(state: &AppState, service: &str, image: &str, tag: &str) -> Version {
    let m = state.moteur();
    let epinglee = actions::conteneurs_du_service(m, service)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.etat.tourne() && c.image.contains('@'))
        .map(|c| digest_de(&c.image).to_string())
        .next();
    let digest = match epinglee {
        Some(d) => Some(d),
        None => m
            .epingler(image, tag)
            .await
            .ok()
            .map(|r| digest_de(&r).to_string()),
    };
    Version {
        image: image.into(),
        tag: tag.into(),
        digest,
    }
}

impl Redeployeur for ParStrategie {
    fn redeployer<'a>(&'a self, state: &'a AppState, p: &'a Personne, service: &'a str) -> Fut<'a> {
        Box::pin(async move {
            let s = depot::exiger(state.base(), service).await?;
            if s.definition.strategie != Strategie::BleuVert || s.etat_voulu != EtatVoulu::Demarre {
                return ParRecreation.redeployer(state, p, service).await;
            }
            let garde = state.verrou(service).lock_owned().await;
            let version =
                version_en_place(state, service, &s.definition.image, &s.definition.tag).await;
            let (d, tache) = lancer(
                state,
                garde,
                Demande {
                    genre: Genre::Deploiement,
                    service: service.into(),
                    version,
                    auteur: Auteur::from(p),
                    retour_de: None,
                },
            )
            .await?;
            let fin = tache.await.map_err(|_| Erreur::interne())?;
            if fin.resultat == Resultat::Reussi {
                Ok(json!({ "mode": "blue_green", "deployment": d.id }))
            } else {
                Err(Erreur::conflit(
                    "deployment_failed",
                    format!("déploiement {} : {}", d.id, fin.message.unwrap_or_default()),
                ))
            }
        })
    }
}
