use axum::{
    body::Bytes,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{
    Connexion, HOTE, ORGANISATION_DEFAUT, depot,
    github::Github,
    image_du_paquet, jeton_valide,
    nettoyage::{self, GARDER_MAX},
    non_configure, organisation_valide, paquet_de,
};
use crate::{
    coffre::injection::indisponible,
    deploiement,
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, lire_json, ok, sans_contenu},
    journal, services,
};

fn cible() -> String {
    format!("registry:{HOTE}")
}

fn vue(c: Option<Connexion>) -> Value {
    json!({ "registry": c })
}

async fn connexion(state: &AppState) -> Result<(Connexion, Zeroizing<String>), Erreur> {
    if depot::lire(state.base()).await?.is_none() {
        return Err(non_configure());
    }
    let coffre = state.coffre().ok_or_else(indisponible)?;
    depot::lire_jeton(state.base(), coffre)
        .await?
        .ok_or_else(non_configure)
}

fn github<'a>(state: &'a AppState, jeton: &'a str) -> Github<'a> {
    Github {
        http: state.http(),
        url: &state.config().github_api_url,
        jeton,
    }
}

pub async fn lire(State(state): State<AppState>) -> Reponse {
    Ok(ok(&vue(depot::lire(state.base()).await?)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Demande {
    token: String,
    #[serde(default)]
    organization: Option<String>,
}

pub async fn enregistrer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let mut organisation = None;
    let r = async {
        let coffre = state.coffre().ok_or_else(indisponible)?;
        let d: Demande = lire_json(&corps)?;
        let jeton = Zeroizing::new(d.token);
        let org = d
            .organization
            .unwrap_or_else(|| ORGANISATION_DEFAUT.to_string());
        if !organisation_valide(&org) {
            return Err(Erreur::invalide(
                "organization : 1 à 39 caractères parmi A-Z, a-z, 0-9 et « - »",
            ));
        }
        organisation = Some(org.clone());
        if !jeton_valide(&jeton) {
            return Err(Erreur::invalide(
                "token : jeton GitHub attendu (1 à 255 caractères visibles, sans espace)",
            ));
        }
        let g = github(&state, &jeton);
        let utilisateur = g.utilisateur().await?;
        g.espace(&org, &utilisateur).await?;
        depot::enregistrer(state.base(), coffre, &p, &org, &utilisateur, &jeton).await
    }
    .await;
    let details = match &r {
        Ok(c) => json!({ "organization": c.organisation, "username": c.utilisateur }),
        Err(_) => json!({ "organization": organisation }),
    };
    journal::noter(state.base(), &p, "registry.update", &cible(), details, &r).await;
    Ok(ok(&vue(Some(r?))))
}

pub async fn supprimer(State(state): State<AppState>, p: Personne) -> Reponse {
    let r = async {
        if depot::supprimer(state.base()).await? {
            Ok(())
        } else {
            Err(Erreur::introuvable("aucune connexion au registre"))
        }
    }
    .await;
    journal::noter(state.base(), &p, "registry.delete", &cible(), json!({}), &r).await;
    r.map(|()| sans_contenu())
}

pub async fn images(State(state): State<AppState>) -> Reponse {
    let (c, jeton) = connexion(&state).await?;
    let g = github(&state, &jeton);
    let espace = g.espace(&c.organisation, &c.utilisateur).await?;
    let mut paquets = g.paquets(&espace).await?;
    depot::verifie(state.base()).await?;
    paquets.sort_by(|a, b| a.name.cmp(&b.name));
    let services = services::depot::lister(state.base()).await?;
    let images: Vec<Value> = paquets
        .into_iter()
        .map(|p| {
            let image = image_du_paquet(&c.organisation, &p.name);
            let utilisateurs: Vec<&str> = services
                .iter()
                .filter(|s| s.definition.image == image)
                .map(|s| s.nom.as_str())
                .collect();
            json!({
                "name": p.name,
                "image": image,
                "updated_at": p.updated_at,
                "services": utilisateurs,
            })
        })
        .collect();
    Ok(ok(&json!({ "images": images })))
}

pub async fn tags(State(state): State<AppState>, Path(nom): Path<String>) -> Reponse {
    let s = services::depot::exiger(state.base(), &nom).await?;
    let (c, jeton) = connexion(&state).await?;
    let image = s.definition.image;
    let Some(paquet) = paquet_de(&image, &c.organisation) else {
        return Err(Erreur::conflit(
            "not_registry_image",
            format!(
                "{image} n'est pas une image de {HOTE}/{}",
                c.organisation.to_lowercase()
            ),
        ));
    };
    let g = github(&state, &jeton);
    let espace = g.espace(&c.organisation, &c.utilisateur).await?;
    let mut versions = g.versions(&espace, paquet).await?;
    depot::verifie(state.base()).await?;
    versions.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let deploye = deploiement::depot::dernier_digest(state.base(), &nom).await?;
    let tags: Vec<Value> = versions
        .iter()
        .flat_map(|v| {
            let en_place = deploye.as_deref() == Some(v.name.as_str());
            v.tags().iter().map(move |t| {
                json!({
                    "tag": t,
                    "digest": v.name,
                    "created_at": v.created_at,
                    "deployed": en_place,
                })
            })
        })
        .collect();
    Ok(ok(&json!({ "image": image, "tags": tags })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nettoyage {
    #[serde(default)]
    keep: Option<usize>,
    #[serde(default)]
    dry_run: bool,
}

pub async fn nettoyer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let n: Nettoyage = if corps.is_empty() {
            Nettoyage {
                keep: None,
                dry_run: false,
            }
        } else {
            lire_json(&corps)?
        };
        let garder = n.keep.unwrap_or(state.config().images_gardees);
        if !(1..=GARDER_MAX).contains(&garder) {
            return Err(Erreur::invalide(format!(
                "keep : entier de 1 à {GARDER_MAX} attendu"
            )));
        }
        nettoyage::nettoyer(&state, garder, n.dry_run, None).await
    }
    .await;
    let details = match &r {
        Ok(b) => json!({ "keep": b.keep, "dry_run": b.dry_run, "removed": b.removed.len() }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "images.prune", "images", details, &r).await;
    Ok(ok(&r?))
}
