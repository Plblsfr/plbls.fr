use std::{
    io::SeekFrom,
    path::{Path as CheminFs, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use axum::{
    body::Body,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{
    bibliotheque::{self, PALIERS, paliers, uuid},
    config::ModeMateriel,
    droits::Droit,
    etat::AppState,
    ffprobe::Video,
    ffprobe::{self, Analyse},
    flux::{Acces, Limites, Mode, Ouverture, Refus, maintenant_unix},
    garde::Personne,
    http::{self, bd, erreur, introuvable, invalide, objet, ok},
    identite::Identite,
    sous_titres::{self, Echec},
    transcodage::{
        self, Abonnement, Couverture, Etat, PAS_GRILLE, PLAYLIST, Parametres, depart_de_grille,
    },
};

const ATTENTE_PLAYLIST: Duration = Duration::from_secs(40);
const ATTENTE_AVANCE: Duration = Duration::from_secs(5);
const ATTENTE_SEGMENT: Duration = Duration::from_secs(30);
const SEGMENT_LENT: Duration = Duration::from_secs(8);
const ATTENTE_MEDIA: Duration = Duration::from_secs(10);
const PAS: Duration = Duration::from_millis(150);
pub const BLOC_LECTURE: usize = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Support {
    pub conteneurs: Vec<String>,
    pub video: Vec<String>,
    pub audio: Vec<String>,
}

impl Support {
    pub fn lire(v: Option<&Value>) -> Self {
        let liste = |k: &str| -> Vec<String> {
            v.and_then(|v| v[k].as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .take(32)
                        .map(|s| s.to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_default()
        };
        Support {
            conteneurs: liste("containers"),
            video: liste("video"),
            audio: liste("audio"),
        }
    }
}

pub fn famille_conteneur(conteneur: &str) -> &'static str {
    let c = conteneur.to_ascii_lowercase();
    if c.contains("mp4") || c.contains("mov") {
        "mp4"
    } else if c.contains("matroska") || c.contains("webm") {
        "mkv"
    } else if c.contains("avi") {
        "avi"
    } else {
        "autre"
    }
}

pub fn lisible_tel_quel(a: &Analyse, s: &Support, audio: usize, palier: &str) -> bool {
    let Some(v) = &a.video else { return false };
    let famille = famille_conteneur(&a.conteneur);
    let webm = famille == "mkv"
        && matches!(v.codec.as_str(), "vp8" | "vp9" | "av1")
        && a.audio
            .iter()
            .all(|x| matches!(x.codec.as_str(), "opus" | "vorbis"));
    let conteneur_ok = s.conteneurs.iter().any(|c| c == famille)
        || (webm && s.conteneurs.iter().any(|c| c == "webm"));
    let audio_ok = match a.audio.get(audio) {
        None => a.audio.is_empty(),
        Some(p) => audio == 0 && s.audio.contains(&p.codec),
    };
    palier == "original" && conteneur_ok && s.video.contains(&v.codec) && audio_ok
}

pub fn recopiable(v: &Video, s: &Support) -> bool {
    let annonce = |nom: &str| s.video.iter().any(|c| c == nom);
    match (v.codec.as_str(), v.bits) {
        ("h264", None | Some(8)) => annonce("h264"),
        ("hevc", Some(8)) => annonce("hevc"),
        ("hevc", Some(10)) => annonce("hevc10"),
        _ => false,
    }
}

pub async fn completer_bits(state: &AppState, fichier: Uuid, chemin: &str, video: &mut Video) {
    let Ok(a) = ffprobe::analyser(&state.config().ffprobe, CheminFs::new(chemin)).await else {
        return;
    };
    let Some(bits) = a.video.and_then(|v| v.bits) else {
        return;
    };
    video.bits = Some(bits);
    let ecrit = sqlx::query(
        "UPDATE fichiers SET infos = jsonb_set(infos, '{video,bits}', to_jsonb($2::int)) WHERE id = $1",
    )
    .bind(fichier)
    .bind(i32::from(bits))
    .execute(state.pool())
    .await;
    if let Err(e) = ecrit {
        tracing::warn!("profondeur de couleur non enregistrée : {e}");
    }
}

pub(crate) fn hauteur_palier(a: &Analyse, palier: &str) -> Result<Option<i64>, ()> {
    if palier == "original" {
        return Ok(None);
    }
    let h = PALIERS
        .iter()
        .find(|(n, _)| *n == palier)
        .map(|(_, h)| *h)
        .ok_or(())?;
    if paliers(a).contains(&palier) {
        Ok(Some(h))
    } else {
        Err(())
    }
}

fn mime_direct(chemin: &str) -> &'static str {
    match chemin
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        _ => "video/mp4",
    }
}

pub fn entetes_de_flux(r: &mut Response, mime: &'static str) {
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
}

fn jeton_refuse() -> Response {
    erreur(
        StatusCode::UNAUTHORIZED,
        "stream_expired",
        "cette lecture a expiré, il faut la relancer",
    )
}

fn limites(state: &AppState) -> Limites {
    let c = state.config();
    Limites {
        flux: c.max_flux,
        inactivite: c.inactivite,
    }
}

fn charge(message: &str) -> Response {
    erreur(StatusCode::SERVICE_UNAVAILABLE, "serveur_charge", message)
}

fn refus_de_transcodage(e: transcodage::Refus) -> Response {
    match e {
        transcodage::Refus::Charge => charge(
            "le serveur convertit déjà trop de films, il faut attendre qu’une conversion se termine",
        ),
        transcodage::Refus::Erreur(e) => {
            tracing::error!("transcodage : {e}");
            http::indisponible(
                "transcode_failed",
                "la conversion de ce film n’a pas pu démarrer",
            )
        }
    }
}

pub async fn arreter_flux(state: &AppState, ids: &[String]) {
    for id in ids {
        state.transcodeur().arreter(id).await;
    }
}

pub async fn ouvrir(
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
    let debut = match corps.get("start") {
        None | Some(Value::Null) => 0.0,
        Some(v) => v
            .as_f64()
            .filter(|d| d.is_finite() && (0.0..=86_400.0).contains(d))
            .ok_or_else(|| invalide("position de départ invalide"))?,
    };
    let support = Support::lire(corps.get("support"));
    let l = bibliotheque::ligne(&state, p.sub(), id).await?;
    let (fichier, chemin, analyse) = bibliotheque::fichier_de(&state, id)
        .await?
        .ok_or_else(introuvable)?;
    let mut video = analyse.video.clone().ok_or_else(introuvable)?;
    if audio > 0 && audio >= analyse.audio.len() {
        return Err(invalide("piste audio invalide"));
    }
    let hauteur = hauteur_palier(&analyse, &palier)
        .map_err(|_| invalide("qualité non proposée pour ce titre"))?;
    let mode = if lisible_tel_quel(&analyse, &support, audio, &palier) {
        Mode::Direct
    } else {
        Mode::Hls
    };
    if mode == Mode::Hls
        && state.transcodeur().taille().await > state.config().transcodage_max_octets
    {
        return Err(charge(
            "le serveur n’a plus de place pour convertir un film de plus, nouvel essai possible dans quelques minutes",
        ));
    }
    let ouverture = Ouverture {
        sub: p.sub().to_string(),
        titre: id,
        fichier,
        mode,
    };
    let (flux_id, signe, morts) = match state.flux().ouvrir(
        ouverture,
        limites(&state),
        &state.config().secret_flux,
        Instant::now(),
        maintenant_unix(),
    ) {
        Ok(o) => o,
        Err(Refus::TropDeFlux) => {
            return Err(erreur(
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_streams",
                "trop de films sont déjà en cours sur ce compte, il faut en fermer un pour lancer celui-ci",
            ));
        }
    };
    let base = format!("/stream/{signe}");
    let mut decalage = 0.0;
    let mut copie = false;
    let mut cache = Value::Null;
    let url = if mode == Mode::Hls {
        if hauteur.is_none()
            && matches!(video.codec.as_str(), "h264" | "hevc")
            && video.bits.is_none()
            && support.video.iter().any(|c| c.starts_with(&video.codec))
        {
            completer_bits(&state, fichier, &chemin, &mut video).await;
        }
        let copie_video = hauteur.is_none() && recopiable(&video, &support);
        if hauteur.is_none() && !copie_video && video.codec == "hevc" {
            tracing::info!(
                "source hevc {} bits réencodée : l’appareil n’annonce que {}",
                video.bits.map_or("?".into(), |b| b.to_string()),
                support.video.join(", ")
            );
        }
        let mut params = Parametres {
            source: PathBuf::from(&chemin),
            index_video: video.index,
            index_audio: analyse.audio.get(audio).map(|a| a.index),
            hauteur,
            copie_video,
            codec_video: video.codec.clone(),
            debut,
            origine: debut,
            mode: state.materiel().mode(),
            peripherique: state.config().peripherique.clone(),
            vitesse: state.config().transcodage_vitesse,
            threads: state.config().transcodage_threads,
        };
        let grille = params.sur_grille();
        let abonnement = |decalage: f64| Abonnement {
            avance: (debut - decalage).max(0.0),
            premier: (decalage / PAS_GRILLE).round() as i64,
            duree: analyse.duree,
        };
        let mut rejoint = false;
        if let Some((rang, origine)) = state.transcodeur().partageable(&params, debut).await {
            let depart = if grille {
                depart_de_grille(debut)
            } else {
                origine
            };
            if state
                .transcodeur()
                .rejoindre(&flux_id, rang, abonnement(depart))
                .await
            {
                rejoint = true;
                decalage = depart;
            }
        }
        arreter_flux(&state, &morts).await;
        if !rejoint {
            decalage = debut;
            if copie_video && debut > 0.0 {
                let source = std::path::Path::new(&chemin);
                let ffprobe = &state.config().ffprobe;
                match ffprobe::depart_de_copie(ffprobe, source, video.index, debut).await {
                    Some(d) => (decalage, params.debut) = (d.image_cle, d.viser),
                    None => {
                        tracing::warn!("image clé avant {debut} s introuvable, reprise approchée")
                    }
                }
            } else if grille {
                decalage = depart_de_grille(debut);
                params.debut = decalage;
            }
            params.origine = decalage;
            let demarrage = state
                .transcodeur()
                .demarrer(
                    &state.config().ffmpeg,
                    &flux_id,
                    &params,
                    abonnement(decalage),
                    state.config().max_transcodages,
                )
                .await;
            if let Err(e) = demarrage {
                state.flux().fermer(&flux_id, p.sub());
                return Err(refus_de_transcodage(e));
            }
        }
        copie = copie_video;
        if let Some(reel) = state.transcodeur().parametres(&flux_id) {
            cache = json!(format!("{fichier}-{palier}-{audio}-{}", reel.serie()));
        }
        format!("{base}/hls.m3u8")
    } else {
        arreter_flux(&state, &morts).await;
        format!("{base}/direct")
    };
    let intro = crate::intros::intro_de(state.pool(), fichier)
        .await
        .map_err(bd)?;
    let generique = crate::intros::generique_de(state.pool(), fichier)
        .await
        .map_err(bd)?;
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
    crate::activite::lecture_ouverte(&state, &p.identite);
    Ok(ok(&json!({
        "stream_id": flux_id,
        "mode": if mode == Mode::Hls { "hls" } else { "direct" },
        "url": url,
        "start": debut,
        "offset": decalage,
        "duration": l.get::<Option<f64>, _>("duree").or(analyse.duree),
        "quality": palier,
        "qualities": pistes["qualities"],
        "audio": pistes["audio"],
        "audio_n": audio,
        "subtitles": sous_titres,
        "image_subtitles": pistes["image_subtitles"],
        "intro": crate::intros::en_json(intro),
        "outro": crate::intros::en_json(generique),
        "video": {"codec": video.codec, "copy": copie},
        "cache": cache,
    })))
}

use sqlx::Row;

pub async fn fermer(
    State(state): State<AppState>,
    p: Personne,
    Path(flux): Path<String>,
) -> Result<Response, Response> {
    match state.flux().fermer(&flux, p.sub()) {
        None => Err(introuvable()),
        Some(_) => {
            state.transcodeur().arreter(&flux).await;
            Ok(http::sans_contenu())
        }
    }
}

async fn acces(state: &AppState, jeton: &str, entetes: &HeaderMap) -> Result<Acces, Response> {
    let a = state
        .flux()
        .valider(
            jeton,
            &state.config().secret_flux,
            Instant::now(),
            maintenant_unix(),
        )
        .ok_or_else(jeton_refuse)?;
    if let Some(j) = state.identites().justificatif(entetes)
        && let Ok(id) = state.identites().resoudre(Some(&j)).await
        && id.sub != a.ouverture.sub
    {
        return Err(erreur(
            StatusCode::FORBIDDEN,
            "forbidden",
            "ce flux appartient à une autre personne",
        ));
    }
    let identite = Identite {
        sub: a.ouverture.sub.clone(),
        nom: String::new(),
        email: String::new(),
    };
    match state.droits_de_flux(&identite).await {
        Ok(d) if d.a(Droit::Acces) => Ok(a),
        Ok(_) => Err(crate::garde::interdit(Droit::Acces)),
        Err(_) => Err(erreur(
            StatusCode::SERVICE_UNAVAILABLE,
            "aegis_unavailable",
            "les droits d’accès ne peuvent pas être vérifiés pour le moment",
        )),
    }
}

async fn fichier(state: &AppState, id: Uuid) -> Result<(String, Analyse), Response> {
    let l = sqlx::query("SELECT chemin, infos FROM fichiers WHERE id = $1")
        .bind(id)
        .fetch_optional(state.pool())
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let a: sqlx::types::Json<Analyse> = l.get(1);
    Ok((l.get(0), a.0))
}

pub(crate) fn plage(entetes: &HeaderMap, taille: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(v) = entetes.get(header::RANGE) else {
        return Ok(None);
    };
    let texte = v.to_str().map_err(|_| ())?;
    let (debut, fin) = texte
        .strip_prefix("bytes=")
        .ok_or(())?
        .split_once('-')
        .ok_or(())?;
    if debut.contains(',') || fin.contains(',') || taille == 0 {
        return Err(());
    }
    let nombre = |s: &str| s.trim().parse::<u64>().map_err(|_| ());
    let (a, b) = match (debut.trim().is_empty(), fin.trim().is_empty()) {
        (true, true) => return Err(()),
        (true, false) => {
            let n = nombre(fin)?.min(taille);
            if n == 0 {
                return Err(());
            }
            (taille - n, taille - 1)
        }
        (false, true) => (nombre(debut)?, taille - 1),
        (false, false) => (nombre(debut)?, nombre(fin)?.min(taille - 1)),
    };
    if a > b || a >= taille {
        return Err(());
    }
    Ok(Some((a, b)))
}

pub(crate) async fn media<T>(
    lecture: impl Future<Output = std::io::Result<T>>,
) -> Result<T, Response> {
    match tokio::time::timeout(ATTENTE_MEDIA, lecture).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => {
            tracing::warn!("média illisible : {e}");
            Err(introuvable())
        }
        Err(_) => {
            tracing::warn!(
                "stockage des médias muet depuis {} s",
                ATTENTE_MEDIA.as_secs()
            );
            Err(http::indisponible(
                "medias_unavailable",
                "le stockage des films ne répond pas",
            ))
        }
    }
}

pub async fn direct(
    State(state): State<AppState>,
    Path(jeton): Path<String>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let a = acces(&state, &jeton, &entetes).await?;
    if a.ouverture.mode != Mode::Direct {
        return Err(jeton_refuse());
    }
    let (chemin, _) = fichier(&state, a.ouverture.fichier).await?;
    let mut f = media(tokio::fs::File::open(&chemin)).await?;
    let taille = media(f.metadata()).await?.len();
    let mut r = Response::new(Body::empty());
    let (debut, longueur) = match plage(&entetes, taille) {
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
    entetes_de_flux(&mut r, mime_direct(&chemin));
    let h = r.headers_mut();
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(longueur));
    let garde = state.flux().lecture(&a.flux);
    let flux = ReaderStream::with_capacity(f.take(longueur), BLOC_LECTURE);
    *r.body_mut() = Body::from_stream(futures_util::StreamExt::map(flux, move |m| {
        garde.avancer();
        m
    }));
    Ok(r)
}

async fn relancer_sur_cpu(state: &AppState, flux: &str) -> Result<bool, transcodage::Refus> {
    let Some(mut p) = state.transcodeur().parametres(flux) else {
        return Ok(false);
    };
    if p.copie_video {
        return Ok(false);
    }
    if p.mode == ModeMateriel::Cpu {
        return Ok(state.transcodeur().etat(flux) == Etat::EnCours);
    }
    state
        .materiel()
        .signaler("ffmpeg a échoué au démarrage d'un transcodage, relancé sur le CPU");
    p.mode = ModeMateriel::Cpu;
    state
        .transcodeur()
        .relancer(
            &state.config().ffmpeg,
            flux,
            &p,
            state.config().max_transcodages,
        )
        .map(|()| true)
}

pub fn playlist_propre(brut: &str) -> String {
    let mut sortie = String::new();
    for ligne in brut.lines() {
        let l = ligne.trim_end_matches('\r');
        if l.starts_with("#EXT-X-MAP") {
            sortie.push_str("#EXT-X-MAP:URI=\"");
            sortie.push_str(transcodage::INIT);
            sortie.push_str("\"\n");
            continue;
        }
        if l.starts_with('#') {
            if l.starts_with("#EXT") {
                sortie.push_str(l);
                sortie.push('\n');
            }
            continue;
        }
        let nom = l.rsplit(['/', '\\']).next().unwrap_or_default();
        if transcodage::segment_valide(nom) {
            sortie.push_str(nom);
            sortie.push('\n');
        }
    }
    sortie
}

fn playlist_a_partir_de(brut: &str, avance: f64) -> String {
    playlist_propre(brut).replacen(
        "#EXTM3U\n",
        &format!("#EXTM3U\n#EXT-X-START:TIME-OFFSET={avance:.3},PRECISE=YES\n"),
        1,
    )
}

pub fn playlist_suffisante(texte: &str, avance: f64) -> bool {
    let durees: Vec<f64> = texte
        .lines()
        .filter_map(|l| l.strip_prefix("#EXTINF:"))
        .filter_map(|l| l.split(',').next()?.trim().parse().ok())
        .collect();
    if durees.is_empty() {
        return false;
    }
    if avance <= 0.0 || texte.contains("#EXT-X-ENDLIST") {
        return true;
    }
    let mut fin = 0.0;
    let depart = durees.iter().position(|d| {
        fin += d;
        fin > avance
    });
    depart.is_some_and(|i| i + 1 < durees.len())
}

pub async fn hls(
    State(state): State<AppState>,
    Path(jeton): Path<String>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let a = acces(&state, &jeton, &entetes).await?;
    if a.ouverture.mode != Mode::Hls {
        return Err(jeton_refuse());
    }
    let _garde = state.flux().lecture(&a.flux);
    let limite = Instant::now() + ATTENTE_PLAYLIST;
    let patience = Instant::now() + ATTENTE_AVANCE;
    let abonnement = state.transcodeur().abonnement(&a.flux).unwrap_or_default();
    let liste = state
        .transcodeur()
        .parametres(&a.flux)
        .filter(Parametres::sur_grille)
        .and(abonnement.duree)
        .map(|duree| transcodage::playlist_de_grille(abonnement.premier, duree));
    let avance = if liste.is_some() {
        f64::MIN_POSITIVE
    } else {
        abonnement.avance
    };
    let mut relance = false;
    loop {
        if let Some(d) = state.transcodeur().dossier(&a.flux)
            && let Ok(texte) = tokio::fs::read_to_string(d.join(PLAYLIST)).await
            && playlist_suffisante(
                &texte,
                if Instant::now() > patience {
                    0.0
                } else {
                    avance
                },
            )
        {
            let mut r = Response::new(Body::from(
                liste.unwrap_or_else(|| playlist_a_partir_de(&texte, abonnement.avance)),
            ));
            entetes_de_flux(&mut r, "application/vnd.apple.mpegurl");
            return Ok(r);
        }
        match state.transcodeur().etat(&a.flux) {
            Etat::EnCours => state.transcodeur().reprendre(&a.flux),
            Etat::Echec
                if !relance
                    && relancer_sur_cpu(&state, &a.flux)
                        .await
                        .map_err(refus_de_transcodage)? =>
            {
                relance = true
            }
            _ => {
                return Err(http::indisponible(
                    "transcode_failed",
                    "la conversion de ce film a échoué",
                ));
            }
        }
        if Instant::now() > limite {
            return Err(http::indisponible(
                "transcode_timeout",
                "la conversion de ce film met trop de temps à démarrer",
            ));
        }
        tokio::time::sleep(PAS).await;
    }
}

async fn placer(state: &AppState, flux: &str, nom: &str, avance: bool) -> Result<(), Response> {
    let t = state.transcodeur();
    let Some(indice) = transcodage::indice_de_segment(nom) else {
        return Ok(());
    };
    let Some(p) = t.parametres(flux).filter(Parametres::sur_grille) else {
        return Ok(());
    };
    let _saut = t.sauts().lock().await;
    let Some(p) = t.parametres(flux).filter(|q| q.meme_sortie(&p)) else {
        return Err(introuvable());
    };
    if let Some(d) = t.dossier(flux)
        && tokio::fs::try_exists(d.join(nom)).await.unwrap_or(false)
    {
        return Ok(());
    }
    let position = indice as f64 * PAS_GRILLE;
    let abonnement = t.abonnement(flux).unwrap_or_default();
    match t.couverture(&p, position).await {
        Couverture::Par(rang, _) if t.rang(flux) == Some(rang) => Ok(()),
        Couverture::ApresLaFin => Err(introuvable()),
        _ if avance => Err(introuvable()),
        Couverture::Par(rang, _) => {
            if t.rejoindre(flux, rang, abonnement).await {
                Ok(())
            } else {
                Err(introuvable())
            }
        }
        Couverture::Aucune => {
            let mut ici = p.clone();
            ici.debut = position;
            ici.origine = position;
            let c = state.config();
            t.demarrer(&c.ffmpeg, flux, &ici, abonnement, c.max_transcodages)
                .await
                .map(|_| ())
                .map_err(refus_de_transcodage)
        }
    }
}

pub async fn segment(
    State(state): State<AppState>,
    Path((jeton, nom)): Path<(String, String)>,
    RawQuery(requete): RawQuery,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let mime = transcodage::type_de_segment(&nom).ok_or_else(introuvable)?;
    let a = acces(&state, &jeton, &entetes).await?;
    if a.ouverture.mode != Mode::Hls {
        return Err(jeton_refuse());
    }
    let _garde = state.flux().lecture(&a.flux);
    let marque = |nom: &str| {
        requete
            .as_deref()
            .is_some_and(|q| q.split('&').any(|c| c == nom))
    };
    let avance = marque("avance=1");
    if marque("relance=1") {
        tracing::warn!(
            "lecture {} : {nom} redemandé, la requête d’avant est restée sans réponse",
            &a.flux[..8]
        );
    }
    let arrivee = Instant::now();
    let limite = arrivee + ATTENTE_SEGMENT;
    let mut place = None;
    loop {
        let dossier = state
            .transcodeur()
            .dossier(&a.flux)
            .ok_or_else(introuvable)?;
        if let Ok(octets) = tokio::fs::read(dossier.join(&nom)).await {
            state.transcodeur().noter_lecture(&a.flux, &nom);
            if arrivee.elapsed() > SEGMENT_LENT {
                tracing::warn!(
                    "lecture {} : {nom} servi après {} s d’attente",
                    &a.flux[..8],
                    arrivee.elapsed().as_secs()
                );
            }
            let mut r = Response::new(Body::from(octets));
            entetes_de_flux(&mut r, mime);
            return Ok(r);
        }
        if state.transcodeur().recopie_effacee(&a.flux, &nom) {
            return Err(jeton_refuse());
        }
        match place {
            None => {
                placer(&state, &a.flux, &nom, avance).await?;
                place = Some(state.transcodeur().rang(&a.flux));
                continue;
            }
            Some(rang) if rang != state.transcodeur().rang(&a.flux) => return Err(introuvable()),
            Some(_) => {}
        }
        if state.transcodeur().etat(&a.flux) != Etat::EnCours || Instant::now() > limite {
            tracing::warn!(
                "lecture {} : {nom} absent après {} s d’attente",
                &a.flux[..8],
                arrivee.elapsed().as_secs()
            );
            return Err(introuvable());
        }
        state.transcodeur().reprendre(&a.flux);
        tokio::time::sleep(PAS).await;
    }
}

async fn extraire_vtt(
    ffmpeg: &str,
    source: &CheminFs,
    index: Option<i64>,
) -> Result<String, String> {
    let mut c = tokio::process::Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(source);
    if let Some(i) = index {
        c.args(["-map", &format!("0:{i}")]);
    }
    c.args(["-f", "webvtt", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut enfant = c.spawn().map_err(|e| format!("ffmpeg : {e}"))?;
    let mut sortie = enfant.stdout.take().ok_or("ffmpeg sans sortie")?;
    let lecture = async {
        let mut tampon = Vec::new();
        let mut morceau = [0u8; 65536];
        loop {
            let n = sortie.read(&mut morceau).await.map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            tampon.extend_from_slice(&morceau[..n]);
            if tampon.len() > sous_titres::TAILLE_MAX {
                return Err("sous-titres trop gros".to_string());
            }
        }
        Ok(tampon)
    };
    let tampon = tokio::time::timeout(Duration::from_secs(600), lecture)
        .await
        .map_err(|_| "extraction trop longue".to_string())??;
    let statut = enfant.wait().await.map_err(|e| e.to_string())?;
    if !statut.success() {
        return Err("extraction refusée par ffmpeg".into());
    }
    Ok(String::from_utf8_lossy(&tampon).into_owned())
}

pub async fn sous_titre(
    State(state): State<AppState>,
    Path((jeton, n)): Path<(String, usize)>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let a = acces(&state, &jeton, &entetes).await?;
    let vtt = vtt_de(&state, a.ouverture.fichier, n).await?;
    let mut r = Response::new(Body::from(vtt));
    entetes_de_flux(&mut r, "text/vtt; charset=utf-8");
    Ok(r)
}

pub async fn vtt_de(state: &AppState, fichier_id: Uuid, n: usize) -> Result<String, Response> {
    let cle = n.to_string();
    let en_cache: Option<String> =
        sqlx::query_scalar("SELECT vtt FROM sous_titres WHERE fichier_id = $1 AND piste = $2")
            .bind(fichier_id)
            .bind(&cle)
            .fetch_optional(state.pool())
            .await
            .map_err(bd)?;
    let vtt = match en_cache {
        Some(v) => v,
        None => {
            let (chemin, analyse) = fichier(state, fichier_id).await?;
            let piste = analyse.sous_titres.get(n).ok_or_else(introuvable)?;
            let (source, index) = match &piste.externe {
                Some(e) => (PathBuf::from(e), None),
                None => (PathBuf::from(chemin), piste.index),
            };
            let (etat, piste_cle) = (state, cle.clone());
            state
                .extractions()
                .obtenir(fichier_id, &piste_cle, || async move {
                    let requete = "SELECT vtt FROM sous_titres WHERE fichier_id = $1 AND piste = $2";
                    let deja: Option<String> = sqlx::query_scalar(requete)
                        .bind(fichier_id)
                        .bind(&cle)
                        .fetch_optional(etat.pool())
                        .await
                        .map_err(|e| Echec::Base(e.to_string()))?;
                    if let Some(v) = deja {
                        return Ok(v);
                    }
                    let brut = extraire_vtt(&etat.config().ffmpeg, &source, index)
                        .await
                        .map_err(Echec::Extraction)?;
                    let propre = sous_titres::nettoyer(&brut);
                    sqlx::query("INSERT INTO sous_titres (fichier_id, piste, vtt) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
                        .bind(fichier_id)
                        .bind(&cle)
                        .bind(&propre)
                        .execute(etat.pool())
                        .await
                        .map_err(|e| Echec::Base(e.to_string()))?;
                    Ok(propre)
                })
                .await
                .map_err(|e| match e {
                    Echec::Extraction(e) => {
                        tracing::warn!("sous-titres : {e}");
                        http::indisponible("subtitles_failed", "sous-titres illisibles")
                    }
                    Echec::Base(e) => {
                        tracing::warn!("base : {e}");
                        http::interne()
                    }
                })?
        }
    };
    Ok(vtt)
}

pub async fn menage(state: &AppState) {
    let mortes: Vec<String> = state
        .flux()
        .purger(Instant::now())
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    arreter_flux(state, &mortes).await;
    for id in state.transcodeur().identifiants() {
        if !state.flux().existe(&id) {
            state.transcodeur().arreter(&id).await;
        }
    }
    let max = state.config().transcodage_max_octets;
    let t = state.transcodeur();
    if t.taille().await > max / 4 * 3 {
        t.effacer_lus().await;
    }
    let recents = state.flux().recents(Instant::now());
    for id in t.plafonner(max, &recents).await {
        tracing::warn!(
            "flux {id} arrêté : dossier de transcodage au-delà de ENTRACTE_TRANSCODE_MAX_GO"
        );
        state.flux().retirer(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffprobe::{Audio, Video};

    fn analyse(conteneur: &str, video: &str, audios: &[&str], hauteur: i64) -> Analyse {
        Analyse {
            conteneur: conteneur.into(),
            duree: Some(100.0),
            video: Some(Video {
                index: 0,
                codec: video.into(),
                largeur: hauteur * 16 / 9,
                hauteur,
                bits: Some(8),
            }),
            audio: audios
                .iter()
                .enumerate()
                .map(|(i, c)| Audio {
                    index: i as i64 + 1,
                    codec: c.to_string(),
                    langue: None,
                    titre: None,
                    canaux: 2,
                })
                .collect(),
            sous_titres: vec![],
            sous_titres_image: None,
        }
    }

    fn navigateur() -> Support {
        Support {
            conteneurs: vec!["mp4".into(), "webm".into()],
            video: vec!["h264".into(), "vp9".into(), "av1".into()],
            audio: vec!["aac".into(), "mp3".into(), "opus".into()],
        }
    }

    #[test]
    fn decision_directe_ou_hls() {
        let s = navigateur();
        let mp4 = analyse("mov,mp4,m4a,3gp,3g2,mj2", "h264", &["aac", "ac3"], 1080);
        assert!(lisible_tel_quel(&mp4, &s, 0, "original"));
        assert!(!lisible_tel_quel(&mp4, &s, 1, "original"));
        assert!(!lisible_tel_quel(&mp4, &s, 0, "720p"));
        assert!(!lisible_tel_quel(&mp4, &Support::default(), 0, "original"));
        assert!(!lisible_tel_quel(
            &analyse("matroska,webm", "hevc", &["aac"], 2160),
            &s,
            0,
            "original"
        ));
        assert!(!lisible_tel_quel(
            &analyse("matroska,webm", "h264", &["aac"], 1080),
            &s,
            0,
            "original"
        ));
        assert!(lisible_tel_quel(
            &analyse("matroska,webm", "vp9", &["opus"], 1080),
            &s,
            0,
            "original"
        ));
        assert!(!lisible_tel_quel(
            &analyse("mov,mp4", "h264", &["eac3"], 1080),
            &s,
            0,
            "original"
        ));
    }

    #[test]
    fn paliers_bornes_par_la_source() {
        let a = analyse("mp4", "h264", &["aac"], 720);
        assert_eq!(paliers(&a), ["original", "480p"]);
        assert_eq!(hauteur_palier(&a, "original"), Ok(None));
        assert_eq!(hauteur_palier(&a, "480p"), Ok(Some(480)));
        assert!(hauteur_palier(&a, "720p").is_err());
        assert!(hauteur_palier(&a, "1080p").is_err());
        assert!(hauteur_palier(&a, "4k").is_err());
        assert_eq!(
            paliers(&analyse("mp4", "h264", &[], 2160)),
            ["original", "1080p", "720p", "480p"]
        );
    }

    #[test]
    fn plages() {
        let h = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::RANGE, v.parse().unwrap());
            h
        };
        assert_eq!(plage(&HeaderMap::new(), 100), Ok(None));
        assert_eq!(plage(&h("bytes=0-9"), 100), Ok(Some((0, 9))));
        assert_eq!(plage(&h("bytes=90-"), 100), Ok(Some((90, 99))));
        assert_eq!(plage(&h("bytes=-10"), 100), Ok(Some((90, 99))));
        assert_eq!(plage(&h("bytes=50-500"), 100), Ok(Some((50, 99))));
        for faux in [
            "bytes=100-",
            "bytes=5-1",
            "bytes=-0",
            "octets=0-1",
            "bytes=0-1,3-4",
            "bytes=-",
        ] {
            assert_eq!(plage(&h(faux), 100), Err(()), "{faux}");
        }
    }

    #[test]
    fn playlist_servie_quand_elle_depasse_le_segment_de_depart() {
        let p = |n: usize| "#EXTM3U\n".to_string() + &"#EXTINF:10.000000,\nseg.ts\n".repeat(n);
        assert!(!playlist_suffisante("#EXTM3U\n", 0.0));
        assert!(playlist_suffisante(&p(1), 0.0));
        assert!(
            !playlist_suffisante(&p(1), 7.0),
            "le lecteur s'arrêterait à 10 s"
        );
        assert!(playlist_suffisante(&p(2), 7.0));
        assert!(!playlist_suffisante(&p(2), 12.0));
        assert!(playlist_suffisante(&p(3), 12.0));
        assert!(playlist_suffisante(&(p(1) + "#EXT-X-ENDLIST\n"), 7.0));
    }

    #[test]
    fn playlist_sans_chemin() {
        let p = playlist_propre(
            "#EXTM3U\n# commentaire /secret\n#EXTINF:4.0,\n/tmp/entracte/abc/seg00000.ts\n#EXTINF:4.0,\nseg00001.ts\n../../etc/passwd\n",
        );
        assert_eq!(
            p,
            "#EXTM3U\n#EXTINF:4.0,\nseg00000.ts\n#EXTINF:4.0,\nseg00001.ts\n"
        );
    }

    #[test]
    fn recopie_selon_le_codec_et_la_profondeur() {
        let video = |codec: &str, bits| Video {
            index: 0,
            codec: codec.into(),
            largeur: 1920,
            hauteur: 1080,
            bits,
        };
        let appareil = |v: &[&str]| Support {
            conteneurs: vec![],
            video: v.iter().map(|c| c.to_string()).collect(),
            audio: vec![],
        };
        assert!(recopiable(&video("h264", None), &appareil(&["h264"])));
        assert!(recopiable(&video("h264", Some(8)), &appareil(&["h264"])));
        assert!(!recopiable(&video("h264", Some(10)), &appareil(&["h264"])));
        assert!(!recopiable(&video("h264", Some(8)), &appareil(&["hevc"])));
        assert!(recopiable(&video("hevc", Some(8)), &appareil(&["hevc"])));
        assert!(!recopiable(&video("hevc", Some(10)), &appareil(&["hevc"])));
        assert!(recopiable(
            &video("hevc", Some(10)),
            &appareil(&["hevc", "hevc10"])
        ));
        assert!(!recopiable(&video("hevc", Some(8)), &appareil(&["hevc10"])));
        assert!(!recopiable(
            &video("hevc", None),
            &appareil(&["hevc", "hevc10"])
        ));
        assert!(!recopiable(
            &video("hevc", Some(12)),
            &appareil(&["hevc", "hevc10"])
        ));
        assert!(!recopiable(&video("av1", Some(8)), &appareil(&["av1"])));
    }

    #[test]
    fn playlist_fmp4_sans_chemin_du_serveur() {
        let propre = playlist_propre(
            "#EXTM3U\n#EXT-X-MAP:URI=\"/tmp/entracte/t3/init.mp4\"\n#EXTINF:4.0,\n/tmp/entracte/t3/seg00000.m4s\n#EXTINF:4.0,\n../secret.m4s\n",
        );
        assert_eq!(
            propre,
            "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\nseg00000.m4s\n#EXTINF:4.0,\n"
        );
    }
}
