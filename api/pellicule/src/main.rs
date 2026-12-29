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
    commun::journal::initialiser("pellicule");
    let env = commun::env::Env::charger();
    let cfg = match pellicule::Config::from_env(|k| env.get(k)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let pool = PgPoolOptions::new()
        .max_connections(commun::env::connexions_max(&env))
        .connect_lazy(&cfg.database_url)?;
    pellicule::MIGRATIONS.run(&pool).await?;
    if let Err(e) = sqlx::query("SELECT now() AT TIME ZONE $1")
        .bind(&cfg.fuseau)
        .execute(&pool)
        .await
    {
        eprintln!("FUSEAU invalide : {} ({e})", cfg.fuseau);
        std::process::exit(1);
    }
    let port = cfg.port;
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))).await?;
    tracing::info!("pellicule sur :{port}");
    tokio::fs::create_dir_all(&cfg.envois).await?;
    let etat = pellicule::AppState::new(cfg, pool);
    pellicule::serve(listener, etat, arret()).await?;
    Ok(())
}
