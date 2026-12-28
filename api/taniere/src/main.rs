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
        .max_connections(10)
        .connect_lazy(&cfg.database_url)?;
    taniere::MIGRATIONS.run(&pool).await?;
    let port = cfg.port;
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))).await?;
    tracing::info!("taniere sur :{port}");
    let etat = taniere::AppState::new(cfg, pool);
    taniere::serve(listener, etat, arret()).await?;
    Ok(())
}
