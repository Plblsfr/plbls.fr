#![allow(clippy::result_large_err)]

pub mod activite;
pub mod arr;
pub mod arr_gestion;
pub mod badges;
pub mod bibliotheque;
pub mod catalogue;
pub mod config;
pub mod demandes;
pub mod droits;
pub mod etat;
pub mod ffprobe;
pub mod filtre;
pub mod flux;
pub mod garde;
pub mod gestion;
pub mod http;
pub use commun::session as identite;
pub mod images;
pub mod import_estompe;
pub mod interne;
pub mod intros;
pub mod lecture;
pub mod materiel;
pub mod progression;
pub mod push;
pub mod routes;
pub mod sablier;
pub mod sous_titres;
pub mod telechargements;
pub mod tmdb;
pub mod transcodage;
pub mod tvmaze;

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
    listener: TcpListener,
    state: AppState,
    arret: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    state.transcodeur().preparer().await;
    state.demarrer_taches();
    axum::serve(
        listener,
        routes::routeur(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(arret)
    .await
}
