use std::{sync::Arc, time::Duration};

use axum::{http::StatusCode, response::Response};
use commun::comptes::Annuaire;
use sqlx::PgPool;

use crate::{
    chiffrement::Coffre,
    config::Config,
    droits::{Aegis, Droit, Droits, Injoignable},
    garde::interdit,
    http::erreur,
    identite::{Identite, Resolveur},
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);
pub const PERIODE_PURGE: Duration = Duration::from_secs(3600);

pub struct Inner {
    cfg: Config,
    pool: PgPool,
    identites: Resolveur,
    aegis: Option<Aegis>,
    annuaire: Option<Annuaire>,
    coffre: Coffre,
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
        let annuaire = cfg.aegis.as_ref().map(|(url, jeton)| {
            Annuaire::new(http.clone(), url, jeton, "Griffon", Droit::Acces.nom())
        });
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, &cfg.cookie, http),
            coffre: Coffre::new(&cfg.cle),
            cfg,
            pool,
            aegis,
            annuaire,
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

    pub fn aegis(&self) -> Option<&Aegis> {
        self.0.aegis.as_ref()
    }

    pub fn annuaire(&self) -> Option<&Annuaire> {
        self.0.annuaire.as_ref()
    }

    pub async fn destinataire(
        &self,
        moi: &str,
        compte: Option<&str>,
        adresse: Option<&str>,
    ) -> Result<String, Response> {
        let Some(annuaire) = self.annuaire() else {
            return Err(interdit(Droit::Acces));
        };
        annuaire
            .destinataire(moi, compte, adresse)
            .await
            .map_err(|r| {
                let (statut, code, message) = annuaire.reponse(&r);
                erreur(
                    StatusCode::from_u16(statut).expect("statut"),
                    code,
                    &message,
                )
            })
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
                    Ok(n) => tracing::info!("corbeille : {n} éléments supprimés définitivement"),
                    Err(e) => tracing::warn!("corbeille : purge impossible ({e})"),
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
