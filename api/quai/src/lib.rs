#![allow(clippy::result_large_err)]

pub mod adoption;
pub mod alertes;
pub mod base;
pub mod coffre;
pub mod config;
pub mod console;
pub mod deploiement;
pub mod dns;
pub mod droits;
pub mod etat;
pub mod garde;
pub mod http;
pub mod identite;
pub mod import;
pub mod interne;
pub mod journal;
pub mod journaux;
pub mod maj;
pub mod metriques;
pub mod moteur;
pub mod proxy;
pub mod reconciliation;
pub mod registre;
pub mod ressources;
pub mod routes;
pub mod sauvegarde;
pub mod services;
pub mod sondes;
pub mod systemd;

#[cfg(test)]
mod tests_api;
#[cfg(test)]
mod testutil;

use std::net::SocketAddr;

use tokio::net::TcpListener;

pub use config::Config;
pub use etat::AppState;

pub async fn serve(
    listener: TcpListener,
    state: AppState,
    arret: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    alertes::estompe::brancher(&state);
    state.demarrer_taches();
    axum::serve(
        listener,
        routes::routeur(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(arret)
    .await
}

pub fn ecoute_systemd(
    listen_pid: Option<&str>,
    listen_fds: Option<&str>,
) -> Result<Option<std::os::fd::RawFd>, String> {
    let Some(n) = listen_fds else {
        return Ok(None);
    };
    if let Some(pid) = listen_pid
        && pid.parse::<u32>().ok() != Some(std::process::id())
    {
        return Ok(None);
    }
    match n.parse::<u32>() {
        Ok(1) => Ok(Some(3)),
        _ => Err(format!(
            "LISTEN_FDS={n} : une seule socket attendue (quai.socket)"
        )),
    }
}
