use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{alertes, anomalies, bannis, config::Config, journaux};

pub const DELAI_DETECTION: Duration = Duration::from_secs(120);
pub const PERIODE_DETECTION: Duration = Duration::from_secs(60);
pub const PERIODE_MENAGE: Duration = Duration::from_secs(3600);

pub struct Inner {
    cfg: Config,
    http: reqwest::Client,
    pool: PgPool,
    blocage: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        let http = commun::http::client(Duration::from_secs(15));
        Self(Arc::new(Inner {
            http,
            cfg,
            pool,
            blocage: tokio::sync::Mutex::new(()),
        }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.0.http
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn blocage(&self) -> &tokio::sync::Mutex<()> {
        &self.0.blocage
    }

    pub fn demarrer_taches(&self) {
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(PERIODE_MENAGE);
            loop {
                t.tick().await;
                if let Err(e) = journaux::purger(
                    etat.pool(),
                    etat.config().conservation_jours,
                    etat.config().conservation_courante_jours,
                )
                .await
                {
                    tracing::warn!("ménage des journaux : {e}");
                }
            }
        });
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval_at(
                tokio::time::Instant::now() + DELAI_DETECTION,
                PERIODE_DETECTION,
            );
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                t.tick().await;
                if let Err(e) = anomalies::detecter(etat.pool()).await {
                    tracing::warn!("détection des anomalies : {e}");
                }
                if let Err(e) = bannis::synchroniser(&etat).await {
                    tracing::warn!("adresses bannies : {e}");
                }
                if let Err(e) = alertes::envoyer(&etat).await {
                    tracing::warn!("alerte non envoyée à Estompe : {e}");
                }
            }
        });
    }
}
