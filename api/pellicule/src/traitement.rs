use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::{chiffrement, etat::AppState, objets};

const DELAI_IMAGE: Duration = Duration::from_secs(120);
const DELAI_VIDEO: Duration = Duration::from_secs(4 * 3600);
const MINIATURE: u32 = 256;

#[derive(Debug, Default, PartialEq)]
pub struct Infos {
    pub mime: Option<String>,
    pub largeur: Option<i32>,
    pub hauteur: Option<i32>,
    pub orientation: i64,
    pub pris_le: Option<(DateTime<Utc>, bool)>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub appareil: Option<String>,
    pub duree_ms: Option<i64>,
}

fn date_exif(texte: &str, decalage: Option<&str>) -> Option<(DateTime<Utc>, bool)> {
    let debut = texte.get(..19)?;
    let naive = NaiveDateTime::parse_from_str(debut, "%Y:%m:%d %H:%M:%S").ok()?;
    if naive.and_utc().timestamp() <= 0 {
        return None;
    }
    let decalage = decalage.or_else(|| texte.get(19..).filter(|r| r.len() == 6));
    match decalage.and_then(|d| d.parse::<FixedOffset>().ok()) {
        Some(o) => Some((o.from_local_datetime(&naive).single()?.to_utc(), true)),
        None => Some((naive.and_utc(), false)),
    }
}

pub fn lire_infos(v: &Value, video: bool) -> Infos {
    let texte = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let nombre = |k: &str| v.get(k).and_then(Value::as_f64);
    let orientation = nombre("Orientation").map_or(1, |o| o as i64);
    let rotation = nombre("Rotation").map_or(0, |r| r as i64);
    let tourne = if video {
        rotation % 180 == 90
    } else {
        (5..=8).contains(&orientation)
    };
    let (mut l, mut h) = (
        nombre("ImageWidth").map(|x| x as i32),
        nombre("ImageHeight").map(|x| x as i32),
    );
    if tourne {
        std::mem::swap(&mut l, &mut h);
    }
    let pris_le = if video {
        ["CreateDate", "MediaCreateDate", "TrackCreateDate"]
            .iter()
            .find_map(|k| texte(k).and_then(|t| date_exif(t, Some("+00:00"))))
    } else {
        texte("DateTimeOriginal")
            .and_then(|t| date_exif(t, texte("OffsetTimeOriginal")))
            .or_else(|| {
                texte("CreateDate").and_then(|t| date_exif(t, texte("OffsetTimeDigitized")))
            })
    };
    let coordonnee = |k: &str, max: f64| nombre(k).filter(|x| x.abs() <= max && *x != 0.0);
    let (lat, lon) = (
        coordonnee("GPSLatitude", 90.0),
        coordonnee("GPSLongitude", 180.0),
    );
    let (lat, lon) = if lat.is_some() && lon.is_some() {
        (lat, lon)
    } else {
        (None, None)
    };
    let make = texte("Make").unwrap_or_default();
    let model = texte("Model").unwrap_or_default();
    let appareil = if model.starts_with(make) {
        model.to_string()
    } else {
        format!("{make} {model}").trim().to_string()
    };
    Infos {
        mime: texte("MIMEType")
            .filter(|m| crate::envois::type_accepte(m).is_some())
            .map(str::to_string),
        largeur: l.filter(|x| *x > 0),
        hauteur: h.filter(|x| *x > 0),
        orientation,
        pris_le,
        latitude: lat,
        longitude: lon,
        appareil: Some(appareil).filter(|a| !a.is_empty()),
        duree_ms: nombre("Duration")
            .filter(|_| video)
            .map(|d| (d * 1000.0) as i64),
    }
}

async fn lancer(programme: &str, args: &[&str], delai: Duration) -> Result<Vec<u8>, String> {
    let enfant = tokio::process::Command::new(programme)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{programme} : {e}"))?;
    let sortie = tokio::time::timeout(delai, enfant.wait_with_output())
        .await
        .map_err(|_| format!("{programme} : délai dépassé"))?
        .map_err(|e| format!("{programme} : {e}"))?;
    if !sortie.status.success() {
        let err = String::from_utf8_lossy(&sortie.stderr);
        return Err(format!(
            "{programme} : {}",
            err.lines().last().unwrap_or("échec")
        ));
    }
    Ok(sortie.stdout)
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap_or_default()
}

async fn exif(fichier: &Path) -> Value {
    match lancer(
        "exiftool",
        &["-json", "-n", "-fast", s(fichier)],
        DELAI_IMAGE,
    )
    .await
    {
        Ok(o) => serde_json::from_slice::<Value>(&o)
            .ok()
            .and_then(|v| v.get(0).cloned())
            .unwrap_or(Value::Null),
        Err(e) => {
            tracing::warn!("{e}");
            Value::Null
        }
    }
}

fn echelle(cote: u32, plus_court: bool) -> String {
    let f = if plus_court { "min" } else { "max" };
    format!(
        "scale='max(1,trunc(min(1,{cote}/{f}(iw,ih))*iw))':'max(1,trunc(min(1,{cote}/{f}(iw,ih))*ih))'"
    )
}

async fn webp(
    source: &Path,
    sortie: &Path,
    cote: u32,
    plus_court: bool,
    debut: Option<f64>,
) -> Result<(), String> {
    let debut = debut.map(|d| format!("{d:.3}"));
    let filtre = echelle(cote, plus_court);
    let mut args = vec!["-v", "error", "-y"];
    if let Some(d) = &debut {
        args.extend(["-ss", d]);
    }
    args.extend([
        "-i",
        s(source),
        "-vf",
        &filtre,
        "-frames:v",
        "1",
        "-c:v",
        "libwebp",
        "-quality",
        "80",
        s(sortie),
    ]);
    lancer("ffmpeg", &args, DELAI_IMAGE).await.map(|_| ())
}

fn heif(mime: &str) -> bool {
    matches!(
        mime,
        "image/heic" | "image/heif" | "image/heic-sequence" | "image/heif-sequence" | "image/avif"
    )
}

fn brut(mime: &str) -> bool {
    mime.starts_with("image/x-") && !matches!(mime, "image/x-ms-bmp" | "image/x-icon")
}

async fn source_image(
    fichier: &Path,
    dossier: &Path,
    mime: &str,
    orientation: i64,
) -> Result<PathBuf, String> {
    let jpeg = dossier.join("source.jpg");
    if heif(mime) {
        lancer(
            "heif-convert",
            &["-q", "92", s(fichier), s(&jpeg)],
            DELAI_IMAGE,
        )
        .await?;
        if jpeg.exists() {
            return Ok(jpeg);
        }
        let premier = dossier.join("source-1.jpg");
        return if premier.exists() {
            Ok(premier)
        } else {
            Err("heif-convert : aucune image".into())
        };
    }
    if brut(mime) {
        for etiquette in ["-JpgFromRaw", "-PreviewImage"] {
            if let Ok(o) = lancer("exiftool", &["-b", etiquette, s(fichier)], DELAI_IMAGE).await
                && o.starts_with(&[0xff, 0xd8])
            {
                tokio::fs::write(&jpeg, o)
                    .await
                    .map_err(|e| e.to_string())?;
                let o = format!("-Orientation={orientation}");
                lancer(
                    "exiftool",
                    &["-q", "-overwrite_original", "-n", &o, s(&jpeg)],
                    DELAI_IMAGE,
                )
                .await?;
                return Ok(jpeg);
            }
        }
    }
    Ok(fichier.to_path_buf())
}

struct Video {
    directe: bool,
}

async fn sonder(fichier: &Path, mime: &str) -> Video {
    let sortie = lancer(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,codec_name",
            "-of",
            "json",
            s(fichier),
        ],
        DELAI_IMAGE,
    )
    .await
    .ok()
    .and_then(|o| serde_json::from_slice::<Value>(&o).ok())
    .unwrap_or(Value::Null);
    let flux: Vec<(&str, &str)> = sortie["streams"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|f| {
                    (
                        f["codec_type"].as_str().unwrap_or_default(),
                        f["codec_name"].as_str().unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let image = flux.iter().find(|(t, _)| *t == "video").map(|(_, c)| *c);
    let son = flux.iter().find(|(t, _)| *t == "audio").map(|(_, c)| *c);
    Video {
        directe: mime == "video/mp4" && image == Some("h264") && matches!(son, None | Some("aac")),
    }
}

async fn transcoder(fichier: &Path, sortie: &Path, hauteur: u32) -> Result<(), String> {
    let filtre = format!(
        "scale='trunc(min(1,{hauteur}/min(iw,ih))*iw/2)*2':'trunc(min(1,{hauteur}/min(iw,ih))*ih/2)*2'"
    );
    lancer(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-y",
            "-i",
            s(fichier),
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-vf",
            &filtre,
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
            s(sortie),
        ],
        DELAI_VIDEO,
    )
    .await
    .map(|_| ())
}

pub async fn deriver_rendu(
    source: &Path,
    dossier: &Path,
    pixels: u32,
) -> Result<(PathBuf, PathBuf), String> {
    let (apercu, miniature) = (dossier.join("p.webp"), dossier.join("t.webp"));
    webp(source, &apercu, pixels, false, None).await?;
    webp(source, &miniature, MINIATURE, true, None).await?;
    Ok((apercu, miniature))
}

#[derive(Default)]
pub struct Derives {
    pub miniature: Option<PathBuf>,
    pub apercu: Option<PathBuf>,
    pub video: Option<PathBuf>,
    pub directe: bool,
}

pub async fn deriver(
    fichier: &Path,
    dossier: &Path,
    mime: &str,
    infos: &Infos,
    (pixels, hauteur): (u32, u32),
) -> Derives {
    let mut d = Derives::default();
    let miniature = dossier.join("t.webp");
    let apercu = dossier.join("p.webp");
    let (source, debut) = if mime.starts_with("video/") {
        let v = sonder(fichier, mime).await;
        d.directe = v.directe;
        if !v.directe {
            let sortie = dossier.join("v.mp4");
            match transcoder(fichier, &sortie, hauteur).await {
                Ok(()) => d.video = Some(sortie),
                Err(e) => tracing::warn!("transcodage impossible : {e}"),
            }
        }
        let duree = infos.duree_ms.unwrap_or(0) as f64 / 1000.0;
        (fichier.to_path_buf(), Some((duree / 2.0).min(1.0)))
    } else {
        match source_image(fichier, dossier, mime, infos.orientation).await {
            Ok(s) => (s, None),
            Err(e) => {
                tracing::warn!("image illisible : {e}");
                return d;
            }
        }
    };
    match webp(&source, &miniature, MINIATURE, true, debut).await {
        Ok(()) => d.miniature = Some(miniature),
        Err(e) => tracing::warn!("miniature impossible : {e}"),
    }
    match webp(&source, &apercu, pixels, false, debut).await {
        Ok(()) => d.apercu = Some(apercu),
        Err(e) => tracing::warn!("aperçu impossible : {e}"),
    }
    d
}

pub async fn traiter_suivant(state: &AppState) -> Result<bool, sqlx::Error> {
    let ligne: Option<(Uuid, String, bool)> = sqlx::query_as(
        "UPDATE medias SET prochain_essai = now() + interval '2 hours'
         WHERE id = (SELECT id FROM medias
                     WHERE etat = 'traitement' AND prochain_essai <= now()
                     ORDER BY cree_le LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING id, mime, date_fiable",
    )
    .fetch_optional(state.pool())
    .await?;
    let Some((id, mime, date_fiable)) = ligne else {
        return Ok(false);
    };
    let fichier = state.config().envois.join(id.to_string());
    if !fichier.exists() {
        tracing::warn!("média {id} : fichier reçu introuvable, média retiré");
        sqlx::query("DELETE FROM medias WHERE id = $1")
            .bind(id)
            .execute(state.pool())
            .await?;
        return Ok(true);
    }
    let dossier = state.config().envois.join(format!("{id}.d"));
    let resultat = traiter(state, id, &fichier, &dossier, &mime, date_fiable).await;
    let _ = tokio::fs::remove_dir_all(&dossier).await;
    match resultat {
        Ok(()) => {
            let _ = tokio::fs::remove_file(&fichier).await;
            state.noter_traite();
        }
        Err(e) => {
            tracing::warn!("média {id} : traitement reporté ({e})");
            sqlx::query(
                "UPDATE medias SET essais = essais + 1,
                     prochain_essai = now() + make_interval(mins => LEAST(360, power(2, essais)::int))
                 WHERE id = $1",
            )
            .bind(id)
            .execute(state.pool())
            .await?;
        }
    }
    Ok(true)
}

async fn traiter(
    state: &AppState,
    id: Uuid,
    fichier: &Path,
    dossier: &Path,
    mime_declare: &str,
    date_fiable: bool,
) -> Result<(), String> {
    tokio::fs::create_dir_all(dossier)
        .await
        .map_err(|e| e.to_string())?;
    let mut infos = lire_infos(&exif(fichier).await, mime_declare.starts_with("video/"));
    let mime = infos
        .mime
        .clone()
        .filter(|m| m.split('/').next() == mime_declare.split('/').next())
        .unwrap_or_else(|| mime_declare.to_string());
    let derives = deriver(
        fichier,
        dossier,
        &mime,
        &infos,
        (state.config().apercu_pixels, state.config().video_hauteur),
    )
    .await;
    if heif(&mime) {
        let jpeg = dossier.join("source.jpg");
        let autre = lire_infos(&exif(&jpeg).await, false);
        infos.largeur = autre.largeur.or(infos.largeur);
        infos.hauteur = autre.hauteur.or(infos.hauteur);
    }
    let sel = chiffrement::sel();
    let mut tailles: [Option<i64>; 3] = [None; 3];
    objets::deposer(state, &sel, &objets::nom(id, "o"), fichier)
        .await
        .map_err(|e| e.to_string())?;
    for (i, (variante, chemin)) in [
        ("t", &derives.miniature),
        ("p", &derives.apercu),
        ("v", &derives.video),
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(c) = chemin {
            let t = objets::deposer(state, &sel, &objets::nom(id, variante), c)
                .await
                .map_err(|e| e.to_string())?;
            tailles[i] = Some(t as i64);
        }
    }
    let date = infos
        .pris_le
        .filter(|(_, exacte)| *exacte || !date_fiable)
        .map(|(d, _)| d);
    let lieu = infos
        .latitude
        .zip(infos.longitude)
        .map(|(la, lo)| crate::lieux::trouver(la, lo));
    sqlx::query(
        "UPDATE medias SET etat = 'pret', sel = $2, mime = $3, largeur = $4, hauteur = $5, duree_ms = $6,
             pris_le = COALESCE($7, pris_le), latitude = $8, longitude = $9, appareil_photo = $10,
             taille_miniature = $11, taille_apercu = $12, taille_video = $13, video_directe = $14,
             lieu = $15, lieu_cle = $16, revision = nextval('revision')
         WHERE id = $1",
    )
    .bind(id)
    .bind(&sel)
    .bind(&mime)
    .bind(infos.largeur)
    .bind(infos.hauteur)
    .bind(infos.duree_ms)
    .bind(date)
    .bind(infos.latitude)
    .bind(infos.longitude)
    .bind(&infos.appareil)
    .bind(tailles[0])
    .bind(tailles[1])
    .bind(tailles[2])
    .bind(derives.directe)
    .bind(lieu.as_ref().map(|l| &l.nom))
    .bind(lieu.as_ref().map(|l| &l.cle))
    .execute(state.pool())
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn avancement(
    axum::extract::State(state): axum::extract::State<AppState>,
    p: crate::garde::Personne,
) -> axum::response::Response {
    let comptes: Result<(i64, i64), _> = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE proprietaire = $1 AND supprime_le IS NULL), count(*)
         FROM medias WHERE etat = 'traitement'",
    )
    .bind(p.sub())
    .fetch_one(state.pool())
    .await;
    match comptes {
        Ok((miens, tous)) => crate::http::ok(&serde_json::json!({
            "remaining": miens,
            "queue": tous,
            "eta_seconds": state.debit().filter(|_| tous > 0).map(|d| (tous as f64 / d).ceil() as i64),
        })),
        Err(e) => crate::http::bd(e),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn infos_d_une_photo() {
        let i = lire_infos(
            &json!({
                "MIMEType": "image/jpeg", "ImageWidth": 4000, "ImageHeight": 3000, "Orientation": 6,
                "DateTimeOriginal": "2024:05:01 12:34:56", "OffsetTimeOriginal": "+02:00",
                "GPSLatitude": 48.85, "GPSLongitude": -2.35, "Make": "Google", "Model": "Pixel 8"
            }),
            false,
        );
        assert_eq!(i.mime.as_deref(), Some("image/jpeg"));
        assert_eq!((i.largeur, i.hauteur), (Some(3000), Some(4000)));
        assert_eq!(
            i.pris_le,
            Some(("2024-05-01T10:34:56Z".parse().unwrap(), true))
        );
        assert_eq!((i.latitude, i.longitude), (Some(48.85), Some(-2.35)));
        assert_eq!(i.appareil.as_deref(), Some("Google Pixel 8"));
        assert_eq!(i.duree_ms, None);
    }

    #[test]
    fn infos_incompletes_ou_fausses() {
        let i = lire_infos(
            &json!({
                "MIMEType": "text/html", "DateTimeOriginal": "0000:00:00 00:00:00",
                "CreateDate": "2023:01:02 03:04:05", "GPSLatitude": 0, "GPSLongitude": 0,
                "Make": "Apple", "Model": "Apple iPhone"
            }),
            false,
        );
        assert_eq!(i.mime, None);
        assert_eq!(
            i.pris_le,
            Some(("2023-01-02T03:04:05Z".parse().unwrap(), false))
        );
        assert_eq!((i.latitude, i.longitude), (None, None));
        assert_eq!(i.appareil.as_deref(), Some("Apple iPhone"));
        assert_eq!(
            lire_infos(&Value::Null, false),
            Infos {
                orientation: 1,
                ..Infos::default()
            }
        );
    }

    #[test]
    fn infos_d_une_video() {
        let i = lire_infos(
            &json!({
                "MIMEType": "video/mp4", "ImageWidth": 1920, "ImageHeight": 1080, "Rotation": 90,
                "CreateDate": "2024:07:14 20:00:00", "Duration": 12.5
            }),
            true,
        );
        assert_eq!((i.largeur, i.hauteur), (Some(1080), Some(1920)));
        assert_eq!(
            i.pris_le,
            Some(("2024-07-14T20:00:00Z".parse().unwrap(), true))
        );
        assert_eq!(i.duree_ms, Some(12500));
    }

    async fn outils() -> bool {
        for o in ["ffmpeg", "ffprobe", "exiftool"] {
            if lancer(o, &["-ver"], DELAI_IMAGE).await.is_err()
                && lancer(o, &["-version"], DELAI_IMAGE).await.is_err()
            {
                eprintln!("ignoré : {o} absent");
                return false;
            }
        }
        true
    }

    #[tokio::test]
    async fn derives_reels_d_une_photo_tournee_et_d_une_video_hevc() {
        if !outils().await {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let photo = d.path().join("a.jpg");
        lancer(
            "ffmpeg",
            &[
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=640x480",
                "-frames:v",
                "1",
                s(&photo),
            ],
            DELAI_IMAGE,
        )
        .await
        .unwrap();
        lancer(
            "exiftool",
            &[
                "-q",
                "-overwrite_original",
                "-n",
                "-Orientation=6",
                "-DateTimeOriginal=2024:05:01 12:34:56",
                "-GPSLatitude=48.85",
                "-GPSLatitudeRef=N",
                "-GPSLongitude=2.35",
                "-GPSLongitudeRef=W",
                s(&photo),
            ],
            DELAI_IMAGE,
        )
        .await
        .unwrap();
        let infos = lire_infos(&exif(&photo).await, false);
        assert_eq!((infos.largeur, infos.hauteur), (Some(480), Some(640)));
        assert_eq!(infos.longitude, Some(-2.35));
        let sortie = d.path().join("photo");
        std::fs::create_dir(&sortie).unwrap();
        let r = deriver(&photo, &sortie, "image/jpeg", &infos, (2048, 1080)).await;
        let t = lire_infos(&exif(r.miniature.as_ref().unwrap()).await, false);
        assert_eq!((t.largeur, t.hauteur), (Some(256), Some(341)));
        assert!(r.apercu.is_some() && r.video.is_none());

        let video = d.path().join("v.mp4");
        lancer(
            "ffmpeg",
            &[
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=640x360:duration=2",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=2",
                "-c:v",
                "libx265",
                "-c:a",
                "aac",
                "-shortest",
                s(&video),
            ],
            DELAI_IMAGE,
        )
        .await
        .unwrap();
        let infos = lire_infos(&exif(&video).await, true);
        assert!(infos.duree_ms.unwrap() > 1500);
        let sortie = d.path().join("video");
        std::fs::create_dir(&sortie).unwrap();
        let r = deriver(&video, &sortie, "video/mp4", &infos, (2048, 1080)).await;
        assert!(!r.directe);
        assert!(r.miniature.is_some() && r.apercu.is_some());
        let v = sonder(r.video.as_ref().unwrap(), "video/mp4").await;
        assert!(v.directe);
    }
}
