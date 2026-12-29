use std::{sync::Arc, time::Duration};

use commun::emission::Emetteur;
use sqlx::PgPool;

use crate::{
    config::Config,
    droits::{Aegis, Droit, Droits, Injoignable},
    identite::{Identite, Resolveur},
    import::Planificateur,
    meteo::Meteo,
    outils::RateLimiter,
    recherche::Photon,
    trafic::Trafic,
    valhalla,
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    identites: Resolveur,
    aegis: Vec<(Droit, Aegis)>,
    http: reqwest::Client,
    emetteur: Emetteur,
    pub valhalla: valhalla::Client,
    pub trafic: Trafic,
    pub meteo: Meteo,
    pub photon: Photon,
    pub limiteur_calcul: RateLimiter,
    pub limiteur_recherche: RateLimiter,
    pub limiteur_photon: RateLimiter,
    pub limiteur_carte: RateLimiter,
    pub limiteur_statistiques: RateLimiter,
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
        Self::avec_emetteur(cfg, pool, Emetteur::inactif())
    }

    pub fn avec_emetteur(cfg: Config, pool: PgPool, emetteur: Emetteur) -> Self {
        let http = commun::http::client(Duration::from_secs(15));
        let aegis = [
            (Droit::Escale, &cfg.aegis),
            (Droit::Virage, &cfg.aegis_virage),
        ]
        .into_iter()
        .filter_map(|(d, acces)| {
            let (url, jeton) = acces.as_ref()?;
            Some((d, Aegis::new(d, url, jeton, http.clone())))
        })
        .collect();
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, &cfg.cookie, http.clone()),
            valhalla: valhalla::Client::new(&cfg.reglages.valhalla_url),
            trafic: Trafic::new(
                &cfg.reglages.trafic_url,
                &cfg.reglages.reperes_url,
                cfg.reglages.prives,
            ),
            meteo: Meteo::new(&cfg.reglages.meteo_url),
            photon: Photon::new(&cfg.reglages.photon_url),
            limiteur_calcul: RateLimiter::default(),
            limiteur_recherche: RateLimiter::default(),
            limiteur_photon: RateLimiter::default(),
            limiteur_carte: RateLimiter::default(),
            limiteur_statistiques: RateLimiter::default(),
            http,
            emetteur,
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

    pub fn emetteur(&self) -> &Emetteur {
        &self.0.emetteur
    }

    pub fn identites(&self) -> &Resolveur {
        &self.0.identites
    }

    pub async fn droits_de(&self, id: &Identite, droit: Droit) -> Result<Droits, Injoignable> {
        match self.0.aegis.iter().find(|(d, _)| *d == droit) {
            Some((_, a)) => a.droits(id).await,
            None => Ok(Droits::default()),
        }
    }

    pub fn demarrer_taches(&self) {
        Arc::new(Planificateur::new(
            self.clone(),
            Arc::new(self.config().reglages.clone()),
        ))
        .lancer();
        if self.0.aegis.is_empty() {
            return;
        }
        let etat = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(PERIODE_MANIFESTE);
            loop {
                t.tick().await;
                for (_, a) in &etat.0.aegis {
                    if let Err(e) = a.envoyer_manifeste().await {
                        tracing::warn!("manifeste non envoyé à aegis : {e}");
                    }
                }
            }
        });
    }
}
