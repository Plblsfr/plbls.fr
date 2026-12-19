use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::Notify;

use crate::{
    chiffrement::Coffre,
    config::Config,
    droits::{Aegis, Droits, Injoignable},
    identite::{Identite, Resolveur},
    stockage::Stockage,
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);
pub const PERIODE_PURGE: Duration = Duration::from_secs(3600);
pub const PERIODE_TRAITEMENT: Duration = Duration::from_secs(60);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    identites: Resolveur,
    aegis: Option<Aegis>,
    coffre: Coffre,
    stockage: Stockage,
    a_traiter: Notify,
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
        let s3 = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(120))
            .build()
            .expect("client HTTP");
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, http),
            coffre: Coffre::new(&cfg.cle),
            stockage: Stockage::new(&cfg.s3, s3),
            cfg,
            pool,
            aegis,
            a_traiter: Notify::new(),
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

    pub fn coffre(&self) -> &Coffre {
        &self.0.coffre
    }

    pub fn stockage(&self) -> &Stockage {
        &self.0.stockage
    }

    pub fn aegis(&self) -> Option<&Aegis> {
        self.0.aegis.as_ref()
    }

    pub fn signaler_a_traiter(&self) {
        self.0.a_traiter.notify_one();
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
            let mut t = tokio::time::interval(PERIODE_PURGE);
            loop {
                t.tick().await;
                match crate::corbeille::purger(&etat).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!("corbeille : {n} médias supprimés définitivement"),
                    Err(e) => tracing::warn!("corbeille : purge impossible ({e})"),
                }
                if let Err(e) = crate::envois::purger(&etat).await {
                    tracing::warn!("envois : purge impossible ({e})");
                }
            }
        });
        let etat = self.clone();
        tokio::spawn(async move {
            loop {
                match crate::traitement::traiter_suivant(&etat).await {
                    Ok(true) => continue,
                    Ok(false) => {}
                    Err(e) => tracing::warn!("traitement : {e}"),
                }
                let _ = tokio::time::timeout(PERIODE_TRAITEMENT, etat.0.a_traiter.notified()).await;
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
