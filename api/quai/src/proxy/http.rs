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
    dns::service::{self as dns, CorpsDns},
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
};

struct Contexte {
    cibles: BTreeMap<String, std::net::IpAddr>,
    dns: BTreeMap<String, bool>,
}

async fn contexte(state: &AppState) -> Result<Contexte, Erreur> {
    Ok(Contexte {
        cibles: route::cibles(state.base()).await?,
        dns: crate::dns::depot::domaines(state.base()).await?,
    })
}

fn vue(r: &Route, c: &Contexte) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or_default();
    v["target"] = json!(c.cibles.get(&r.definition.service).map(|ip| ip.to_string()));
    v["dns"] = match c.dns.get(&r.definition.domaine) {
        Some(p) => json!({"managed": true, "proxied": p}),
        None => Value::Null,
    };
    v
}

fn definition(corps: &[u8]) -> Result<(Definition, Option<CorpsDns>), Erreur> {
    let mut brut = lire_json::<Value>(corps)?;
    let dns = match brut.as_object_mut().and_then(|o| o.remove("dns")) {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            serde_json::from_value::<CorpsDns>(v)
                .map_err(|e| Erreur::invalide(format!("dns : {e}")))?,
        ),
    };
    let mut d: Definition =
        serde_json::from_value(brut).map_err(|e| Erreur::invalide(format!("route : {e}")))?;
    d.normaliser();
    d.valider().map_err(Erreur::invalide)?;
    Ok((d, dns))
}

async fn avec_dns(state: &AppState, p: &Personne, domaine: &str, corps: CorpsDns) -> Value {
    let (r, avertissements) = dns::appliquer(state, p, domaine, corps).await;
    match r {
        Ok(a) => json!({"result": a.resultat, "message": null, "warnings": a.avertissements}),
        Err(e) => {
            let resultat = match e.code {
                "dns_record_unmanaged" => "needs_confirm",
                "dns_not_configured" => "not_configured",
                _ => "error",
            };
            json!({"result": resultat, "message": e.message, "warnings": avertissements})
        }
    }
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
    let c = contexte(&state).await?;
    Ok(ok(&json!({
        "routes": routes.iter().map(|r| vue(r, &c)).collect::<Vec<_>>(),
    })))
}

pub async fn lire(State(state): State<AppState>, Path(id): Path<i64>) -> Reponse {
    let r = route::exiger(state.base(), id).await?;
    Ok(ok(&vue(&r, &contexte(&state).await?)))
}

pub async fn creer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let mut dns = None;
    let r = async {
        let (d, x) = definition(&corps)?;
        dns = x;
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
    let issue = match dns {
        Some(c) => Some(avec_dns(&state, &p, &r.definition.domaine, c).await),
        None => None,
    };
    let mut v = vue(&r, &contexte(&state).await?);
    v["proxy_reloaded"] = recharge;
    if let Some(mut i) = issue {
        i["managed"] = json!(v["dns"]["managed"].as_bool().unwrap_or(false));
        i["proxied"] = json!(v["dns"]["proxied"].as_bool().unwrap_or(false));
        v["dns"] = i;
    }
    Ok(cree(&v))
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let mut dns = None;
    let r = async {
        let (d, x) = definition(&corps)?;
        dns = x;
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
    let issue = match dns {
        Some(c) => Some(avec_dns(&state, &p, &r.definition.domaine, c).await),
        None => None,
    };
    let mut v = vue(&r, &contexte(&state).await?);
    v["proxy_reloaded"] = recharge;
    if let Some(mut i) = issue {
        i["managed"] = json!(v["dns"]["managed"].as_bool().unwrap_or(false));
        i["proxied"] = json!(v["dns"]["proxied"].as_bool().unwrap_or(false));
        v["dns"] = i;
    }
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
