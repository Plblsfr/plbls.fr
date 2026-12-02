use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use arc_swap::ArcSwap;
use serde::Serialize;
use tokio::sync::Notify;

use super::table::{Entree, Resolution, TableRoutage};

pub struct Aiguilleur {
    table: ArcSwap<TableRoutage>,
    ouvertes: Mutex<HashMap<IpAddr, usize>>,
    liberee: Notify,
}

pub struct Jeton {
    aiguilleur: Arc<Aiguilleur>,
    ip: IpAddr,
}

impl std::fmt::Debug for Jeton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Jeton({})", self.ip)
    }
}

impl Drop for Jeton {
    fn drop(&mut self) {
        let mut o = self.aiguilleur.ouvertes.lock().unwrap();
        if let Some(n) = o.get_mut(&self.ip) {
            *n -= 1;
            if *n == 0 {
                o.remove(&self.ip);
            }
        }
        drop(o);
        self.aiguilleur.liberee.notify_waiters();
    }
}

pub enum Prise {
    Aucune,
    SansCible(Arc<Entree>),
    Cible(Arc<Entree>, SocketAddr, Jeton),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Drainage {
    #[serde(rename = "remaining")]
    pub restantes: usize,
    #[serde(rename = "waited_ms")]
    pub attendu_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncoreRoutee(pub IpAddr);

impl std::fmt::Display for EncoreRoutee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} reçoit encore des requêtes : basculer avant de drainer",
            self.0
        )
    }
}

impl Aiguilleur {
    pub fn new(table: TableRoutage) -> Arc<Self> {
        Arc::new(Self {
            table: ArcSwap::from_pointee(table),
            ouvertes: Mutex::default(),
            liberee: Notify::new(),
        })
    }

    pub fn table(&self) -> Arc<TableRoutage> {
        self.table.load_full()
    }

    pub fn remplacer(&self, table: TableRoutage) -> bool {
        let _o = self.ouvertes.lock().unwrap();
        if **self.table.load() == table {
            return false;
        }
        self.table.store(Arc::new(table));
        true
    }

    pub fn basculer(&self, service: &str, cible: IpAddr) -> Option<IpAddr> {
        let _o = self.ouvertes.lock().unwrap();
        let actuelle = self.table.load();
        let ancienne = actuelle.cible(service);
        self.table
            .store(Arc::new(actuelle.avec_cible(service, cible)));
        ancienne
    }

    pub fn prendre(self: &Arc<Self>, hote: &str, chemin: &str) -> Prise {
        let mut o = self.ouvertes.lock().unwrap();
        match self.table.load().resoudre(hote, chemin) {
            Resolution::Aucune => Prise::Aucune,
            Resolution::SansCible(e) => Prise::SansCible(e),
            Resolution::Cible(e, adresse) => {
                *o.entry(adresse.ip()).or_default() += 1;
                Prise::Cible(
                    e,
                    adresse,
                    Jeton {
                        aiguilleur: self.clone(),
                        ip: adresse.ip(),
                    },
                )
            }
        }
    }

    pub fn ouvertes(&self, ip: IpAddr) -> usize {
        self.ouvertes
            .lock()
            .unwrap()
            .get(&ip)
            .copied()
            .unwrap_or_default()
    }

    pub fn toutes_ouvertes(&self) -> BTreeMap<IpAddr, usize> {
        self.ouvertes
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| (*k, *v))
            .collect()
    }

    pub async fn drainer(
        &self,
        ancienne: IpAddr,
        delai: Duration,
    ) -> Result<Drainage, EncoreRoutee> {
        let debut = Instant::now();
        let fin = tokio::time::Instant::now() + delai;
        loop {
            let liberee = self.liberee.notified();
            tokio::pin!(liberee);
            liberee.as_mut().enable();
            let restantes = {
                let o = self.ouvertes.lock().unwrap();
                if self.table.load().routee(ancienne) {
                    return Err(EncoreRoutee(ancienne));
                }
                o.get(&ancienne).copied().unwrap_or_default()
            };
            if restantes == 0 || tokio::time::Instant::now() >= fin {
                return Ok(Drainage {
                    restantes,
                    attendu_ms: u64::try_from(debut.elapsed().as_millis()).unwrap_or(u64::MAX),
                });
            }
            tokio::select! {
                () = liberee => {},
                () = tokio::time::sleep_until(fin) => {},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::route::{Definition, Options, Route};

    fn aiguilleur() -> Arc<Aiguilleur> {
        let r = Route {
            id: 1,
            definition: Definition {
                domaine: "a.fr".into(),
                prefixe: String::new(),
                service: "web".into(),
                port: 80,
                options: Options::default(),
            },
            cree_le: String::new(),
            modifie_le: String::new(),
        };
        Aiguilleur::new(TableRoutage::new(
            &[r],
            BTreeMap::from([("web".to_string(), "10.0.0.1".parse().unwrap())]),
        ))
    }

    fn jeton(a: &Arc<Aiguilleur>) -> Jeton {
        match a.prendre("a.fr", "/") {
            Prise::Cible(_, _, j) => j,
            _ => panic!("cible attendue"),
        }
    }

    #[tokio::test]
    async fn compteurs_et_drainage() {
        let a = aiguilleur();
        let ancienne: IpAddr = "10.0.0.1".parse().unwrap();
        let nouvelle: IpAddr = "10.0.0.2".parse().unwrap();
        let j1 = jeton(&a);
        let j2 = jeton(&a);
        assert_eq!(a.ouvertes(ancienne), 2);
        assert_eq!(
            a.drainer(ancienne, Duration::from_millis(10)).await,
            Err(EncoreRoutee(ancienne))
        );
        assert_eq!(a.basculer("web", nouvelle), Some(ancienne));
        let j3 = jeton(&a);
        assert_eq!(a.ouvertes(nouvelle), 1);
        let d = a
            .drainer(ancienne, Duration::from_millis(50))
            .await
            .unwrap();
        assert_eq!(d.restantes, 2);
        assert!(d.attendu_ms >= 50);
        drop(j1);
        let a2 = a.clone();
        let attente =
            tokio::spawn(async move { a2.drainer(ancienne, Duration::from_secs(10)).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!attente.is_finished());
        drop(j2);
        let d = attente.await.unwrap().unwrap();
        assert_eq!(d.restantes, 0);
        assert!(d.attendu_ms < 5000);
        assert_eq!(a.toutes_ouvertes(), BTreeMap::from([(nouvelle, 1)]));
        drop(j3);
        assert!(a.toutes_ouvertes().is_empty());
    }

    #[test]
    fn remplacer_signale_un_changement() {
        let a = aiguilleur();
        let t = (*a.table()).clone();
        assert!(!a.remplacer(t.clone()));
        assert!(a.remplacer(TableRoutage::default()));
        assert!(matches!(a.prendre("a.fr", "/"), Prise::Aucune));
    }
}
