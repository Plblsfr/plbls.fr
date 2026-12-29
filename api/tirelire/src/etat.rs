use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{
    banque::{self, Banque},
    chiffrement::Coffre,
    config::Config,
    droits::{Aegis, Droits, Injoignable},
    enablebanking::{self, EnableBanking},
    identite::{Identite, Resolveur},
    sirene::{self, Sirene},
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    coffre: Arc<Coffre>,
    identites: Resolveur,
    aegis: Option<Aegis>,
    sirene: Option<Arc<Sirene>>,
    banque: Option<Banque>,
    reveil: Arc<tokio::sync::Notify>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub fn client_http() -> reqwest::Client {
    commun::http::client(Duration::from_secs(15))
}

impl AppState {
    pub fn new(cfg: Config, pool: PgPool) -> Self {
        let http = client_http();
        let aegis = cfg
            .aegis
            .as_ref()
            .map(|(url, jeton)| Aegis::new(url, jeton, http.clone()));
        let sirene = cfg
            .sirene_url
            .as_deref()
            .map(|url| Arc::new(Sirene::new(url, sirene::DELAI, sirene::INTERVALLE)));
        let banque = cfg
            .banque
            .as_ref()
            .and_then(|b| match enablebanking::cle_privee(&b.cle) {
                Ok(cle) => Some(Banque::new(
                    EnableBanking::new(&b.url, &b.app, cle),
                    &b.retour,
                    &b.app_url,
                )),
                Err(e) => {
                    tracing::error!("connexion bancaire désactivée : {e}");
                    None
                }
            });
        let coffre = Arc::new(Coffre::new(&cfg.chiffrement));
        Self(Arc::new(Inner {
            banque,
            identites: Resolveur::new(&cfg.gateway_url, &cfg.cookie, http),
            cfg,
            pool,
            coffre,
            aegis,
            sirene,
            reveil: Arc::default(),
        }))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn pool(&self) -> &PgPool {
        &self.0.pool
    }

    pub fn coffre(&self) -> &Coffre {
        &self.0.coffre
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

    pub fn sirene(&self) -> Option<&Sirene> {
        self.0.sirene.as_deref()
    }

    pub fn banque(&self) -> Option<&Banque> {
        self.0.banque.as_ref()
    }

    pub fn relancer_sirene(&self) {
        self.0.reveil.notify_one();
    }

    pub fn demarrer_taches(&self) {
        if let Some(s) = &self.0.sirene {
            tokio::spawn(sirene::tourner(
                self.0.pool.clone(),
                self.0.coffre.clone(),
                s.clone(),
                self.0.reveil.clone(),
            ));
        }
        if self.banque().is_some() {
            tokio::spawn(banque::tourner(self.clone()));
        }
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
