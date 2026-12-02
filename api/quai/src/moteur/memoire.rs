use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use super::{
    Conteneur, DetailConteneur, ErreurMoteur, Etat, Fut, Image, Labels, Moteur, Reseau, Resultat,
    Sante, SpecConteneur, TypeMontage, Volume, reference,
};

#[derive(Default)]
struct Interne {
    compteur: u64,
    conteneurs: BTreeMap<String, DetailConteneur>,
    images: Vec<Image>,
    volumes: BTreeMap<String, Volume>,
    reseaux: BTreeMap<String, Reseau>,
    operations: Vec<String>,
    envs: BTreeMap<String, Vec<(String, String)>>,
    en_panne: bool,
}

#[derive(Default)]
pub struct Memoire(Mutex<Interne>);

impl Memoire {
    fn verrou(&self) -> Resultat<MutexGuard<'_, Interne>> {
        let g = self.0.lock().unwrap();
        if g.en_panne {
            return Err(ErreurMoteur::Indisponible("panne simulée".into()));
        }
        Ok(g)
    }

    pub fn en_panne(&self, panne: bool) {
        self.0.lock().unwrap().en_panne = panne;
    }

    pub fn operations(&self) -> Vec<String> {
        self.0.lock().unwrap().operations.clone()
    }

    pub fn ajouter_image(&self, image: &str, tag: &str) {
        let mut g = self.0.lock().unwrap();
        g.compteur += 1;
        let id = format!("sha256:{:064x}", g.compteur);
        g.images.push(Image {
            id,
            tags: vec![reference(image, tag)],
            taille: 1 << 20,
            cree: 0,
            conteneurs: 0,
        });
    }

    pub fn ajouter_conteneur(&self, c: Conteneur) {
        self.0.lock().unwrap().conteneurs.insert(
            c.id.clone(),
            DetailConteneur {
                conteneur: c,
                commande: vec![],
                demarre_le: None,
                arrete_le: None,
                code_sortie: None,
                redemarrages: 0,
                politique_redemarrage: "no".into(),
                adresses: BTreeMap::new(),
            },
        );
    }

    pub fn creer_volume_externe(&self, nom: &str) {
        self.0.lock().unwrap().volumes.insert(
            nom.into(),
            Volume {
                nom: nom.into(),
                pilote: "local".into(),
                point_montage: format!("/var/lib/docker/volumes/{nom}/_data"),
                labels: Labels::new(),
                taille: None,
                cree: None,
            },
        );
    }

    pub fn regler_sante(&self, nom: &str, sante: Option<Sante>) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.conteneur.sante = sante;
        }
    }

    pub fn env_cree(&self, nom: &str) -> Option<Vec<(String, String)>> {
        self.0.lock().unwrap().envs.get(nom).cloned()
    }

    pub fn conteneur(&self, nom: &str) -> Option<Conteneur> {
        self.0
            .lock()
            .unwrap()
            .conteneurs
            .values()
            .find(|d| d.conteneur.nom == nom)
            .map(|d| d.conteneur.clone())
    }
}

fn trouver<'a>(g: &'a mut Interne, id: &str) -> Resultat<&'a mut DetailConteneur> {
    g.conteneurs
        .values_mut()
        .find(|d| d.conteneur.id == id || d.conteneur.nom == id)
        .ok_or_else(|| ErreurMoteur::Introuvable(format!("conteneur {id}")))
}

fn changer_etat(m: &Memoire, op: &str, id: &str, etat: Etat) -> Resultat<()> {
    let mut g = m.verrou()?;
    let d = trouver(&mut g, id)?;
    d.conteneur.etat = etat;
    d.conteneur.statut = format!("{etat:?}");
    if etat == Etat::EnCours {
        d.demarre_le = Some(chrono::Utc::now().to_rfc3339());
    } else {
        d.arrete_le = Some(chrono::Utc::now().to_rfc3339());
        d.code_sortie = Some(0);
    }
    let nom = d.conteneur.nom.clone();
    g.operations.push(format!("{op} {nom}"));
    Ok(())
}

impl Moteur for Memoire {
    fn conteneurs(&self) -> Fut<'_, Vec<Conteneur>> {
        Box::pin(async move {
            Ok(self
                .verrou()?
                .conteneurs
                .values()
                .map(|d| d.conteneur.clone())
                .collect())
        })
    }

    fn inspecter<'a>(&'a self, id: &'a str) -> Fut<'a, DetailConteneur> {
        Box::pin(async move { Ok(trouver(&mut *self.verrou()?, id)?.clone()) })
    }

    fn creer<'a>(&'a self, spec: &'a SpecConteneur) -> Fut<'a, String> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            if g.conteneurs.values().any(|d| d.conteneur.nom == spec.nom) {
                return Err(ErreurMoteur::Conflit(format!("nom {} déjà pris", spec.nom)));
            }
            if !g.images.iter().any(|i| i.tags.contains(&spec.image)) {
                return Err(ErreurMoteur::Introuvable(format!("image {}", spec.image)));
            }
            for r in &spec.reseaux {
                if !g.reseaux.contains_key(r) {
                    return Err(ErreurMoteur::Introuvable(format!("réseau {r}")));
                }
            }
            for m in &spec.montages {
                if m.genre == TypeMontage::Volume && !g.volumes.contains_key(&m.source) {
                    g.volumes.insert(
                        m.source.clone(),
                        Volume {
                            nom: m.source.clone(),
                            pilote: "local".into(),
                            point_montage: format!("/var/lib/docker/volumes/{}/_data", m.source),
                            labels: Labels::new(),
                            taille: Some(0),
                            cree: None,
                        },
                    );
                }
            }
            g.compteur += 1;
            let n = g.compteur;
            let id = format!("{:064x}", n);
            g.conteneurs.insert(
                id.clone(),
                DetailConteneur {
                    conteneur: Conteneur {
                        id: id.clone(),
                        nom: spec.nom.clone(),
                        image: spec.image.clone(),
                        etat: Etat::Cree,
                        statut: "Created".into(),
                        sante: None,
                        cree: chrono::Utc::now().timestamp(),
                        labels: spec.labels.clone(),
                        reseaux: spec.reseaux.clone(),
                        montages: spec.montages.clone(),
                        ports: spec.ports.clone(),
                    },
                    commande: spec.commande.clone().unwrap_or_default(),
                    demarre_le: None,
                    arrete_le: None,
                    code_sortie: None,
                    redemarrages: 0,
                    politique_redemarrage: spec.redemarrage.docker().into(),
                    adresses: spec
                        .reseaux
                        .iter()
                        .enumerate()
                        .map(|(i, r)| (r.clone(), format!("172.{}.0.{}", 18 + i, 1 + n % 250)))
                        .collect(),
                },
            );
            g.envs.insert(spec.nom.clone(), spec.env.clone());
            g.operations.push(format!("creer {}", spec.nom));
            Ok(id)
        })
    }

    fn demarrer<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move { changer_etat(self, "demarrer", id, Etat::EnCours) })
    }

    fn arreter<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()> {
        Box::pin(async move {
            changer_etat(
                self,
                &format!("arreter({}s)", delai.as_secs()),
                id,
                Etat::Arrete,
            )
        })
    }

    fn redemarrer<'a>(&'a self, id: &'a str, delai: Duration) -> Fut<'a, ()> {
        Box::pin(async move {
            changer_etat(
                self,
                &format!("redemarrer({}s)", delai.as_secs()),
                id,
                Etat::EnCours,
            )?;
            trouver(&mut *self.verrou()?, id)?.redemarrages += 1;
            Ok(())
        })
    }

    fn supprimer<'a>(&'a self, id: &'a str, forcer: bool) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let d = trouver(&mut g, id)?;
            if d.conteneur.etat.tourne() && !forcer {
                return Err(ErreurMoteur::Conflit("conteneur en cours".into()));
            }
            let (cle, nom) = (d.conteneur.id.clone(), d.conteneur.nom.clone());
            g.conteneurs.remove(&cle);
            g.operations.push(format!("supprimer {nom}"));
            Ok(())
        })
    }

    fn tirer<'a>(&'a self, image: &'a str, tag: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            if image.contains("introuvable") {
                return Err(ErreurMoteur::Introuvable(format!("image {image}:{tag}")));
            }
            self.verrou()?
                .operations
                .push(format!("tirer {}", reference(image, tag)));
            self.ajouter_image(image, tag);
            Ok(())
        })
    }

    fn images(&self) -> Fut<'_, Vec<Image>> {
        Box::pin(async move { Ok(self.verrou()?.images.clone()) })
    }

    fn creer_volume<'a>(&'a self, nom: &'a str, labels: &'a Labels) -> Fut<'a, Volume> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let v = Volume {
                nom: nom.into(),
                pilote: "local".into(),
                point_montage: format!("/var/lib/docker/volumes/{nom}/_data"),
                labels: labels.clone(),
                taille: Some(0),
                cree: Some(chrono::Utc::now().to_rfc3339()),
            };
            g.volumes.entry(nom.into()).or_insert_with(|| v.clone());
            g.operations.push(format!("creer_volume {nom}"));
            Ok(g.volumes[nom].clone())
        })
    }

    fn volumes(&self) -> Fut<'_, Vec<Volume>> {
        Box::pin(async move { Ok(self.verrou()?.volumes.values().cloned().collect()) })
    }

    fn supprimer_volume<'a>(&'a self, nom: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            if !g.volumes.contains_key(nom) {
                return Err(ErreurMoteur::Introuvable(format!("volume {nom}")));
            }
            if let Some(d) = g.conteneurs.values().find(|d| {
                d.conteneur
                    .montages
                    .iter()
                    .any(|m| m.genre == TypeMontage::Volume && m.source == nom)
            }) {
                return Err(ErreurMoteur::Conflit(format!(
                    "volume {nom} monté par {}",
                    d.conteneur.nom
                )));
            }
            g.volumes.remove(nom);
            g.operations.push(format!("supprimer_volume {nom}"));
            Ok(())
        })
    }

    fn creer_reseau<'a>(
        &'a self,
        nom: &'a str,
        interne: bool,
        labels: &'a Labels,
    ) -> Fut<'a, Reseau> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            if g.reseaux.contains_key(nom) {
                return Err(ErreurMoteur::Conflit(format!("réseau {nom} existant")));
            }
            g.compteur += 1;
            let r = Reseau {
                id: format!("{:064x}", g.compteur),
                nom: nom.into(),
                pilote: "bridge".into(),
                interne,
                labels: labels.clone(),
            };
            g.reseaux.insert(nom.into(), r.clone());
            g.operations.push(format!("creer_reseau {nom}"));
            Ok(r)
        })
    }

    fn reseaux(&self) -> Fut<'_, Vec<Reseau>> {
        Box::pin(async move { Ok(self.verrou()?.reseaux.values().cloned().collect()) })
    }

    fn connecter<'a>(&'a self, reseau: &'a str, conteneur: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            if !g.reseaux.contains_key(reseau) {
                return Err(ErreurMoteur::Introuvable(format!("réseau {reseau}")));
            }
            let d = trouver(&mut g, conteneur)?;
            if !d.conteneur.reseaux.iter().any(|r| r == reseau) {
                d.conteneur.reseaux.push(reseau.into());
            }
            let nom = d.conteneur.nom.clone();
            g.operations.push(format!("connecter {reseau} {nom}"));
            Ok(())
        })
    }
}
