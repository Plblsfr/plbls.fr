use std::{net::IpAddr, sync::Arc, time::Duration};

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{Deploiement, EnCours, Evenement, Genre, LIGNES_MAX, Resultat, depot, sante};
use crate::{
    coffre::injection,
    etat::AppState,
    moteur::{Conteneur, LABEL_COULEUR, LABEL_DEPLOIEMENT, Moteur, digest_de},
    proxy::{
        cibles::{self, adresse},
        controle::PERIODE_RECHARGEMENT,
        route,
    },
    registre::nettoyage,
    services::{self, EtatVoulu, Service, Strategie, actions, origine},
};

#[derive(Clone)]
pub struct Suivi {
    pub state: AppState,
    id: i64,
    encours: Arc<EnCours>,
}

impl Suivi {
    pub async fn noter(&self, genre: &str, donnees: Value) {
        let _ordre = self.encours.ecriture.lock().await;
        let e = Evenement {
            seq: self.encours.prochain(),
            le: chrono::Utc::now().to_rfc3339(),
            genre: genre.into(),
            donnees,
        };
        if let Err(err) = depot::ajouter_evenement(self.state.base(), self.id, &e).await {
            tracing::warn!(
                "déploiement {} : évènement non écrit ({})",
                self.id,
                err.message
            );
        }
        let _ = self.encours.diffusion.send(e);
    }

    async fn etape(&self, etape: &str, statut: &str, message: impl Into<String>) {
        self.noter(
            "step",
            json!({"step": etape, "status": statut, "message": message.into()}),
        )
        .await;
    }
}

enum Arret {
    Echec(String),
    Annule,
}

impl<E: std::fmt::Display> From<E> for Arret {
    fn from(e: E) -> Self {
        Arret::Echec(e.to_string())
    }
}

fn erreur(e: crate::http::Erreur) -> Arret {
    Arret::Echec(e.message)
}

struct Execution<'a> {
    suivi: Suivi,
    dep: &'a Deploiement,
    annulation: CancellationToken,
}

pub async fn executer(state: &AppState, dep: &Deploiement, encours: &Arc<EnCours>) -> Deploiement {
    let suivi = Suivi {
        state: state.clone(),
        id: dep.id,
        encours: encours.clone(),
    };
    let ctx = Execution {
        suivi: suivi.clone(),
        dep,
        annulation: encours.annulation.clone(),
    };
    tracing::info!(
        "déploiement {} de {} : {}:{}",
        dep.id,
        dep.service,
        dep.image,
        dep.tag
    );
    let (resultat, message) = match ctx.derouler().await {
        Ok(m) => (Resultat::Reussi, m),
        Err(Arret::Echec(m)) => (Resultat::Echec, m),
        Err(Arret::Annule) => (
            Resultat::Annule,
            "annulé avant la bascule : l'ancienne version n'a pas été touchée".to_string(),
        ),
    };
    if let Err(e) = depot::terminer(state.base(), dep.id, resultat, &message).await {
        tracing::error!("déploiement {} : fin non écrite ({})", dep.id, e.message);
    }
    if resultat == Resultat::Reussi {
        nettoyer(&suivi, &dep.service).await;
    }
    if resultat == Resultat::Echec {
        state.alerter(crate::alertes::Alerte {
            genre: crate::alertes::Genre::Deploiement,
            sujet: crate::metriques::cible_service(&dep.service),
            message: format!(
                "déploiement {} de {} ({}:{}) en échec : {message}",
                dep.id, dep.service, dep.image, dep.tag
            ),
        });
    }
    suivi
        .noter(
            "result",
            json!({"result": resultat.anglais(), "message": message}),
        )
        .await;
    tracing::info!(
        "déploiement {} de {} : {} ({message})",
        dep.id,
        dep.service,
        resultat.anglais()
    );
    depot::lire(state.base(), dep.id)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| dep.clone())
}

async fn nettoyer(suivi: &Suivi, service: &str) {
    let garder = suivi.state.config().images_gardees;
    match nettoyage::nettoyer(&suivi.state, garder, false, Some(service)).await {
        Ok(b) if b.removed.is_empty() && b.errors.is_empty() => {}
        Ok(b) => {
            let statut = if b.errors.is_empty() {
                "done"
            } else {
                "failed"
            };
            suivi.etape("prune", statut, b.resume()).await;
        }
        Err(e) => suivi.etape("prune", "failed", e.message).await,
    }
}

fn couleur(anciens: &[Conteneur]) -> &'static str {
    let vert = anciens
        .iter()
        .filter(|c| c.etat.tourne())
        .any(|c| c.labels.get(LABEL_COULEUR).map(String::as_str) == Some("vert"));
    if vert { "bleu" } else { "vert" }
}

async fn suivre_journal(suivi: Suivi, id: String, arret: CancellationToken) {
    let mut dernier: Option<chrono::DateTime<chrono::FixedOffset>> = None;
    let mut ecrites = 0usize;
    let mut fin = false;
    loop {
        let depuis = dernier.map_or(0, |d| d.timestamp());
        if let Ok(lignes) = suivi.state.moteur().journaux(&id, depuis).await {
            for l in lignes {
                let (t, texte) = l.split_once(' ').unwrap_or(("", l.as_str()));
                let t = chrono::DateTime::parse_from_rfc3339(t).ok();
                if t.is_some() && dernier.is_some() && t <= dernier {
                    continue;
                }
                if t.is_some() {
                    dernier = t;
                }
                ecrites += 1;
                if ecrites > LIGNES_MAX {
                    if ecrites == LIGNES_MAX + 1 {
                        suivi
                            .noter(
                                "log",
                                json!({"line": format!("… journal tronqué à {LIGNES_MAX} lignes")}),
                            )
                            .await;
                    }
                    continue;
                }
                suivi.noter("log", json!({"line": texte})).await;
            }
        }
        if fin {
            return;
        }
        tokio::select! {
            () = arret.cancelled() => fin = true,
            () = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
}

impl Execution<'_> {
    fn m(&self) -> &dyn Moteur {
        self.suivi.state.moteur()
    }

    async fn annulable<T>(&self, f: impl Future<Output = Result<T, Arret>>) -> Result<T, Arret> {
        tokio::select! {
            biased;
            () = self.annulation.cancelled() => Err(Arret::Annule),
            r = f => r,
        }
    }

    async fn tirer(&self) -> Result<String, Arret> {
        let r = self.tirer_epingler().await;
        if let Err(Arret::Echec(m)) = &r {
            self.suivi.etape("pull", "failed", m.clone()).await;
        }
        r
    }

    async fn tirer_epingler(&self) -> Result<String, Arret> {
        let d = self.dep;
        let m = self.m();
        let auth = crate::registre::identifiants_pour(&self.suivi.state, &d.image).await;
        let reference = match &d.digest {
            Some(digest) => {
                let r = format!("{}@{digest}", d.image);
                self.suivi
                    .etape("pull", "started", format!("{r} (version épinglée)"))
                    .await;
                let images = m.images().await?;
                if images.iter().any(|i| &i.id == digest) {
                    digest.clone()
                } else {
                    if !images.iter().any(|i| i.digests.contains(&r)) {
                        m.tirer(&d.image, digest, auth.as_ref()).await?;
                    }
                    r
                }
            }
            None => {
                let r = crate::moteur::reference(&d.image, &d.tag);
                let locale = d.genre == Genre::Reprise
                    && m.images().await?.iter().any(|i| i.tags.contains(&r));
                self.suivi
                    .etape(
                        "pull",
                        "started",
                        if locale {
                            format!("{r} (image présente sur l'hôte, pas de pull)")
                        } else {
                            r.clone()
                        },
                    )
                    .await;
                if !locale {
                    m.tirer(&d.image, &d.tag, auth.as_ref()).await?;
                }
                m.epingler(&d.image, &d.tag).await?
            }
        };
        let digest = digest_de(&reference).to_string();
        depot::regler_digest(self.suivi.state.base(), d.id, &digest)
            .await
            .map_err(erreur)?;
        self.suivi
            .etape("pull", "done", format!("digest {digest}"))
            .await;
        Ok(reference)
    }

    async fn creer(
        &self,
        cible: &Service,
        reference: &str,
        anciens: &mut Vec<Conteneur>,
    ) -> Result<String, Arret> {
        let m = self.m();
        let couleur = couleur(anciens);
        let nom = format!("{}-{couleur}", services::nom_conteneur(&cible.nom));
        if let Some(i) = anciens.iter().position(|c| c.nom == nom) {
            if anciens[i].etat.tourne() {
                return Err(Arret::Echec(format!("{nom} tourne déjà")));
            }
            m.supprimer(&anciens[i].id, false).await?;
            anciens.remove(i);
        }
        self.suivi
            .etape("create", "started", format!("{nom} ({couleur})"))
            .await;
        actions::preparer_ressources(m, cible).await?;
        let ajouts = injection::ajouts(&self.suivi.state, cible)
            .await
            .map_err(erreur)?;
        let mut spec = cible.spec(&nom, &ajouts).map_err(Arret::Echec)?;
        spec.image = reference.into();
        spec.labels.insert(LABEL_COULEUR.into(), couleur.into());
        spec.labels
            .insert(LABEL_DEPLOIEMENT.into(), self.dep.id.to_string());
        let id = m.creer(&spec).await?;
        if let Err(e) = m.demarrer(&id).await {
            m.supprimer(&id, true).await.ok();
            return Err(e.into());
        }
        self.suivi
            .etape("create", "done", format!("{nom} démarré"))
            .await;
        Ok(id)
    }

    async fn sante(&self, id: &str, cible: &Service) -> Result<(), Arret> {
        self.suivi
            .etape("health", "started", "attente du healthcheck")
            .await;
        let arret = CancellationToken::new();
        let journal = tokio::spawn(suivre_journal(
            self.suivi.clone(),
            id.to_string(),
            arret.clone(),
        ));
        let r = self
            .annulable(async {
                sante::attendre(&self.suivi, id, cible)
                    .await
                    .map_err(Arret::Echec)
            })
            .await;
        arret.cancel();
        journal.await.ok();
        match &r {
            Ok(()) => {
                self.suivi
                    .etape("health", "done", "nouvelle version saine")
                    .await
            }
            Err(Arret::Echec(m)) => self.suivi.etape("health", "failed", m.clone()).await,
            Err(Arret::Annule) => {}
        }
        r
    }

    async fn retirer(&self, id: &str, delai: Duration) {
        let m = self.m();
        if m.arreter(id, delai).await.is_err() || m.supprimer(id, false).await.is_err() {
            m.supprimer(id, true).await.ok();
        }
        self.suivi
            .etape("cleanup", "done", "nouveau conteneur supprimé")
            .await;
    }

    async fn retirer_anciens(&self, anciens: &[Conteneur], delai: Duration) -> Vec<String> {
        let m = self.m();
        let mut ennuis = vec![];
        self.suivi
            .etape(
                "stop_old",
                "started",
                format!("{} conteneur(s)", anciens.len()),
            )
            .await;
        for c in anciens {
            if c.etat.tourne()
                && let Err(e) = m.arreter(&c.id, delai).await
            {
                ennuis.push(format!("{} : {e}", c.nom));
                continue;
            }
            if let Err(e) = m.supprimer(&c.id, false).await {
                ennuis.push(format!("{} : {e}", c.nom));
            }
        }
        if ennuis.is_empty() {
            self.suivi
                .etape("stop_old", "done", "ancienne version arrêtée et supprimée")
                .await;
        } else {
            self.suivi
                .etape("stop_old", "failed", ennuis.join(" ; "))
                .await;
        }
        ennuis
    }

    async fn basculer(&self) -> Result<(), Arret> {
        if !self.suivi.encours.basculer() {
            return Err(Arret::Annule);
        }
        depot::marquer_bascule(self.suivi.state.base(), self.dep.id)
            .await
            .map_err(erreur)
    }

    async fn derouler(&self) -> Result<String, Arret> {
        let state = &self.suivi.state;
        let s = services::depot::exiger(state.base(), &self.dep.service)
            .await
            .map_err(erreur)?;
        let mut cible = s.clone();
        cible.definition.image = self.dep.image.clone();
        cible.definition.tag = self.dep.tag.clone();
        let reference = self.annulable(self.tirer()).await?;
        let mut anciens = actions::conteneurs_du_service(self.m(), &s.nom).await?;
        let issue = match (self.dep.genre, cible.definition.strategie) {
            (Genre::Reprise, _) => self.reprise(&cible, &reference, &mut anciens).await?,
            (_, Strategie::BleuVert) => self.bleu_vert(&cible, &reference, &mut anciens).await?,
            (_, Strategie::Recreation) => self.recreation(&cible, &reference, &mut anciens).await?,
        };
        services::depot::remplacer(state.base(), &s.nom, &cible.definition)
            .await
            .map_err(erreur)?;
        services::depot::regler_etat_voulu(state.base(), &s.nom, EtatVoulu::Demarre)
            .await
            .map_err(erreur)?;
        Ok(issue)
    }

    async fn bleu_vert(
        &self,
        cible: &Service,
        reference: &str,
        anciens: &mut Vec<Conteneur>,
    ) -> Result<String, Arret> {
        let state = &self.suivi.state;
        let delai = cible.definition.delai_arret();
        let id = self
            .annulable(self.creer(cible, reference, anciens))
            .await?;
        if let Err(a) = self.sante(&id, cible).await {
            self.retirer(&id, delai).await;
            return Err(a);
        }
        let routee = route::services_routes(state.base())
            .await
            .map_err(erreur)?
            .contains(&cible.nom);
        if routee {
            let d = self.m().inspecter(&id).await?;
            let Some(nouvelle) = adresse(&d, &cible.definition.reseaux) else {
                self.retirer(&id, delai).await;
                return Err(Arret::Echec(
                    "le nouveau conteneur n'a pas d'adresse IP".into(),
                ));
            };
            let ancienne = route::cible(state.base(), &cible.nom)
                .await
                .map_err(erreur)?;
            if let Err(a) = self.basculer().await {
                self.retirer(&id, delai).await;
                return Err(a);
            }
            self.suivi
                .etape(
                    "switch",
                    "started",
                    format!(
                        "{} → {nouvelle}",
                        ancienne.map_or("aucune".to_string(), |a| a.to_string())
                    ),
                )
                .await;
            match cibles::basculer(state, &cible.nom, nouvelle).await {
                Ok(()) => self.suivi.etape("switch", "done", "proxy basculé").await,
                Err(e) if e.code == "proxy_unavailable" => {
                    self.suivi
                        .etape(
                            "switch",
                            "done",
                            "quai-proxy injoignable : la base est à jour, il la relit dans les 5 s",
                        )
                        .await;
                    tokio::time::sleep(PERIODE_RECHARGEMENT + Duration::from_secs(1)).await;
                }
                Err(e) => {
                    self.suivi
                        .etape("switch", "failed", e.message.clone())
                        .await;
                    self.retirer(&id, delai).await;
                    return Err(Arret::Echec(format!("bascule impossible : {}", e.message)));
                }
            }
            if let Some(a) = ancienne.filter(|a| *a != nouvelle) {
                self.drainer(a, cible.definition.delai_drainage()).await;
            }
        } else {
            if let Err(a) = self.basculer().await {
                self.retirer(&id, delai).await;
                return Err(a);
            }
            self.suivi
                .etape(
                    "switch",
                    "skipped",
                    "service sans route : pas de bascule du proxy",
                )
                .await;
        }
        let ennuis = self.retirer_anciens(anciens, delai).await;
        Ok(if ennuis.is_empty() {
            format!(
                "{}:{} en place",
                cible.definition.image, cible.definition.tag
            )
        } else {
            format!(
                "{}:{} en place, ancienne version mal retirée : {}",
                cible.definition.image,
                cible.definition.tag,
                ennuis.join(" ; ")
            )
        })
    }

    async fn drainer(&self, ancienne: IpAddr, delai: Duration) {
        self.suivi
            .etape(
                "drain",
                "started",
                format!("{ancienne}, {} s au plus", delai.as_secs()),
            )
            .await;
        match cibles::drainer(&self.suivi.state, ancienne, delai).await {
            Ok(d) if d.restantes == 0 => {
                self.suivi
                    .etape(
                        "drain",
                        "done",
                        format!("connexions fermées en {} ms", d.attendu_ms),
                    )
                    .await;
            }
            Ok(d) => {
                self.suivi
                    .etape(
                        "drain",
                        "done",
                        format!(
                            "délai atteint, {} connexion(s) coupée(s) par l'arrêt",
                            d.restantes
                        ),
                    )
                    .await;
            }
            Err(e) => {
                self.suivi
                    .etape(
                        "drain",
                        "failed",
                        format!("{} : attente du délai de drainage", e.message),
                    )
                    .await;
                if e.code == "proxy_unavailable" {
                    tokio::time::sleep(delai).await;
                }
            }
        }
    }

    async fn recreation(
        &self,
        cible: &Service,
        reference: &str,
        anciens: &mut Vec<Conteneur>,
    ) -> Result<String, Arret> {
        let m = self.m();
        let delai = cible.definition.delai_arret();
        self.basculer().await?;
        let en_cours: Vec<Conteneur> = anciens
            .iter()
            .filter(|c| c.etat.tourne())
            .cloned()
            .collect();
        self.suivi
            .etape(
                "stop_old",
                "started",
                format!("{} conteneur(s), coupure assumée", en_cours.len()),
            )
            .await;
        for c in &en_cours {
            m.arreter(&c.id, delai).await?;
        }
        for c in anciens.iter_mut() {
            c.etat = crate::moteur::Etat::Arrete;
        }
        self.suivi
            .etape("stop_old", "done", "ancienne version arrêtée")
            .await;
        let restaurer = async |raison: String| {
            let mut redemarres = vec![];
            for c in &en_cours {
                if m.demarrer(&c.id).await.is_ok() {
                    redemarres.push(c.nom.clone());
                }
            }
            self.suivi
                .etape(
                    "restore",
                    "done",
                    format!("ancienne version redémarrée : {}", redemarres.join(", ")),
                )
                .await;
            Arret::Echec(format!("{raison} ; ancienne version redémarrée"))
        };
        let id = match self.creer(cible, reference, anciens).await {
            Ok(id) => id,
            Err(Arret::Echec(e)) => {
                self.suivi.etape("create", "failed", e.clone()).await;
                return Err(restaurer(e).await);
            }
            Err(Arret::Annule) => return Err(restaurer("annulé".into()).await),
        };
        match self.sante(&id, cible).await {
            Ok(()) => {}
            Err(Arret::Echec(e)) => {
                self.retirer(&id, delai).await;
                return Err(restaurer(e).await);
            }
            Err(Arret::Annule) => {
                self.retirer(&id, delai).await;
                return Err(restaurer("annulé".into()).await);
            }
        }
        let ennuis = self.retirer_anciens(anciens, delai).await;
        cibles::signaler(&self.suivi.state, &cible.nom).await;
        Ok(if ennuis.is_empty() {
            format!(
                "{}:{} en place",
                cible.definition.image, cible.definition.tag
            )
        } else {
            format!(
                "{}:{} en place, ancienne version mal retirée : {}",
                cible.definition.image,
                cible.definition.tag,
                ennuis.join(" ; ")
            )
        })
    }

    async fn cible_reprise(&self, id: &str, cible: &Service) {
        let state = &self.suivi.state;
        let routee = match route::services_routes(state.base()).await {
            Ok(r) => r.contains(&cible.nom),
            Err(e) => {
                self.suivi.etape("switch", "failed", e.message).await;
                return;
            }
        };
        if !routee {
            self.suivi
                .etape(
                    "switch",
                    "skipped",
                    "service sans route : pas de bascule du proxy",
                )
                .await;
            return;
        }
        let nouvelle = match self.m().inspecter(id).await {
            Ok(d) => adresse(&d, &cible.definition.reseaux),
            Err(_) => None,
        };
        let Some(nouvelle) = nouvelle else {
            self.suivi
                .etape(
                    "switch",
                    "failed",
                    "le conteneur de Quai n'a pas d'adresse IP",
                )
                .await;
            return;
        };
        self.suivi
            .etape("switch", "started", format!("cible du proxy → {nouvelle}"))
            .await;
        match cibles::basculer(state, &cible.nom, nouvelle).await {
            Ok(()) => self.suivi.etape("switch", "done", "proxy basculé").await,
            Err(e) if e.code == "proxy_unavailable" => {
                self.suivi
                    .etape(
                        "switch",
                        "done",
                        "quai-proxy injoignable : la base est à jour, il la relira",
                    )
                    .await
            }
            Err(e) => self.suivi.etape("switch", "failed", e.message).await,
        }
    }

    async fn arreter_origine(&self, origine: &[Conteneur], delai: Duration) -> Vec<String> {
        let m = self.m();
        self.suivi
            .etape(
                "stop_origin",
                "started",
                format!(
                    "{} (gardé, pas supprimé)",
                    origine
                        .iter()
                        .map(|c| c.nom.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
            .await;
        let mut ennuis = vec![];
        for c in origine {
            if let Err(e) = m.arreter(&c.id, delai).await {
                ennuis.push(format!("{} : {e}", c.nom));
            }
        }
        if ennuis.is_empty() {
            self.suivi
                .etape("stop_origin", "done", "conteneur d'origine arrêté")
                .await;
        } else {
            self.suivi
                .etape("stop_origin", "failed", ennuis.join(" ; "))
                .await;
        }
        ennuis
    }

    async fn relancer_origine(&self, origine: &[Conteneur]) {
        let m = self.m();
        let mut relances = vec![];
        for c in origine {
            if m.demarrer(&c.id).await.is_ok() {
                relances.push(c.nom.clone());
            }
        }
        self.suivi
            .etape(
                "restore",
                "done",
                format!("conteneur d'origine redémarré : {}", relances.join(", ")),
            )
            .await;
    }

    async fn reprise(
        &self,
        cible: &Service,
        reference: &str,
        anciens: &mut Vec<Conteneur>,
    ) -> Result<String, Arret> {
        let delai = cible.definition.delai_arret();
        if let Some(c) = anciens.iter().find(|c| c.etat.tourne()) {
            return Err(Arret::Echec(format!(
                "{} tourne déjà : rien à reprendre",
                c.nom
            )));
        }
        let origine: Vec<Conteneur> = origine::conteneurs(self.m(), cible)
            .await?
            .into_iter()
            .filter(|c| c.etat.tourne())
            .collect();
        let ennuis = match cible.definition.strategie {
            Strategie::BleuVert => {
                let id = self
                    .annulable(self.creer(cible, reference, anciens))
                    .await?;
                if let Err(a) = self.sante(&id, cible).await {
                    self.retirer(&id, delai).await;
                    return Err(a);
                }
                if let Err(a) = self.basculer().await {
                    self.retirer(&id, delai).await;
                    return Err(a);
                }
                self.cible_reprise(&id, cible).await;
                self.arreter_origine(&origine, delai).await
            }
            Strategie::Recreation => {
                self.basculer().await?;
                let ennuis = self.arreter_origine(&origine, delai).await;
                if !ennuis.is_empty() {
                    self.relancer_origine(&origine).await;
                    return Err(Arret::Echec(format!(
                        "conteneur d'origine non arrêté : {}",
                        ennuis.join(" ; ")
                    )));
                }
                let id = match self.creer(cible, reference, anciens).await {
                    Ok(id) => id,
                    Err(a) => {
                        let e = match a {
                            Arret::Echec(e) => e,
                            Arret::Annule => "annulé".into(),
                        };
                        self.suivi.etape("create", "failed", e.clone()).await;
                        self.relancer_origine(&origine).await;
                        return Err(Arret::Echec(format!("{e} ; conteneur d'origine redémarré")));
                    }
                };
                if let Err(a) = self.sante(&id, cible).await {
                    self.retirer(&id, delai).await;
                    self.relancer_origine(&origine).await;
                    let e = match a {
                        Arret::Echec(e) => e,
                        Arret::Annule => "annulé".into(),
                    };
                    return Err(Arret::Echec(format!("{e} ; conteneur d'origine redémarré")));
                }
                self.cible_reprise(&id, cible).await;
                vec![]
            }
        };
        let restes: Vec<Conteneur> = anciens
            .iter()
            .filter(|c| !c.etat.tourne())
            .cloned()
            .collect();
        let mut ennuis = ennuis;
        if !restes.is_empty() {
            ennuis.extend(self.retirer_anciens(&restes, delai).await);
        }
        let quoi = format!(
            "{}:{} repris par Quai, conteneur d'origine arrêté et gardé",
            cible.definition.image, cible.definition.tag
        );
        Ok(if ennuis.is_empty() {
            quoi
        } else {
            format!("{quoi} ; à vérifier : {}", ennuis.join(" ; "))
        })
    }
}
