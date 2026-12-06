use std::{
    collections::HashMap,
    io::SeekFrom,
    path::{Path as CheminFs, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use serde_json::{Map, Value, json};
use sha2::Sha256;
use sqlx::{PgPool, Row, postgres::PgRow};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, BufReader};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{
    bibliotheque::{self, uuid},
    config::ModeMateriel,
    droits::Droit,
    etat::AppState,
    ffprobe::Analyse,
    flux::maintenant_unix,
    garde::Personne,
    http::{self, bd, erreur, horodatage, introuvable, invalide, objet, ok},
    identite::justificatif,
    lecture::{self, Support, completer_bits, entetes_de_flux, hauteur_palier, recopiable},
    transcodage::{debit, encodeur, entree_materielle},
};

pub const VALIDITE_JOURS: i64 = 30;
pub const DUREE_LIEN: u64 = 48 * 3600;
pub const RENOUVELLEMENT_MAX: usize = 1000;
pub const REPOS_AVANT_EVICTION: Duration = Duration::from_secs(6 * 3600);
const AUDIO_KBPS: u64 = 160;
const RAFRAICHISSEMENT: Duration = Duration::from_secs(2);
const ATTENTE_FILE: Duration = Duration::from_secs(30);
const EXTENSION: &str = "mp4";
const PARTIEL: &str = "part";

#[derive(Clone, Debug, PartialEq)]
pub struct Commande {
    pub source: PathBuf,
    pub index_video: i64,
    pub index_audio: Option<i64>,
    pub hauteur: Option<i64>,
    pub copie: bool,
    pub codec_video: String,
    pub mode: ModeMateriel,
    pub peripherique: String,
    pub threads: u32,
}

pub fn arguments(c: &Commande, sortie: &CheminFs) -> Vec<String> {
    let mut a: Vec<String> = [
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-progress",
        "pipe:1",
        "-y",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if !c.copie {
        a.extend(entree_materielle(c.mode, &c.peripherique));
    }
    a.extend(["-i".into(), c.source.to_string_lossy().to_string()]);
    a.extend(["-map".into(), format!("0:{}", c.index_video)]);
    if let Some(i) = c.index_audio {
        a.extend(["-map".into(), format!("0:{i}")]);
    }
    if c.copie {
        a.extend(["-c:v".into(), "copy".into()]);
        if c.codec_video == "hevc" {
            a.extend(["-tag:v".into(), "hvc1".into()]);
        }
    } else {
        a.extend(encodeur(c.mode, c.hauteur, false));
        if c.mode == ModeMateriel::Cpu && c.threads > 0 {
            a.extend(["-threads".into(), c.threads.to_string()]);
        }
    }
    if c.index_audio.is_some() {
        a.extend(
            ["-c:a", "aac", "-ac", "2", "-b:a", "160k"]
                .iter()
                .map(|s| s.to_string()),
        );
    }
    a.extend(
        [
            "-sn",
            "-dn",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    a.push(sortie.to_string_lossy().to_string());
    a
}

pub fn avancement(ligne: &str, duree: f64) -> Option<f64> {
    let micro: f64 = ligne
        .strip_prefix("out_time_us=")
        .or_else(|| ligne.strip_prefix("out_time_ms="))?
        .trim()
        .parse()
        .ok()?;
    (duree > 0.0 && micro >= 0.0).then(|| (micro / 1e6 / duree).clamp(0.0, 0.99))
}

pub fn taille_estimee(hauteur: Option<i64>, copie: bool, duree: f64, taille_source: i64) -> i64 {
    if copie {
        return taille_source.max(0);
    }
    let kbps = u64::from(debit(hauteur)) + AUDIO_KBPS;
    (kbps as f64 * 1000.0 / 8.0 * duree.max(0.0)).round() as i64
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pret {
    pub id: Uuid,
    pub taille: i64,
    pub repos: Duration,
}

pub fn a_liberer(prets: &[Pret], occupe: i64, besoin: i64, max: i64) -> Result<Vec<Uuid>, i64> {
    let mut total = occupe;
    let mut liste = Vec::new();
    for p in prets {
        if total + besoin <= max {
            break;
        }
        if p.repos < REPOS_AVANT_EVICTION {
            continue;
        }
        total -= p.taille;
        liste.push(p.id);
    }
    if total + besoin <= max {
        Ok(liste)
    } else {
        Err(total + besoin - max)
    }
}

fn mac(secret: &str, sub: &str, preparation: Uuid, exp: u64) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("clé HMAC");
    m.update(format!("telechargement|{sub}|{preparation}|{exp}").as_bytes());
    m
}

pub fn signer(secret: &str, sub: &str, preparation: Uuid, exp: u64) -> String {
    let code = mac(secret, sub, preparation, exp).finalize().into_bytes();
    format!(
        "{}.{}.{exp}.{}",
        preparation.simple(),
        URL_SAFE_NO_PAD.encode(sub),
        URL_SAFE_NO_PAD.encode(code)
    )
}

pub fn verifier(secret: &str, jeton: &str, unix: u64) -> Option<(Uuid, String)> {
    let mut parts = jeton.split('.');
    let (Some(id), Some(sub), Some(exp), Some(code), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    let id = Uuid::try_parse(id).ok()?;
    let sub = String::from_utf8(URL_SAFE_NO_PAD.decode(sub).ok()?).ok()?;
    let exp: u64 = exp.parse().ok()?;
    let code = URL_SAFE_NO_PAD.decode(code).ok()?;
    mac(secret, &sub, id, exp).verify_slice(&code).ok()?;
    (exp > unix).then_some((id, sub))
}

fn etat_public(etat: &str) -> &'static str {
    match etat {
        "en_file" => "queued",
        "en_cours" => "running",
        "pret" => "ready",
        _ => "failed",
    }
}

fn chemin_pret(state: &AppState, id: Uuid) -> PathBuf {
    state
        .config()
        .dossier_telechargements
        .join(format!("{}.{EXTENSION}", id.simple()))
}

const COLONNES: &str = "p.id, p.palier, p.audio, p.etat, p.avancement, p.taille, p.erreur, p.copie,
    f.id AS fichier_id, f.titre_id, f.taille AS source_taille, f.infos";

async fn preparation(state: &AppState, id: Uuid) -> Result<Option<PgRow>, Response> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM preparations p JOIN fichiers f ON f.id = p.fichier_id WHERE p.id = $1"
    )))
    .bind(id)
    .fetch_optional(state.pool())
    .await
    .map_err(bd)
}

fn vue(state: &AppState, sub: &str, l: &PgRow) -> Value {
    let id: Uuid = l.get("id");
    let etat: String = l.get("etat");
    let palier: String = l.get("palier");
    let analyse: sqlx::types::Json<Analyse> = l.get("infos");
    let duree = analyse.duree.unwrap_or_default();
    let hauteur = hauteur_palier(&analyse, &palier).ok().flatten();
    let mut v = json!({
        "id": id,
        "title_id": l.get::<Uuid, _>("titre_id"),
        "quality": palier,
        "audio": l.get::<i32, _>("audio"),
        "state": etat_public(&etat),
        "progress": if etat == "pret" { 1.0 } else { l.get::<f64, _>("avancement") },
        "size": l.get::<Option<i64>, _>("taille"),
        "estimated_size": taille_estimee(hauteur, l.get("copie"), duree, l.get("source_taille")),
        "duration": analyse.duree,
        "error": l.get::<Option<String>, _>("erreur"),
    });
    if etat == "pret" {
        let jeton = signer(
            &state.config().secret_flux,
            sub,
            id,
            maintenant_unix() + DUREE_LIEN,
        );
        let base = format!("/download/{jeton}");
        let pistes = bibliotheque::pistes(&analyse);
        let sous_titres: Vec<Value> = pistes["subtitles"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut s| {
                s["url"] = json!(format!("{base}/sub/{}", s["n"]));
                s
            })
            .collect();
        v["url"] = json!(base);
        v["subtitles"] = json!(sous_titres);
        v["expires_at"] = json!(horodatage(&expiration()));
    }
    v
}

fn expiration() -> DateTime<Utc> {
    Utc::now() + chrono::Duration::days(VALIDITE_JOURS)
}

pub async fn demander(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Body,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    let corps: Map<String, Value> = objet(corps).await?;
    let audio = match corps.get("audio") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| invalide("piste audio invalide"))?,
    };
    let palier = corps
        .get("quality")
        .and_then(Value::as_str)
        .unwrap_or("original")
        .to_string();
    let support = Support::lire(corps.get("support"));
    bibliotheque::ligne(&state, p.sub(), id).await?;
    let (fichier, chemin, analyse) = bibliotheque::fichier_de(&state, id)
        .await?
        .ok_or_else(introuvable)?;
    let mut video = analyse.video.clone().ok_or_else(introuvable)?;
    if audio > 0 && audio >= analyse.audio.len() {
        return Err(invalide("piste audio invalide"));
    }
    let hauteur = hauteur_palier(&analyse, &palier)
        .map_err(|_| invalide("qualité non proposée pour ce titre"))?;
    if hauteur.is_none()
        && video.codec == "hevc"
        && video.bits.is_none()
        && support.video.iter().any(|c| c.starts_with("hevc"))
    {
        completer_bits(&state, fichier, &chemin, &mut video).await;
    }
    let copie = hauteur.is_none() && recopiable(&video, &support);
    let audio_n = i32::try_from(audio).map_err(|_| invalide("piste audio invalide"))?;
    let preparation_id: Uuid = sqlx::query_scalar(
        "INSERT INTO preparations AS p (fichier_id, palier, audio, copie, etat, source_taille, source_modifie_le, demandeur)
         SELECT f.id, $2, $3, $4, 'en_file', f.taille, f.modifie_le, $5 FROM fichiers f WHERE f.id = $1
         ON CONFLICT (fichier_id, palier, audio, copie) DO UPDATE SET
           utilise_le = now(),
           demandeur = EXCLUDED.demandeur,
           etat = CASE WHEN p.etat = 'echec' OR p.source_taille <> EXCLUDED.source_taille
                         OR p.source_modifie_le IS DISTINCT FROM EXCLUDED.source_modifie_le
                       THEN 'en_file' ELSE p.etat END,
           avancement = CASE WHEN p.etat = 'echec' OR p.source_taille <> EXCLUDED.source_taille
                         OR p.source_modifie_le IS DISTINCT FROM EXCLUDED.source_modifie_le
                       THEN 0 ELSE p.avancement END,
           erreur = CASE WHEN p.etat = 'echec' THEN NULL ELSE p.erreur END,
           demande_le = CASE WHEN p.etat = 'echec' OR p.source_taille <> EXCLUDED.source_taille
                         OR p.source_modifie_le IS DISTINCT FROM EXCLUDED.source_modifie_le
                       THEN now() ELSE p.demande_le END,
           source_taille = EXCLUDED.source_taille,
           source_modifie_le = EXCLUDED.source_modifie_le
         RETURNING id",
    )
    .bind(fichier)
    .bind(&palier)
    .bind(audio_n)
    .bind(copie)
    .bind(p.sub())
    .fetch_one(state.pool())
    .await
    .map_err(bd)?;
    crate::activite::telechargement_demande(&state, &p.identite);
    state.reveiller_preparations();
    let l = preparation(&state, preparation_id)
        .await?
        .ok_or_else(introuvable)?;
    Ok(ok(&vue(&state, p.sub(), &l)))
}

pub async fn consulter(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    let l = preparation(&state, id).await?.ok_or_else(introuvable)?;
    bibliotheque::ligne(&state, p.sub(), l.get("titre_id")).await?;
    if l.get::<String, _>("etat") == "pret" {
        toucher(state.pool(), id).await;
    }
    Ok(ok(&vue(&state, p.sub(), &l)))
}

async fn toucher(pool: &PgPool, id: Uuid) {
    if let Err(e) = sqlx::query("UPDATE preparations SET utilise_le = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
    {
        tracing::warn!("préparation {id} non marquée utilisée : {e}");
    }
}

pub async fn renouveler(State(state): State<AppState>, corps: Body) -> Result<Response, Response> {
    let corps: Map<String, Value> = objet(corps).await?;
    let liste = corps
        .get("titles")
        .and_then(Value::as_array)
        .ok_or_else(|| invalide("titles attendu"))?;
    if liste.len() > RENOUVELLEMENT_MAX {
        return Err(invalide("trop de titres"));
    }
    let ids = liste
        .iter()
        .map(|v| {
            v.as_str()
                .and_then(|s| Uuid::try_parse(s).ok())
                .ok_or_else(|| invalide("identifiant de titre invalide"))
        })
        .collect::<Result<Vec<Uuid>, Response>>()?;
    let disponibles: Vec<Uuid> = sqlx::query_scalar(
        "SELECT t.id FROM titres t WHERE t.id = ANY($1) AND t.present
         AND EXISTS (SELECT 1 FROM fichiers f WHERE f.titre_id = t.id)",
    )
    .bind(&ids)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&json!({
        "expires_at": horodatage(&expiration()),
        "items": ids.iter().map(|id| json!({"id": id, "available": disponibles.contains(id)})).collect::<Vec<_>>(),
    })))
}

fn lien_refuse() -> Response {
    erreur(
        StatusCode::UNAUTHORIZED,
        "download_expired",
        "lien de téléchargement expiré ou invalide",
    )
}

async fn acces(state: &AppState, jeton: &str, entetes: &HeaderMap) -> Result<Uuid, Response> {
    let (id, sub) =
        verifier(&state.config().secret_flux, jeton, maintenant_unix()).ok_or_else(lien_refuse)?;
    if let Some(j) = justificatif(entetes)
        && let Ok(qui) = state.identites().resoudre(Some(&j)).await
        && qui.sub != sub
    {
        return Err(erreur(
            StatusCode::FORBIDDEN,
            "forbidden",
            "ce téléchargement appartient à une autre personne",
        ));
    }
    let identite = crate::identite::Identite {
        sub,
        nom: String::new(),
        email: String::new(),
    };
    match state.droits_de(&identite).await {
        Ok(d) if d.a(Droit::Telechargement) => Ok(id),
        Ok(_) => Err(crate::garde::interdit(Droit::Telechargement)),
        Err(_) => Err(erreur(
            StatusCode::SERVICE_UNAVAILABLE,
            "aegis_unavailable",
            "service de droits injoignable",
        )),
    }
}

fn nom_de_fichier(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.,()'!&+".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(150)
        .collect();
    let propre = propre.trim_matches(|c: char| c == ' ' || c == '.');
    let base = if propre.is_empty() { "film" } else { propre };
    if base.to_lowercase().ends_with(".mp4") {
        base.to_string()
    } else {
        format!("{base}.mp4")
    }
}

fn en_piece_jointe(nom: &str) -> Option<HeaderValue> {
    let nom = nom_de_fichier(nom);
    let ascii: String = nom
        .chars()
        .map(|c| if c.is_ascii() && c != '"' { c } else { '_' })
        .collect();
    let encode: String = nom
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{encode}"
    ))
    .ok()
}

pub async fn fichier(
    State(state): State<AppState>,
    Path(jeton): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let id = acces(&state, &jeton, &entetes).await?;
    let pret: Option<String> = sqlx::query_scalar("SELECT etat FROM preparations WHERE id = $1")
        .bind(id)
        .fetch_optional(state.pool())
        .await
        .map_err(bd)?;
    if pret.as_deref() != Some("pret") {
        return Err(introuvable());
    }
    let mut f = tokio::fs::File::open(chemin_pret(&state, id))
        .await
        .map_err(|_| introuvable())?;
    let taille = f.metadata().await.map_err(|_| introuvable())?.len();
    toucher(state.pool(), id).await;
    let mut r = Response::new(Body::empty());
    let (debut, longueur) = match lecture::plage(&entetes, taille) {
        Err(()) => {
            let mut r = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("bytes */{taille}")) {
                r.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            return Ok(r);
        }
        Ok(None) => (0, taille),
        Ok(Some((a, b))) => {
            *r.status_mut() = StatusCode::PARTIAL_CONTENT;
            if let Ok(v) = HeaderValue::from_str(&format!("bytes {a}-{b}/{taille}")) {
                r.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            (a, b - a + 1)
        }
    };
    f.seek(SeekFrom::Start(debut))
        .await
        .map_err(|_| http::interne())?;
    entetes_de_flux(&mut r, "video/mp4");
    let h = r.headers_mut();
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(longueur));
    if let Some(v) = q.get("nom").and_then(|n| en_piece_jointe(n)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    *r.body_mut() = Body::from_stream(ReaderStream::new(f.take(longueur)));
    Ok(r)
}

pub async fn sous_titre(
    State(state): State<AppState>,
    Path((jeton, n)): Path<(String, usize)>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let id = acces(&state, &jeton, &entetes).await?;
    let fichier: Uuid = sqlx::query_scalar("SELECT fichier_id FROM preparations WHERE id = $1")
        .bind(id)
        .fetch_optional(state.pool())
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let vtt = lecture::vtt_de(&state, fichier, n).await?;
    let mut r = Response::new(Body::from(vtt));
    entetes_de_flux(&mut r, "text/vtt; charset=utf-8");
    Ok(r)
}

struct Tache {
    id: Uuid,
    palier: String,
    audio: usize,
    copie: bool,
    chemin: String,
    analyse: Analyse,
    source_taille: i64,
}

async fn prendre(pool: &PgPool) -> Result<Option<Tache>, sqlx::Error> {
    let l = sqlx::query(
        "UPDATE preparations p SET etat = 'en_cours', avancement = 0, erreur = NULL
         FROM fichiers f
         WHERE p.id = (SELECT id FROM preparations WHERE etat = 'en_file'
                       ORDER BY demande_le LIMIT 1 FOR UPDATE SKIP LOCKED)
           AND f.id = p.fichier_id
         RETURNING p.id, p.palier, p.audio, p.copie, f.chemin, f.infos, f.taille",
    )
    .fetch_optional(pool)
    .await?;
    Ok(l.map(|l| {
        let a: sqlx::types::Json<Analyse> = l.get(5);
        Tache {
            id: l.get(0),
            palier: l.get(1),
            audio: usize::try_from(l.get::<i32, _>(2)).unwrap_or_default(),
            copie: l.get(3),
            chemin: l.get(4),
            analyse: a.0,
            source_taille: l.get(6),
        }
    }))
}

async fn echouer(pool: &PgPool, id: Uuid, message: &str) {
    if let Err(e) = sqlx::query(
        "UPDATE preparations SET etat = 'echec', erreur = $2 WHERE id = $1 AND etat = 'en_cours'",
    )
    .bind(id)
    .bind(message)
    .execute(pool)
    .await
    {
        tracing::warn!("préparation {id} : échec non enregistré : {e}");
    }
}

pub async fn liberer(state: &AppState, besoin: i64) -> Result<(), i64> {
    let lignes = match sqlx::query(
        "SELECT id, COALESCE(taille, 0), EXTRACT(EPOCH FROM now() - utilise_le)::float8
         FROM preparations WHERE etat = 'pret' ORDER BY utilise_le",
    )
    .fetch_all(state.pool())
    .await
    {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!("préparations : place non calculée : {e}");
            return Ok(());
        }
    };
    let prets: Vec<Pret> = lignes
        .iter()
        .map(|l| Pret {
            id: l.get(0),
            taille: l.get(1),
            repos: Duration::from_secs_f64(l.get::<f64, _>(2).max(0.0)),
        })
        .collect();
    let occupe: i64 = prets.iter().map(|p| p.taille).sum();
    let max = i64::try_from(state.config().telechargements_max_octets).unwrap_or(i64::MAX);
    let liste = a_liberer(&prets, occupe, besoin, max)?;
    for id in liste {
        let retire = sqlx::query("DELETE FROM preparations WHERE id = $1 AND etat = 'pret'")
            .bind(id)
            .execute(state.pool())
            .await;
        match retire {
            Ok(r) if r.rows_affected() == 1 => {
                let _ = tokio::fs::remove_file(chemin_pret(state, id)).await;
                tracing::info!("préparation {id} retirée pour faire de la place");
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("préparation {id} non retirée : {e}"),
        }
    }
    Ok(())
}

fn commande(state: &AppState, t: &Tache, mode: ModeMateriel) -> Result<Commande, &'static str> {
    let video = t.analyse.video.as_ref().ok_or("aucun flux vidéo")?;
    let hauteur =
        hauteur_palier(&t.analyse, &t.palier).map_err(|_| "qualité non proposée pour ce titre")?;
    let c = state.config();
    Ok(Commande {
        source: PathBuf::from(&t.chemin),
        index_video: video.index,
        index_audio: t.analyse.audio.get(t.audio).map(|a| a.index),
        hauteur,
        copie: t.copie,
        codec_video: video.codec.clone(),
        mode,
        peripherique: c.peripherique.clone(),
        threads: c.transcodage_threads,
    })
}

enum Fin {
    Fait,
    Abandon,
    Echec(String),
}

async fn encoder(state: &AppState, t: &Tache, c: &Commande, sortie: &CheminFs) -> Fin {
    let cfg = state.config();
    let args = arguments(c, sortie);
    let lancer = |avec_nice: bool| {
        let mut cmd = if avec_nice && cfg.preparation_nice > 0 {
            let mut x = tokio::process::Command::new("nice");
            x.args(["-n", &cfg.preparation_nice.to_string(), &cfg.ffmpeg]);
            x
        } else {
            tokio::process::Command::new(&cfg.ffmpeg)
        };
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        cmd.spawn()
    };
    let mut enfant = match lancer(true) {
        Ok(e) => e,
        Err(_) if cfg.preparation_nice > 0 => match lancer(false) {
            Ok(e) => e,
            Err(e) => return Fin::Echec(format!("ffmpeg : {e}")),
        },
        Err(e) => return Fin::Echec(format!("ffmpeg : {e}")),
    };
    state.suivi().preparation_lancee(t.id, enfant.id());
    let fin = suivre(state, t, &mut enfant).await;
    state.suivi().preparation_finie(t.id);
    fin
}

async fn suivre(state: &AppState, t: &Tache, enfant: &mut tokio::process::Child) -> Fin {
    let duree = t.analyse.duree.unwrap_or_default();
    let mut erreurs = enfant.stderr.take();
    let journal = tokio::spawn(async move {
        let mut texte = String::new();
        if let Some(e) = erreurs.as_mut() {
            let _ = e.take(16 * 1024).read_to_string(&mut texte).await;
        }
        texte
    });
    if let Some(sortie_ffmpeg) = enfant.stdout.take() {
        let mut lignes = BufReader::new(sortie_ffmpeg).lines();
        let mut dernier = Instant::now();
        while let Ok(Some(ligne)) = lignes.next_line().await {
            let Some(a) = avancement(&ligne, duree) else {
                continue;
            };
            if dernier.elapsed() < RAFRAICHISSEMENT {
                continue;
            }
            dernier = Instant::now();
            let maj = sqlx::query(
                "UPDATE preparations SET avancement = $2 WHERE id = $1 AND etat = 'en_cours'",
            )
            .bind(t.id)
            .bind(a)
            .execute(state.pool())
            .await;
            if matches!(maj, Ok(r) if r.rows_affected() == 0) {
                let _ = enfant.kill().await;
                return Fin::Abandon;
            }
        }
    }
    let statut = enfant.wait().await;
    let journal = journal.await.unwrap_or_default();
    match statut {
        Ok(s) if s.success() => Fin::Fait,
        Ok(s) => Fin::Echec(format!(
            "ffmpeg ({s}) : {}",
            journal.lines().last().unwrap_or_default()
        )),
        Err(e) => Fin::Echec(format!("ffmpeg : {e}")),
    }
}

async fn traiter(state: &AppState, t: Tache) {
    let dossier = &state.config().dossier_telechargements;
    if let Err(e) = tokio::fs::create_dir_all(dossier).await {
        tracing::error!("dossier des téléchargements : {e}");
        echouer(state.pool(), t.id, "préparation impossible").await;
        return;
    }
    let mode = state.materiel().mode();
    let mut c = match commande(state, &t, mode) {
        Ok(c) => c,
        Err(m) => {
            echouer(state.pool(), t.id, m).await;
            return;
        }
    };
    let besoin = taille_estimee(
        c.hauteur,
        c.copie,
        t.analyse.duree.unwrap_or_default(),
        t.source_taille,
    );
    if liberer(state, besoin).await.is_err() {
        echouer(
            state.pool(),
            t.id,
            "plus de place sur le serveur, réessayez plus tard",
        )
        .await;
        return;
    }
    let suffixe: u64 = rand::rng().random();
    let partiel = dossier.join(format!("{}.{suffixe:016x}.{PARTIEL}", t.id.simple()));
    let debut = Instant::now();
    let mut fin = encoder(state, &t, &c, &partiel).await;
    if matches!(fin, Fin::Echec(_)) && !c.copie && c.mode != ModeMateriel::Cpu {
        state.materiel().signaler(
            "ffmpeg a échoué pendant une préparation de téléchargement, relancée sur le CPU",
        );
        c.mode = ModeMateriel::Cpu;
        fin = encoder(state, &t, &c, &partiel).await;
    }
    match fin {
        Fin::Abandon => {
            let _ = tokio::fs::remove_file(&partiel).await;
        }
        Fin::Echec(e) => {
            let _ = tokio::fs::remove_file(&partiel).await;
            tracing::warn!("préparation {} : {e}", t.id);
            echouer(state.pool(), t.id, "préparation impossible").await;
        }
        Fin::Fait => {
            let taille = tokio::fs::metadata(&partiel)
                .await
                .map(|m| m.len())
                .unwrap_or_default();
            let final_ = chemin_pret(state, t.id);
            if let Err(e) = tokio::fs::rename(&partiel, &final_).await {
                tracing::error!("préparation {} non déplacée : {e}", t.id);
                let _ = tokio::fs::remove_file(&partiel).await;
                echouer(state.pool(), t.id, "préparation impossible").await;
                return;
            }
            let fait = sqlx::query(
                "UPDATE preparations SET etat = 'pret', avancement = 1, taille = $2, utilise_le = now()
                 WHERE id = $1 AND etat = 'en_cours'",
            )
            .bind(t.id)
            .bind(i64::try_from(taille).unwrap_or(i64::MAX))
            .execute(state.pool())
            .await;
            match fait {
                Ok(r) if r.rows_affected() == 1 => tracing::info!(
                    "préparation {} prête : {} {}, {} Mo en {:.0} s",
                    t.id,
                    t.palier,
                    if c.copie { "recopiée" } else { "réencodée" },
                    taille / (1 << 20),
                    debut.elapsed().as_secs_f64()
                ),
                Ok(_) => {}
                Err(e) => tracing::warn!("préparation {} : état non enregistré : {e}", t.id),
            }
        }
    }
}

pub async fn menage(state: &AppState, au_demarrage: bool) {
    let dossier = &state.config().dossier_telechargements;
    let Ok(mut entrees) = tokio::fs::read_dir(dossier).await else {
        return;
    };
    let prets: Vec<Uuid> =
        match sqlx::query_scalar("SELECT id FROM preparations WHERE etat = 'pret'")
            .fetch_all(state.pool())
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("ménage des téléchargements : {e}");
                return;
            }
        };
    while let Ok(Some(e)) = entrees.next_entry().await {
        let nom = e.file_name().to_string_lossy().to_string();
        let garder = match nom.rsplit_once('.') {
            Some((_, PARTIEL)) => !au_demarrage,
            Some((id, EXTENSION)) => Uuid::try_parse(id).is_ok_and(|id| prets.contains(&id)),
            _ => true,
        };
        if !garder {
            let _ = tokio::fs::remove_file(e.path()).await;
        }
    }
    let _ = liberer(state, 0).await;
}

pub async fn travailleur(state: AppState) {
    if let Err(e) = sqlx::query("UPDATE preparations SET etat = 'en_file' WHERE etat = 'en_cours'")
        .execute(state.pool())
        .await
    {
        tracing::warn!("reprise des préparations : {e}");
    }
    menage(&state, true).await;
    for _ in 0..state.config().preparations_max.max(1) {
        let etat = state.clone();
        tokio::spawn(async move {
            loop {
                loop {
                    match prendre(etat.pool()).await {
                        Ok(Some(t)) => traiter(&etat, t).await,
                        Ok(None) => break,
                        Err(e) => {
                            tracing::warn!("file des préparations : {e}");
                            break;
                        }
                    }
                }
                let _ = tokio::time::timeout(ATTENTE_FILE, etat.attendre_preparations()).await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commande(copie: bool, hauteur: Option<i64>, mode: ModeMateriel) -> Commande {
        Commande {
            source: PathBuf::from("/srv/medias/film.mkv"),
            index_video: 0,
            index_audio: Some(2),
            hauteur,
            copie,
            codec_video: "hevc".into(),
            mode,
            peripherique: "/dev/dri/renderD128".into(),
            threads: 3,
        }
    }

    #[test]
    fn piece_jointe_au_nom_du_titre_sans_caractere_dangereux() {
        assert_eq!(
            nom_de_fichier("Série · S01E02 · Pilote"),
            "Série _ S01E02 _ Pilote.mp4"
        );
        assert_eq!(nom_de_fichier("../../etc/passwd"), "_.._etc_passwd.mp4");
        assert_eq!(nom_de_fichier("a\"b\r\nc"), "a_b__c.mp4");
        assert_eq!(nom_de_fichier(" . "), "film.mp4");
        assert_eq!(nom_de_fichier("Film.MP4"), "Film.MP4");
        assert_eq!(
            en_piece_jointe("Élise").unwrap(),
            "attachment; filename=\"_lise.mp4\"; filename*=UTF-8''%C3%89lise.mp4"
        );
    }

    fn suite(a: &[String], attendu: &[&str]) -> bool {
        a.windows(attendu.len()).any(|w| w == attendu)
    }

    #[test]
    fn mp4_reencode_au_palier_avec_la_piste_choisie() {
        let a = arguments(
            &commande(false, Some(720), ModeMateriel::Cpu),
            CheminFs::new("/t/x.part"),
        );
        assert!(suite(&a, &["-map", "0:0", "-map", "0:2"]));
        assert!(suite(&a, &["-vf", "scale=-2:720,format=yuv420p"]));
        assert!(suite(&a, &["-b:v", "4000k"]));
        assert!(suite(&a, &["-threads", "3"]));
        assert!(suite(&a, &["-c:a", "aac", "-ac", "2", "-b:a", "160k"]));
        assert!(suite(&a, &["-movflags", "+faststart", "-f", "mp4"]));
        assert!(suite(&a, &["-progress", "pipe:1"]));
        assert_eq!(a.last().unwrap(), "/t/x.part");
        assert!(!a.iter().any(|x| x == "-readrate" || x == "hls"));
    }

    #[test]
    fn mp4_recopie_sans_acceleration_materielle() {
        let a = arguments(
            &commande(true, None, ModeMateriel::Vaapi),
            CheminFs::new("/t/x.part"),
        );
        assert!(suite(&a, &["-c:v", "copy", "-tag:v", "hvc1"]));
        assert!(!a.iter().any(|x| x == "-hwaccel" || x == "libx264"));
        let m = arguments(
            &commande(false, Some(1080), ModeMateriel::Vaapi),
            CheminFs::new("/t/x.part"),
        );
        assert!(suite(&m, &["-hwaccel", "vaapi"]));
        assert!(m.iter().any(|x| x == "h264_vaapi"));
        assert!(!m.iter().any(|x| x == "-threads"));
    }

    #[test]
    fn avancement_lu_dans_la_sortie_de_progres() {
        assert_eq!(avancement("out_time_us=30000000", 120.0), Some(0.25));
        assert_eq!(avancement("out_time_ms=60000000", 120.0), Some(0.5));
        assert_eq!(avancement("out_time_us=999000000", 120.0), Some(0.99));
        assert_eq!(avancement("out_time_us=N/A", 120.0), None);
        assert_eq!(avancement("progress=continue", 120.0), None);
        assert_eq!(avancement("out_time_us=1000", 0.0), None);
    }

    #[test]
    fn taille_estimee_selon_le_debit_du_palier() {
        assert_eq!(taille_estimee(Some(720), false, 3600.0, 0), 1_872_000_000);
        assert_eq!(taille_estimee(Some(480), false, 100.0, 0), 20_750_000);
        assert_eq!(taille_estimee(None, true, 3600.0, 5_000), 5_000);
    }

    #[test]
    fn liberation_des_plus_anciens_au_repos() {
        let repos = REPOS_AVANT_EVICTION + Duration::from_secs(1);
        let id = Uuid::from_u128;
        let prets = [
            Pret {
                id: id(1),
                taille: 40,
                repos,
            },
            Pret {
                id: id(2),
                taille: 30,
                repos: Duration::from_secs(60),
            },
            Pret {
                id: id(3),
                taille: 30,
                repos,
            },
        ];
        assert_eq!(a_liberer(&prets, 100, 0, 100), Ok(vec![]));
        assert_eq!(a_liberer(&prets, 100, 20, 100), Ok(vec![id(1)]));
        assert_eq!(a_liberer(&prets, 100, 50, 100), Ok(vec![id(1), id(3)]));
        assert_eq!(a_liberer(&prets, 100, 80, 100), Err(10));
    }

    #[test]
    fn lien_signe_lie_a_la_personne_et_a_la_preparation() {
        let secret = "s".repeat(40);
        let id = Uuid::from_u128(7);
        let j = signer(&secret, "sub-alice", id, 2_000);
        assert_eq!(verifier(&secret, &j, 1_000), Some((id, "sub-alice".into())));
        assert_eq!(verifier(&secret, &j, 2_000), None);
        assert_eq!(verifier(&"t".repeat(40), &j, 1_000), None);
        let mut parts: Vec<String> = j.split('.').map(String::from).collect();
        parts[1] = URL_SAFE_NO_PAD.encode("sub-bob");
        assert_eq!(verifier(&secret, &parts.join("."), 1_000), None);
        let flux = crate::flux::jeton(&secret, "sub-alice", &id.simple().to_string(), 2_000);
        assert_eq!(verifier(&secret, &flux, 1_000), None);
        assert_eq!(verifier(&secret, "a.b.c.d.e", 1_000), None);
    }
}
