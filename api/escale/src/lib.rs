#![allow(clippy::result_large_err)]

mod alertes;
mod calcul;
mod carburant;
mod carte_routiere;
mod chronologie;
pub mod config;
pub mod droits;
pub mod etat;
pub mod garde;
mod geo;
mod hebergements;
mod heure;
pub mod http;
pub use commun::session as identite;
mod import;
pub mod interne;
mod meteo;
mod modele;
mod nuit;
mod outils;
mod partage;
mod peage;
mod recherche;
pub mod reglages;
pub mod routes;
mod statistiques;
mod trafic;
mod valhalla;
mod voyages;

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
    listener: TcpListener,
    state: AppState,
    arret: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    state.demarrer_taches();
    axum::serve(
        listener,
        routes::routeur(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(arret)
    .await
}
