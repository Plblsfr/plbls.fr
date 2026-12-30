use std::{sync::Arc, time::Duration};

use crate::{config::Config, qbittorrent::Session};

pub struct Inner {
    cfg: Config,
    http: reqwest::Client,
    qbittorrent: Session,
    outils: crate::outils::Registre,
    suivi: crate::suivi::Suivi,
    depots: crate::depots::Etat,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub fn client_http() -> reqwest::Client {
    commun::http::client(Duration::from_secs(20))
}

impl AppState {
    pub fn new(cfg: Config) -> Result<Self, String> {
        let http = client_http();
        let outils = crate::outils::Registre::charger(&cfg)?;
        Ok(Self(Arc::new(Inner {
            cfg,
            http,
            outils,
            qbittorrent: Session::default(),
            suivi: crate::suivi::Suivi::default(),
            depots: crate::depots::Etat::default(),
        })))
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
    }

    pub fn outils(&self) -> &crate::outils::Registre {
        &self.0.outils
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.0.http
    }

    pub fn session_qbittorrent(&self) -> &Session {
        &self.0.qbittorrent
    }

    pub fn suivi(&self) -> &crate::suivi::Suivi {
        &self.0.suivi
    }

    pub fn depots(&self) -> &crate::depots::Etat {
        &self.0.depots
    }
}
