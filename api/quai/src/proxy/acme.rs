use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use instant_acme::{
    Account, AccountCredentials, AuthorizationStatus, ChallengeType, Identifier, NewAccount,
    NewOrder, OrderStatus, RetryPolicy,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Notify;
use zeroize::Zeroizing;

use super::tls::{Certificats, lire_paire};
use crate::coffre::chiffrement::Coffre;

pub const LETS_ENCRYPT: &str = "https://acme-v02.api.letsencrypt.org/directory";
pub const LETS_ENCRYPT_STAGING: &str = "https://acme-staging-v02.api.letsencrypt.org/directory";
pub const RENOUVELLEMENT: chrono::TimeDelta = chrono::TimeDelta::days(30);
pub const PERIODE: Duration = Duration::from_secs(6 * 3600);
pub const PAUSE_APRES_ECHEC: Duration = Duration::from_secs(3600);
pub const PREFIXE_DEFI: &str = "/.well-known/acme-challenge/";

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

pub trait DefiDns: Send + Sync {
    fn publier<'a>(&'a self, nom: &'a str, valeur: &'a str) -> Fut<'a, ()>;
    fn retirer<'a>(&'a self, nom: &'a str) -> Fut<'a, ()>;
}

#[derive(Clone, Default)]
pub struct DefisHttp(Arc<RwLock<HashMap<String, String>>>);

impl DefisHttp {
    pub fn poser(&self, jeton: &str, autorisation: &str) {
        self.0
            .write()
            .unwrap()
            .insert(jeton.to_string(), autorisation.to_string());
    }

    pub fn retirer(&self, jeton: &str) {
        self.0.write().unwrap().remove(jeton);
    }

    pub fn reponse(&self, chemin: &str) -> Option<String> {
        let jeton = chemin.strip_prefix(PREFIXE_DEFI)?;
        self.0.read().unwrap().get(jeton).cloned()
    }
}

pub fn defi_dns(joker: bool, dns_configure: bool, proxied: bool) -> bool {
    joker || (dns_configure && proxied)
}

pub fn a_renouveler(expire_le: DateTime<Utc>, maintenant: DateTime<Utc>) -> bool {
    expire_le - maintenant <= RENOUVELLEMENT
}

#[derive(Serialize, Deserialize)]
struct Paquet {
    chain: String,
    key: String,
}

fn domaine_certificat(domaine: &str) -> [&[u8]; 2] {
    [b"certificat\0", domaine.as_bytes()]
}

fn domaine_compte(annuaire: &str) -> [&[u8]; 2] {
    [b"acme\0", annuaire.as_bytes()]
}

pub async fn enregistrer_certificat(
    base: &SqlitePool,
    coffre: &Coffre,
    domaine: &str,
    chaine_pem: &str,
    cle_pem: &str,
) -> Result<DateTime<Utc>, String> {
    let paire = lire_paire(chaine_pem, cle_pem)?;
    let clair = Zeroizing::new(
        serde_json::to_vec(&Paquet {
            chain: chaine_pem.to_string(),
            key: cle_pem.to_string(),
        })
        .map_err(|e| e.to_string())?,
    );
    let chiffre = coffre.sceller(&domaine_certificat(domaine), domaine.as_bytes(), &clair);
    sqlx::query(
        "INSERT INTO certificats (domaine, chiffre, expire_le, emis_le) VALUES (?, ?, ?, ?)
         ON CONFLICT (domaine) DO UPDATE SET chiffre = excluded.chiffre, expire_le = excluded.expire_le, emis_le = excluded.emis_le",
    )
    .bind(domaine)
    .bind(chiffre)
    .bind(paire.expire_le.to_rfc3339())
    .bind(Utc::now().to_rfc3339())
    .execute(base)
    .await
    .map_err(|e| format!("certificat de {domaine} non enregistré : {e}"))?;
    Ok(paire.expire_le)
}

pub async fn charger_certificats(
    base: &SqlitePool,
    coffre: &Coffre,
    certificats: &Certificats,
) -> Result<HashMap<String, DateTime<Utc>>, String> {
    let lignes: Vec<(String, Vec<u8>)> = sqlx::query_as("SELECT domaine, chiffre FROM certificats")
        .fetch_all(base)
        .await
        .map_err(|e| format!("certificats illisibles : {e}"))?;
    let mut expirations = HashMap::new();
    for (domaine, chiffre) in lignes {
        let lu = coffre
            .ouvrir(&domaine_certificat(&domaine), domaine.as_bytes(), &chiffre)
            .map_err(|e| e.to_string())
            .and_then(|clair| serde_json::from_slice::<Paquet>(&clair).map_err(|e| e.to_string()))
            .and_then(|p| {
                let cle = Zeroizing::new(p.key);
                lire_paire(&p.chain, &cle)
            });
        match lu {
            Ok(paire) => {
                certificats.installer(&domaine, paire.cle);
                expirations.insert(domaine, paire.expire_le);
            }
            Err(e) => tracing::warn!("certificat de {domaine} ignoré : {e}"),
        }
    }
    Ok(expirations)
}

pub struct Acme {
    pub annuaire: String,
    pub contact: Option<String>,
    base: SqlitePool,
    coffre: Arc<Coffre>,
    defis: DefisHttp,
    dns: Option<Arc<dyn DefiDns>>,
    certificats: Arc<Certificats>,
    expirations: Mutex<HashMap<String, DateTime<Utc>>>,
    echecs: Mutex<HashMap<String, Instant>>,
    pub reveil: Notify,
}

impl Acme {
    pub fn new(
        annuaire: String,
        contact: Option<String>,
        base: SqlitePool,
        coffre: Arc<Coffre>,
        defis: DefisHttp,
        certificats: Arc<Certificats>,
    ) -> Self {
        Self {
            annuaire,
            contact,
            base,
            coffre,
            defis,
            dns: None,
            certificats,
            expirations: Mutex::default(),
            echecs: Mutex::default(),
            reveil: Notify::new(),
        }
    }

    pub fn avec_dns(mut self, dns: Arc<dyn DefiDns>) -> Self {
        self.dns = Some(dns);
        self
    }

    pub async fn charger(&self) -> Result<usize, String> {
        let e = charger_certificats(&self.base, &self.coffre, &self.certificats).await?;
        let n = e.len();
        *self.expirations.lock().unwrap() = e;
        Ok(n)
    }

    pub fn a_obtenir(&self, domaines: &[String], maintenant: DateTime<Utc>) -> Vec<String> {
        let expirations = self.expirations.lock().unwrap();
        let echecs = self.echecs.lock().unwrap();
        domaines
            .iter()
            .filter(|d| {
                expirations
                    .get(*d)
                    .is_none_or(|e| a_renouveler(*e, maintenant))
            })
            .filter(|d| {
                echecs
                    .get(*d)
                    .is_none_or(|t| t.elapsed() >= PAUSE_APRES_ECHEC)
            })
            .cloned()
            .collect()
    }

    pub async fn tour(&self) {
        let domaines = match super::route::domaines(&self.base).await {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!("ACME : domaines illisibles ({})", e.message);
                return;
            }
        };
        for d in self.a_obtenir(&domaines, Utc::now()) {
            match self.obtenir(&d).await {
                Ok(expire) => {
                    tracing::info!("ACME : certificat de {d} obtenu, expire le {expire}");
                    self.echecs.lock().unwrap().remove(&d);
                }
                Err(e) => {
                    tracing::warn!("ACME : certificat de {d} non obtenu : {e}");
                    self.echecs.lock().unwrap().insert(d, Instant::now());
                }
            }
        }
    }

    pub async fn boucle(self: Arc<Self>) {
        loop {
            self.tour().await;
            tokio::select! {
                () = tokio::time::sleep(PERIODE) => {},
                () = self.reveil.notified() => {},
            }
        }
    }

    async fn compte(&self) -> Result<Account, String> {
        let chiffre: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT chiffre FROM acme_comptes WHERE annuaire = ?")
                .bind(&self.annuaire)
                .fetch_optional(&self.base)
                .await
                .map_err(|e| e.to_string())?;
        let constructeur = Account::builder().map_err(|e| e.to_string())?;
        if let Some(c) = chiffre {
            let clair = self
                .coffre
                .ouvrir(
                    &domaine_compte(&self.annuaire),
                    self.annuaire.as_bytes(),
                    &c,
                )
                .map_err(|e| format!("compte ACME : {e}"))?;
            let identifiants: AccountCredentials =
                serde_json::from_slice(&clair).map_err(|e| e.to_string())?;
            return constructeur
                .from_credentials(identifiants)
                .await
                .map_err(|e| e.to_string());
        }
        let contact = self.contact.as_ref().map(|c| format!("mailto:{c}"));
        let contacts: Vec<&str> = contact.iter().map(String::as_str).collect();
        let (compte, identifiants) = constructeur
            .create(
                &NewAccount {
                    contact: &contacts,
                    terms_of_service_agreed: true,
                    only_return_existing: false,
                },
                self.annuaire.clone(),
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
        let clair = Zeroizing::new(serde_json::to_vec(&identifiants).map_err(|e| e.to_string())?);
        let chiffre = self.coffre.sceller(
            &domaine_compte(&self.annuaire),
            self.annuaire.as_bytes(),
            &clair,
        );
        sqlx::query("INSERT INTO acme_comptes (annuaire, chiffre, cree_le) VALUES (?, ?, ?)")
            .bind(&self.annuaire)
            .bind(chiffre)
            .bind(Utc::now().to_rfc3339())
            .execute(&self.base)
            .await
            .map_err(|e| e.to_string())?;
        tracing::info!("ACME : compte créé chez {}", self.annuaire);
        Ok(compte)
    }

    pub async fn par_dns(&self, domaine: &str) -> bool {
        let joker = domaine.starts_with("*.");
        let proxied = match (&self.dns, joker) {
            (Some(_), false) => crate::dns::depot::proxied(&self.base, domaine)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!("ACME : état DNS de {domaine} illisible ({})", e.message);
                    false
                }),
            _ => false,
        };
        defi_dns(joker, self.dns.is_some(), proxied)
    }

    async fn obtenir(&self, domaine: &str) -> Result<DateTime<Utc>, String> {
        let joker = domaine.starts_with("*.");
        if joker && self.dns.is_none() {
            return Err("un joker exige un défi DNS-01 (DefiDns), non configuré".into());
        }
        let par_dns = self.par_dns(domaine).await;
        if par_dns {
            tracing::info!("ACME : défi DNS-01 pour {domaine}");
        }
        let compte = self.compte().await?;
        let identifiants = [Identifier::Dns(domaine.to_string())];
        let mut commande = compte
            .new_order(&NewOrder::new(&identifiants))
            .await
            .map_err(|e| e.to_string())?;
        let mut poses: Vec<(bool, String)> = vec![];
        let issue = async {
            let mut autorisations = commande.authorizations();
            while let Some(a) = autorisations.next().await {
                let mut a = a.map_err(|e| e.to_string())?;
                match a.status {
                    AuthorizationStatus::Pending => {}
                    AuthorizationStatus::Valid => continue,
                    s => return Err(format!("autorisation {s:?}")),
                }
                let genre = if par_dns {
                    ChallengeType::Dns01
                } else {
                    ChallengeType::Http01
                };
                let mut defi = a
                    .challenge(genre.clone())
                    .ok_or_else(|| format!("défi {genre:?} absent"))?;
                let autorisation = defi.key_authorization();
                match (&self.dns, par_dns) {
                    (Some(dns), true) => {
                        let nom = format!("_acme-challenge.{}", domaine.trim_start_matches("*."));
                        dns.publier(&nom, &autorisation.dns_value()).await?;
                        poses.push((true, nom));
                    }
                    _ => {
                        self.defis.poser(&defi.token, autorisation.as_str());
                        poses.push((false, defi.token.clone()));
                    }
                }
                defi.set_ready().await.map_err(|e| e.to_string())?;
            }
            let politique = RetryPolicy::new().timeout(Duration::from_secs(120));
            let etat = commande
                .poll_ready(&politique)
                .await
                .map_err(|e| e.to_string())?;
            if etat != OrderStatus::Ready {
                return Err(format!("commande {etat:?}"));
            }
            let cle = Zeroizing::new(commande.finalize().await.map_err(|e| e.to_string())?);
            let chaine = commande
                .poll_certificate(&politique)
                .await
                .map_err(|e| e.to_string())?;
            Ok((chaine, cle))
        }
        .await;
        for (dns, nom) in poses {
            if dns {
                if let Some(d) = &self.dns
                    && let Err(e) = d.retirer(&nom).await
                {
                    tracing::warn!("ACME : enregistrement {nom} non retiré : {e}");
                }
            } else {
                self.defis.retirer(&nom);
            }
        }
        let (chaine, cle) = issue?;
        let expire =
            enregistrer_certificat(&self.base, &self.coffre, domaine, &chaine, &cle).await?;
        let paire = lire_paire(&chaine, &cle)?;
        self.certificats.installer(domaine, paire.cle);
        self.expirations
            .lock()
            .unwrap()
            .insert(domaine.to_string(), expire);
        Ok(expire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::tls::tests::auto_signe;

    #[test]
    fn renouvellement_a_trente_jours() {
        let t = Utc::now();
        assert!(a_renouveler(t + chrono::TimeDelta::days(30), t));
        assert!(a_renouveler(t - chrono::TimeDelta::days(1), t));
        assert!(!a_renouveler(t + chrono::TimeDelta::days(31), t));
    }

    #[test]
    fn defis_http() {
        let d = DefisHttp::default();
        d.poser("abc", "abc.empreinte");
        assert_eq!(
            d.reponse("/.well-known/acme-challenge/abc").as_deref(),
            Some("abc.empreinte")
        );
        assert_eq!(d.reponse("/.well-known/acme-challenge/abd"), None);
        assert_eq!(d.reponse("/abc"), None);
        d.retirer("abc");
        assert_eq!(d.reponse("/.well-known/acme-challenge/abc"), None);
    }

    #[tokio::test]
    async fn certificats_chiffres_en_base_et_relus() {
        let base = crate::base::memoire().await;
        let coffre = Arc::new(Coffre::pour_tests());
        let (chaine, cle) = auto_signe(&["a.plbls.fr"]);
        let expire = enregistrer_certificat(&base, &coffre, "a.plbls.fr", &chaine, &cle)
            .await
            .unwrap();
        let brut: Vec<u8> = sqlx::query_scalar("SELECT chiffre FROM certificats")
            .fetch_one(&base)
            .await
            .unwrap();
        let marque = b"PRIVATE KEY";
        assert!(!brut.windows(marque.len()).any(|w| w == marque));
        assert!(!brut.windows(10).any(|w| w == &chaine.as_bytes()[30..40]));
        sqlx::query("INSERT INTO certificats (domaine, chiffre, expire_le, emis_le) SELECT 'b.plbls.fr', chiffre, expire_le, emis_le FROM certificats")
            .execute(&base)
            .await
            .unwrap();
        let certificats = Arc::new(Certificats::default());
        let acme = Acme::new(
            LETS_ENCRYPT_STAGING.into(),
            None,
            base.clone(),
            coffre.clone(),
            DefisHttp::default(),
            certificats.clone(),
        );
        assert_eq!(acme.charger().await.unwrap(), 1);
        assert_eq!(certificats.domaines(), ["a.plbls.fr"]);
        let domaines = vec!["a.plbls.fr".to_string(), "c.plbls.fr".to_string()];
        assert_eq!(acme.a_obtenir(&domaines, Utc::now()), ["c.plbls.fr"]);
        assert_eq!(
            acme.a_obtenir(&domaines, expire - chrono::TimeDelta::days(10)),
            domaines
        );
        acme.echecs
            .lock()
            .unwrap()
            .insert("c.plbls.fr".into(), Instant::now());
        assert!(acme.a_obtenir(&domaines, Utc::now()).is_empty());
        let autre = Coffre::new(&crate::coffre::cle::CleMaitresse::depuis_octets([9; 32]));
        let vide = Certificats::default();
        assert!(
            charger_certificats(&base, &autre, &vide)
                .await
                .unwrap()
                .is_empty()
        );
    }

    struct DnsFaux;

    impl DefiDns for DnsFaux {
        fn publier<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn retirer<'a>(&'a self, _: &'a str) -> Fut<'a, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    #[test]
    fn choix_du_defi() {
        assert!(defi_dns(true, true, false));
        assert!(defi_dns(true, false, false));
        assert!(defi_dns(false, true, true));
        assert!(!defi_dns(false, false, true));
        assert!(!defi_dns(false, true, false));
    }

    #[tokio::test]
    async fn domaine_proxied_par_dns01() {
        let base = crate::base::memoire().await;
        let nouveau = |base: SqlitePool| {
            Acme::new(
                LETS_ENCRYPT_STAGING.into(),
                None,
                base,
                Arc::new(Coffre::pour_tests()),
                DefisHttp::default(),
                Arc::new(Certificats::default()),
            )
        };
        let e = |id: &str, nom: &str| crate::dns::Enregistrement {
            id: id.into(),
            genre: crate::dns::Genre::A,
            nom: nom.into(),
            contenu: "51.15.20.30".into(),
            proxied: Some(true),
            ttl: 1,
            commentaire: None,
        };
        use crate::dns::depot::{GenreGere, marquer};
        marquer(
            &base,
            "z",
            &e("r1", "app.plbls.fr"),
            GenreGere::Domaine,
            true,
        )
        .await
        .unwrap();
        marquer(
            &base,
            "z",
            &e("r2", "web.plbls.fr"),
            GenreGere::Domaine,
            false,
        )
        .await
        .unwrap();
        let avec = nouveau(base.clone()).avec_dns(Arc::new(DnsFaux));
        assert!(avec.par_dns("app.plbls.fr").await);
        assert!(!avec.par_dns("web.plbls.fr").await);
        assert!(!avec.par_dns("autre.plbls.fr").await);
        assert!(avec.par_dns("*.plbls.fr").await);
        let sans = nouveau(base);
        assert!(!sans.par_dns("app.plbls.fr").await);
    }

    #[tokio::test]
    async fn joker_sans_dns_refuse() {
        let acme = Acme::new(
            LETS_ENCRYPT_STAGING.into(),
            None,
            crate::base::memoire().await,
            Arc::new(Coffre::pour_tests()),
            DefisHttp::default(),
            Arc::new(Certificats::default()),
        );
        assert!(
            acme.obtenir("*.plbls.fr")
                .await
                .unwrap_err()
                .contains("DNS-01")
        );
    }
}
