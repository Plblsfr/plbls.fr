use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{config::Config, mesures};

pub const PERIODE_MENAGE: Duration = Duration::from_secs(3600);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        Self(Arc::new(Inner { cfg, pool }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn demarrer_taches(&self) {
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(PERIODE_MENAGE);
            loop {
                t.tick().await;
                if let Err(e) = mesures::purger(etat.pool(), etat.config().conservation_jours).await
                {
                    tracing::warn!("ménage des mesures : {e}");
                }
            }
        });
    }
}
