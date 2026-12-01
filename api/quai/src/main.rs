use std::{os::fd::FromRawFd, sync::Arc};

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

fn quitter(e: impl std::fmt::Display) -> ! {
    eprintln!("{e}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let env = commun::env::Env::charger();
    let cfg = quai::Config::from_env(|k| env.get(k)).unwrap_or_else(|e| quitter(e));
    let base = quai::base::ouvrir(&cfg.base)
        .await
        .unwrap_or_else(|e| quitter(e));
    let moteur =
        quai::moteur::docker::MoteurDocker::connecter(&cfg.docker).unwrap_or_else(|e| quitter(e));
    let systemd = quai::ecoute_systemd(
        std::env::var("LISTEN_PID").ok().as_deref(),
        std::env::var("LISTEN_FDS").ok().as_deref(),
    )
    .unwrap_or_else(|e| quitter(e));
    let listener = match systemd {
        Some(fd) => {
            let l = unsafe { std::net::TcpListener::from_raw_fd(fd) };
            l.set_nonblocking(true)?;
            tracing::info!("quai sur la socket systemd {}", l.local_addr()?);
            tokio::net::TcpListener::from_std(l)?
        }
        None => {
            let l = tokio::net::TcpListener::bind(cfg.adresse).await?;
            tracing::info!("quai sur {}", cfg.adresse);
            l
        }
    };
    let state = quai::AppState::new(cfg, base, Arc::new(moteur));
    quai::serve(listener, state, arret()).await?;
    Ok(())
}
