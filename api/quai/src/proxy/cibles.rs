use std::{net::IpAddr, time::Duration};

use axum::http::StatusCode;

use super::{aiguilleur::Drainage, controle::ErreurProxy, route};
use crate::{
    etat::AppState,
    http::Erreur,
    moteur::DetailConteneur,
    services::{Service, actions::conteneurs_du_service, depot},
};

impl From<ErreurProxy> for Erreur {
    fn from(e: ErreurProxy) -> Self {
        match e {
            ErreurProxy::Injoignable(m) => {
                tracing::warn!("quai-proxy : {m}");
                Erreur::new(
                    StatusCode::BAD_GATEWAY,
                    "proxy_unavailable",
                    "quai-proxy injoignable",
                )
            }
            ErreurProxy::Refus(m) => Erreur::conflit("proxy_refused", m),
        }
    }
}

pub fn adresse(d: &DetailConteneur, reseaux: &[String]) -> Option<IpAddr> {
    reseaux
        .iter()
        .filter_map(|r| d.adresses.get(r))
        .chain(d.adresses.values())
        .find_map(|a| a.parse().ok())
}

pub async fn adresse_du_service(state: &AppState, s: &Service) -> Result<Option<IpAddr>, Erreur> {
    let m = state.moteur();
    let en_cours: Vec<_> = conteneurs_du_service(m, &s.nom)
        .await?
        .into_iter()
        .filter(|c| c.etat.tourne())
        .collect();
    let [seul] = en_cours.as_slice() else {
        return Ok(None);
    };
    let d = m.inspecter(&seul.id).await?;
    Ok(adresse(&d, &s.definition.reseaux))
}

pub async fn basculer(state: &AppState, service: &str, cible: IpAddr) -> Result<(), Erreur> {
    route::ecrire_cible(state.base(), service, cible).await?;
    state.aiguillage().recharger().await?;
    tracing::info!("proxy : {service} basculé vers {cible}");
    Ok(())
}

pub async fn drainer(
    state: &AppState,
    ancienne: IpAddr,
    delai: Duration,
) -> Result<Drainage, Erreur> {
    Ok(state.aiguillage().drainer(ancienne, delai).await?)
}

pub async fn rafraichir(state: &AppState, service: &str) -> Result<Option<IpAddr>, Erreur> {
    if !route::services_routes(state.base())
        .await?
        .iter()
        .any(|s| s == service)
    {
        return Ok(None);
    }
    let s = depot::exiger(state.base(), service).await?;
    let Some(ip) = adresse_du_service(state, &s).await? else {
        return Ok(None);
    };
    if route::cible(state.base(), service).await? == Some(ip) {
        return Ok(None);
    }
    route::ecrire_cible(state.base(), service, ip).await?;
    if let Err(e) = state.aiguillage().recharger().await {
        tracing::warn!(
            "cible de {service} écrite, proxy non prévenu ({e}) : il la lira au prochain rechargement"
        );
    }
    tracing::info!("proxy : cible de {service} = {ip}");
    Ok(Some(ip))
}

pub async fn signaler(state: &AppState, service: &str) {
    if let Err(e) = rafraichir(state, service).await {
        tracing::warn!("cible de {service} non mise à jour : {}", e.message);
    }
}

pub async fn rafraichir_tout(state: &AppState) {
    let services = match route::services_routes(state.base()).await {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("cibles du proxy : {}", e.message);
            return;
        }
    };
    for s in services {
        signaler(state, &s).await;
    }
}
