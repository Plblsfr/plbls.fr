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

const USAGE_CONSOLE: &str = "usage :\n  quai console jeton <chemin>\n  quai console ouvrir [--duree 1h] [<chemin>]\n  quai console fermer [<chemin>]\n<chemin> : fichier du jeton (QUAI_CONSOLE_TOKEN_FILE, par défaut /etc/quai/console.hash)";

fn chemin_jeton(arg: Option<&String>) -> Result<std::path::PathBuf, String> {
    let chemin = match arg {
        Some(a) => a.clone(),
        None => std::env::var("QUAI_CONSOLE_TOKEN_FILE")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "/etc/quai/console.hash".into()),
    };
    if chemin == "off" {
        return Err(
            "console désactivée (QUAI_CONSOLE_TOKEN_FILE=off) : rien à ouvrir ni à fermer".into(),
        );
    }
    Ok(chemin.into())
}

fn ouvrir_console(args: &[String]) -> Result<String, String> {
    let (duree, reste) = match args {
        [d, v, reste @ ..] if d == "--duree" => (quai::console::ouverture::lire_duree(v)?, reste),
        _ => (quai::console::ouverture::DUREE_DEFAUT, args),
    };
    let chemin = match reste {
        [] => chemin_jeton(None)?,
        [c] if !c.starts_with('-') => chemin_jeton(Some(c))?,
        _ => return Err(USAGE_CONSOLE.into()),
    };
    let jusqu_a = quai::console::ouverture::ouvrir(&chemin, duree, chrono::Utc::now())?;
    Ok(format!(
        "console ouverte jusqu'au {} UTC, même si la gateway et aegis répondent (quai console fermer pour revenir avant au mode automatique)\n{}",
        jusqu_a.format("%Y-%m-%d %H:%M:%S"),
        quai::console::ouverture::fichier_force(&chemin).display()
    ))
}

fn fermer_console(args: &[String]) -> Result<String, String> {
    let chemin = match args {
        [] => chemin_jeton(None)?,
        [c] if !c.starts_with('-') => chemin_jeton(Some(c))?,
        _ => return Err(USAGE_CONSOLE.into()),
    };
    Ok(if quai::console::ouverture::fermer(&chemin)? {
        "ouverture forcée levée : la console est fermée tant que la gateway et aegis répondent, et se rouvre dès que l'un d'eux est injoignable".into()
    } else {
        "aucune ouverture forcée : la console suit déjà la gateway et aegis".into()
    })
}

fn commande(args: &[String]) -> Option<Result<String, String>> {
    match args {
        [c, g, chemin] if c == "cle" && g == "generer" => Some(
            quai::coffre::cle::CleMaitresse::generer(std::path::Path::new(chemin))
                .map(|()| format!("clé maîtresse écrite dans {chemin} (0400)")),
        ),
        [c, ..] if c == "cle" => Some(Err("usage : quai cle generer <chemin>".into())),
        [c, j, chemin] if c == "console" && j == "jeton" => Some(
            quai::console::generer(std::path::Path::new(chemin)).map(|jeton| {
                format!(
                    "jeton de la console locale (affiché une seule fois, l'ancien est révoqué) :\n{jeton}\nempreinte écrite dans {chemin}"
                )
            }),
        ),
        [c, o, reste @ ..] if c == "console" && o == "ouvrir" => Some(ouvrir_console(reste)),
        [c, f, reste @ ..] if c == "console" && f == "fermer" => Some(fermer_console(reste)),
        [c, ..] if c == "console" => Some(Err(USAGE_CONSOLE.into())),
        [c] if c == "version" => Some(Ok(format!("quai {}", env!("CARGO_PKG_VERSION")))),
        _ => None,
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(r) = commande(&args) {
        match r {
            Ok(m) => {
                println!("{m}");
                return Ok(());
            }
            Err(e) => quitter(e),
        }
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let env = commun::env::Env::charger();
    let cfg = quai::Config::from_env(|k| env.get(k)).unwrap_or_else(|e| quitter(e));
    let cle = quai::coffre::cle::CleMaitresse::charger(&cfg.cle_maitresse, cfg.cle_par_systemd)
        .unwrap_or_else(|e| quitter(e));
    let coffre = quai::coffre::chiffrement::Coffre::new(&cle);
    drop(cle);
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
    let state = quai::AppState::new(cfg, base, Arc::new(moteur)).avec_coffre(coffre);
    let essai = quai::maj::au_demarrage(&state).await;
    if let Some(e) = &essai {
        tracing::info!("mise à jour {} → {} : contrôle de santé", e.de, e.vers);
        if let Err(m) = quai::maj::sante(&state).await {
            quitter(format!(
                "mise à jour vers {} : {m} ; systemd relance l'ancienne version",
                e.vers
            ));
        }
    }
    match quai::coffre::injection::restaurer(&state).await {
        Ok(n) => tracing::info!("coffre chargé, {n} fichiers de secrets en place"),
        Err(e) => quitter(format!("coffre : {}", e.message)),
    }
    match quai::services::fichiers::restaurer(&state).await {
        Ok(0) => {}
        Ok(n) => tracing::info!("{n} fichiers de configuration en place"),
        Err(e) => tracing::warn!("fichiers de configuration : {}", e.message),
    }
    match quai::deploiement::depot::clore_interrompus(state.base()).await {
        Ok(0) => {}
        Ok(n) => {
            tracing::warn!("{n} déploiement(s) interrompu(s) par l'arrêt de Quai, marqués en échec")
        }
        Err(e) => tracing::warn!("déploiements interrompus : {}", e.message),
    }
    match quai::sauvegarde::clore_interrompus(&state).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!(
            "{n} sauvegarde(s) ou restauration(s) interrompue(s) par l'arrêt de Quai, marquées en échec"
        ),
        Err(e) => tracing::warn!("sauvegardes interrompues : {}", e.message),
    }
    match quai::reconciliation::relancer_apres_demarrage(&state).await {
        Ok(r) if !r.is_empty() => tracing::info!("conteneurs relancés : {}", r.join(", ")),
        Ok(_) => {}
        Err(e) => tracing::warn!("relance des conteneurs arrêtés : {}", e.message),
    }
    match state.config().socket_dns.clone() {
        Some(chemin) => match quai::dns::defi::ecouter(&chemin, state.clone()) {
            Ok(_) => tracing::info!("socket DNS-01 sur {}", chemin.display()),
            Err(e) => tracing::warn!(
                "socket DNS-01 {} : {e} (certificats en DNS-01 indisponibles)",
                chemin.display()
            ),
        },
        None => tracing::info!("socket DNS-01 désactivée (QUAI_DNS_SOCKET=off)"),
    }
    quai::systemd::notifier("READY=1");
    if let Some(e) = essai {
        let etat = state.clone();
        tokio::spawn(async move { quai::maj::confirmer(&etat, &e).await });
    }
    quai::serve(listener, state, arret()).await?;
    Ok(())
}
