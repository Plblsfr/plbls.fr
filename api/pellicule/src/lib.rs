#![allow(clippy::result_large_err)]

pub mod albums;
pub mod analyse;
pub mod chiffrement;
pub mod config;
pub mod corbeille;
pub mod droits;
pub mod envois;
pub mod etat;
pub mod garde;
pub mod http;
pub use commun::session as identite;
pub mod interne;
pub mod lecture;
pub mod lieux;
pub mod medias;
pub mod objets;
pub mod recherche;
pub mod retouche;
pub mod routes;
pub mod stockage;
pub mod synchro;
pub mod traitement;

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
    state.demarrer_taches();
    axum::serve(
        listener,
        routes::routeur(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(arret)
    .await
}
