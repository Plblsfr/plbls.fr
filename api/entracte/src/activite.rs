use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};

use axum::{
    extract::{Path as Chemin, Query, State},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    etat::AppState,
    flux::Mode,
    http::{bd, horodatage, introuvable, invalide, ok, sans_contenu},
    identite::Identite,
    transcodage::{PLAYLIST, duree_playlist, nature},
};

pub const ACTIF: Duration = Duration::from_secs(300);
pub const ECRITURE: Duration = Duration::from_secs(60);
pub const CONSERVATION_JOURS: i32 = 90;
pub const PERIODE_MENAGE: Duration = Duration::from_secs(3600);
const ECHANTILLON: Duration = Duration::from_millis(250);
const TOPS_PAR_SECONDE: f64 = 100.0;
const DELAI_DF: Duration = Duration::from_secs(5);
const HISTORIQUE_MAX: i64 = 200;
const ANNULEE: &str = "annulée par l’administration";

struct Compte {
    ecrit: Option<Instant>,
    requetes: i64,
}

#[derive(Default)]
pub struct Suivi {
    personnes: Mutex<HashMap<String, Compte>>,
    preparations: Mutex<HashMap<Uuid, u32>>,
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Suivi {
    pub fn noter(&self, sub: &str, now: Instant) -> Option<i64> {
        let mut m = verrou(&self.personnes);
        let c = m.entry(sub.to_string()).or_insert(Compte {
            ecrit: None,
            requetes: 0,
        });
        c.requetes += 1;
        if c.ecrit
            .is_some_and(|e| now.saturating_duration_since(e) < ECRITURE)
        {
            return None;
        }
        c.ecrit = Some(now);
        Some(std::mem::take(&mut c.requetes))
    }

    pub fn purger(&self, now: Instant) {
        verrou(&self.personnes).retain(|_, c| {
            c.requetes > 0
                || c.ecrit
                    .is_some_and(|e| now.saturating_duration_since(e) < ECRITURE)
        });
    }

    pub fn preparation_lancee(&self, id: Uuid, pid: Option<u32>) {
        if let Some(pid) = pid {
            verrou(&self.preparations).insert(id, pid);
        }
    }

    pub fn preparation_finie(&self, id: Uuid) {
        verrou(&self.preparations).remove(&id);
    }

    fn pids_preparations(&self) -> HashMap<Uuid, u32> {
        verrou(&self.preparations).clone()
    }
}

async fn enregistrer(pool: &PgPool, id: &Identite, requetes: i64, lectures: i64, tel: i64) {
    let r = sqlx::query(
        "INSERT INTO activite (sub, nom, requetes, lectures, telechargements) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (sub) DO UPDATE SET
           nom = CASE WHEN EXCLUDED.nom <> '' THEN EXCLUDED.nom ELSE activite.nom END,
           derniere_le = now(),
           requetes = activite.requetes + EXCLUDED.requetes,
           lectures = activite.lectures + EXCLUDED.lectures,
           telechargements = activite.telechargements + EXCLUDED.telechargements",
    )
    .bind(&id.sub)
    .bind(&id.nom)
    .bind(requetes)
    .bind(lectures)
    .bind(tel)
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::warn!("activité non enregistrée : {e}");
    }
}

pub fn noter(state: &AppState, id: &Identite) {
    if let Some(n) = state.suivi().noter(&id.sub, Instant::now()) {
        let pool = state.pool().clone();
        let id = id.clone();
        tokio::spawn(async move { enregistrer(&pool, &id, n, 0, 0).await });
    }
}

pub fn lecture_ouverte(state: &AppState, id: &Identite) {
    let pool = state.pool().clone();
    let id = id.clone();
    tokio::spawn(async move { enregistrer(&pool, &id, 0, 1, 0).await });
}

pub fn telechargement_demande(state: &AppState, id: &Identite) {
    let pool = state.pool().clone();
    let id = id.clone();
    tokio::spawn(async move { enregistrer(&pool, &id, 0, 0, 1).await });
}

pub async fn menage(state: &AppState) {
    state.suivi().purger(Instant::now());
    if let Err(e) =
        sqlx::query("DELETE FROM activite WHERE derniere_le < now() - make_interval(days => $1)")
            .bind(CONSERVATION_JOURS)
            .execute(state.pool())
            .await
    {
        tracing::warn!("ménage de l'activité : {e}");
    }
}

pub fn tops_processus(stat: &str) -> Option<u64> {
    let (_, apres) = stat.rsplit_once(')')?;
    let champs: Vec<&str> = apres.split_whitespace().collect();
    let utilisateur: u64 = champs.get(11)?.parse().ok()?;
    let systeme: u64 = champs.get(12)?.parse().ok()?;
    Some(utilisateur + systeme)
}

pub fn memoire_processus(status: &str) -> Option<u64> {
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
        .map(|ko| ko * 1024)
}

pub fn tops_globaux(stat: &str) -> Option<(u64, u64)> {
    let ligne = stat.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = ligne
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|c| c.parse().unwrap_or(0))
        .collect();
    if v.len() < 5 {
        return None;
    }
    let inactif = v[3] + v[4];
    Some((v.iter().sum(), inactif))
}

pub fn coeurs(stat: &str) -> usize {
    stat.lines()
        .filter(|l| {
            l.strip_prefix("cpu")
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        })
        .count()
}

pub fn memoire_globale(meminfo: &str) -> Option<(u64, u64)> {
    let valeur = |cle: &str| {
        meminfo
            .lines()
            .find_map(|l| l.strip_prefix(cle))
            .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
            .map(|ko| ko * 1024)
    };
    Some((valeur("MemTotal:")?, valeur("MemAvailable:")?))
}

pub fn charge(loadavg: &str) -> Option<[f64; 3]> {
    let mut l = loadavg.split_whitespace().map(|v| v.parse::<f64>().ok());
    Some([l.next()??, l.next()??, l.next()??])
}

pub fn limite_cpu(cpu_max: &str) -> Option<f64> {
    let mut l = cpu_max.split_whitespace();
    let quota: f64 = l.next()?.parse().ok()?;
    let periode: f64 = l.next()?.parse().ok()?;
    (periode > 0.0).then_some(quota / periode)
}

pub fn octets_cgroup(texte: &str) -> Option<u64> {
    texte.trim().parse().ok()
}

pub fn disque(df: &str) -> Option<(u64, u64, u64)> {
    let ligne = df.lines().nth(1)?;
    let c: Vec<&str> = ligne.split_whitespace().collect();
    Some((
        c.get(1)?.parse().ok()?,
        c.get(2)?.parse().ok()?,
        c.get(3)?.parse().ok()?,
    ))
}

pub fn pourcentage(avant: u64, apres: u64, ecoule: Duration) -> Option<f64> {
    let s = ecoule.as_secs_f64();
    (s > 0.0 && apres >= avant).then(|| (apres - avant) as f64 / TOPS_PAR_SECONDE / s * 100.0)
}

pub fn occupation(avant: (u64, u64), apres: (u64, u64)) -> Option<f64> {
    let total = apres.0.checked_sub(avant.0)?;
    let inactif = apres.1.checked_sub(avant.1)?;
    (total > 0).then(|| (total.saturating_sub(inactif)) as f64 / total as f64 * 100.0)
}

async fn lire(chemin: impl AsRef<Path>) -> Option<String> {
    tokio::fs::read_to_string(chemin).await.ok()
}

async fn tops(pids: &HashSet<u32>) -> HashMap<u32, u64> {
    let mut m = HashMap::new();
    for pid in pids {
        if let Some(t) = lire(format!("/proc/{pid}/stat"))
            .await
            .as_deref()
            .and_then(tops_processus)
        {
            m.insert(*pid, t);
        }
    }
    m
}

struct Mesure {
    global: Option<f64>,
    processus: HashMap<u32, f64>,
}

async fn mesurer(pids: HashSet<u32>) -> Mesure {
    let debut = Instant::now();
    let global_avant = lire("/proc/stat").await.as_deref().and_then(tops_globaux);
    let avant = tops(&pids).await;
    tokio::time::sleep(ECHANTILLON).await;
    let global_apres = lire("/proc/stat").await.as_deref().and_then(tops_globaux);
    let apres = tops(&pids).await;
    let ecoule = debut.elapsed();
    Mesure {
        global: global_avant
            .zip(global_apres)
            .and_then(|(a, b)| occupation(a, b)),
        processus: apres
            .iter()
            .filter_map(|(pid, b)| Some((*pid, pourcentage(*avant.get(pid)?, *b, ecoule)?)))
            .collect(),
    }
}

async fn memoire_de(pid: Option<u32>) -> Option<u64> {
    lire(format!("/proc/{}/status", pid?))
        .await
        .as_deref()
        .and_then(memoire_processus)
}

struct Titre {
    nom: String,
    duree: Option<f64>,
}

async fn titres(state: &AppState, ids: &[Uuid]) -> Result<HashMap<Uuid, Titre>, Response> {
    let lignes = sqlx::query(
        "SELECT t.id, t.titre, t.genre, t.saison, t.episode, s.titre, t.duree
         FROM titres t LEFT JOIN titres s ON s.id = t.serie_id WHERE t.id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(lignes
        .iter()
        .map(|l| {
            let titre: String = l.get(1);
            let nom = match (
                l.get::<Option<String>, _>(5),
                l.get::<Option<i32>, _>(3),
                l.get::<Option<i32>, _>(4),
            ) {
                (Some(serie), Some(s), Some(e)) => format!("{serie} · S{s} E{e} · {titre}"),
                _ => titre,
            };
            (
                l.get(0),
                Titre {
                    nom,
                    duree: l.get(6),
                },
            )
        })
        .collect())
}

async fn noms(state: &AppState, subs: &[String]) -> Result<HashMap<String, String>, Response> {
    let lignes = sqlx::query("SELECT sub, nom FROM activite WHERE sub = ANY($1)")
        .bind(subs)
        .fetch_all(state.pool())
        .await
        .map_err(bd)?;
    Ok(lignes.iter().map(|l| (l.get(0), l.get(1))).collect())
}

fn personne(noms: &HashMap<String, String>, sub: &str) -> Value {
    json!({"sub": sub, "name": noms.get(sub).cloned().unwrap_or_default()})
}

fn titre_json(titres: &HashMap<Uuid, Titre>, id: Uuid) -> Value {
    json!({"id": id, "name": titres.get(&id).map(|t| t.nom.clone()).unwrap_or_default()})
}

fn depuis(t: SystemTime) -> Option<String> {
    Some(horodatage(&DateTime::<Utc>::from(t)))
}

pub async fn taches(State(state): State<AppState>) -> Result<Response, Response> {
    let sessions = state.flux().sessions();
    let transcodages = state.transcodeur().instantanes();
    let preparations = sqlx::query(
        "SELECT p.id, p.palier, p.copie, p.etat, p.avancement, p.demande_le, p.demandeur, f.titre_id
         FROM preparations p JOIN fichiers f ON f.id = p.fichier_id
         WHERE p.etat IN ('en_file', 'en_cours') ORDER BY p.etat DESC, p.demande_le",
    )
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let pids_preparations = state.suivi().pids_preparations();
    let mut pids: HashSet<u32> = transcodages.iter().filter_map(|t| t.pid).collect();
    pids.extend(pids_preparations.values().copied());
    let mesure = mesurer(pids).await;

    let mut ids_titres: Vec<Uuid> = sessions.iter().map(|(_, o)| o.titre).collect();
    ids_titres.extend(preparations.iter().map(|l| l.get::<Uuid, _>(7)));
    let mut subs: Vec<String> = sessions.iter().map(|(_, o)| o.sub.clone()).collect();
    subs.extend(
        preparations
            .iter()
            .filter_map(|l| l.get::<Option<String>, _>(6)),
    );
    let titres = titres(&state, &ids_titres).await?;
    let noms = noms(&state, &subs).await?;
    let par_flux: HashMap<&str, &crate::flux::Ouverture> =
        sessions.iter().map(|(id, o)| (id.as_str(), o)).collect();
    let rang_de: HashMap<&str, u64> = transcodages
        .iter()
        .flat_map(|t| t.flux.iter().map(move |f| (f.as_str(), t.rang)))
        .collect();

    let flux: Vec<Value> = sessions
        .iter()
        .map(|(id, o)| {
            json!({
                "id": id,
                "user": personne(&noms, &o.sub),
                "title": titre_json(&titres, o.titre),
                "mode": match o.mode { Mode::Direct => "direct", Mode::Hls => "hls" },
                "transcode": rang_de.get(id.as_str()),
            })
        })
        .collect();

    let mut liste_transcodages = Vec::new();
    for t in &transcodages {
        let (produit, _) = tokio::fs::read_to_string(t.dossier.join(PLAYLIST))
            .await
            .map(|texte| duree_playlist(&texte))
            .unwrap_or_default();
        let ouvertures: Vec<&crate::flux::Ouverture> = t
            .flux
            .iter()
            .filter_map(|f| par_flux.get(f.as_str()).copied())
            .collect();
        let titre = ouvertures.first().map(|o| o.titre);
        liste_transcodages.push(json!({
            "id": t.rang,
            "title": titre.map(|id| titre_json(&titres, id)),
            "description": nature(&t.parametres),
            "copy": t.parametres.copie_video,
            "height": t.parametres.hauteur,
            "started_at": depuis(t.depuis),
            "from": t.parametres.origine,
            "covered": t.parametres.origine + produit,
            "duration": titre.and_then(|id| titres.get(&id)).and_then(|x| x.duree),
            "viewers": ouvertures.iter().map(|o| personne(&noms, &o.sub)).collect::<Vec<_>>(),
            "cpu": t.pid.and_then(|p| mesure.processus.get(&p)),
            "memory": memoire_de(t.pid).await,
        }));
    }

    let mut liste_preparations = Vec::new();
    for l in &preparations {
        let id: Uuid = l.get(0);
        let pid = pids_preparations.get(&id).copied();
        let demandeur: Option<String> = l.get(6);
        liste_preparations.push(json!({
            "id": id,
            "title": titre_json(&titres, l.get(7)),
            "quality": l.get::<String, _>(1),
            "copy": l.get::<bool, _>(2),
            "state": l.get::<String, _>(3),
            "progress": l.get::<f64, _>(4),
            "requested_at": horodatage(&l.get::<DateTime<Utc>, _>(5)),
            "user": demandeur.as_deref().map(|s| personne(&noms, s)),
            "cpu": pid.and_then(|p| mesure.processus.get(&p)),
            "memory": memoire_de(pid).await,
        }));
    }

    let cfg = state.config();
    Ok(ok(&json!({
        "streams": flux,
        "transcodes": liste_transcodages,
        "preparations": liste_preparations,
        "limits": {
            "transcodes": cfg.max_transcodages,
            "preparations": cfg.preparations_max.max(1),
            "threads": cfg.transcodage_threads,
            "speed": cfg.transcodage_vitesse,
            "nice": cfg.preparation_nice,
        },
        "cpu": mesure.global,
    })))
}

pub async fn arreter_transcodage(
    State(state): State<AppState>,
    Chemin(id): Chemin<String>,
) -> Result<Response, Response> {
    let rang: u64 = id.parse().map_err(|_| introuvable())?;
    let flux = state
        .transcodeur()
        .arreter_tache(rang)
        .await
        .ok_or_else(introuvable)?;
    for f in &flux {
        state.flux().retirer(f);
    }
    tracing::info!(
        "transcodage t{rang} arrêté par l'administration ({} flux)",
        flux.len()
    );
    Ok(sans_contenu())
}

pub async fn annuler_preparation(
    State(state): State<AppState>,
    Chemin(id): Chemin<String>,
) -> Result<Response, Response> {
    let id = Uuid::try_parse(&id).map_err(|_| introuvable())?;
    let r = sqlx::query(
        "UPDATE preparations SET etat = 'echec', erreur = $2 WHERE id = $1 AND etat IN ('en_file', 'en_cours')",
    )
    .bind(id)
    .bind(ANNULEE)
    .execute(state.pool())
    .await
    .map_err(bd)?;
    if r.rows_affected() == 0 {
        return Err(introuvable());
    }
    tracing::info!("préparation {id} annulée par l'administration");
    Ok(sans_contenu())
}

#[derive(Deserialize)]
pub struct FiltreHistorique {
    user: Option<String>,
    limit: Option<i64>,
}

pub async fn historique(
    State(state): State<AppState>,
    Query(f): Query<FiltreHistorique>,
) -> Result<Response, Response> {
    let limite = f.limit.unwrap_or(100);
    if !(1..=HISTORIQUE_MAX).contains(&limite) {
        return Err(invalide("limit entre 1 et 200"));
    }
    let utilisateur = f.user.filter(|u| !u.is_empty());
    let lignes = sqlx::query(
        "SELECT p.id, p.palier, p.copie, p.etat, p.taille, p.erreur, p.demande_le, p.utilise_le,
                p.demandeur, a.nom, f.titre_id
         FROM preparations p JOIN fichiers f ON f.id = p.fichier_id
         LEFT JOIN activite a ON a.sub = p.demandeur
         WHERE p.etat IN ('pret', 'echec') AND ($1::text IS NULL OR p.demandeur = $1)
         ORDER BY p.demande_le DESC LIMIT $2",
    )
    .bind(&utilisateur)
    .bind(limite)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let ids: Vec<Uuid> = lignes.iter().map(|l| l.get(10)).collect();
    let titres = titres(&state, &ids).await?;
    Ok(ok(&json!({
        "items": lignes.iter().map(|l| {
            let demandeur: Option<String> = l.get(8);
            json!({
                "id": l.get::<Uuid, _>(0),
                "title": titre_json(&titres, l.get(10)),
                "quality": l.get::<String, _>(1),
                "copy": l.get::<bool, _>(2),
                "state": l.get::<String, _>(3),
                "size": l.get::<Option<i64>, _>(4),
                "error": l.get::<Option<String>, _>(5),
                "requested_at": horodatage(&l.get::<DateTime<Utc>, _>(6)),
                "used_at": horodatage(&l.get::<DateTime<Utc>, _>(7)),
                "user": demandeur.map(|s| json!({"sub": s, "name": l.get::<Option<String>, _>(9).unwrap_or_default()})),
            })
        }).collect::<Vec<_>>(),
    })))
}

pub async fn utilisateurs(State(state): State<AppState>) -> Result<Response, Response> {
    let lignes = sqlx::query(
        "SELECT sub, nom, premiere_le, derniere_le, requetes, lectures, telechargements,
                derniere_le > now() - make_interval(secs => $1)
         FROM activite ORDER BY derniere_le DESC LIMIT 500",
    )
    .bind(ACTIF.as_secs_f64())
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let mut en_lecture: HashMap<String, usize> = HashMap::new();
    for (_, o) in state.flux().sessions() {
        *en_lecture.entry(o.sub).or_default() += 1;
    }
    Ok(ok(&json!({
        "active_minutes": ACTIF.as_secs() / 60,
        "retention_days": CONSERVATION_JOURS,
        "items": lignes.iter().map(|l| {
            let sub: String = l.get(0);
            json!({
                "sub": sub,
                "name": l.get::<String, _>(1),
                "first_seen": horodatage(&l.get::<DateTime<Utc>, _>(2)),
                "last_seen": horodatage(&l.get::<DateTime<Utc>, _>(3)),
                "requests": l.get::<i64, _>(4),
                "playbacks": l.get::<i64, _>(5),
                "downloads": l.get::<i64, _>(6),
                "active": l.get::<bool, _>(7),
                "streams": en_lecture.get(&sub).copied().unwrap_or(0),
            })
        }).collect::<Vec<_>>(),
    })))
}

async fn espace(chemin: &Path) -> Option<(u64, u64, u64)> {
    let sortie = tokio::time::timeout(
        DELAI_DF,
        tokio::process::Command::new("df")
            .arg("-PB1")
            .arg("--")
            .arg(chemin)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    disque(&String::from_utf8_lossy(&sortie.stdout))
}

pub async fn systeme(State(state): State<AppState>) -> Result<Response, Response> {
    let mesure = mesurer(HashSet::new()).await;
    let stat = lire("/proc/stat").await.unwrap_or_default();
    let memoire = lire("/proc/meminfo")
        .await
        .as_deref()
        .and_then(memoire_globale);
    let cfg = state.config();
    let mut disques = Vec::new();
    for (nom, chemin) in [
        ("medias", &cfg.medias),
        ("downloads", &cfg.dossier_telechargements),
        ("transcoding", &cfg.dossier_transcodage),
    ] {
        let e = espace(chemin).await;
        disques.push(json!({
            "name": nom,
            "total": e.map(|d| d.0),
            "used": e.map(|d| d.1),
            "available": e.map(|d| d.2),
        }));
    }
    Ok(ok(&json!({
        "cpu": {
            "percent": mesure.global,
            "cores": coeurs(&stat),
            "load": lire("/proc/loadavg").await.as_deref().and_then(charge),
        },
        "memory": {
            "total": memoire.map(|m| m.0),
            "available": memoire.map(|m| m.1),
        },
        "container": {
            "cpus": lire("/sys/fs/cgroup/cpu.max").await.as_deref().and_then(limite_cpu),
            "memory_limit": lire("/sys/fs/cgroup/memory.max").await.as_deref().and_then(octets_cgroup),
            "memory_used": lire("/sys/fs/cgroup/memory.current").await.as_deref().and_then(octets_cgroup),
        },
        "disks": disques,
        "transcoding_dir": state.transcodeur().taille().await,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecriture_limitee_a_une_par_minute_et_par_personne() {
        let s = Suivi::default();
        let t0 = Instant::now();
        assert_eq!(s.noter("a", t0), Some(1));
        assert_eq!(s.noter("a", t0 + Duration::from_secs(10)), None);
        assert_eq!(s.noter("a", t0 + Duration::from_secs(20)), None);
        assert_eq!(s.noter("b", t0 + Duration::from_secs(20)), Some(1));
        assert_eq!(s.noter("a", t0 + Duration::from_secs(61)), Some(3));
        s.purger(t0 + Duration::from_secs(200));
        assert_eq!(s.noter("a", t0 + Duration::from_secs(201)), Some(1));
    }

    #[test]
    fn processus_lu_dans_proc() {
        let stat = "4242 (ffmpeg (x)) S 1 4242 4242 0 -1 4194560 3000 0 0 0 1500 250 0 0 39 19 7 0 123456 1000000 2000 18446744073709551615";
        assert_eq!(tops_processus(stat), Some(1750));
        assert_eq!(tops_processus("pas de parenthèse"), None);
        assert_eq!(
            memoire_processus("Name:\tffmpeg\nVmRSS:\t  20480 kB\nThreads:\t7\n"),
            Some(20480 * 1024)
        );
        assert_eq!(
            pourcentage(1000, 1050, Duration::from_millis(250)),
            Some(200.0)
        );
        assert_eq!(pourcentage(1000, 900, Duration::from_millis(250)), None);
    }

    #[test]
    fn charge_globale_lue_dans_proc() {
        let stat = "cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 50 0 50 350 50 0 0 0 0 0\ncpu1 50 0 50 350 50 0 0 0 0 0\nintr 1\n";
        assert_eq!(tops_globaux(stat), Some((1000, 800)));
        assert_eq!(coeurs(stat), 2);
        assert_eq!(occupation((1000, 800), (1200, 900)), Some(50.0));
        assert_eq!(occupation((1000, 800), (1000, 800)), None);
        assert_eq!(
            memoire_globale("MemTotal:  8000 kB\nMemFree: 100 kB\nMemAvailable:  2000 kB\n"),
            Some((8000 * 1024, 2000 * 1024))
        );
        assert_eq!(charge("1.50 0.75 0.20 2/300 999\n"), Some([1.5, 0.75, 0.2]));
    }

    #[test]
    fn limites_du_conteneur() {
        assert_eq!(limite_cpu("max 100000\n"), None);
        assert_eq!(limite_cpu("300000 100000\n"), Some(3.0));
        assert_eq!(octets_cgroup("max\n"), None);
        assert_eq!(octets_cgroup("1073741824\n"), Some(1 << 30));
    }

    #[test]
    fn espace_disque_lu_dans_df() {
        let df = "Filesystem 1-blocks Used Available Capacity Mounted on\n/dev/sda1 1000 600 400 60% /srv/medias\n";
        assert_eq!(disque(df), Some((1000, 600, 400)));
        assert_eq!(disque("Filesystem\n"), None);
    }
}
