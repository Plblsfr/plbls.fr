use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use super::{
    Conteneur, DetailConteneur, Environnement, ErreurMoteur, Etat, Flux, FluxJournal, Fut,
    Identifiants, Image, Labels, LigneJournal, Moteur, Reseau, Resultat, Sante, Sortie,
    SpecConteneur, SpecEphemere, StatsConteneur, TypeMontage, Volume, reference,
};

pub type Gestionnaire = Arc<dyn Fn(&SpecEphemere) -> Sortie + Send + Sync>;

#[derive(Default)]
struct Interne {
    compteur: u64,
    conteneurs: BTreeMap<String, DetailConteneur>,
    images: Vec<Image>,
    volumes: BTreeMap<String, Volume>,
    reseaux: BTreeMap<String, Reseau>,
    operations: Vec<String>,
    specs: BTreeMap<String, SpecConteneur>,
    tirages: Vec<(String, Option<String>)>,
    journaux: BTreeMap<String, Vec<LigneJournal>>,
    regles: BTreeMap<String, Regle>,
    en_panne: bool,
    stats: BTreeMap<String, StatsConteneur>,
    ephemeres: Vec<SpecEphemere>,
    gestionnaire: Option<Gestionnaire>,
}

#[derive(Clone, Default)]
pub struct Regle {
    pub sante: Option<Sante>,
    pub lignes: Vec<String>,
    pub sort: Option<Etat>,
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

    pub fn tirages(&self) -> Vec<(String, Option<String>)> {
        self.0.lock().unwrap().tirages.clone()
    }

    pub fn references(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .images
            .iter()
            .flat_map(|i| i.tags.iter().chain(i.digests.iter()).cloned())
            .collect()
    }

    pub fn ajouter_image(&self, image: &str, tag: &str) {
        let mut g = self.0.lock().unwrap();
        let r = reference(image, tag);
        for i in &mut g.images {
            i.tags.retain(|t| t != &r);
        }
        g.compteur += 1;
        let n = g.compteur;
        g.images.push(Image {
            id: format!("sha256:{n:064x}"),
            tags: vec![r],
            taille: 1 << 20,
            cree: 0,
            conteneurs: 0,
            digests: vec![format!("{image}@sha256:{:064x}", n + (1 << 32))],
        });
    }

    pub fn regler_image(&self, reference: &str, regle: Regle) {
        self.0
            .lock()
            .unwrap()
            .regles
            .insert(reference.into(), regle);
    }

    pub fn ecrire_journal(&self, nom: &str, ligne: &str) {
        self.ecrire_journal_le(nom, chrono::Utc::now(), Flux::Sortie, ligne);
    }

    pub fn ecrire_journal_le(
        &self,
        nom: &str,
        le: chrono::DateTime<chrono::Utc>,
        flux: Flux,
        ligne: &str,
    ) {
        self.0
            .lock()
            .unwrap()
            .journaux
            .entry(nom.into())
            .or_default()
            .push(LigneJournal {
                t: le.timestamp_nanos_opt().unwrap_or_default(),
                flux,
                texte: ligne.into(),
            });
    }

    pub fn regler_etat(&self, nom: &str, etat: Etat) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.conteneur.etat = etat;
        }
    }

    pub fn noms(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .conteneurs
            .values()
            .map(|d| d.conteneur.nom.clone())
            .collect()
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
                oom: false,
                politique_redemarrage: "no".into(),
                adresses: BTreeMap::new(),
                env: Environnement::default(),
            },
        );
    }

    pub fn regler_detail(&self, nom: &str, commande: Vec<String>, env: Vec<(String, String)>) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.commande = commande;
            d.env = Environnement(env);
        }
    }

    pub fn regler_adresses(&self, nom: &str, adresses: &[(&str, &str)]) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.adresses = adresses
                .iter()
                .map(|(r, a)| (r.to_string(), a.to_string()))
                .collect();
        }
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

    pub fn regler_stats(&self, nom: &str, s: StatsConteneur) {
        self.0.lock().unwrap().stats.insert(nom.into(), s);
    }

    pub fn simuler_redemarrage(&self, nom: &str) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.redemarrages += 1;
            d.conteneur.etat = Etat::EnCours;
            d.demarre_le = Some(chrono::Utc::now().to_rfc3339());
        }
    }

    pub fn simuler_oom(&self, nom: &str, arrete_le: &str) {
        let mut g = self.0.lock().unwrap();
        if let Some(d) = g.conteneurs.values_mut().find(|d| d.conteneur.nom == nom) {
            d.oom = true;
            d.conteneur.etat = Etat::Arrete;
            d.code_sortie = Some(137);
            d.arrete_le = Some(arrete_le.into());
        }
    }

    pub fn env_cree(&self, nom: &str) -> Option<Vec<(String, String)>> {
        self.spec_creee(nom).map(|s| s.env)
    }

    pub fn spec_creee(&self, nom: &str) -> Option<SpecConteneur> {
        self.0.lock().unwrap().specs.get(nom).cloned()
    }

    pub fn regler_ephemere(&self, g: impl Fn(&SpecEphemere) -> Sortie + Send + Sync + 'static) {
        self.0.lock().unwrap().gestionnaire = Some(Arc::new(g));
    }

    pub fn ephemeres(&self) -> Vec<SpecEphemere> {
        self.0.lock().unwrap().ephemeres.clone()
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
        d.oom = false;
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
            let Some(image) = g
                .images
                .iter()
                .find(|i| i.tags.contains(&spec.image) || i.digests.contains(&spec.image))
            else {
                return Err(ErreurMoteur::Introuvable(format!("image {}", spec.image)));
            };
            let regle = image
                .tags
                .iter()
                .chain(image.digests.iter())
                .find_map(|t| g.regles.get(t))
                .cloned()
                .unwrap_or_default();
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
                        sante: regle.sante,
                        cree: i64::try_from(n).unwrap_or_default(),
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
                    oom: false,
                    politique_redemarrage: spec.redemarrage.docker().into(),
                    adresses: spec
                        .reseaux
                        .iter()
                        .enumerate()
                        .map(|(i, r)| (r.clone(), format!("172.{}.0.{}", 18 + i, 1 + n % 250)))
                        .collect(),
                    env: Environnement(spec.env.clone()),
                },
            );
            g.specs.insert(spec.nom.clone(), spec.clone());
            g.journaux.insert(spec.nom.clone(), vec![]);
            g.operations.push(format!("creer {}", spec.nom));
            Ok(id)
        })
    }

    fn demarrer<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            changer_etat(self, "demarrer", id, Etat::EnCours)?;
            let mut g = self.verrou()?;
            let d = trouver(&mut g, id)?;
            let (nom, image) = (d.conteneur.nom.clone(), d.conteneur.image.clone());
            let regle = g
                .images
                .iter()
                .find(|i| i.tags.contains(&image) || i.digests.contains(&image))
                .and_then(|i| {
                    i.tags
                        .iter()
                        .chain(i.digests.iter())
                        .find_map(|t| g.regles.get(t))
                })
                .cloned()
                .unwrap_or_default();
            if let Some(etat) = regle.sort {
                let d = trouver(&mut g, id)?;
                d.conteneur.etat = etat;
                d.code_sortie = Some(1);
            }
            drop(g);
            for l in &regle.lignes {
                self.ecrire_journal(&nom, l);
            }
            Ok(())
        })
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

    fn tirer<'a>(
        &'a self,
        image: &'a str,
        tag: &'a str,
        auth: Option<&'a Identifiants>,
    ) -> Fut<'a, ()> {
        Box::pin(async move {
            if image.contains("introuvable") || tag.contains("introuvable") {
                return Err(ErreurMoteur::Introuvable(format!("image {image}:{tag}")));
            }
            let mut g = self.verrou()?;
            g.operations
                .push(format!("tirer {}", reference(image, tag)));
            g.tirages.push((
                reference(image, tag),
                auth.map(|a| format!("{}@{}", a.utilisateur, a.serveur)),
            ));
            if tag.starts_with("sha256:") {
                let r = format!("{image}@{tag}");
                return if g.images.iter().any(|i| i.digests.contains(&r)) {
                    Ok(())
                } else {
                    Err(ErreurMoteur::Introuvable(format!("image {r}")))
                };
            }
            let r = reference(image, tag);
            if g.images.iter().any(|i| i.tags.contains(&r)) {
                return Ok(());
            }
            drop(g);
            self.ajouter_image(image, tag);
            Ok(())
        })
    }

    fn images(&self) -> Fut<'_, Vec<Image>> {
        Box::pin(async move { Ok(self.verrou()?.images.clone()) })
    }

    fn supprimer_image<'a>(&'a self, r: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let Some(i) = g
                .images
                .iter()
                .position(|i| i.id == r || i.tags.iter().chain(&i.digests).any(|t| t == r))
            else {
                return Err(ErreurMoteur::Introuvable(format!("image {r}")));
            };
            let image = &g.images[i];
            let dernier = image.id == r || image.tags.len() + image.digests.len() == 1;
            if dernier
                && let Some(d) = g.conteneurs.values().find(|d| {
                    let c = &d.conteneur.image;
                    *c == image.id || image.tags.contains(c) || image.digests.contains(c)
                })
            {
                return Err(ErreurMoteur::Conflit(format!(
                    "image {r} utilisée par {}",
                    d.conteneur.nom
                )));
            }
            if dernier {
                g.images.remove(i);
            } else {
                let image = &mut g.images[i];
                image.tags.retain(|t| t != r);
                image.digests.retain(|t| t != r);
            }
            g.operations.push(format!("supprimer_image {r}"));
            Ok(())
        })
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

    fn epingler<'a>(&'a self, image: &'a str, tag: &'a str) -> Fut<'a, String> {
        Box::pin(async move {
            let r = reference(image, tag);
            let g = self.verrou()?;
            let i = g
                .images
                .iter()
                .find(|i| i.tags.contains(&r))
                .ok_or_else(|| ErreurMoteur::Introuvable(format!("image {r}")))?;
            Ok(i.digests.first().cloned().unwrap_or_else(|| i.id.clone()))
        })
    }

    fn journaux<'a>(&'a self, id: &'a str, depuis: i64) -> Fut<'a, Vec<String>> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let nom = trouver(&mut g, id)?.conteneur.nom.clone();
            Ok(g.journaux
                .get(&nom)
                .into_iter()
                .flatten()
                .filter(|l| l.t.div_euclid(1_000_000_000) >= depuis)
                .map(|l| {
                    let t = chrono::DateTime::from_timestamp_nanos(l.t)
                        .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
                    format!("{t} {}", l.texte)
                })
                .collect())
        })
    }

    fn suivre_journaux<'a>(&'a self, id: &'a str, depuis: i64) -> FluxJournal<'a> {
        Box::pin(futures_util::stream::unfold(
            0usize,
            move |mut i| async move {
                if i == usize::MAX {
                    return None;
                }
                loop {
                    {
                        let mut g = match self.verrou() {
                            Ok(g) => g,
                            Err(e) => return Some((Err(e), usize::MAX)),
                        };
                        let (nom, tourne) = match trouver(&mut g, id) {
                            Ok(d) => (d.conteneur.nom.clone(), d.conteneur.etat.tourne()),
                            Err(_) => return None,
                        };
                        let lignes = g.journaux.get(&nom).map(Vec::as_slice).unwrap_or_default();
                        while let Some(l) = lignes.get(i) {
                            i += 1;
                            if l.t.div_euclid(1_000_000_000) >= depuis {
                                return Some((Ok(l.clone()), i));
                            }
                        }
                        if !tourne {
                            return None;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            },
        ))
    }

    fn executer<'a>(&'a self, spec: &'a SpecEphemere) -> Fut<'a, Sortie> {
        Box::pin(async move {
            let gestionnaire = {
                let mut g = self.verrou()?;
                for m in &spec.montages {
                    if m.genre == TypeMontage::Volume && !g.volumes.contains_key(&m.source) {
                        return Err(ErreurMoteur::Introuvable(format!("volume {}", m.source)));
                    }
                }
                if let Some(r) = &spec.reseau
                    && !g.reseaux.contains_key(r)
                {
                    return Err(ErreurMoteur::Introuvable(format!("réseau {r}")));
                }
                g.ephemeres.push(spec.clone());
                g.operations.push(format!(
                    "executer {} {}",
                    spec.image,
                    spec.commande
                        .first()
                        .map(String::as_str)
                        .unwrap_or_default()
                ));
                g.gestionnaire.clone()
            };
            Ok(gestionnaire.map(|f| f(spec)).unwrap_or_default())
        })
    }

    fn mettre_en_pause<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let d = trouver(&mut g, id)?;
            if d.conteneur.etat != Etat::EnCours {
                return Err(ErreurMoteur::Conflit(format!(
                    "{} ne tourne pas",
                    d.conteneur.nom
                )));
            }
            d.conteneur.etat = Etat::EnPause;
            let nom = d.conteneur.nom.clone();
            g.operations.push(format!("pause {nom}"));
            Ok(())
        })
    }

    fn reprendre<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let d = trouver(&mut g, id)?;
            if d.conteneur.etat != Etat::EnPause {
                return Err(ErreurMoteur::Conflit(format!(
                    "{} n'est pas en pause",
                    d.conteneur.nom
                )));
            }
            d.conteneur.etat = Etat::EnCours;
            let nom = d.conteneur.nom.clone();
            g.operations.push(format!("reprendre {nom}"));
            Ok(())
        })
    }

    fn stats<'a>(&'a self, id: &'a str) -> Fut<'a, StatsConteneur> {
        Box::pin(async move {
            let mut g = self.verrou()?;
            let nom = trouver(&mut g, id)?.conteneur.nom.clone();
            Ok(g.stats.get(&nom).copied().unwrap_or_default())
        })
    }
}
