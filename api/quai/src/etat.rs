use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use sqlx::SqlitePool;

use crate::{
    coffre::chiffrement::Coffre,
    config::Config,
    dns::{
        FournisseurDns,
        ip::{Detection, IpPublique},
    },
    droits::{Aegis, Droits, Injoignable},
    http::Erreur,
    identite::{Identite, Resolveur},
    moteur::Moteur,
    proxy::controle::{Aiguillage, ClientProxy},
    reconciliation::Rapport,
};

pub const PERIODE_MANIFESTE: Duration = Duration::from_secs(600);

pub struct Inner {
    cfg: Config,
    identites: Resolveur,
    http: reqwest::Client,
    aegis: Option<Aegis>,
    base: SqlitePool,
    moteur: Arc<dyn Moteur>,
    verrous: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    rapport: Mutex<Option<Rapport>>,
    coffre: Option<Coffre>,
    aiguillage: Arc<dyn Aiguillage>,
    deploiements: crate::deploiement::Registre,
    sauvegardes: crate::sauvegarde::Sauvegardes,
    dns: Mutex<Option<Arc<dyn FournisseurDns>>>,
    ip: Detection,
    surveillance: crate::metriques::Surveillance,
    journaux: crate::journaux::Journaux,
    sondes: crate::sondes::Sondes,
    alertes: crate::alertes::Alertes,
    console: crate::console::Ouverture,
    maj: crate::maj::Etat,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub fn client_http() -> reqwest::Client {
    commun::http::client(Duration::from_secs(20))
}

impl AppState {
    pub fn new(cfg: Config, base: SqlitePool, moteur: Arc<dyn Moteur>) -> Self {
        let http = client_http();
        let aegis = cfg
            .aegis
            .as_ref()
            .map(|(url, jeton)| Aegis::new(url, jeton, http.clone()));
        let console = crate::console::Ouverture::new(&cfg, http.clone());
        Self(Arc::new(Inner {
            console,
            identites: Resolveur::new(&cfg.gateway_url, http.clone()),
            http,
            aiguillage: Arc::new(ClientProxy::new(cfg.socket_proxy.clone())),
            cfg,
            aegis,
            base,
            moteur,
            verrous: Mutex::default(),
            rapport: Mutex::default(),
            coffre: None,
            deploiements: Default::default(),
            sauvegardes: Default::default(),
            dns: Mutex::default(),
            ip: Detection::default(),
            surveillance: Default::default(),
            journaux: Default::default(),
            sondes: Default::default(),
            alertes: Default::default(),
            maj: Default::default(),
        }))
    }

    pub fn avec_coffre(mut self, coffre: Coffre) -> Self {
        Arc::get_mut(&mut self.0)
            .expect("coffre posé avant de partager l'état")
            .coffre = Some(coffre);
        self
    }

    pub fn avec_aiguillage(mut self, a: Arc<dyn Aiguillage>) -> Self {
        Arc::get_mut(&mut self.0)
            .expect("aiguillage posé avant de partager l'état")
            .aiguillage = a;
        self
    }

    pub fn avec_stockage(mut self, f: crate::sauvegarde::Fabrique) -> Self {
        Arc::get_mut(&mut self.0)
            .expect("stockage posé avant de partager l'état")
            .sauvegardes
            .avec_fabrique(f);
        self
    }

    pub fn avec_alerteur(mut self, a: Arc<dyn crate::alertes::Alerteur>) -> Self {
        Arc::get_mut(&mut self.0)
            .expect("alerteur posé avant de partager l'état")
            .sauvegardes
            .avec_alerteur(a);
        self
    }

    pub fn avec_lecteur_hote(mut self, l: Arc<dyn crate::metriques::hote::LecteurHote>) -> Self {
        Arc::get_mut(&mut self.0)
            .expect("lecteur de l'hôte posé avant de partager l'état")
            .surveillance = crate::metriques::Surveillance::new(l);
        self
    }

    pub fn console(&self) -> &crate::console::Ouverture {
        &self.0.console
    }

    pub fn surveillance(&self) -> &crate::metriques::Surveillance {
        &self.0.surveillance
    }

    pub fn journaux(&self) -> &crate::journaux::Journaux {
        &self.0.journaux
    }

    pub fn sondes(&self) -> &crate::sondes::Sondes {
        &self.0.sondes
    }

    pub fn alertes(&self) -> &crate::alertes::Alertes {
        &self.0.alertes
    }

    pub fn alerter(&self, a: crate::alertes::Alerte) {
        use crate::alertes::Alerteur;
        self.0.sauvegardes.alerter(a.clone());
        self.0.alertes.signaler(a);
    }

    pub fn avec_maj(mut self, regler: impl FnOnce(&mut crate::maj::Etat)) -> Self {
        regler(
            &mut Arc::get_mut(&mut self.0)
                .expect("mise à jour réglée avant de partager l'état")
                .maj,
        );
        self
    }

    pub fn maj(&self) -> &crate::maj::Etat {
        &self.0.maj
    }

    pub fn sauvegardes(&self) -> &crate::sauvegarde::Sauvegardes {
        &self.0.sauvegardes
    }

    pub fn avec_dns(&self, f: Arc<dyn FournisseurDns>) {
        *self.0.dns.lock().unwrap() = Some(f);
    }

    pub async fn fournisseur_dns(&self) -> Result<Option<Arc<dyn FournisseurDns>>, Erreur> {
        let pose = self.0.dns.lock().unwrap().clone();
        match pose {
            Some(f) => Ok(Some(f)),
            None => crate::dns::fournisseur(self).await,
        }
    }

    pub async fn ip_publique(&self) -> IpPublique {
        self.0.ip.obtenir(&self.0.cfg).await
    }

    pub fn aiguillage(&self) -> &dyn Aiguillage {
        self.0.aiguillage.as_ref()
    }

    pub fn deploiements(&self) -> &crate::deploiement::Registre {
        &self.0.deploiements
    }

    pub fn coffre(&self) -> Option<&Coffre> {
        self.0.coffre.as_ref()
    }

    pub fn config(&self) -> &Config {
        &self.0.cfg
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

    pub fn base(&self) -> &SqlitePool {
        &self.0.base
    }

    pub fn moteur(&self) -> &dyn Moteur {
        self.0.moteur.as_ref()
    }

    pub fn verrou(&self, service: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.0
            .verrous
            .lock()
            .unwrap()
            .entry(service.to_string())
            .or_default()
            .clone()
    }

    pub fn dernier_rapport(&self) -> Option<Rapport> {
        self.0.rapport.lock().unwrap().clone()
    }

    pub fn garder_rapport(&self, r: Rapport) {
        *self.0.rapport.lock().unwrap() = Some(r);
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
            let mut t = tokio::time::interval(etat.config().periode_reconciliation);
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                t.tick().await;
                crate::reconciliation::tour(&etat).await;
            }
        });
        let etat = self.clone();
        tokio::spawn(async move { crate::sauvegarde::execution::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::metriques::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::journaux::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::sondes::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::alertes::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::alertes::mise_a_jour::planifier(&etat).await });
        let etat = self.clone();
        tokio::spawn(async move { crate::console::ouverture::planifier(&etat).await });
        crate::maj::planifier(self);
        if self.aegis().is_none() {
            tracing::warn!(
                "AEGIS_TOKEN_QUAI absent : toutes les permissions sont refusées, sauf à la console locale"
            );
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
