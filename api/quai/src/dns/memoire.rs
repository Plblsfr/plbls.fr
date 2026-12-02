use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use super::{Enregistrement, ErreurDns, FournisseurDns, FutDns, Nouveau, ResultatDns, Zone};

#[derive(Default)]
struct Interne {
    zones: Vec<Zone>,
    enregistrements: BTreeMap<String, Vec<Enregistrement>>,
    compteur: u64,
    panne: Option<String>,
}

#[derive(Default)]
pub struct MemoireDns {
    interne: Mutex<Interne>,
    ecritures: AtomicUsize,
}

fn construire(id: String, n: &Nouveau) -> Enregistrement {
    Enregistrement {
        id,
        genre: n.genre.clone(),
        nom: n.nom.clone(),
        contenu: n.contenu.clone(),
        proxied: n.proxied,
        ttl: n.ttl,
        commentaire: n.commentaire.clone(),
    }
}

impl MemoireDns {
    pub fn avec_zones(zones: &[(&str, &str)]) -> Self {
        let m = Self::default();
        {
            let mut i = m.interne.lock().unwrap();
            for (id, nom) in zones {
                i.zones.push(Zone {
                    id: id.to_string(),
                    nom: nom.to_string(),
                });
                i.enregistrements.insert(id.to_string(), vec![]);
            }
        }
        m
    }

    pub fn ajouter(&self, zone: &str, n: &Nouveau) -> Enregistrement {
        let mut i = self.interne.lock().unwrap();
        i.compteur += 1;
        let e = construire(format!("ext{}", i.compteur), n);
        i.enregistrements
            .entry(zone.to_string())
            .or_default()
            .push(e.clone());
        e
    }

    pub fn tous(&self, zone: &str) -> Vec<Enregistrement> {
        self.interne
            .lock()
            .unwrap()
            .enregistrements
            .get(zone)
            .cloned()
            .unwrap_or_default()
    }

    pub fn panne(&self, message: Option<&str>) {
        self.interne.lock().unwrap().panne = message.map(str::to_string);
    }

    pub fn ecritures(&self) -> usize {
        self.ecritures.load(Ordering::SeqCst)
    }

    fn verifier(&self, i: &Interne, zone: Option<&str>) -> ResultatDns<()> {
        if let Some(p) = &i.panne {
            return Err(ErreurDns(p.clone()));
        }
        if let Some(z) = zone
            && !i.enregistrements.contains_key(z)
        {
            return Err(ErreurDns(format!("zone {z} inconnue")));
        }
        Ok(())
    }
}

impl FournisseurDns for MemoireDns {
    fn zones<'a>(&'a self) -> FutDns<'a, Vec<Zone>> {
        Box::pin(async move {
            let i = self.interne.lock().unwrap();
            self.verifier(&i, None)?;
            Ok(i.zones.clone())
        })
    }

    fn enregistrements<'a>(&'a self, zone: &'a str) -> FutDns<'a, Vec<Enregistrement>> {
        Box::pin(async move {
            let i = self.interne.lock().unwrap();
            self.verifier(&i, Some(zone))?;
            Ok(i.enregistrements[zone].clone())
        })
    }

    fn creer<'a>(&'a self, zone: &'a str, n: &'a Nouveau) -> FutDns<'a, Enregistrement> {
        Box::pin(async move {
            let mut i = self.interne.lock().unwrap();
            self.verifier(&i, Some(zone))?;
            self.ecritures.fetch_add(1, Ordering::SeqCst);
            i.compteur += 1;
            let e = construire(format!("rec{}", i.compteur), n);
            i.enregistrements
                .get_mut(zone)
                .expect("zone vérifiée")
                .push(e.clone());
            Ok(e)
        })
    }

    fn modifier<'a>(
        &'a self,
        zone: &'a str,
        id: &'a str,
        n: &'a Nouveau,
    ) -> FutDns<'a, Enregistrement> {
        Box::pin(async move {
            let mut i = self.interne.lock().unwrap();
            self.verifier(&i, Some(zone))?;
            self.ecritures.fetch_add(1, Ordering::SeqCst);
            let liste = i.enregistrements.get_mut(zone).expect("zone vérifiée");
            let e = liste
                .iter_mut()
                .find(|e| e.id == id)
                .ok_or_else(|| ErreurDns(format!("enregistrement {id} inconnu")))?;
            *e = construire(id.to_string(), n);
            Ok(e.clone())
        })
    }

    fn supprimer<'a>(&'a self, zone: &'a str, id: &'a str) -> FutDns<'a, ()> {
        Box::pin(async move {
            let mut i = self.interne.lock().unwrap();
            self.verifier(&i, Some(zone))?;
            self.ecritures.fetch_add(1, Ordering::SeqCst);
            let liste = i.enregistrements.get_mut(zone).expect("zone vérifiée");
            let avant = liste.len();
            liste.retain(|e| e.id != id);
            if liste.len() == avant {
                return Err(ErreurDns(format!("enregistrement {id} inconnu")));
            }
            Ok(())
        })
    }
}
