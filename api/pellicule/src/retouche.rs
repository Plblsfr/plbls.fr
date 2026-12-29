use std::path::Path as Chemin;

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, corps, erreur, interne, invalide, ok},
    medias::{a_moi, visible},
    objets, traitement,
};

pub const CORPS_MAX: usize = 24 << 20;
const REGLAGES_MAX: usize = 256 << 10;

#[derive(Deserialize)]
struct Depot {
    edits: Map<String, Value>,
    rotation: i16,
    image: String,
}

fn image_reconnue(o: &[u8]) -> bool {
    o.starts_with(&[0xff, 0xd8, 0xff])
        || o.starts_with(b"\x89PNG\r\n\x1a\n")
        || (o.starts_with(b"RIFF") && o.get(8..12) == Some(b"WEBP"))
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let media = match a_moi(&state, &p, &id).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_, Option<Value>>("SELECT retouche FROM medias WHERE id = $1")
        .bind(media.id)
        .fetch_one(state.pool())
        .await
    {
        Ok(r) => ok(&serde_json::json!({ "edits": r })),
        Err(e) => bd(e),
    }
}

pub async fn effacer_rendu(state: &AppState, id: Uuid, rendu: Uuid) {
    for nom in [objets::rendu(id, rendu), objets::rendu_miniature(id, rendu)] {
        if let Err(e) = state.stockage().supprimer(&nom).await {
            tracing::warn!("{nom} non effacé : {e}");
        }
    }
}

async fn ranger(
    state: &AppState,
    id: Uuid,
    rendu: Uuid,
    sel: &[u8],
    dossier: &Chemin,
    image: &[u8],
) -> Result<(i64, i64), String> {
    let source = dossier.join("source");
    tokio::fs::create_dir_all(dossier)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::write(&source, image)
        .await
        .map_err(|e| e.to_string())?;
    let (apercu, miniature) =
        traitement::deriver_rendu(&source, dossier, state.config().apercu_pixels).await?;
    let grand = objets::deposer(state, sel, &objets::rendu(id, rendu), &apercu)
        .await
        .map_err(|e| e.to_string())?;
    let petit = objets::deposer(state, sel, &objets::rendu_miniature(id, rendu), &miniature)
        .await
        .map_err(|e| e.to_string())?;
    Ok((grand as i64, petit as i64))
}

pub async fn deposer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let d: Depot = match corps(&octets, "corps JSON attendu : {edits, rotation, image}") {
        Ok(d) => d,
        Err(r) => return r,
    };
    if ![0, 90, 180, 270].contains(&d.rotation) {
        return invalide("rotation : 0, 90, 180 ou 270");
    }
    let edits = Value::Object(d.edits);
    if edits.to_string().len() > REGLAGES_MAX {
        return invalide("edits : 256 Kio au plus");
    }
    let image = match STANDARD.decode(&d.image) {
        Ok(i) if image_reconnue(&i) => i,
        _ => return invalide("image : WebP, PNG ou JPEG en base64"),
    };
    let media = match a_moi(&state, &p, &id).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if media.kind != "photo" {
        return invalide("seules les photos se retouchent");
    }
    let sel = match sqlx::query_scalar::<_, Option<Vec<u8>>>("SELECT sel FROM medias WHERE id = $1")
        .bind(media.id)
        .fetch_one(state.pool())
        .await
    {
        Ok(Some(s)) => s,
        Ok(None) => {
            return erreur(
                StatusCode::CONFLICT,
                "processing",
                "média en cours de traitement",
            );
        }
        Err(e) => return bd(e),
    };
    let rendu = Uuid::new_v4();
    let dossier = state.config().envois.join(format!("{rendu}.r"));
    let resultat = ranger(&state, media.id, rendu, &sel, &dossier, &image).await;
    let _ = tokio::fs::remove_dir_all(&dossier).await;
    let (grand, petit) = match resultat {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("média {} : retouche non enregistrée ({e})", media.id);
            effacer_rendu(&state, media.id, rendu).await;
            return interne();
        }
    };
    let ancien = sqlx::query_scalar::<_, Option<Uuid>>(
        "UPDATE medias m SET retouche = $2, rotation = $3, rendu = $4, taille_rendu = $5,
             taille_rendu_miniature = $6, revision = nextval('revision')
         FROM (SELECT id, rendu FROM medias WHERE id = $1 FOR UPDATE) avant
         WHERE m.id = avant.id RETURNING avant.rendu",
    )
    .bind(media.id)
    .bind(sqlx::types::Json(edits))
    .bind(d.rotation)
    .bind(rendu)
    .bind(grand)
    .bind(petit)
    .fetch_one(state.pool())
    .await;
    match ancien {
        Ok(Some(a)) => effacer_rendu(&state, media.id, a).await,
        Ok(None) => {}
        Err(e) => {
            effacer_rendu(&state, media.id, rendu).await;
            return bd(e);
        }
    }
    match visible(&state, &p, media.id).await {
        Ok(m) => ok(&m),
        Err(r) => r,
    }
}
