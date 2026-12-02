use axum::{
    body::Bytes,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
    moteur::{Conteneur, TypeMontage, est_gere, labels_quai},
};

fn nom_ressource_valide(n: &str) -> bool {
    (2..=64).contains(&n.len())
        && n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn resume(c: &Conteneur) -> Value {
    let mut v = serde_json::to_value(c).unwrap_or_default();
    v["managed"] = json!(c.gere());
    v["service"] = json!(c.service());
    v
}

pub async fn conteneurs(State(state): State<AppState>) -> Reponse {
    let liste = state.moteur().conteneurs().await?;
    Ok(ok(&json!({
        "containers": liste.iter().map(resume).collect::<Vec<_>>(),
    })))
}

pub async fn conteneur(State(state): State<AppState>, Path(id): Path<String>) -> Reponse {
    let mut d = state.moteur().inspecter(&id).await?;
    if d.conteneur.gere()
        && let Some(nom) = d.conteneur.service()
        && let Some(s) = crate::services::depot::lire(state.base(), nom).await?
    {
        crate::coffre::injection::masquer(&state, &s, &mut d.commande).await;
    }
    let mut v = serde_json::to_value(&d).unwrap_or_default();
    v["managed"] = json!(d.conteneur.gere());
    v["service"] = json!(d.conteneur.service());
    Ok(ok(&v))
}

pub async fn images(State(state): State<AppState>) -> Reponse {
    Ok(ok(&json!({ "images": state.moteur().images().await? })))
}

pub async fn volumes(State(state): State<AppState>) -> Reponse {
    let m = state.moteur();
    let volumes = m.volumes().await?;
    let conteneurs = m.conteneurs().await?;
    let liste: Vec<Value> = volumes
        .iter()
        .map(|vol| {
            let mut v = serde_json::to_value(vol).unwrap_or_default();
            v["managed"] = json!(est_gere(&vol.labels));
            v["mounted_by"] = json!(
                conteneurs
                    .iter()
                    .filter(|c| c
                        .montages
                        .iter()
                        .any(|m| m.genre == TypeMontage::Volume && m.source == vol.nom))
                    .map(|c| c.nom.as_str())
                    .collect::<Vec<_>>()
            );
            v
        })
        .collect();
    Ok(ok(&json!({ "volumes": liste })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NouveauVolume {
    name: String,
}

pub async fn creer_volume(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let saisie = lire_json::<NouveauVolume>(&corps).and_then(|n| {
        if nom_ressource_valide(&n.name) {
            Ok(n.name)
        } else {
            Err(Erreur::invalide(
                "name : 2 à 64 caractères parmi a-z, 0-9, _ . -",
            ))
        }
    });
    let cible = format!("volume:{}", saisie.as_deref().unwrap_or("?"));
    let r = async {
        let nom = saisie?;
        let m = state.moteur();
        if m.volumes().await?.iter().any(|v| v.nom == nom) {
            return Err(Erreur::conflit(
                "volume_exists",
                format!("le volume {nom} existe déjà"),
            ));
        }
        Ok(m.creer_volume(&nom, &labels_quai()).await?)
    }
    .await;
    journal::noter(state.base(), &p, "volume.create", &cible, json!({}), &r).await;
    Ok(cree(&r?))
}

pub async fn supprimer_volume(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    let r = async {
        let m = state.moteur();
        let v = m
            .volumes()
            .await?
            .into_iter()
            .find(|v| v.nom == nom)
            .ok_or_else(|| Erreur::introuvable(format!("volume {nom} inconnu")))?;
        if !est_gere(&v.labels) {
            return Err(Erreur::conflit(
                "not_managed",
                format!("le volume {nom} n'est pas géré par Quai"),
            ));
        }
        m.supprimer_volume(&nom).await?;
        Ok(())
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "volume.delete",
        &format!("volume:{nom}"),
        json!({}),
        &r,
    )
    .await;
    r.map(|()| sans_contenu())
}

pub async fn reseaux(State(state): State<AppState>) -> Reponse {
    let m = state.moteur();
    let reseaux = m.reseaux().await?;
    let conteneurs = m.conteneurs().await?;
    let liste: Vec<Value> = reseaux
        .iter()
        .map(|r| {
            let mut v = serde_json::to_value(r).unwrap_or_default();
            v["managed"] = json!(est_gere(&r.labels));
            v["containers"] = json!(
                conteneurs
                    .iter()
                    .filter(|c| c.reseaux.contains(&r.nom))
                    .map(|c| c.nom.as_str())
                    .collect::<Vec<_>>()
            );
            v
        })
        .collect();
    Ok(ok(&json!({ "networks": liste })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NouveauReseau {
    name: String,
    #[serde(default)]
    internal: bool,
}

pub async fn creer_reseau(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let saisie = lire_json::<NouveauReseau>(&corps).and_then(|n| {
        if nom_ressource_valide(&n.name) && !matches!(n.name.as_str(), "host" | "none" | "bridge") {
            Ok(n)
        } else {
            Err(Erreur::invalide(
                "name : 2 à 64 caractères parmi a-z, 0-9, _ . -, hors host, none et bridge",
            ))
        }
    });
    let cible = format!(
        "network:{}",
        saisie.as_ref().map(|n| n.name.as_str()).unwrap_or("?")
    );
    let interne = saisie.as_ref().is_ok_and(|n| n.internal);
    let r = async {
        let n = saisie?;
        let m = state.moteur();
        if m.reseaux().await?.iter().any(|r| r.nom == n.name) {
            return Err(Erreur::conflit(
                "network_exists",
                format!("le réseau {} existe déjà", n.name),
            ));
        }
        Ok(m.creer_reseau(&n.name, n.internal, &labels_quai()).await?)
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "network.create",
        &cible,
        json!({ "internal": interne }),
        &r,
    )
    .await;
    Ok(cree(&r?))
}
