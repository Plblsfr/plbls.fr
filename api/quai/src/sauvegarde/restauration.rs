use std::path::Path;

use axum::http::StatusCode;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::{
    Activite, Genre, Occupation,
    cibles::{self, GenreCible, base_valide, volume_valide},
    destination,
    index::Instantane,
    sources,
};
use crate::{
    alertes::{self, Alerte},
    deploiement::{Auteur, Resultat},
    etat::AppState,
    http::Erreur,
    moteur::{LABEL_SERVICE, labels_quai},
    services::{self, actions},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[serde(rename = "original")]
    Origine,
    #[serde(rename = "copy")]
    Copie,
}

impl Mode {
    fn texte(self) -> &'static str {
        match self {
            Mode::Origine => "origine",
            Mode::Copie => "copie",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Restauration {
    pub id: i64,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "snapshot")]
    pub instantane: String,
    pub element: String,
    #[serde(rename = "kind")]
    pub genre: Genre,
    pub mode: Mode,
    pub destination: String,
    #[serde(rename = "author")]
    pub auteur: Auteur,
    #[serde(rename = "started_at")]
    pub debut: String,
    #[serde(rename = "finished_at")]
    pub fin: Option<String>,
    #[serde(rename = "result")]
    pub resultat: Resultat,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demande {
    pub element: String,
    pub mode: Mode,
    #[serde(rename = "copy_name", default)]
    pub nom_copie: Option<String>,
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub confirm_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub element: String,
    pub genre: Genre,
    pub mode: Mode,
    pub destination: String,
}

fn horodatage() -> String {
    chrono::Local::now().format("%Y%m%d%H%M").to_string()
}

pub fn preparer(i: &Instantane, d: &Demande) -> Result<Plan, Erreur> {
    if !d.confirm || d.confirm_name.as_deref() != Some(d.element.as_str()) {
        return Err(Erreur::new(
            StatusCode::BAD_REQUEST,
            "confirmation_required",
            "double confirmation requise : {\"confirm\": true, \"confirm_name\": \"<nom de l'élément>\"}",
        ));
    }
    let e = i.element(&d.element).ok_or_else(|| {
        Erreur::introuvable(format!(
            "l'instantané {} n'a pas d'élément {}",
            i.id, d.element
        ))
    })?;
    let destination = match (e.genre, d.mode) {
        (Genre::Etat, Mode::Origine) => {
            return Err(Erreur::invalide(
                "l'état de Quai se restaure seulement vers une copie (bascule à la main, Quai arrêté)",
            ));
        }
        (Genre::Etat, Mode::Copie) => {
            if d.nom_copie.is_some() {
                return Err(Erreur::invalide("copy_name sans objet pour l'état"));
            }
            String::new()
        }
        (_, Mode::Origine) => {
            if d.nom_copie.is_some() {
                return Err(Erreur::invalide("copy_name réservé au mode copy"));
            }
            e.nom.clone()
        }
        (Genre::Postgres, Mode::Copie) => {
            let n = d
                .nom_copie
                .clone()
                .unwrap_or_else(|| format!("{}_restauree_{}", e.nom, horodatage()));
            if !base_valide(&n) || n == e.nom {
                return Err(Erreur::invalide(format!("copy_name invalide : {n}")));
            }
            n
        }
        (Genre::Volume, Mode::Copie) => {
            let n = d
                .nom_copie
                .clone()
                .unwrap_or_else(|| format!("{}-restaure-{}", e.nom, horodatage()));
            if !volume_valide(&n) || n == e.nom {
                return Err(Erreur::invalide(format!("copy_name invalide : {n}")));
            }
            n
        }
    };
    Ok(Plan {
        element: e.nom.clone(),
        genre: e.genre,
        mode: d.mode,
        destination,
    })
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!(
            "SELECT id, cible, instantane, element, genre, mode, destination, sub, nom, debut, fin, resultat, message FROM sauvegarde_restaurations ",
            $fin
        )
    };
}

fn ligne(l: &SqliteRow) -> Restauration {
    Restauration {
        id: l.get("id"),
        cible: l.get("cible"),
        instantane: l.get("instantane"),
        element: l.get("element"),
        genre: match l.get::<&str, _>("genre") {
            "postgres" => Genre::Postgres,
            "volume" => Genre::Volume,
            _ => Genre::Etat,
        },
        mode: if l.get::<&str, _>("mode") == "origine" {
            Mode::Origine
        } else {
            Mode::Copie
        },
        destination: l.get("destination"),
        auteur: Auteur {
            sub: l.get("sub"),
            nom: l.get("nom"),
        },
        debut: l.get("debut"),
        fin: l.get("fin"),
        resultat: Resultat::lire(l.get("resultat")),
        message: l.get("message"),
    }
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Restauration>, Erreur> {
    Ok(sqlx::query(choisir!("WHERE id = ?"))
        .bind(id)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne))
}

pub async fn exiger(base: &SqlitePool, id: i64) -> Result<Restauration, Erreur> {
    lire(base, id)
        .await?
        .ok_or_else(|| Erreur::introuvable(format!("restauration {id} inconnue")))
}

pub async fn lister(
    base: &SqlitePool,
    limite: i64,
    avant: i64,
) -> Result<Vec<Restauration>, Erreur> {
    Ok(
        sqlx::query(choisir!("WHERE id < ? ORDER BY id DESC LIMIT ?"))
            .bind(avant)
            .bind(limite)
            .fetch_all(base)
            .await?
            .iter()
            .map(ligne)
            .collect(),
    )
}

async fn creer(base: &SqlitePool, i: &Instantane, p: &Plan, a: &Auteur) -> Result<i64, Erreur> {
    Ok(sqlx::query_scalar(
        "INSERT INTO sauvegarde_restaurations (cible, instantane, element, genre, mode, destination, sub, nom, debut, resultat)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'en_cours') RETURNING id",
    )
    .bind(&i.cible)
    .bind(&i.id)
    .bind(&p.element)
    .bind(p.genre.texte())
    .bind(p.mode.texte())
    .bind(&p.destination)
    .bind(&a.sub)
    .bind(&a.nom)
    .bind(Utc::now().to_rfc3339())
    .fetch_one(base)
    .await?)
}

async fn regler_destination(base: &SqlitePool, id: i64, d: &str) -> Result<(), Erreur> {
    sqlx::query("UPDATE sauvegarde_restaurations SET destination = ? WHERE id = ?")
        .bind(d)
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

async fn terminer(base: &SqlitePool, id: i64, r: &Result<String, String>) -> Result<(), Erreur> {
    let (resultat, message) = match r {
        Ok(m) => (Resultat::Reussi, m),
        Err(m) => (Resultat::Echec, m),
    };
    sqlx::query(
        "UPDATE sauvegarde_restaurations SET resultat = ?, message = ?, fin = ? WHERE id = ?",
    )
    .bind(resultat.texte())
    .bind(message)
    .bind(Utc::now().to_rfc3339())
    .bind(id)
    .execute(base)
    .await?;
    Ok(())
}

fn fichier(p: &Plan) -> String {
    match p.genre {
        Genre::Postgres => format!("{}.dump", p.element),
        Genre::Volume => format!("{}.tar", p.element),
        Genre::Etat => sources::FICHIER_ETAT.into(),
    }
}

async fn volume_vers_origine(
    state: &AppState,
    dossier: &Path,
    nom: &str,
    f: &str,
) -> Result<String, String> {
    let tous = services::depot::lister(state.base())
        .await
        .map_err(|e| e.message)?;
    let mut concernes: Vec<services::Service> = tous
        .into_iter()
        .filter(|s| {
            s.definition
                .volumes
                .iter()
                .any(|v| v.nomme() && v.source == nom)
        })
        .collect();
    concernes.sort_by(|a, b| a.nom.cmp(&b.nom));
    let noms: Vec<&str> = concernes.iter().map(|s| s.nom.as_str()).collect();
    if let Some(c) = sources::conteneurs_qui_montent(state, nom)
        .await?
        .iter()
        .find(|c| c.etat.tourne() && !(c.gere() && c.service().is_some_and(|s| noms.contains(&s))))
    {
        return Err(format!(
            "{nom} est monté par {}, hors des services Quai : l'arrêter d'abord",
            c.nom
        ));
    }
    let m = state.moteur();
    if !m
        .volumes()
        .await
        .map_err(|e| e.to_string())?
        .iter()
        .any(|v| v.nom == nom)
    {
        let mut l = labels_quai();
        if let Some(s) = noms.first() {
            l.insert(LABEL_SERVICE.into(), (*s).to_string());
        }
        m.creer_volume(nom, &l).await.map_err(|e| e.to_string())?;
    }
    let mut gardes = Vec::with_capacity(concernes.len());
    for s in &concernes {
        gardes.push(state.verrou(&s.nom).lock_owned().await);
    }
    let mut arretes = vec![];
    let mut erreurs = vec![];
    for s in &concernes {
        match actions::conteneurs_du_service(m, &s.nom).await {
            Ok(cs) => {
                for c in cs.iter().filter(|c| c.etat.tourne()) {
                    match m.arreter(&c.id, s.definition.delai_arret()).await {
                        Ok(()) => arretes.push((s.nom.clone(), c.id.clone(), c.nom.clone())),
                        Err(e) => erreurs.push(format!("arrêt de {} : {e}", c.nom)),
                    }
                }
            }
            Err(e) => erreurs.push(format!("conteneurs de {} : {e}", s.nom)),
        }
    }
    let r = if erreurs.is_empty() {
        sources::vider_et_extraire(state, dossier, nom, f, true).await
    } else {
        Err(erreurs.join(" ; "))
    };
    let mut relances = vec![];
    for (service, id, conteneur) in &arretes {
        match m.demarrer(id).await {
            Ok(()) => {
                crate::proxy::cibles::signaler(state, service).await;
                relances.push(conteneur.clone());
            }
            Err(e) => {
                tracing::error!("{conteneur} non redémarré après la restauration de {nom} : {e}");
                erreurs.push(format!("redémarrage de {conteneur} : {e}"));
            }
        }
    }
    drop(gardes);
    r?;
    if !erreurs.is_empty() {
        return Err(erreurs.join(" ; "));
    }
    Ok(if relances.is_empty() {
        format!("volume {nom} restauré")
    } else {
        format!(
            "volume {nom} restauré, redémarrés : {}",
            relances.join(", ")
        )
    })
}

async fn appliquer(
    state: &AppState,
    i: &Instantane,
    p: &Plan,
    dossier: &Path,
    f: &str,
) -> Result<String, String> {
    match (p.genre, p.mode) {
        (Genre::Etat, _) => Ok(format!(
            "copie de l'état dans {} : bascule à la main, Quai arrêté",
            dossier.join(f).display()
        )),
        (Genre::Volume, Mode::Origine) => {
            volume_vers_origine(state, dossier, &p.destination, f).await
        }
        (Genre::Volume, Mode::Copie) => {
            let m = state.moteur();
            if m.volumes()
                .await
                .map_err(|e| e.to_string())?
                .iter()
                .any(|v| v.nom == p.destination)
            {
                return Err(format!("le volume {} existe déjà", p.destination));
            }
            m.creer_volume(&p.destination, &labels_quai())
                .await
                .map_err(|e| e.to_string())?;
            sources::vider_et_extraire(state, dossier, &p.destination, f, false).await?;
            Ok(format!(
                "volume {} créé depuis {}",
                p.destination, p.element
            ))
        }
        (Genre::Postgres, mode) => {
            let c = cibles::lire_par_nom(state.base(), &i.cible)
                .await
                .map_err(|e| e.message)?
                .filter(|c| c.genre == GenreCible::Postgres)
                .ok_or_else(|| {
                    format!("cible postgres {} supprimée : connexion inconnue", i.cible)
                })?;
            let params = c.postgres.as_ref().ok_or("paramètres postgres absents")?;
            let pg = sources::Postgres {
                p: params,
                mot_de_passe: sources::mot_de_passe(state, &params.mot_de_passe).await?,
            };
            match mode {
                Mode::Origine => {
                    if let Err(e) = pg.creer_base(state, dossier, &p.destination).await {
                        tracing::info!("createdb {} avant restauration : {e}", p.destination);
                    }
                    pg.restaurer(state, dossier, f, &p.destination, true)
                        .await?;
                    Ok(format!("base {} restaurée", p.destination))
                }
                Mode::Copie => {
                    pg.creer_base(state, dossier, &p.destination).await?;
                    pg.restaurer(state, dossier, f, &p.destination, false)
                        .await?;
                    Ok(format!("base {} créée depuis {}", p.destination, p.element))
                }
            }
        }
    }
}

async fn derouler(state: &AppState, id: i64, i: &Instantane, p: &Plan) -> Result<String, String> {
    let depot = destination::ouvrir(state).await.map_err(|e| e.message)?;
    let dossier = sources::dossier_restauration(state, id);
    sources::creer_dossier(&dossier)?;
    let f = fichier(p);
    let r = async {
        depot
            .restaurer(&i.cible, &i.id, &p.element, &dossier.join(&f))
            .await
            .map_err(|e| e.to_string())?;
        appliquer(state, i, p, &dossier, &f).await
    }
    .await;
    if p.genre != Genre::Etat || r.is_err() {
        sources::effacer(&dossier).await;
    }
    r
}

pub fn activite(i: &Instantane) -> Activite {
    Activite::new("restore", Some(&i.cible), Some(&i.id))
}

pub async fn lancer(
    state: &AppState,
    occupation: Occupation,
    i: Instantane,
    p: Plan,
    a: &Auteur,
) -> Result<(Restauration, tokio::task::JoinHandle<Restauration>), Erreur> {
    let id = creer(state.base(), &i, &p, a).await?;
    occupation.regler_id(id);
    if p.genre == Genre::Etat {
        let chemin = sources::dossier_restauration(state, id).join(sources::FICHIER_ETAT);
        regler_destination(state.base(), id, &chemin.to_string_lossy()).await?;
    }
    let r = exiger(state.base(), id).await?;
    let etat = state.clone();
    let tache = tokio::spawn(async move {
        let fini = derouler(&etat, id, &i, &p).await;
        if let Err(e) = terminer(etat.base(), id, &fini).await {
            tracing::error!("restauration {id} non close : {}", e.message);
        }
        if let Err(m) = &fini {
            etat.sauvegardes().alerter(Alerte {
                genre: alertes::Genre::Restauration,
                sujet: format!("backup:snapshot/{}", i.id),
                message: format!(
                    "restauration de {} ({}/{}) en échec : {m}",
                    p.element, i.cible, i.id
                ),
            });
        }
        drop(occupation);
        exiger(etat.base(), id)
            .await
            .unwrap_or_else(|_| Restauration {
                id,
                cible: i.cible.clone(),
                instantane: i.id.clone(),
                element: p.element.clone(),
                genre: p.genre,
                mode: p.mode,
                destination: p.destination.clone(),
                auteur: Auteur {
                    sub: String::new(),
                    nom: String::new(),
                },
                debut: String::new(),
                fin: None,
                resultat: Resultat::Echec,
                message: None,
            })
    });
    Ok((r, tache))
}
