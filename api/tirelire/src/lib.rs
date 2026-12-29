#![allow(clippy::result_large_err)]

pub mod banque;
pub mod categories;
pub mod chiffrement;
pub mod cmb;
pub mod config;
pub mod droits;
pub mod enablebanking;
pub mod etat;
pub mod extraction;
pub mod garde;
pub mod http;
pub use commun::session as identite;
pub mod import;
pub mod interne;
pub mod metriques;
pub mod mots;
pub mod normalisation;
pub mod pages;
pub mod personnes;
pub mod releves;
pub mod routes;

pub mod classement;
pub mod naf;
pub mod questions;
pub mod sirene;
#[cfg(test)]
mod tests_classement;

pub mod tableau;

pub mod abonnements;
pub mod depenses;
pub mod periodes;
#[cfg(test)]
mod tests_tableau;

#[cfg(test)]
mod tests_api;
#[cfg(test)]
mod tests_banque;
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
