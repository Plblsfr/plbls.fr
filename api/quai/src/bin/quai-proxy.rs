use std::sync::Arc;

use quai::{
    coffre::{chiffrement::Coffre, cle::CleMaitresse},
    proxy::{
        acme::{Acme, DefisHttp},
        aiguilleur::Aiguilleur,
        config::ConfigProxy,
        controle::{self, Rechargeur},
        defi_dns::{self, DefiDnsQuai},
        passerelle::Passerelle,
        serveur::{self, Ecouteurs, Proxy},
        table::TableRoutage,
        tls::Certificats,
    },
};

fn quitter(e: impl std::fmt::Display) -> ! {
    eprintln!("{e}");
    std::process::exit(1);
}

async fn arret() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("signal SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = term.recv() => {},
    }
}

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("version") {
        println!("quai-proxy {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();
    let env = commun::env::Env::charger();
    let cfg = ConfigProxy::from_env(|k| env.get(k)).unwrap_or_else(|e| quitter(e));
    let cle = CleMaitresse::charger(&cfg.cle, cfg.cle_par_systemd).unwrap_or_else(|e| quitter(e));
    let coffre = Arc::new(Coffre::new(&cle));
    drop(cle);
    let base = quai::base::ouvrir(&cfg.base)
        .await
        .unwrap_or_else(|e| quitter(e));
    let ecouteurs = match serveur::ecouteurs_systemd(
        std::env::var("LISTEN_PID").ok().as_deref(),
        std::env::var("LISTEN_FDS").ok().as_deref(),
    )
    .unwrap_or_else(|e| quitter(e))
    {
        Some([a, b]) => serveur::ordonner(
            serveur::depuis_fd(a).unwrap_or_else(|e| quitter(e)),
            serveur::depuis_fd(b).unwrap_or_else(|e| quitter(e)),
        ),
        None => Ecouteurs {
            http: tokio::net::TcpListener::bind(cfg.http)
                .await
                .unwrap_or_else(|e| quitter(format!("{} : {e}", cfg.http))),
            https: tokio::net::TcpListener::bind(cfg.https)
                .await
                .unwrap_or_else(|e| quitter(format!("{} : {e}", cfg.https))),
        },
    };
    tracing::info!(
        "quai-proxy sur {} (HTTP) et {} (HTTPS)",
        ecouteurs
            .http
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_default(),
        ecouteurs
            .https
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_default(),
    );
    let certificats = Arc::new(Certificats::default());
    let defis = DefisHttp::default();
    let acme = cfg.acme.clone().map(|annuaire| {
        let a = Acme::new(
            annuaire,
            cfg.contact.clone(),
            base.clone(),
            coffre.clone(),
            defis.clone(),
            certificats.clone(),
        );
        Arc::new(match &cfg.dns {
            Some(s) => {
                tracing::info!("ACME : défi DNS-01 par Quai ({})", s.display());
                a.avec_dns(Arc::new(DefiDnsQuai::new(s, defi_dns::PROPAGATION)))
            }
            None => {
                tracing::info!("ACME : DNS-01 désactivé (QUAI_DNS_SOCKET=off)");
                a
            }
        })
    });
    let charges = match &acme {
        Some(a) => a.charger().await,
        None => quai::proxy::acme::charger_certificats(&base, &coffre, &certificats)
            .await
            .map(|c| c.len()),
    };
    tracing::info!(
        "{} certificats chargés",
        charges.unwrap_or_else(|e| quitter(e))
    );
    let aiguilleur = Aiguilleur::new(TableRoutage::default());
    let rechargeur = Arc::new(Rechargeur::new(
        base.clone(),
        aiguilleur.clone(),
        acme.clone(),
    ));
    match rechargeur.recharger().await {
        Ok(n) => tracing::info!("{n} routes chargées"),
        Err(e) => quitter(format!("table de routage : {e}")),
    }
    let redemarrage = rechargeur.redemarrage();
    controle::ecouter(&cfg.controle, rechargeur.clone())
        .unwrap_or_else(|e| quitter(format!("{} : {e}", cfg.controle.display())));
    tokio::spawn(rechargeur.boucle());
    match acme {
        Some(a) => {
            tokio::spawn(a.boucle());
        }
        None => tracing::warn!("ACME désactivé (QUAI_ACME_DIRECTORY=off)"),
    }
    let proxy = Proxy::new(Passerelle::new(aiguilleur, defis), certificats);
    serveur::servir(proxy, ecouteurs, async move {
        tokio::select! {
            () = arret() => {},
            () = redemarrage.notified() => tracing::info!("arrêt pour redémarrage, systemd relance le proxy"),
        }
    })
    .await;
}
