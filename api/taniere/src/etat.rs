use std::sync::{Arc, Mutex};
use std::time::Duration;

use sqlx::PgPool;

use crate::{
    appareils::Defis,
    config::Config,
    coolify::Coolify,
    deploiement::{Delais, Livraison},
    depot::Depot,
    entree::Entrees,
    lecture::Memoire,
    verrou::Verrous,
};

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    http: reqwest::Client,
    relais: reqwest::Client,
    entrees: Entrees,
    verrous: Verrous,
    defis: Defis,
    coolify: Option<Coolify>,
    depot: Option<Depot>,
    livraison: Mutex<Option<Livraison>>,
    memoire: Memoire,
    delais: Delais,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        Self::avec_delais(cfg, pool, Delais::default())
    }

    pub fn avec_delais(cfg: Config, pool: PgPool, delais: Delais) -> Self {
        let http = commun::http::client(Duration::from_secs(10));
        let relais = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(120))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("client HTTP");
        Self(Arc::new(Inner {
            entrees: Entrees::default(),
            verrous: Verrous::default(),
            defis: Defis::default(),
            coolify: cfg.coolify.as_ref().map(Coolify::new),
            depot: cfg.depot.as_ref().map(Depot::new),
            livraison: Mutex::default(),
            memoire: Memoire::default(),
            cfg,
            pool,
            http,
            relais,
            delais,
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

    pub fn client_relais(&self) -> &reqwest::Client {
        &self.0.relais
    }

    pub fn entrees(&self) -> &Entrees {
        &self.0.entrees
    }

    pub fn verrous(&self) -> &Verrous {
        &self.0.verrous
    }

    pub fn defis(&self) -> &Defis {
        &self.0.defis
    }

    pub fn coolify(&self) -> Option<&Coolify> {
        self.0.coolify.as_ref()
    }

    pub fn depot(&self) -> Option<&Depot> {
        self.0.depot.as_ref()
    }

    pub fn livraison(&self) -> &Mutex<Option<Livraison>> {
        &self.0.livraison
    }

    pub fn memoire(&self) -> &Memoire {
        &self.0.memoire
    }

    pub fn delais(&self) -> &Delais {
        &self.0.delais
    }
}
