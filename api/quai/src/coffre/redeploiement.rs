use std::{future::Future, pin::Pin};

use serde_json::{Value, json};

use super::injection;
use crate::{
    etat::AppState,
    garde::Personne,
    http::Erreur,
    journal,
    services::{EtatVoulu, actions, depot},
};

pub type Fut<'a> = Pin<Box<dyn Future<Output = Result<Value, Erreur>> + Send + 'a>>;

pub trait Redeployeur: Send + Sync {
    fn redeployer<'a>(&'a self, state: &'a AppState, p: &'a Personne, service: &'a str) -> Fut<'a>;
}

pub struct ParRecreation;

impl Redeployeur for ParRecreation {
    fn redeployer<'a>(
        &'a self,
        state: &'a AppState,
        _p: &'a Personne,
        service: &'a str,
    ) -> Fut<'a> {
        Box::pin(async move {
            let verrou = state.verrou(service);
            let _garde = verrou.lock().await;
            let s = depot::exiger(state.base(), service).await?;
            let m = state.moteur();
            if s.etat_voulu == EtatVoulu::Arrete {
                let mut retires = vec![];
                for c in actions::conteneurs_du_service(m, service).await? {
                    if !c.etat.tourne() {
                        m.supprimer(&c.id, false).await?;
                        retires.push(c.nom);
                    }
                }
                return Ok(json!({ "mode": "removed_stopped", "removed": retires }));
            }
            let ajouts = injection::ajouts(state, &s).await?;
            let arretes = actions::arreter(m, &s).await?;
            let retires = actions::retirer_conteneurs(m, service).await?;
            let auth = crate::registre::identifiants_pour(state, &s.definition.image).await;
            let demarres = actions::demarrer(m, &s, &ajouts, auth.as_ref()).await?;
            crate::proxy::cibles::signaler(state, service).await;
            Ok(json!({
                "mode": "recreated",
                "stopped": arretes["stopped"],
                "removed": retires,
                "started": demarres["started"],
            }))
        })
    }
}

pub async fn redeployer_tous(
    r: &dyn Redeployeur,
    state: &AppState,
    p: &Personne,
    services: &[String],
) -> Vec<Value> {
    let mut sortie = vec![];
    for s in services {
        let issue = r.redeployer(state, p, s).await;
        journal::noter(
            state.base(),
            p,
            "service.recreate",
            &format!("service:{s}"),
            issue.as_ref().cloned().unwrap_or_else(|_| json!({})),
            &issue,
        )
        .await;
        sortie.push(match issue {
            Ok(detail) => json!({ "service": s, "result": "ok", "detail": detail }),
            Err(e) => {
                json!({ "service": s, "result": "failed", "error": e.code, "message": e.message })
            }
        });
    }
    sortie
}
