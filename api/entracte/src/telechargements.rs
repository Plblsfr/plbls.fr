use std::io::SeekFrom;

use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use sqlx::{Row, postgres::PgRow};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{
    bibliotheque::{self, uuid},
    droits::Droit,
    etat::AppState,
    flux::maintenant_unix,
    garde::Personne,
    http::{self, erreur, introuvable, ok},
    identite::justificatif,
    lecture::{self, entetes_de_flux},
};

pub const DUREE_LIEN: u64 = 48 * 3600;

fn mac(secret: &str, sub: &str, titre: Uuid, exp: u64) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("clé HMAC");
    m.update(format!("telechargement|{sub}|{titre}|{exp}").as_bytes());
    m
}

pub fn signer(secret: &str, sub: &str, titre: Uuid, exp: u64) -> String {
    let code = mac(secret, sub, titre, exp).finalize().into_bytes();
    format!(
        "{}.{}.{exp}.{}",
        titre.simple(),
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

fn extension(chemin: &str) -> Option<String> {
    let nom = chemin.rsplit(['/', '\\']).next()?;
    let (base, ext) = nom.rsplit_once('.')?;
    (!base.is_empty()
        && !ext.is_empty()
        && ext.len() <= 8
        && ext.chars().all(|c| c.is_ascii_alphanumeric()))
    .then(|| ext.to_ascii_lowercase())
}

pub fn libelle(l: &PgRow) -> String {
    let titre: String = l.get("titre");
    match (
        l.get::<Option<String>, _>("serie_titre"),
        l.get::<Option<i32>, _>("saison"),
        l.get::<Option<i32>, _>("episode"),
    ) {
        (Some(serie), Some(s), Some(e)) => format!("{serie} - S{s:02}E{e:02} - {titre}"),
        _ => match l.get::<Option<i32>, _>("annee") {
            Some(a) => format!("{titre} ({a})"),
            None => titre,
        },
    }
}

pub fn nom_de_fichier(libelle: &str, chemin: &str) -> String {
    let propre: String = libelle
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
    match extension(chemin) {
        Some(ext) => format!("{base}.{ext}"),
        None => base.to_string(),
    }
}

fn en_piece_jointe(nom: &str) -> Option<HeaderValue> {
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

pub async fn demander(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    let l = bibliotheque::ligne(&state, p.sub(), id).await?;
    let (_, chemin, _) = bibliotheque::fichier_de(&state, id)
        .await?
        .ok_or_else(introuvable)?;
    let taille = tokio::fs::metadata(&chemin)
        .await
        .map_err(|_| introuvable())?
        .len();
    let nom = nom_de_fichier(&libelle(&l), &chemin);
    let exp = maintenant_unix() + DUREE_LIEN;
    let jeton = signer(&state.config().secret_flux, p.sub(), id, exp);
    if let Err(e) =
        sqlx::query("INSERT INTO telechargements (sub, titre_id, taille) VALUES ($1, $2, $3)")
            .bind(p.sub())
            .bind(id)
            .bind(i64::try_from(taille).unwrap_or(i64::MAX))
            .execute(state.pool())
            .await
    {
        tracing::warn!("téléchargement non historisé : {e}");
    }
    crate::activite::telechargement_demande(&state, &p.identite);
    tracing::info!("téléchargement de {nom} demandé par {}", p.sub());
    Ok(ok(&serde_json::json!({
        "url": format!("/download/{jeton}"),
        "name": nom,
        "size": taille,
        "expires_in": DUREE_LIEN,
    })))
}

fn lien_refuse() -> Response {
    erreur(
        StatusCode::UNAUTHORIZED,
        "download_expired",
        "lien de téléchargement expiré ou invalide",
    )
}

async fn acces(
    state: &AppState,
    jeton: &str,
    entetes: &HeaderMap,
) -> Result<(Uuid, String), Response> {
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
        sub: sub.clone(),
        nom: String::new(),
        email: String::new(),
    };
    match state.droits_de(&identite).await {
        Ok(d) if d.a(Droit::Telechargement) => Ok((id, sub)),
        Ok(_) => Err(crate::garde::interdit(Droit::Telechargement)),
        Err(_) => Err(erreur(
            StatusCode::SERVICE_UNAVAILABLE,
            "aegis_unavailable",
            "service de droits injoignable",
        )),
    }
}

pub async fn fichier(
    State(state): State<AppState>,
    Path(jeton): Path<String>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    let (id, sub) = acces(&state, &jeton, &entetes).await?;
    let l = bibliotheque::ligne(&state, &sub, id).await?;
    let (_, chemin, _) = bibliotheque::fichier_de(&state, id)
        .await?
        .ok_or_else(introuvable)?;
    let mut f = tokio::fs::File::open(&chemin).await.map_err(|e| {
        tracing::warn!("téléchargement : {e}");
        introuvable()
    })?;
    let taille = f.metadata().await.map_err(|_| introuvable())?.len();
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
    entetes_de_flux(&mut r, "application/octet-stream");
    let h = r.headers_mut();
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(longueur));
    if let Some(v) = en_piece_jointe(&nom_de_fichier(&libelle(&l), &chemin)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    *r.body_mut() = Body::from_stream(ReaderStream::new(f.take(longueur)));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_du_titre_avec_l_extension_d_origine_sans_caractere_dangereux() {
        assert_eq!(
            nom_de_fichier("Série · S01E02 · Pilote", "/srv/media/a.mkv"),
            "Série _ S01E02 _ Pilote.mkv"
        );
        assert_eq!(
            nom_de_fichier("../../etc/passwd", "/srv/x.MP4"),
            "_.._etc_passwd.mp4"
        );
        assert_eq!(nom_de_fichier("a\"b\r\nc", "/f.avi"), "a_b__c.avi");
        assert_eq!(nom_de_fichier(" . ", "/srv/film.webm"), "film.webm");
        assert_eq!(nom_de_fichier("Film", "/srv/sans_extension"), "Film");
        assert_eq!(nom_de_fichier("Film", "/srv/.cache"), "Film");
        assert_eq!(nom_de_fichier("Film", "/srv/a.m k v"), "Film");
        assert_eq!(
            en_piece_jointe(&nom_de_fichier("Élise", "/a.mkv")).unwrap(),
            "attachment; filename=\"_lise.mkv\"; filename*=UTF-8''%C3%89lise.mkv"
        );
    }

    #[test]
    fn lien_signe_lie_a_la_personne_et_au_titre() {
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
