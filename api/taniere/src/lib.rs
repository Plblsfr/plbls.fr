#![allow(clippy::result_large_err)]

pub mod appareils;
pub mod attente;
pub mod composes;
pub mod config;
pub mod coolify;
pub mod deploiement;
pub mod depot;
pub mod entree;
pub mod essais;
pub mod etat;
pub mod http;
pub mod interne;
pub mod lecture;
pub mod postgres;
pub mod relais;
pub mod routes;
pub mod sauvegardes;
pub mod serveurs;
pub mod services;
pub mod signalements;
pub mod terminal;
pub mod variables;
pub mod verrou;

#[cfg(test)]
mod tests_api;
#[cfg(test)]
mod testutil;

use std::net::SocketAddr;

use tokio::net::TcpListener;

pub use config::Config;
pub use etat::AppState;

pub static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate::Migrator {
    ignore_missing: true,
    ..sqlx::migrate!("./migrations")
};

pub async fn serve(
    prive: TcpListener,
    public: TcpListener,
    state: AppState,
    arret: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let (fin, finie) = tokio::sync::watch::channel(());
    let servir = |ecoute: TcpListener, routeur: axum::Router| {
        let mut finie = finie.clone();
        axum::serve(
            ecoute,
            routeur.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            finie.changed().await.ok();
        })
        .into_future()
    };
    tokio::spawn(async move {
        arret.await;
        drop(fin);
    });
    tokio::try_join!(
        servir(prive, routes::routeur(state.clone())),
        servir(public, routes::routeur_public(state)),
    )?;
    Ok(())
}
