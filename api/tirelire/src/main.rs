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
    commun::journal::initialiser("tirelire");
    let env = commun::env::Env::charger();
    let cfg = match tirelire::Config::from_env(|k| env.get(k)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let pool = PgPoolOptions::new()
        .max_connections(commun::env::connexions_max(&env))
        .connect_lazy(&cfg.database_url)?;
    tirelire::MIGRATIONS.run(&pool).await?;
    let port = cfg.port;
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))).await?;
    tracing::info!("tirelire sur :{port}");
    let etat = tirelire::AppState::new(cfg, pool);
    tirelire::chiffrement::migrer(etat.pool(), etat.coffre()).await?;
    tirelire::serve(listener, etat, arret()).await?;
    Ok(())
}
