use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, interne, introuvable, invalide, json, ok},
    medias::{COLONNES, Media, id_chemin, visible},
};

pub const MORCEAU_MAX: usize = 16 << 20;
const NOM_MAX: usize = 255;
const SOURCE_MAX: usize = 200;

#[derive(Deserialize)]
struct Creation {
    sha256: String,
    name: String,
    size: u64,
    #[serde(rename = "type")]
    genre: String,
    #[serde(default)]
    taken_at: Option<DateTime<Utc>>,
    #[serde(default)]
    device: Option<String>,
    #[serde(default)]
    source_id: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Envoi {
    id: Uuid,
    size: i64,
    offset: i64,
}

const COLONNES_ENVOI: &str = "id, taille AS size, recu AS \"offset\"";

pub fn type_accepte(t: &str) -> Option<&'static str> {
    let valide = t.len() <= 100
        && t.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/.+-".contains(&b));
    if !valide || t == "image/svg+xml" {
        return None;
    }
    match t.split_once('/') {
        Some(("image", s)) if !s.is_empty() => Some("photo"),
        Some(("video", s)) if !s.is_empty() => Some("video"),
        _ => None,
    }
}

pub fn nom_propre(nom: &str) -> String {
    let base = nom.rsplit(['/', '\\']).next().unwrap_or_default();
    base.chars()
        .filter(|c| !c.is_control())
        .take(NOM_MAX)
        .collect::<String>()
        .trim()
        .to_string()
}

fn texte_court(v: Option<String>) -> Result<Option<String>, Response> {
    match v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > SOURCE_MAX || s.chars().any(char::is_control) => {
            Err(invalide("device ou source_id invalide"))
        }
        v => Ok(v),
    }
}

fn chemin(state: &AppState, id: Uuid) -> std::path::PathBuf {
    state.config().envois.join(id.to_string())
}

pub async fn creer(State(state): State<AppState>, p: Personne, octets: Bytes) -> Response {
    let c: Creation = match corps(&octets, "corps JSON attendu") {
        Ok(c) => c,
        Err(r) => return r,
    };
    let sha = c.sha256.to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return invalide("sha256 : 64 caractères hexadécimaux");
    }
    let max_go = state.config().media_max_go;
    if c.size == 0 || c.size > max_go.saturating_mul(1 << 30) {
        return invalide(&format!("size : de 1 octet à {max_go} Gio"));
    }
    if type_accepte(&c.genre).is_none() {
        return invalide("type : image/* ou video/* attendu");
    }
    let nom = nom_propre(&c.name);
    if nom.is_empty() {
        return invalide("name obligatoire");
    }
    let (device, source) = match (texte_court(c.device), texte_court(c.source_id)) {
        (Ok(d), Ok(s)) => (d, s),
        (Err(r), _) | (_, Err(r)) => return r,
    };
    let existant = sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m WHERE m.proprietaire = $1 AND m.sha256 = $2"
    )))
    .bind(p.sub())
    .bind(&sha)
    .fetch_optional(state.pool())
    .await;
    match existant {
        Ok(Some(m)) => return ok(&json!({ "media": m, "upload": null })),
        Ok(None) => {}
        Err(e) => return bd(e),
    }
    let insere = sqlx::query_as::<_, Envoi>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO envois (id, proprietaire, sha256, nom, mime, taille, pris_le, source_appareil, source_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (proprietaire, sha256) DO NOTHING
         RETURNING {COLONNES_ENVOI}"
    )))
    .bind(Uuid::new_v4())
    .bind(p.sub())
    .bind(&sha)
    .bind(&nom)
    .bind(&c.genre)
    .bind(c.size as i64)
    .bind(c.taken_at)
    .bind(device)
    .bind(source)
    .fetch_optional(state.pool())
    .await;
    match insere {
        Ok(Some(e)) => cree(&json!({ "media": null, "upload": e })),
        Ok(None) => match sqlx::query_as::<_, Envoi>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLONNES_ENVOI} FROM envois WHERE proprietaire = $1 AND sha256 = $2"
        )))
        .bind(p.sub())
        .bind(&sha)
        .fetch_one(state.pool())
        .await
        {
            Ok(e) => ok(&json!({ "media": null, "upload": e })),
            Err(e) => bd(e),
        },
        Err(e) => bd(e),
    }
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    match sqlx::query_as::<_, Envoi>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES_ENVOI} FROM envois WHERE id = $1 AND proprietaire = $2"
    )))
    .bind(id)
    .bind(p.sub())
    .fetch_optional(state.pool())
    .await
    {
        Ok(Some(e)) => ok(&e),
        Ok(None) => introuvable(),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
pub struct Position {
    offset: Option<i64>,
}

async fn verrouiller(
    tx: &mut sqlx::PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<(i64, i64, String), Response> {
    sqlx::query_as::<_, (i64, i64, String)>(
        "SELECT taille, recu, sha256 FROM envois WHERE id = $1 AND proprietaire = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(p.sub())
    .fetch_optional(tx)
    .await
    .map_err(bd)?
    .ok_or_else(introuvable)
}

async fn ecrire(chemin: &std::path::Path, recu: u64, octets: &[u8]) -> std::io::Result<()> {
    let mut f = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(chemin)
        .await?;
    f.set_len(recu).await?;
    f.seek(std::io::SeekFrom::Start(recu)).await?;
    f.write_all(octets).await?;
    f.sync_data().await
}

pub async fn morceau(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    Query(q): Query<Position>,
    octets: Bytes,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let Some(offset) = q.offset.filter(|o| *o >= 0) else {
        return invalide("offset obligatoire");
    };
    if octets.is_empty() {
        return invalide("morceau vide");
    }
    let mut tx = match state.pool().begin().await {
        Ok(t) => t,
        Err(e) => return bd(e),
    };
    let (taille, recu, _) = match verrouiller(&mut tx, &p, id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if offset != recu {
        return json(
            StatusCode::CONFLICT,
            &json!({ "error": "offset", "message": "position différente de celle du serveur", "offset": recu }),
        );
    }
    let nouveau = recu + octets.len() as i64;
    if nouveau > taille {
        return invalide("le morceau dépasse la taille annoncée");
    }
    if let Err(e) = ecrire(&chemin(&state, id), recu as u64, &octets).await {
        tracing::warn!("envoi {id} : écriture impossible ({e})");
        return interne();
    }
    let r = sqlx::query("UPDATE envois SET recu = $2 WHERE id = $1")
        .bind(id)
        .bind(nouveau)
        .execute(&mut *tx)
        .await;
    if let Err(e) = r {
        return bd(e);
    }
    if let Err(e) = tx.commit().await {
        return bd(e);
    }
    ok(&Envoi {
        id,
        size: taille,
        offset: nouveau,
    })
}

async fn empreinte(chemin: &std::path::Path) -> std::io::Result<String> {
    let mut f = tokio::fs::File::open(chemin).await?;
    let mut h = Sha256::new();
    let mut tampon = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut tampon).await?;
        if n == 0 {
            break;
        }
        h.update(&tampon[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub async fn terminer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let mut tx = match state.pool().begin().await {
        Ok(t) => t,
        Err(e) => return bd(e),
    };
    let (taille, recu, sha) = match verrouiller(&mut tx, &p, id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if recu != taille {
        return json(
            StatusCode::CONFLICT,
            &json!({ "error": "incomplete", "message": "envoi incomplet", "offset": recu }),
        );
    }
    let fichier = chemin(&state, id);
    let calcule = match empreinte(&fichier).await {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!("envoi {id} : lecture impossible ({e})");
            return interne();
        }
    };
    if calcule != sha {
        let r = sqlx::query("DELETE FROM envois WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await;
        if let Err(e) = r {
            return bd(e);
        }
        if let Err(e) = tx.commit().await {
            return bd(e);
        }
        let _ = tokio::fs::remove_file(&fichier).await;
        return erreur(
            StatusCode::UNPROCESSABLE_ENTITY,
            "sha256_mismatch",
            "le fichier reçu ne correspond pas au sha256 annoncé, envoi à recommencer",
        );
    }
    let insere = sqlx::query(
        "INSERT INTO medias (id, proprietaire, sha256, nom, mime, genre, taille, pris_le, date_fiable,
                             source_appareil, source_id)
         SELECT id, proprietaire, sha256, nom, mime,
                CASE WHEN mime LIKE 'video/%' THEN 'video' ELSE 'photo' END,
                taille, COALESCE(pris_le, now()), pris_le IS NOT NULL, source_appareil, source_id
         FROM envois WHERE id = $1
         ON CONFLICT (proprietaire, sha256) DO NOTHING",
    )
    .bind(id)
    .execute(&mut *tx)
    .await;
    let nouveau = match insere {
        Ok(r) => r.rows_affected() == 1,
        Err(e) => return bd(e),
    };
    let r = sqlx::query("DELETE FROM envois WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await;
    if let Err(e) = r {
        return bd(e);
    }
    if let Err(e) = tx.commit().await {
        return bd(e);
    }
    if !nouveau {
        let _ = tokio::fs::remove_file(&fichier).await;
        return match sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLONNES} FROM medias m WHERE m.proprietaire = $1 AND m.sha256 = $2"
        )))
        .bind(p.sub())
        .bind(&sha)
        .fetch_one(state.pool())
        .await
        {
            Ok(m) => ok(&m),
            Err(e) => bd(e),
        };
    }
    state.signaler_a_traiter();
    match visible(&state, &p, id).await {
        Ok(m) => cree(&m),
        Err(r) => r,
    }
}

pub async fn purger(state: &AppState) -> Result<(), sqlx::Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM envois WHERE cree_le < now() - make_interval(days => $1) RETURNING id",
    )
    .bind(state.config().abandon_jours)
    .fetch_all(state.pool())
    .await?;
    for id in ids {
        let _ = tokio::fs::remove_file(chemin(state, id)).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_et_noms() {
        assert_eq!(type_accepte("image/jpeg"), Some("photo"));
        assert_eq!(type_accepte("image/heic"), Some("photo"));
        assert_eq!(type_accepte("image/x-canon-cr2"), Some("photo"));
        assert_eq!(type_accepte("video/quicktime"), Some("video"));
        assert_eq!(type_accepte("image/svg+xml"), None);
        assert_eq!(type_accepte("text/html"), None);
        assert_eq!(type_accepte("image/"), None);
        assert_eq!(type_accepte("Image/JPEG"), None);
        assert_eq!(type_accepte("image/jpeg; x=\"1\""), None);
        assert_eq!(nom_propre("C:\\DCIM\\IMG_1.jpg"), "IMG_1.jpg");
        assert_eq!(nom_propre("../a/b\n.png "), "b.png");
        assert_eq!(nom_propre("   "), "");
    }
}
