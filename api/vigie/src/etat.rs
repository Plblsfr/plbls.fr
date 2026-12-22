use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::Mutex;

use crate::{
    config::Config,
    droits::{Aegis, Droits, Injoignable},
    identite::{Identite, Resolveur},
    sondes,
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);
pub const PERIODE_SONDES: Duration = Duration::from_secs(1);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    identites: Resolveur,
    aegis: Option<Aegis>,
    statut: Mutex<Option<(Instant, Value)>>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        let http = commun::http::client(Duration::from_secs(15));
        let aegis = cfg
            .aegis
            .as_ref()
            .map(|(url, jeton)| Aegis::new(url, jeton, http.clone()));
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, http),
            cfg,
            pool,
            aegis,
            statut: Mutex::default(),
        }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn identites(&self) -> &Resolveur {
        &self.0.identites
    }

    pub fn aegis(&self) -> Option<&Aegis> {
        self.0.aegis.as_ref()
    }

    pub fn statut(&self) -> &Mutex<Option<(Instant, Value)>> {
        &self.0.statut
    }

    pub async fn droits_de(&self, id: &Identite) -> Result<Droits, Injoignable> {
        match &self.0.aegis {
            Some(a) => a.droits(id).await,
            None => Ok(Droits::default()),
        }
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
        if self.aegis().is_none() {
            return;
        }
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(PERIODE_MANIFESTE);
            loop {
                t.tick().await;
                if let Some(a) = etat.aegis()
                    && let Err(e) = a.envoyer_manifeste().await
                {
                    tracing::warn!("manifeste non envoyé à aegis : {e}");
                }
            }
        });
    }
}
