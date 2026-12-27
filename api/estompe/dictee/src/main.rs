use std::net::{Ipv4Addr, SocketAddr};

use dictee::{
    moteur::Moteur,
    serveur::{Config, Etat, routeur},
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let env = commun::env::Env::charger();
    let c = Config::from_env(|k| env.get(k)).map_err(anyhow::Error::msg)?;
    let moteur =
        Moteur::charger(&c.bibliotheques, &c.modele, c.fils).map_err(anyhow::Error::msg)?;
    let ecoute =
        tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, c.port))).await?;
    tracing::info!("dictée sur :{}", c.port);
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    axum::serve(ecoute, routeur(Etat::depuis(moteur, &c)))
        .with_graceful_shutdown(async move {
            term.recv().await;
        })
        .await?;
    Ok(())
}
