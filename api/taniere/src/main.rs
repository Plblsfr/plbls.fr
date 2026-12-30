use std::net::{Ipv4Addr, SocketAddr};

use sqlx::postgres::PgPoolOptions;

async fn arret() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("signal SIGTERM");
    tokio::select! {
        () = ctrl_c => {},
        _ = term.recv() => {},
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    commun::journal::initialiser("taniere");
    let env = commun::env::Env::charger();
    let cfg = match taniere::Config::from_env(|k| env.get(k)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let pool = PgPoolOptions::new()
        .max_connections(commun::env::connexions_max(&env))
        .connect_lazy(&cfg.database_url)?;
    taniere::MIGRATIONS.run(&pool).await?;
    taniere::variables::prises(&pool, "taniere").await?;
    let (port, public) = (cfg.port, cfg.port_public);
    let ecouter =
        |port| tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)));
    let (prive, ouvert) = (ecouter(port).await?, ecouter(public).await?);
    tracing::info!("taniere sur :{port}, signalements de Plbls sur :{public}");
    let etat = taniere::AppState::new(cfg, pool);
    taniere::deploiement::reprendre(&etat).await?;
    tokio::spawn(taniere::essais::reprendre(etat.clone()));
    tokio::spawn(taniere::lecture::preparer(etat.clone()));
    taniere::serve(prive, ouvert, etat, arret()).await?;
    Ok(())
}
