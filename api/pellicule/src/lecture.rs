use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{erreur, interne, introuvable},
    medias::{id_chemin, visible},
    objets,
};

#[derive(Clone, Copy)]
pub enum Variante {
    Original,
    Miniature,
    Apercu,
    Video,
    Rendu,
    RenduMiniature,
}

#[derive(Debug, PartialEq, Eq)]
pub struct HorsFichier;

pub fn plage(entetes: &HeaderMap, taille: u64) -> Result<Option<(u64, u64)>, HorsFichier> {
    let Some(v) = entetes.get(header::RANGE).and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let Some(spec) = v.trim().strip_prefix("bytes=") else {
        return Ok(None);
    };
    if spec.contains(',') {
        return Ok(None);
    }
    let Some((a, b)) = spec.split_once('-') else {
        return Ok(None);
    };
    let (a, b) = (a.trim(), b.trim());
    let (debut, fin) = if a.is_empty() {
        let n: u64 = b.parse().map_err(|_| HorsFichier)?;
        if n == 0 {
            return Err(HorsFichier);
        }
        (taille.saturating_sub(n), taille.saturating_sub(1))
    } else {
        let debut: u64 = a.parse().map_err(|_| HorsFichier)?;
        let fin = if b.is_empty() {
            taille.saturating_sub(1)
        } else {
            b.parse::<u64>()
                .map_err(|_| HorsFichier)?
                .min(taille.saturating_sub(1))
        };
        (debut, fin)
    };
    if taille == 0 || debut >= taille || fin < debut {
        return Err(HorsFichier);
    }
    Ok(Some((debut, fin)))
}

fn nom_fichier(nom: &str) -> String {
    nom.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct Ligne {
    sel: Option<Vec<u8>>,
    mime: String,
    nom: String,
    taille: i64,
    taille_miniature: Option<i64>,
    taille_apercu: Option<i64>,
    taille_video: Option<i64>,
    video_directe: bool,
    rendu: Option<Uuid>,
    taille_rendu: Option<i64>,
    taille_rendu_miniature: Option<i64>,
}

struct Source {
    sel: Option<Vec<u8>>,
    taille: Option<i64>,
    mime: String,
    nom: String,
    objet: String,
}

async fn source(state: &AppState, id: Uuid, v: Variante) -> Result<Source, Response> {
    let l = sqlx::query_as::<_, Ligne>(
        "SELECT sel, mime, nom, taille, taille_miniature, taille_apercu, taille_video, video_directe,
                rendu, taille_rendu, taille_rendu_miniature
         FROM medias WHERE id = $1",
    )
    .bind(id)
    .fetch_one(state.pool())
    .await
    .map_err(crate::http::bd)?;
    let Ligne {
        sel,
        mime,
        nom,
        taille,
        taille_miniature: miniature,
        taille_apercu: apercu,
        taille_video: video,
        video_directe: directe,
        rendu,
        taille_rendu,
        taille_rendu_miniature,
    } = l;
    let webp = || "image/webp".to_string();
    if let Variante::Rendu | Variante::RenduMiniature = v {
        let version = rendu.ok_or_else(introuvable)?;
        let (objet, taille) = match v {
            Variante::Rendu => (objets::rendu(id, version), taille_rendu),
            _ => (objets::rendu_miniature(id, version), taille_rendu_miniature),
        };
        return Ok(Source {
            sel,
            taille,
            mime: webp(),
            nom,
            objet,
        });
    }
    let (variante, taille, mime) = match v {
        Variante::Original => ("o", sel.as_ref().map(|_| taille), mime),
        Variante::Miniature => ("t", miniature, webp()),
        Variante::Apercu => ("p", apercu, webp()),
        Variante::Video if video.is_some() => ("v", video, "video/mp4".into()),
        Variante::Video if directe => ("o", Some(taille), mime),
        _ => ("v", None, mime),
    };
    Ok(Source {
        sel,
        taille,
        mime,
        nom,
        objet: objets::nom(id, variante),
    })
}

async fn servir(
    state: AppState,
    p: Personne,
    id: String,
    entetes: HeaderMap,
    v: Variante,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let m = match visible(&state, &p, id).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    envoyer(state, m.id, m.state == "processing", entetes, v).await
}

async fn envoyer(
    state: AppState,
    id: Uuid,
    en_traitement: bool,
    entetes: HeaderMap,
    v: Variante,
) -> Response {
    let s = match source(&state, id, v).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let (Some(sel), Some(taille)) = (s.sel, s.taille) else {
        return if en_traitement {
            erreur(
                StatusCode::CONFLICT,
                "processing",
                "média en cours de traitement",
            )
        } else {
            introuvable()
        };
    };
    let taille = taille as u64;
    let (statut, debut, fin) = match plage(&entetes, taille) {
        Ok(Some((a, b))) => (StatusCode::PARTIAL_CONTENT, a, b),
        Ok(None) => (StatusCode::OK, 0, taille.saturating_sub(1)),
        Err(HorsFichier) => {
            let mut r = erreur(StatusCode::RANGE_NOT_SATISFIABLE, "range", "plage invalide");
            if let Ok(v) = HeaderValue::from_str(&format!("bytes */{taille}")) {
                r.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            return r;
        }
    };
    let longueur = if taille == 0 { 0 } else { fin - debut + 1 };
    let nom = s.objet;
    let corps = if longueur <= 4 * crate::chiffrement::BLOC {
        if taille == 0 {
            Body::empty()
        } else {
            let objet = state.coffre().objet(&sel, &nom);
            match objets::plage_claire(&state, &objet, &nom, taille, debut, fin).await {
                Ok(o) => Body::from(o),
                Err(crate::stockage::Erreur::Introuvable) => return introuvable(),
                Err(e) => {
                    tracing::warn!("lecture de {nom} : {e}");
                    return interne();
                }
            }
        }
    } else {
        objets::flux(state.clone(), sel, nom, taille, debut, fin)
    };
    let mut r = (statut, corps).into_response();
    let h = r.headers_mut();
    let mut poser = |k: header::HeaderName, v: String| {
        if let Ok(v) = HeaderValue::from_str(&v) {
            h.insert(k, v);
        }
    };
    poser(header::CONTENT_TYPE, s.mime);
    poser(header::CONTENT_LENGTH, longueur.to_string());
    poser(header::ACCEPT_RANGES, "bytes".into());
    poser(
        header::CACHE_CONTROL,
        "private, max-age=31536000, immutable".into(),
    );
    poser(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; sandbox".into(),
    );
    if statut == StatusCode::PARTIAL_CONTENT {
        poser(
            header::CONTENT_RANGE,
            format!("bytes {debut}-{fin}/{taille}"),
        );
    }
    if matches!(v, Variante::Original) {
        poser(
            header::CONTENT_DISPOSITION,
            format!("inline; filename*=UTF-8''{}", nom_fichier(&s.nom)),
        );
    }
    r
}

pub async fn original(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::Original).await
}

pub async fn miniature(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::Miniature).await
}

pub async fn apercu(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::Apercu).await
}

pub async fn rendu(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::Rendu).await
}

pub async fn rendu_miniature(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::RenduMiniature).await
}

pub async fn video(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Response {
    servir(state, p, id, h, Variante::Video).await
}

const DUREE_BILLET: i64 = 6 * 3600;

pub async fn billet(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let m = match visible(&state, &p, id).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let fin = chrono::Utc::now().timestamp() + DUREE_BILLET;
    let t = state.coffre().billet(m.id, fin);
    crate::http::ok(&serde_json::json!({
        "path": format!("/media/{}/stream?t={t}", m.id),
        "expires_at": fin,
    }))
}

#[derive(serde::Deserialize)]
pub struct Billet {
    #[serde(default)]
    t: String,
}

pub async fn flux_billet(
    State(state): State<AppState>,
    Path(id): Path<String>,
    axum::extract::Query(q): axum::extract::Query<Billet>,
    h: HeaderMap,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    if !state
        .coffre()
        .billet_valide(id, &q.t, chrono::Utc::now().timestamp())
    {
        return introuvable();
    }
    let present: Result<Option<String>, _> =
        sqlx::query_scalar("SELECT etat FROM medias WHERE id = $1 AND supprime_le IS NULL")
            .bind(id)
            .fetch_optional(state.pool())
            .await;
    match present {
        Ok(Some(etat)) => envoyer(state, id, etat == "traitement", h, Variante::Video).await,
        Ok(None) => introuvable(),
        Err(e) => crate::http::bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &str, taille: u64) -> Result<Option<(u64, u64)>, HorsFichier> {
        let mut h = HeaderMap::new();
        h.insert(header::RANGE, v.parse().unwrap());
        plage(&h, taille)
    }

    #[test]
    fn plages() {
        assert_eq!(plage(&HeaderMap::new(), 10), Ok(None));
        assert_eq!(p("bytes=0-", 10), Ok(Some((0, 9))));
        assert_eq!(p("bytes=2-4", 10), Ok(Some((2, 4))));
        assert_eq!(p("bytes=5-100", 10), Ok(Some((5, 9))));
        assert_eq!(p("bytes=-3", 10), Ok(Some((7, 9))));
        assert_eq!(p("bytes=-30", 10), Ok(Some((0, 9))));
        assert_eq!(p("bytes=0-1,4-5", 10), Ok(None));
        assert_eq!(p("items=0-1", 10), Ok(None));
        assert_eq!(p("bytes=10-", 10), Err(HorsFichier));
        assert_eq!(p("bytes=4-2", 10), Err(HorsFichier));
        assert_eq!(p("bytes=-0", 10), Err(HorsFichier));
        assert_eq!(p("bytes=x-2", 10), Err(HorsFichier));
        assert_eq!(p("bytes=0-", 0), Err(HorsFichier));
    }

    #[test]
    fn nom_encode() {
        assert_eq!(nom_fichier("IMG 1.jpg"), "IMG%201.jpg");
        assert_eq!(nom_fichier("été\".png"), "%C3%A9t%C3%A9%22.png");
    }
}
