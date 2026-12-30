use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use futures_util::future::try_join_all;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    coolify::{Coolify, Genre, Programme},
    deploiement::{indisponible, sans_coolify},
    etat::AppState,
    http::{corps, erreur, invalide, ok, sans_contenu},
    services::identifiant,
};

type Rendu = Result<Response, Response>;
type Volume = (Genre, String, String);

fn coolify(state: &AppState) -> Result<&Coolify, Response> {
    state.coolify().ok_or_else(sans_coolify)
}

async fn volume(c: &Coolify, genre: Genre, uuid: &str, v: &Value) -> Result<Value, String> {
    let texte = |k: &str| v[k].as_str().unwrap_or_default();
    let id = texte("uuid");
    let base = v["resource_type"] == "database";
    let (etat, copies) = if base {
        ("database", vec![])
    } else {
        match c.copies(genre, uuid, id).await? {
            Programme::Inconnu => ("unknown", vec![]),
            Programme::Absent => ("none", vec![]),
            Programme::Present(l) => ("scheduled", l),
        }
    };
    let copies: Vec<Value> = copies
        .iter()
        .map(|e| json!({"id": e["uuid"], "status": e["status"], "size": e["size"], "s3": e["s3_uploaded"], "started_at": e["created_at"]}))
        .collect();
    let nom = texte("name");
    Ok(json!({
        "id": id,
        "name": nom.strip_prefix(&format!("{uuid}_")).unwrap_or(nom),
        "path": texte("mount_path"),
        "state": etat,
        "runs": copies,
    }))
}

pub async fn lister(
    State(state): State<AppState>,
    Path((genre, uuid)): Path<(Genre, String)>,
) -> Rendu {
    let c = coolify(&state)?;
    let uuid = identifiant(&uuid)?;
    let (volumes, stockages) =
        tokio::try_join!(c.volumes(genre, uuid), c.stockages()).map_err(|e| indisponible(&e))?;
    let volumes = try_join_all(volumes.iter().map(|v| volume(c, genre, uuid, v)))
        .await
        .map_err(|e| indisponible(&e))?;
    let stockages: Vec<Value> = stockages
        .iter()
        .map(|s| json!({"id": s["uuid"], "name": s["name"]}))
        .collect();
    Ok(ok(
        &json!({ "volumes": volumes, "storages": stockages, "copies": state.config().sauvegarde_copies }),
    ))
}

#[derive(Deserialize)]
struct Destination {
    storage: String,
}

pub async fn programmer(
    State(state): State<AppState>,
    Path((genre, uuid, id)): Path<Volume>,
    octets: axum::body::Bytes,
) -> Rendu {
    let d: Destination = corps(&octets, "stockage S3 attendu")?;
    let c = coolify(&state)?;
    let (uuid, id) = (identifiant(&uuid)?, identifiant(&id)?);
    let volumes = c.volumes(genre, uuid).await.map_err(|e| indisponible(&e))?;
    if !volumes
        .iter()
        .any(|v| v["uuid"] == id && v["resource_type"] != "database")
    {
        return Err(invalide("volume inconnu, ou volume d'une base de données"));
    }
    match c
        .copies(genre, uuid, id)
        .await
        .map_err(|e| indisponible(&e))?
    {
        Programme::Absent => {}
        Programme::Present(_) => {
            return Err(erreur(
                StatusCode::CONFLICT,
                "scheduled",
                "Ce volume a déjà une sauvegarde dans Coolify : Tanière n'y touche pas.",
            ));
        }
        Programme::Inconnu => {
            return Err(erreur(
                StatusCode::CONFLICT,
                "outdated",
                "Cette version de Coolify ne dit pas si une sauvegarde existe déjà : mets-le à jour.",
            ));
        }
    }
    let r = state.config();
    let reglages = json!({
        "frequency": r.sauvegarde_frequence,
        "save_s3": true,
        "s3_storage_uuid": d.storage,
        "disable_local_backup": true,
        "retention_amount_s3": r.sauvegarde_copies,
    });
    c.programmer(genre, uuid, id, &reglages)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(service = %uuid, volume = %id, "sauvegarde d'un volume programmée");
    Ok(sans_contenu())
}

pub async fn copier(State(state): State<AppState>, Path((genre, uuid, id)): Path<Volume>) -> Rendu {
    coolify(&state)?
        .copier(genre, identifiant(&uuid)?, identifiant(&id)?)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(service = %uuid, volume = %id, "sauvegarde d'un volume demandée");
    Ok(sans_contenu())
}
