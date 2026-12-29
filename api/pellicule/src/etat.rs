use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{http::StatusCode, response::Response};
use commun::comptes::Annuaire;
use sqlx::PgPool;
use tokio::sync::Notify;

use crate::{
    chiffrement::Coffre,
    config::Config,
    droits::{Aegis, Droit, Droits, Injoignable},
    garde::interdit,
    http::erreur,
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
    annuaire: Option<Annuaire>,
    coffre: Coffre,
    stockage: Stockage,
    a_traiter: Notify,
    fins: Mutex<VecDeque<Instant>>,
}

pub fn ouvriers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(2, 4)
}

pub fn debit(fins: &VecDeque<Instant>) -> Option<f64> {
    let (premier, dernier) = (fins.front()?, fins.back()?);
    let secondes = dernier.duration_since(*premier).as_secs_f64();
    (fins.len() >= 3 && secondes > 0.0).then(|| (fins.len() - 1) as f64 / secondes)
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
        let annuaire = cfg.aegis.as_ref().map(|(url, jeton)| {
            Annuaire::new(http.clone(), url, jeton, "Pellicule", Droit::Acces.nom())
        });
        Self(Arc::new(Inner {
            identites: Resolveur::new(&cfg.gateway_url, &cfg.cookie, http),
            coffre: Coffre::new(&cfg.cle),
            stockage: Stockage::new(&cfg.s3, s3),
            cfg,
            pool,
            aegis,
            annuaire,
            a_traiter: Notify::new(),
            fins: Mutex::new(VecDeque::new()),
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

    pub fn noter_traite(&self) {
        let mut f = self.0.fins.lock().unwrap_or_else(|e| e.into_inner());
        let maintenant = Instant::now();
        if f.back()
            .is_some_and(|d| maintenant.duration_since(*d) > Duration::from_secs(600))
        {
            f.clear();
        }
        f.push_back(maintenant);
        if f.len() > 60 {
            f.pop_front();
        }
    }

    pub fn debit(&self) -> Option<f64> {
        debit(&self.0.fins.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn signaler_a_traiter(&self) {
        self.0.a_traiter.notify_one();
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
                    Ok(n) => tracing::info!("corbeille : {n} médias supprimés définitivement"),
                    Err(e) => tracing::warn!("corbeille : purge impossible ({e})"),
                }
                if let Err(e) = crate::envois::purger(&etat).await {
                    tracing::warn!("envois : purge impossible ({e})");
                }
            }
        });
        let pool = self.pool().clone();
        tokio::spawn(async move {
            match crate::lieux::completer(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("lieux : {n} médias complétés"),
                Err(e) => tracing::warn!("lieux : {e}"),
            }
        });
        for _ in 0..ouvriers() {
            let etat = self.clone();
            tokio::spawn(async move {
                loop {
                    match crate::traitement::traiter_suivant(&etat).await {
                        Ok(true) => continue,
                        Ok(false) => {}
                        Err(e) => tracing::warn!("traitement : {e}"),
                    }
                    let _ =
                        tokio::time::timeout(PERIODE_TRAITEMENT, etat.0.a_traiter.notified()).await;
                }
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debit_sur_les_derniers_traitements() {
        let t = Instant::now();
        let f: VecDeque<Instant> = [0, 2, 4, 6]
            .iter()
            .map(|s| t + Duration::from_secs(*s))
            .collect();
        assert!((debit(&f).unwrap() - 0.5).abs() < 1e-9);
        assert!(debit(&f.iter().take(2).copied().collect()).is_none());
        assert!((2..=4).contains(&ouvriers()));
    }
}
