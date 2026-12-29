use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::Mutex;

use crate::{config::Config, sondes};

pub const PERIODE_SONDES: Duration = Duration::from_secs(1);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    statut: Mutex<Option<(Instant, Value)>>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        Self(Arc::new(Inner {
            cfg,
            pool,
            statut: Mutex::default(),
        }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn statut(&self) -> &Mutex<Option<(Instant, Value)>> {
        &self.0.statut
    }

    pub fn demarrer_taches(&self) {
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(PERIODE_SONDES);
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                t.tick().await;
                match sondes::a_verifier(etat.pool()).await {
                    Ok(liste) => {
                        for s in liste {
                            let etat = etat.clone();
                            tokio::spawn(async move { sondes::verifier(&etat, &s).await });
                        }
                    }
                    Err(e) => tracing::warn!("surveillances illisibles : {e}"),
                }
            }
        });
    }
}
