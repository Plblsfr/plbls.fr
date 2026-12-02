use std::collections::BTreeMap;

use axum::{
    body::Bytes,
    extract::{Path, State},
};
use serde_json::{Value, json};

use super::{
    cibles,
    route::{self, Definition, Route},
};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
};

fn vue(r: &Route, cibles: &BTreeMap<String, std::net::IpAddr>) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or_default();
    v["target"] = json!(cibles.get(&r.definition.service).map(|ip| ip.to_string()));
    v
}

fn definition(corps: &[u8]) -> Result<Definition, Erreur> {
    let mut d: Definition = serde_json::from_value(lire_json::<Value>(corps)?)
        .map_err(|e| Erreur::invalide(format!("route : {e}")))?;
    d.normaliser();
    d.valider().map_err(Erreur::invalide)?;
    Ok(d)
}

fn details(d: &Definition) -> Value {
    json!({
        "domain": d.domaine,
        "path_prefix": d.prefixe,
        "service": d.service,
        "port": d.port,
    })
}

async fn apres_changement(state: &AppState, service: &str) -> Result<Value, Erreur> {
    cibles::signaler(state, service).await;
    let recharge = match state.aiguillage().recharger().await {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!("{e} : la route sera lue au prochain rechargement");
            false
        }
    };
    Ok(json!(recharge))
}

pub async fn lister(State(state): State<AppState>) -> Reponse {
    let routes = route::lister(state.base()).await?;
    let c = route::cibles(state.base()).await?;
    Ok(ok(&json!({
        "routes": routes.iter().map(|r| vue(r, &c)).collect::<Vec<_>>(),
    })))
}

pub async fn lire(State(state): State<AppState>, Path(id): Path<i64>) -> Reponse {
    let r = route::exiger(state.base(), id).await?;
    Ok(ok(&vue(&r, &route::cibles(state.base()).await?)))
}

pub async fn creer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let d = definition(&corps)?;
        route::creer(state.base(), &d).await
    }
    .await;
    let (cible, det) = match &r {
        Ok(x) => (format!("route:{}", x.id), details(&x.definition)),
        Err(_) => ("route:?".to_string(), json!({})),
    };
    journal::noter(state.base(), &p, "route.create", &cible, det, &r).await;
    let r = r?;
    let recharge = apres_changement(&state, &r.definition.service).await?;
    let mut v = vue(&r, &route::cibles(state.base()).await?);
    v["proxy_reloaded"] = recharge;
    Ok(cree(&v))
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let d = definition(&corps)?;
        route::remplacer(state.base(), id, &d).await
    }
    .await;
    let det = r
        .as_ref()
        .map(|x| details(&x.definition))
        .unwrap_or_else(|_| json!({}));
    journal::noter(
        state.base(),
        &p,
        "route.update",
        &format!("route:{id}"),
        det,
        &r,
    )
    .await;
    let r = r?;
    let recharge = apres_changement(&state, &r.definition.service).await?;
    let mut v = vue(&r, &route::cibles(state.base()).await?);
    v["proxy_reloaded"] = recharge;
    Ok(ok(&v))
}

pub async fn supprimer(State(state): State<AppState>, p: Personne, Path(id): Path<i64>) -> Reponse {
    let r = route::supprimer(state.base(), id).await;
    let det = r
        .as_ref()
        .map(|x| details(&x.definition))
        .unwrap_or_else(|_| json!({}));
    journal::noter(
        state.base(),
        &p,
        "route.delete",
        &format!("route:{id}"),
        det,
        &r,
    )
    .await;
    let r = r?;
    apres_changement(&state, &r.definition.service).await?;
    Ok(sans_contenu())
}
