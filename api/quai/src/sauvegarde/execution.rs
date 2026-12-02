use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::{
    Activite, Depot, Element, ElementEnvoye, Genre, Occupation,
    cibles::{self, Cible, GenreCible},
    destination,
    index::{self, Ajout, EtatVerification},
    planification::Planification,
    sources,
};
use crate::{
    alertes::{self, Alerte},
    deploiement::{Auteur, Resultat},
    etat::AppState,
    http::Erreur,
};

pub const PERIODE_PLANIFICATION: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Declenchement {
    #[serde(rename = "manual")]
    Manuel,
    #[serde(rename = "scheduled")]
    Planifie,
}

impl Declenchement {
    fn texte(self) -> &'static str {
        match self {
            Declenchement::Manuel => "manuel",
            Declenchement::Planifie => "planifie",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ElementExecution {
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "kind")]
    pub genre: Genre,
    #[serde(rename = "result")]
    pub resultat: Resultat,
    #[serde(rename = "size")]
    pub taille: Option<i64>,
    #[serde(rename = "uploaded_size")]
    pub taille_envoyee: Option<i64>,
    #[serde(rename = "new_chunks")]
    pub blocs_nouveaux: Option<i64>,
    #[serde(rename = "reused_chunks")]
    pub blocs_reutilises: Option<i64>,
    #[serde(rename = "duration_ms")]
    pub duree_ms: i64,
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Execution {
    pub id: i64,
    pub target_id: Option<i64>,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "kind")]
    pub genre: GenreCible,
    #[serde(rename = "trigger")]
    pub declenchement: Declenchement,
    #[serde(rename = "author")]
    pub auteur: Option<Auteur>,
    #[serde(rename = "started_at")]
    pub debut: String,
    #[serde(rename = "finished_at")]
    pub fin: Option<String>,
    #[serde(rename = "result")]
    pub resultat: Resultat,
    pub message: Option<String>,
    #[serde(rename = "snapshot")]
    pub instantane: Option<String>,
    #[serde(rename = "total_size")]
    pub taille_totale: Option<i64>,
    #[serde(rename = "uploaded_size")]
    pub taille_envoyee: Option<i64>,
    #[serde(rename = "pruned_snapshots")]
    pub supprimes: Option<i64>,
    #[serde(rename = "freed_size")]
    pub liberes: Option<i64>,
    pub elements: Vec<ElementExecution>,
}

fn entier(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn genre_element(v: &str) -> Genre {
    match v {
        "postgres" => Genre::Postgres,
        "volume" => Genre::Volume,
        _ => Genre::Etat,
    }
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT id, cible, nom_cible, genre, declenchement, sub, nom, debut, fin, resultat, message, instantane, taille_totale, taille_envoyee, supprimes, liberes FROM sauvegarde_executions ", $fin)
    };
}

fn ligne(l: &SqliteRow) -> Execution {
    let sub: Option<String> = l.get("sub");
    let nom: Option<String> = l.get("nom");
    Execution {
        id: l.get("id"),
        target_id: l.get("cible"),
        cible: l.get("nom_cible"),
        genre: GenreCible::lire(l.get("genre")).unwrap_or(GenreCible::Etat),
        declenchement: if l.get::<&str, _>("declenchement") == "planifie" {
            Declenchement::Planifie
        } else {
            Declenchement::Manuel
        },
        auteur: sub.map(|sub| Auteur {
            sub,
            nom: nom.unwrap_or_default(),
        }),
        debut: l.get("debut"),
        fin: l.get("fin"),
        resultat: Resultat::lire(l.get("resultat")),
        message: l.get("message"),
        instantane: l.get("instantane"),
        taille_totale: l.get("taille_totale"),
        taille_envoyee: l.get("taille_envoyee"),
        supprimes: l.get("supprimes"),
        liberes: l.get("liberes"),
        elements: vec![],
    }
}

async fn avec_elements(base: &SqlitePool, mut e: Execution) -> Result<Execution, Erreur> {
    e.elements = sqlx::query(
        "SELECT nom, genre, resultat, taille, taille_envoyee, blocs_nouveaux, blocs_reutilises, duree_ms, message
         FROM sauvegarde_execution_elements WHERE execution = ? ORDER BY rang",
    )
    .bind(e.id)
    .fetch_all(base)
    .await?
    .iter()
    .map(|l| ElementExecution {
        nom: l.get("nom"),
        genre: genre_element(l.get("genre")),
        resultat: Resultat::lire(l.get("resultat")),
        taille: l.get("taille"),
        taille_envoyee: l.get("taille_envoyee"),
        blocs_nouveaux: l.get("blocs_nouveaux"),
        blocs_reutilises: l.get("blocs_reutilises"),
        duree_ms: l.get("duree_ms"),
        message: l.get("message"),
    })
    .collect();
    Ok(e)
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Execution>, Erreur> {
    let Some(l) = sqlx::query(choisir!("WHERE id = ?"))
        .bind(id)
        .fetch_optional(base)
        .await?
    else {
        return Ok(None);
    };
    Ok(Some(avec_elements(base, ligne(&l)).await?))
}

pub async fn exiger(base: &SqlitePool, id: i64) -> Result<Execution, Erreur> {
    lire(base, id)
        .await?
        .ok_or_else(|| Erreur::introuvable(format!("exécution {id} inconnue")))
}

pub async fn lister(
    base: &SqlitePool,
    cible: Option<&str>,
    limite: i64,
    avant: i64,
) -> Result<Vec<Execution>, Erreur> {
    let lignes = sqlx::query(choisir!(
        "WHERE id < ? AND (? IS NULL OR nom_cible = ?) ORDER BY id DESC LIMIT ?"
    ))
    .bind(avant)
    .bind(cible)
    .bind(cible)
    .bind(limite)
    .fetch_all(base)
    .await?;
    let mut sortie = Vec::with_capacity(lignes.len());
    for l in &lignes {
        sortie.push(avec_elements(base, ligne(l)).await?);
    }
    Ok(sortie)
}

pub async fn derniere(base: &SqlitePool, cible: &str) -> Result<Option<Execution>, Erreur> {
    Ok(lister(base, Some(cible), 1, i64::MAX)
        .await?
        .into_iter()
        .next())
}

async fn creer(
    base: &SqlitePool,
    c: &Cible,
    d: Declenchement,
    auteur: Option<&Auteur>,
) -> Result<i64, Erreur> {
    Ok(sqlx::query_scalar(
        "INSERT INTO sauvegarde_executions (cible, nom_cible, genre, declenchement, sub, nom, debut, resultat)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'en_cours') RETURNING id",
    )
    .bind(c.id)
    .bind(&c.nom)
    .bind(c.genre.texte())
    .bind(d.texte())
    .bind(auteur.map(|a| a.sub.as_str()))
    .bind(auteur.map(|a| a.nom.as_str()))
    .bind(Utc::now().to_rfc3339())
    .fetch_one(base)
    .await?)
}

async fn noter_element(
    base: &SqlitePool,
    execution: i64,
    rang: i64,
    e: &ElementExecution,
) -> Result<(), Erreur> {
    sqlx::query(
        "INSERT INTO sauvegarde_execution_elements (execution, rang, nom, genre, resultat, taille, taille_envoyee, blocs_nouveaux, blocs_reutilises, duree_ms, message)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(execution)
    .bind(rang)
    .bind(&e.nom)
    .bind(e.genre.texte())
    .bind(e.resultat.texte())
    .bind(e.taille)
    .bind(e.taille_envoyee)
    .bind(e.blocs_nouveaux)
    .bind(e.blocs_reutilises)
    .bind(e.duree_ms)
    .bind(&e.message)
    .execute(base)
    .await?;
    Ok(())
}

#[derive(Default)]
struct Bilan {
    instantane: Option<String>,
    taille_totale: Option<i64>,
    taille_envoyee: Option<i64>,
    supprimes: Option<i64>,
    liberes: Option<i64>,
    erreurs: Vec<String>,
    envoyes: usize,
}

async fn terminer(base: &SqlitePool, id: i64, b: &Bilan) -> Result<(), Erreur> {
    let (resultat, message) = if b.erreurs.is_empty() {
        (
            Resultat::Reussi,
            format!("{} élément(s) sauvegardé(s)", b.envoyes),
        )
    } else {
        (Resultat::Echec, b.erreurs.join(" ; "))
    };
    sqlx::query(
        "UPDATE sauvegarde_executions SET resultat = ?, message = ?, fin = ?, instantane = ?, taille_totale = ?, taille_envoyee = ?, supprimes = ?, liberes = ?
         WHERE id = ?",
    )
    .bind(resultat.texte())
    .bind(message)
    .bind(Utc::now().to_rfc3339())
    .bind(&b.instantane)
    .bind(b.taille_totale)
    .bind(b.taille_envoyee)
    .bind(b.supprimes)
    .bind(b.liberes)
    .bind(id)
    .execute(base)
    .await?;
    Ok(())
}

struct Collecte<'a> {
    state: &'a AppState,
    id: i64,
    rang: i64,
    reussis: Vec<ElementEnvoye>,
    erreurs: Vec<String>,
}

impl Collecte<'_> {
    async fn noter(
        &mut self,
        nom: &str,
        genre: Genre,
        debut: Instant,
        r: Result<ElementEnvoye, String>,
    ) {
        let duree_ms = i64::try_from(debut.elapsed().as_millis()).unwrap_or(i64::MAX);
        let e = match &r {
            Ok(env) => ElementExecution {
                nom: nom.into(),
                genre,
                resultat: Resultat::Reussi,
                taille: Some(entier(env.element.taille)),
                taille_envoyee: Some(entier(env.element.taille_envoyee)),
                blocs_nouveaux: Some(entier(env.blocs_nouveaux)),
                blocs_reutilises: Some(entier(env.blocs_reutilises)),
                duree_ms,
                message: None,
            },
            Err(m) => ElementExecution {
                nom: nom.into(),
                genre,
                resultat: Resultat::Echec,
                taille: None,
                taille_envoyee: None,
                blocs_nouveaux: None,
                blocs_reutilises: None,
                duree_ms,
                message: Some(m.clone()),
            },
        };
        self.rang += 1;
        if let Err(err) = noter_element(self.state.base(), self.id, self.rang, &e).await {
            tracing::error!(
                "élément {nom} de l'exécution {} non noté : {}",
                self.id,
                err.message
            );
        }
        match r {
            Ok(env) => self.reussis.push(env),
            Err(m) => self.erreurs.push(format!("{nom} : {m}")),
        }
    }
}

async fn envoyer(
    session: &super::Session,
    nom: &str,
    genre: Genre,
    fichier: Result<std::path::PathBuf, String>,
) -> Result<ElementEnvoye, String> {
    let fichier = fichier?;
    let r = session
        .envoyer(&Element {
            nom: nom.into(),
            genre,
            source: fichier.clone(),
        })
        .await
        .map_err(|e| e.to_string());
    sources::effacer(&fichier).await;
    r
}

async fn extraire(
    state: &AppState,
    c: &Cible,
    dossier: &std::path::Path,
    session: &super::Session,
    col: &mut Collecte<'_>,
) -> Result<(), String> {
    match c.genre {
        GenreCible::Etat => {
            let debut = Instant::now();
            let f = sources::copier_etat(state, dossier).await;
            let r = envoyer(session, sources::FICHIER_ETAT, Genre::Etat, f).await;
            col.noter(sources::FICHIER_ETAT, Genre::Etat, debut, r)
                .await;
        }
        GenreCible::Volumes => {
            for v in &c.volumes {
                let debut = Instant::now();
                let f = sources::archiver_volume(state, dossier, v).await;
                let r = envoyer(session, &v.nom, Genre::Volume, f).await;
                col.noter(&v.nom, Genre::Volume, debut, r).await;
            }
        }
        GenreCible::Postgres => {
            let p = c.postgres.as_ref().ok_or("paramètres postgres absents")?;
            let pg = sources::Postgres {
                p,
                mot_de_passe: sources::mot_de_passe(state, &p.mot_de_passe).await?,
            };
            for base in pg.bases(state, dossier).await? {
                let debut = Instant::now();
                let f = pg.dumper(state, dossier, &base).await;
                let r = envoyer(session, &base, Genre::Postgres, f).await;
                col.noter(&base, Genre::Postgres, debut, r).await;
            }
        }
    }
    Ok(())
}

async fn appliquer_retention(
    state: &AppState,
    depot: &Depot,
    c: &Cible,
    b: &mut Bilan,
) -> Result<(), String> {
    let manifestes = depot
        .instantanes(Some(&c.nom))
        .await
        .map_err(|e| e.to_string())?;
    let paires: Vec<(String, DateTime<Utc>)> =
        manifestes.iter().map(|m| (m.id.clone(), m.date)).collect();
    let tri = super::appliquer(&c.retention, &paires, &Local);
    for id in &tri.supprimer {
        depot
            .supprimer_instantane(&c.nom, id)
            .await
            .map_err(|e| e.to_string())?;
        index::supprimer(state.base(), &c.nom, id)
            .await
            .map_err(|e| e.message)?;
    }
    b.supprimes = Some(tri.supprimer.len() as i64);
    let l = depot.ramasser().await.map_err(|e| e.to_string())?;
    b.liberes = Some(entier(l.taille));
    Ok(())
}

async fn derouler(state: &AppState, id: i64, c: &Cible, b: &mut Bilan) -> Result<(), String> {
    let depot = destination::ouvrir(state).await.map_err(|e| e.message)?;
    let session = depot.session().await.map_err(|e| e.to_string())?;
    let dossier = sources::dossier_execution(state, id);
    sources::creer_dossier(&dossier)?;
    let date = Utc::now();
    let mut col = Collecte {
        state,
        id,
        rang: 0,
        reussis: vec![],
        erreurs: vec![],
    };
    let r = extraire(state, c, &dossier, &session, &mut col).await;
    sources::effacer(&dossier).await;
    b.erreurs.append(&mut col.erreurs);
    r?;
    if col.reussis.is_empty() {
        return Err("aucun élément sauvegardé".into());
    }
    b.envoyes = col.reussis.len();
    let resume = session
        .sceller(&c.nom, date, col.reussis)
        .await
        .map_err(|e| e.to_string())?;
    b.instantane = Some(resume.id.clone());
    b.taille_totale = Some(entier(resume.taille_totale));
    b.taille_envoyee = Some(entier(resume.taille_envoyee));
    index::inserer(state.base(), &Ajout::from(&resume))
        .await
        .map_err(|e| e.message)?;
    let v = depot
        .verifier_leger(&c.nom, &resume.id)
        .await
        .map_err(|e| e.to_string())?;
    if !v.intacte() {
        let m = format!("{} bloc(s) manquant(s) après l'envoi", v.manquants.len());
        index::marquer(
            state.base(),
            &c.nom,
            &resume.id,
            EtatVerification::Echec,
            Some(&m),
        )
        .await
        .map_err(|e| e.message)?;
        return Err(m);
    }
    if b.erreurs.is_empty() {
        appliquer_retention(state, &depot, c, b).await?;
    }
    destination::mesurer(state, &depot).await;
    Ok(())
}

pub async fn executer(state: &AppState, id: i64, c: &Cible) -> Execution {
    let mut b = Bilan::default();
    if let Err(e) = derouler(state, id, c, &mut b).await {
        b.erreurs.push(e);
    }
    if let Err(e) = terminer(state.base(), id, &b).await {
        tracing::error!("exécution {id} non close : {}", e.message);
    }
    if b.erreurs.is_empty() {
        tracing::info!(cible = c.nom, id, "sauvegarde réussie");
    } else {
        state.sauvegardes().alerter(Alerte {
            genre: alertes::Genre::Sauvegarde,
            sujet: format!("backup:target/{}", c.id),
            message: format!(
                "sauvegarde {} (exécution {id}) en échec : {}",
                c.nom,
                b.erreurs.join(" ; ")
            ),
        });
    }
    match lire(state.base(), id).await {
        Ok(Some(e)) => e,
        _ => Execution {
            id,
            target_id: Some(c.id),
            cible: c.nom.clone(),
            genre: c.genre,
            declenchement: Declenchement::Manuel,
            auteur: None,
            debut: String::new(),
            fin: None,
            resultat: Resultat::Echec,
            message: None,
            instantane: None,
            taille_totale: None,
            taille_envoyee: None,
            supprimes: None,
            liberes: None,
            elements: vec![],
        },
    }
}

pub fn activite(c: &Cible) -> Activite {
    Activite::new("run", Some(&c.nom), None)
}

pub async fn lancer(
    state: &AppState,
    occupation: Occupation,
    c: Cible,
    d: Declenchement,
    auteur: Option<&Auteur>,
) -> Result<(Execution, tokio::task::JoinHandle<Execution>), Erreur> {
    let id = creer(state.base(), &c, d, auteur).await?;
    occupation.regler_id(id);
    let e = exiger(state.base(), id).await?;
    let etat = state.clone();
    let tache = tokio::spawn(async move {
        let fini = executer(&etat, id, &c).await;
        drop(occupation);
        fini
    });
    Ok((e, tache))
}

pub async fn verifier(state: &AppState, cible: &str, id: &str) -> Result<EtatVerification, Erreur> {
    let r = async {
        let depot = destination::ouvrir(state).await.map_err(|e| e.message)?;
        depot
            .verifier_complet(cible, id)
            .await
            .map_err(|e| e.to_string())
    }
    .await;
    let (etat, message) = match r {
        Ok(v) if v.intacte() => (
            EtatVerification::Verifie,
            format!("{} bloc(s) vérifié(s)", v.blocs),
        ),
        Ok(v) => (
            EtatVerification::Echec,
            format!(
                "{} bloc(s) manquant(s), {} altéré(s) sur {}",
                v.manquants.len(),
                v.alteres.len(),
                v.blocs
            ),
        ),
        Err(m) => (EtatVerification::Echec, m),
    };
    index::marquer(state.base(), cible, id, etat, Some(&message)).await?;
    if etat == EtatVerification::Echec {
        state.sauvegardes().alerter(Alerte {
            genre: alertes::Genre::Verification,
            sujet: format!("backup:snapshot/{id}"),
            message: format!("vérification de l'instantané {cible}/{id} en échec : {message}"),
        });
    }
    Ok(etat)
}

pub fn lancer_verification(
    state: &AppState,
    occupation: Occupation,
    cible: String,
    id: String,
) -> tokio::task::JoinHandle<()> {
    let etat = state.clone();
    tokio::spawn(async move {
        if let Err(e) = verifier(&etat, &cible, &id).await {
            tracing::error!("vérification de {cible}/{id} non notée : {}", e.message);
        }
        drop(occupation);
    })
}

pub fn echues<'a>(
    cibles: &'a [Cible],
    depuis: &DateTime<Local>,
    maintenant: &DateTime<Local>,
) -> Vec<&'a Cible> {
    cibles
        .iter()
        .filter(|c| {
            c.active
                && c.planification()
                    .is_some_and(|p| p.echue(depuis, maintenant))
        })
        .collect()
}

pub async fn tour_planifie(
    state: &AppState,
    depuis: &DateTime<Local>,
    maintenant: &DateTime<Local>,
) {
    let liste = match cibles::lister(state.base()).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!("cibles de sauvegarde illisibles : {}", e.message);
            return;
        }
    };
    for c in echues(&liste, depuis, maintenant) {
        let occupation = state.sauvegardes().attendre(activite(c)).await;
        match lancer(state, occupation, c.clone(), Declenchement::Planifie, None).await {
            Ok((_, tache)) => {
                let _ = tache.await;
            }
            Err(e) => tracing::error!(
                "sauvegarde planifiée de {} non lancée : {}",
                c.nom,
                e.message
            ),
        }
    }
    let verification = Planification::lire(&state.config().verification_sauvegardes);
    if !verification.is_ok_and(|p| p.echue(depuis, maintenant)) {
        return;
    }
    let noms = match index::cibles(state.base()).await {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!("index des instantanés illisible : {}", e.message);
            return;
        }
    };
    for nom in noms {
        let Ok(Some(i)) = index::dernier(state.base(), &nom).await else {
            continue;
        };
        let occupation = state
            .sauvegardes()
            .attendre(Activite::new("verify", Some(&nom), Some(&i.id)))
            .await;
        let _ = lancer_verification(state, occupation, nom, i.id).await;
    }
}

pub async fn planifier(state: &AppState) {
    let mut depuis = Local::now();
    loop {
        tokio::time::sleep(PERIODE_PLANIFICATION).await;
        let maintenant = Local::now();
        tour_planifie(state, &depuis, &maintenant).await;
        depuis = maintenant;
    }
}
