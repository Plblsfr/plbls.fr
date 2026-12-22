use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{
    config::Config,
    droits::{Aegis, Droits, Injoignable},
    identite::{Identite, Resolveur},
    import::Planificateur,
    outils::RateLimiter,
    trafic::Trafic,
    valhalla,
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    identites: Resolveur,
    aegis: Option<Aegis>,
    http: reqwest::Client,
    pub valhalla: valhalla::Client,
    pub trafic: Trafic,
    pub limiteur_calcul: RateLimiter,
    pub limiteur_recherche: RateLimiter,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl std::ops::Deref for AppState {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        let http = commun::http::client(Duration::from_secs(15));
        let aegis = cfg
            .aegis
            .as_ref()
            .map(|(url, jeton)| Aegis::new(url, jeton, http.clone()));
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, http.clone()),
            valhalla: valhalla::Client::new(&cfg.reglages.valhalla_url),
            trafic: Trafic::new(&cfg.reglages.tomtom_url, &cfg.reglages.tomtom_cle),
            limiteur_calcul: RateLimiter::default(),
            limiteur_recherche: RateLimiter::default(),
            http,
            cfg,
            pool,
            aegis,
        }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.0.http
    }

    pub fn identites(&self) -> &Resolveur {
        &self.0.identites
    }

    pub fn aegis(&self) -> Option<&Aegis> {
        self.0.aegis.as_ref()
    }

    pub async fn droits_de(&self, id: &Identite) -> Result<Droits, Injoignable> {
        match &self.0.aegis {
            Some(a) => a.droits(id).await,
            None => Ok(Droits::default()),
        }
    }

    pub fn demarrer_taches(&self) {
        Arc::new(Planificateur::new(
            self.clone(),
            Arc::new(self.config().reglages.clone()),
        ))
        .lancer();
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
