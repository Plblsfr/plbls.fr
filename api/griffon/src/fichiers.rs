use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    acces::{self, ECRITURE, LECTURE},
    etat::AppState,
    garde::Personne,
    http::{bd, cree, erreur, interne, introuvable, invalide, sans_contenu},
};

pub const FICHIER_MAX: usize = 10 * 1024 * 1024;
pub const NOM_MAX: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Png,
    Jpeg,
    Gif,
    Webp,
    Pdf,
}

impl Genre {
    pub fn depuis_type(t: &str) -> Option<Self> {
        match t.split(';').next().unwrap_or_default().trim() {
            "image/png" => Some(Genre::Png),
            "image/jpeg" => Some(Genre::Jpeg),
            "image/gif" => Some(Genre::Gif),
            "image/webp" => Some(Genre::Webp),
            "application/pdf" => Some(Genre::Pdf),
            _ => None,
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Genre::Png => "image/png",
            Genre::Jpeg => "image/jpeg",
            Genre::Gif => "image/gif",
            Genre::Webp => "image/webp",
            Genre::Pdf => "application/pdf",
        }
    }

    pub fn reconnu(self, o: &[u8]) -> bool {
        match self {
            Genre::Png => o.starts_with(b"\x89PNG\r\n\x1a\n"),
            Genre::Jpeg => o.starts_with(&[0xff, 0xd8, 0xff]),
            Genre::Gif => o.starts_with(b"GIF87a") || o.starts_with(b"GIF89a"),
            Genre::Webp => o.len() >= 12 && &o[..4] == b"RIFF" && &o[8..12] == b"WEBP",
            Genre::Pdf => o.starts_with(b"%PDF-"),
        }
    }

    pub fn image(self) -> bool {
        self != Genre::Pdf
    }
}

#[derive(Deserialize)]
pub struct Envoi {
    #[serde(default)]
    name: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Fichier {
    id: Uuid,
    note_id: Uuid,
    name: String,
    #[serde(rename = "type")]
    genre: String,
    size: i64,
    created_at: DateTime<Utc>,
}

fn chemin(state: &AppState, id: Uuid) -> std::path::PathBuf {
    state.config().fichiers.join(id.to_string())
}

pub async fn effacer_du_disque(state: &AppState, id: Uuid) {
    if let Err(e) = tokio::fs::remove_file(chemin(state, id)).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("fichier {id} non effacé : {e}");
    }
}

pub fn nom_propre(brut: &str) -> String {
    let n: String = brut
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | '"'))
        .take(NOM_MAX)
        .collect();
    if n.is_empty() { "fichier".into() } else { n }
}

pub async fn envoyer(
    State(state): State<AppState>,
    p: Personne,
    Path(note): Path<String>,
    Query(q): Query<Envoi>,
    entetes: HeaderMap,
    octets: Bytes,
) -> Response {
    match envoyer_(&state, &p, &note, &q.name, &entetes, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn envoyer_(
    state: &AppState,
    p: &Personne,
    note: &str,
    nom: &str,
    entetes: &HeaderMap,
    octets: &[u8],
) -> Result<Response, Response> {
    let note = acces::id_chemin(note)?;
    let genre = entetes
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(Genre::depuis_type)
        .ok_or_else(|| {
            erreur(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_type",
                "types acceptés : PNG, JPEG, GIF, WebP, PDF",
            )
        })?;
    if octets.is_empty() {
        return Err(invalide("fichier vide"));
    }
    if !genre.reconnu(octets) {
        return Err(invalide("le contenu ne correspond pas au type annoncé"));
    }
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let n = acces::note(&mut tx, p, note)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if n.rang < ECRITURE {
        return Err(acces::interdit_ecriture());
    }
    if n.deleted_at.is_some() {
        return Err(erreur(
            StatusCode::CONFLICT,
            "deleted",
            "note dans la corbeille",
        ));
    }
    let id = Uuid::new_v4();
    let provisoire = state.config().fichiers.join(format!(".{id}.part"));
    let ecrit = async {
        tokio::fs::write(&provisoire, state.coffre().chiffrer(id, octets)).await?;
        tokio::fs::rename(&provisoire, chemin(state, id)).await
    }
    .await;
    if let Err(e) = ecrit {
        tracing::warn!("fichier non écrit : {e}");
        let _ = tokio::fs::remove_file(&provisoire).await;
        return Err(interne());
    }
    let empreinte = Sha256::digest(octets)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let insere = sqlx::query_as::<_, Fichier>(
        "INSERT INTO fichiers (id, note_id, proprietaire, nom, type, taille, sha256)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, note_id, nom AS name, type AS genre, taille AS size, cree_le AS created_at",
    )
    .bind(id)
    .bind(note)
    .bind(&n.owner)
    .bind(nom_propre(nom))
    .bind(genre.mime())
    .bind(i64::try_from(octets.len()).unwrap_or(i64::MAX))
    .bind(empreinte)
    .fetch_one(&mut *tx)
    .await;
    let f = match insere {
        Ok(f) => f,
        Err(e) => {
            effacer_du_disque(state, id).await;
            return Err(bd(e));
        }
    };
    if let Err(e) = tx.commit().await {
        effacer_du_disque(state, id).await;
        return Err(bd(e));
    }
    Ok(cree(&f))
}

async fn trouver(
    state: &AppState,
    p: &Personne,
    id: &str,
    rang_min: i32,
) -> Result<(Uuid, String, String), Response> {
    let id = acces::id_chemin(id)?;
    let mut c = state.pool().acquire().await.map_err(bd)?;
    let ligne: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT note_id, nom, type FROM fichiers WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *c)
            .await
            .map_err(bd)?;
    let (note, nom, genre) = ligne.ok_or_else(introuvable)?;
    let rang = acces::rang_note(&mut c, p, note)
        .await
        .map_err(bd)?
        .unwrap_or(0);
    if rang < LECTURE {
        return Err(introuvable());
    }
    if rang < rang_min {
        return Err(acces::interdit_ecriture());
    }
    Ok((id, nom, genre))
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let (id, nom, genre) = match trouver(&state, &p, &id, LECTURE).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let octets = match tokio::fs::read(chemin(&state, id)).await {
        Ok(o) => match state.coffre().ouvrir(id, &o) {
            Some(clair) => clair,
            None => {
                tracing::warn!("fichier {id} indéchiffrable");
                return interne();
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return introuvable(),
        Err(e) => {
            tracing::warn!("fichier {id} illisible : {e}");
            return interne();
        }
    };
    let image = Genre::depuis_type(&genre).is_some_and(Genre::image);
    let mut r = octets.into_response();
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&genre) {
        h.insert(header::CONTENT_TYPE, v);
    }
    let disposition = if image { "inline" } else { "attachment" };
    let encode: String = nom
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    if let Ok(v) = HeaderValue::from_str(&format!("{disposition}; filename*=UTF-8''{encode}")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    r
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let (id, _, _) = match trouver(&state, &p, &id, ECRITURE).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    match sqlx::query("DELETE FROM fichiers WHERE id = $1")
        .bind(id)
        .execute(state.pool())
        .await
    {
        Ok(_) => {
            effacer_du_disque(&state, id).await;
            sans_contenu()
        }
        Err(e) => bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures() {
        assert!(Genre::Png.reconnu(b"\x89PNG\r\n\x1a\nxxxx"));
        assert!(!Genre::Png.reconnu(b"<svg"));
        assert!(Genre::Webp.reconnu(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!Genre::Webp.reconnu(b"RIFF\0\0\0\0WAVE"));
        assert_eq!(
            Genre::depuis_type("image/png; charset=binary"),
            Some(Genre::Png)
        );
        assert_eq!(Genre::depuis_type("image/svg+xml"), None);
        assert_eq!(Genre::depuis_type("text/html"), None);
    }

    #[test]
    fn noms() {
        assert_eq!(nom_propre(" ../a\\b\"c\n.png "), "..abc.png");
        assert_eq!(nom_propre(""), "fichier");
    }
}
