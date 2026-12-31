use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::future::try_join_all;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    coolify::Coolify,
    deploiement::{indisponible, sans_coolify},
    etat::AppState,
    http::{corps, erreur, invalide, ok, sans_contenu},
    services::identifiant,
};

type Rendu = Result<Response, Response>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menage {
    #[serde(rename(serialize = "docker_cleanup_frequency"))]
    frequency: String,
    #[serde(rename(serialize = "docker_cleanup_threshold"))]
    threshold: u8,
    #[serde(rename(serialize = "force_docker_cleanup"))]
    always: bool,
    #[serde(rename(serialize = "delete_unused_volumes"))]
    volumes: bool,
    #[serde(rename(serialize = "delete_unused_networks"))]
    networks: bool,
}

#[derive(Deserialize)]
struct Configuration {
    configuration: String,
    seen: String,
}

fn coolify(state: &AppState) -> Result<&Coolify, Response> {
    state.coolify().ok_or_else(sans_coolify)
}

fn empreinte(texte: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(texte))
}

async fn serveur(c: &Coolify, s: &Value) -> Result<Value, String> {
    let uuid = s["uuid"].as_str().unwrap_or_default();
    let (m, passages, p) = tokio::try_join!(
        c.serveur(uuid, "/docker-cleanup"),
        c.serveur(uuid, "/docker-cleanup/executions"),
        c.serveur(uuid, "/proxy"),
    )?;
    let passages: Vec<Value> = passages
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| json!({"id": e["uuid"], "status": e["status"], "message": e["message"], "started_at": e["created_at"]}))
        .collect();
    Ok(json!({
        "uuid": uuid,
        "name": s["name"],
        "reachable": s["is_reachable"],
        "cleanup": {
            "frequency": m["docker_cleanup_frequency"],
            "threshold": m["docker_cleanup_threshold"],
            "always": m["force_docker_cleanup"],
            "volumes": m["delete_unused_volumes"],
            "networks": m["delete_unused_networks"],
        },
        "runs": passages,
        "proxy": { "type": p["proxy_type"], "status": p["status"] },
    }))
}

pub async fn lister(State(state): State<AppState>) -> Rendu {
    let c = coolify(&state)?;
    let liste = c.serveurs().await.map_err(|e| indisponible(&e))?;
    let serveurs = try_join_all(liste.iter().map(|s| serveur(c, s)))
        .await
        .map_err(|e| indisponible(&e))?;
    Ok(ok(&json!({ "servers": serveurs })))
}

pub async fn regler_menage(
    State(state): State<AppState>,
    Path(uuid): Path<String>,
    octets: axum::body::Bytes,
) -> Rendu {
    let m: Menage = corps(&octets, "réglages du ménage illisibles")?;
    coolify(&state)?
        .regler_menage(identifiant(&uuid)?, &json!(m))
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(serveur = %uuid, volumes = m.volumes, reseaux = m.networks, "ménage automatique réglé");
    Ok(sans_contenu())
}

pub async fn faire_menage(State(state): State<AppState>, Path(uuid): Path<String>) -> Rendu {
    coolify(&state)?
        .faire_menage(identifiant(&uuid)?)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(serveur = %uuid, "ménage Docker lancé");
    Ok(sans_contenu())
}

async fn configuration(state: &AppState, uuid: &str) -> Result<String, Response> {
    let p = coolify(state)?
        .serveur(identifiant(uuid)?, "/proxy")
        .await
        .map_err(|e| indisponible(&e))?;
    Ok(p["configuration"].as_str().unwrap_or_default().to_string())
}

pub async fn lire_proxy(State(state): State<AppState>, Path(uuid): Path<String>) -> Rendu {
    let texte = configuration(&state, &uuid).await?;
    Ok(ok(
        &json!({ "configuration": texte, "seen": empreinte(&texte) }),
    ))
}

pub async fn ecrire_proxy(
    State(state): State<AppState>,
    Path(uuid): Path<String>,
    octets: axum::body::Bytes,
) -> Rendu {
    let c: Configuration = corps(&octets, "configuration illisible")?;
    let lu: Option<Value> = serde_norway::from_str(&c.configuration).ok();
    if !lu.is_some_and(|v| v["services"].as_object().is_some_and(|s| !s.is_empty())) {
        return Err(invalide(
            "Ce n'est pas un compose : YAML faux, ou aucun service.",
        ));
    }
    if empreinte(&configuration(&state, &uuid).await?) != c.seen {
        return Err(erreur(
            StatusCode::CONFLICT,
            "changed",
            "La configuration a changé dans Coolify. Relis-la avant d'enregistrer.",
        ));
    }
    coolify(&state)?
        .ecrire_proxy(&uuid, &c.configuration)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(serveur = %uuid, "configuration du proxy enregistrée");
    Ok(sans_contenu())
}

pub async fn redemarrer_proxy(State(state): State<AppState>, Path(uuid): Path<String>) -> Rendu {
    coolify(&state)?
        .redemarrer_proxy(identifiant(&uuid)?)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(serveur = %uuid, "redémarrage du proxy demandé");
    Ok(sans_contenu())
}
