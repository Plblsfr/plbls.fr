use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    coolify::{Conteneur, Coolify, Fiche, Genre, Geste},
    deploiement::{est_taniere, indisponible, nom_court, sans_coolify},
    etat::AppState,
    http::{corps, erreur, introuvable, invalide, ok, sans_contenu},
};

type Rendu = Result<Response, Response>;

fn coolify(state: &AppState) -> Result<&Coolify, Response> {
    state.coolify().ok_or_else(sans_coolify)
}

pub fn identifiant(texte: &str) -> Result<&str, Response> {
    let permis = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    if texte.is_empty() || !texte.bytes().all(permis) {
        return Err(introuvable());
    }
    Ok(texte)
}

async fn fiche(state: &AppState, genre: Genre, uuid: &str) -> Result<Fiche, Response> {
    coolify(state)?
        .fiche(genre, identifiant(uuid)?)
        .await
        .map_err(|e| indisponible(&e))
}

fn choisir<'a>(f: &'a Fiche, nom: &str) -> Result<&'a Conteneur, Response> {
    f.conteneurs
        .iter()
        .find(|c| c.nom == nom)
        .ok_or_else(|| invalide("conteneur inconnu"))
}

pub async fn lire(
    State(state): State<AppState>,
    Path((genre, uuid)): Path<(Genre, String)>,
) -> Rendu {
    let f = fiche(&state, genre, &uuid).await?;
    Ok(ok(&json!({
        "name": nom_court(&f.nom),
        "status": f.statut,
        "own": est_taniere(&f.nom),
        "containers": f.conteneurs,
    })))
}

#[derive(Deserialize)]
pub struct Choix {
    #[serde(default)]
    container: String,
}

pub async fn journal(
    State(state): State<AppState>,
    Path((genre, uuid)): Path<(Genre, String)>,
    Query(choix): Query<Choix>,
) -> Rendu {
    let lignes = state.config().journal_lignes;
    let texte = coolify(&state)?
        .journal(genre, identifiant(&uuid)?, &choix.container, lignes)
        .await
        .map_err(|e| indisponible(&e))?;
    Ok(ok(&json!({ "logs": texte, "lines": lignes })))
}

#[derive(Deserialize)]
struct Action {
    action: Geste,
    #[serde(default)]
    container: String,
}

pub async fn agir(
    State(state): State<AppState>,
    Path((genre, uuid)): Path<(Genre, String)>,
    octets: axum::body::Bytes,
) -> Rendu {
    let a: Action = corps(&octets, "action : start, stop ou restart")?;
    let f = fiche(&state, genre, &uuid).await?;
    if est_taniere(&f.nom) {
        return Err(erreur(
            StatusCode::CONFLICT,
            "own_service",
            "Tanière ne s'arrête pas elle-même : passe par la page Déploiement.",
        ));
    }
    let conteneur = match a.container.as_str() {
        "" => None,
        nom => Some(choisir(&f, nom)?),
    };
    coolify(&state)?
        .agir(genre, &uuid, conteneur, a.action)
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(service = %f.nom, conteneur = %a.container, action = ?a.action, "action sur un service");
    Ok(sans_contenu())
}

#[derive(Deserialize)]
struct Commande {
    command: String,
    #[serde(default)]
    container: String,
}

pub async fn commander(
    State(state): State<AppState>,
    Path((genre, uuid)): Path<(Genre, String)>,
    octets: axum::body::Bytes,
) -> Rendu {
    let c: Commande = corps(&octets, "commande illisible")?;
    let commande = c.command.trim();
    let programme = commande
        .split_whitespace()
        .next()
        .ok_or_else(|| invalide("commande vide"))?;
    let f = fiche(&state, genre, &uuid).await?;
    if genre == Genre::Service {
        choisir(&f, &c.container)?;
    }
    let tache = coolify(&state)?
        .commander(
            genre,
            &uuid,
            &c.container,
            commande,
            state.config().commande_secondes,
        )
        .await
        .map_err(|e| indisponible(&e))?;
    tracing::info!(service = %f.nom, conteneur = %c.container, %programme, "commande lancée dans un conteneur");
    Ok(ok(&json!({ "id": tache })))
}

pub async fn resultat(
    State(state): State<AppState>,
    Path((genre, uuid, tache)): Path<(Genre, String, String)>,
) -> Rendu {
    let r = coolify(&state)?
        .resultat(genre, identifiant(&uuid)?, identifiant(&tache)?)
        .await
        .map_err(|e| indisponible(&e))?;
    Ok(ok(&r))
}
