use std::{collections::HashMap, convert::Infallible};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::{StreamExt, stream};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use super::{
    Auteur, Demande, Deploiement, Evenement, Genre, Resultat, Version, depot, lancer, occupe,
};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, json as reponse_json, lire_json, ok},
    journal,
    services::{self, tag_valide},
};

const LIMITE_DEFAUT: i64 = 20;
const LIMITE_MAX: i64 = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nouveau {
    tag: String,
}

fn accepte(d: &Deploiement) -> Response {
    reponse_json(StatusCode::ACCEPTED, &json!({ "deployment": d }))
}

async fn demarrer(state: &AppState, p: &Personne, demande: Demande) -> Result<Deploiement, Erreur> {
    let garde = state
        .verrou(&demande.service)
        .try_lock_owned()
        .map_err(|_| occupe(&demande.service))?;
    let (d, _tache) = lancer(state, garde, demande).await?;
    tracing::info!(
        sub = p.sub(),
        id = d.id,
        service = d.service,
        "déploiement lancé"
    );
    Ok(d)
}

fn details(d: &Result<Deploiement, Erreur>, base: Value) -> Value {
    let mut v = base;
    if let Ok(d) = d {
        v["deployment"] = json!(d.id);
    }
    v
}

pub async fn creer(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let n: Nouveau = lire_json(&corps)?;
        if !tag_valide(&n.tag) {
            return Err(Erreur::invalide(format!("tag invalide : {}", n.tag)));
        }
        let s = services::depot::exiger(state.base(), &nom).await?;
        demarrer(
            &state,
            &p,
            Demande {
                genre: Genre::Deploiement,
                service: nom.clone(),
                version: Version {
                    image: s.definition.image,
                    tag: n.tag,
                    digest: None,
                },
                auteur: Auteur::from(&p),
                retour_de: None,
            },
        )
        .await
    }
    .await;
    let tag = serde_json::from_slice::<Value>(&corps)
        .ok()
        .and_then(|v| v["tag"].as_str().map(str::to_string));
    journal::noter(
        state.base(),
        &p,
        "deployment.create",
        &format!("service:{nom}"),
        details(&r, json!({ "tag": tag.filter(|t| tag_valide(t)) })),
        &r,
    )
    .await;
    Ok(accepte(&r?))
}

pub async fn retour(
    State(state): State<AppState>,
    p: Personne,
    Path((nom, id)): Path<(String, i64)>,
) -> Reponse {
    let r = async {
        let ancien = depot::exiger(state.base(), &nom, id).await?;
        let Some(digest) = ancien
            .digest
            .clone()
            .filter(|_| ancien.resultat == Resultat::Reussi)
        else {
            return Err(Erreur::conflit(
                "not_rollbackable",
                format!("le déploiement {id} n'a pas abouti : pas de version à reprendre"),
            ));
        };
        demarrer(
            &state,
            &p,
            Demande {
                genre: Genre::Deploiement,
                service: nom.clone(),
                version: Version {
                    image: ancien.image,
                    tag: ancien.tag,
                    digest: Some(digest),
                },
                auteur: Auteur::from(&p),
                retour_de: Some(id),
            },
        )
        .await
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "deployment.rollback",
        &format!("service:{nom}"),
        details(&r, json!({ "rollback_of": id })),
        &r,
    )
    .await;
    Ok(accepte(&r?))
}

pub async fn reprendre(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    let r = async {
        let s = services::depot::exiger(state.base(), &nom).await?;
        let garde = state
            .verrou(&nom)
            .try_lock_owned()
            .map_err(|_| occupe(&nom))?;
        let m = state.moteur();
        services::origine::exiger(m, &s).await?;
        if let Some(c) = services::actions::conteneurs_du_service(m, &nom)
            .await?
            .into_iter()
            .find(|c| c.etat.tourne())
        {
            return Err(Erreur::conflit(
                "already_taken_over",
                format!(
                    "{} tourne déjà : Quai sert {nom} (handback pour revenir au conteneur d'origine)",
                    c.nom
                ),
            ));
        }
        let (d, _tache) = lancer(
            &state,
            garde,
            Demande {
                genre: Genre::Reprise,
                service: nom.clone(),
                version: Version {
                    image: s.definition.image,
                    tag: s.definition.tag,
                    digest: None,
                },
                auteur: Auteur::from(&p),
                retour_de: None,
            },
        )
        .await?;
        tracing::info!(sub = p.sub(), id = d.id, service = d.service, "reprise lancée");
        Ok(d)
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "service.takeover",
        &format!("service:{nom}"),
        details(&r, json!({})),
        &r,
    )
    .await;
    Ok(accepte(&r?))
}

pub async fn annuler(
    State(state): State<AppState>,
    p: Personne,
    Path((nom, id)): Path<(String, i64)>,
) -> Reponse {
    let r = async {
        depot::exiger(state.base(), &nom, id).await?;
        let Some(e) = state.deploiements().get(id) else {
            return Err(Erreur::conflit(
                "deployment_finished",
                format!("le déploiement {id} est terminé"),
            ));
        };
        e.annuler()
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "deployment.cancel",
        &format!("service:{nom}"),
        json!({ "deployment": id }),
        &r,
    )
    .await;
    r?;
    Ok(reponse_json(
        StatusCode::ACCEPTED,
        &json!({ "deployment": id, "cancelling": true }),
    ))
}

pub async fn lister(
    State(state): State<AppState>,
    Path(nom): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    services::depot::exiger(state.base(), &nom).await?;
    let entier = |k: &str| -> Result<Option<i64>, Erreur> {
        q.get(k)
            .map(|v| {
                v.parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| Erreur::invalide(format!("{k} : entier positif attendu")))
            })
            .transpose()
    };
    let limite = entier("limit")?.unwrap_or(LIMITE_DEFAUT).min(LIMITE_MAX);
    let avant = entier("before")?.unwrap_or(i64::MAX);
    let mut liste = depot::lister(state.base(), &nom, limite + 1, avant).await?;
    let suivant = if liste.len() as i64 > limite {
        liste.truncate(limite as usize);
        liste.last().map(|d| d.id)
    } else {
        None
    };
    Ok(ok(&json!({ "deployments": liste, "next": suivant })))
}

pub async fn lire(State(state): State<AppState>, Path((nom, id)): Path<(String, i64)>) -> Reponse {
    let d = depot::exiger(state.base(), &nom, id).await?;
    let evenements = depot::evenements(state.base(), id).await?;
    let mut v = json!(d);
    v["events"] = json!(evenements);
    Ok(ok(&v))
}

fn evenement(e: &Evenement) -> Event {
    Event::default()
        .id(e.seq.to_string())
        .event(e.genre.clone())
        .data(json!(e).to_string())
}

pub async fn suivre(
    State(state): State<AppState>,
    Path((nom, id)): Path<(String, i64)>,
) -> Result<Response, Erreur> {
    depot::exiger(state.base(), &nom, id).await?;
    let direct = state
        .deploiements()
        .get(id)
        .map(|e| e.diffusion.subscribe());
    let passes = depot::evenements(state.base(), id).await?;
    let dernier = passes.last().map_or(0, |e| e.seq);
    let historique = stream::iter(passes.iter().map(evenement).collect::<Vec<_>>());
    let en_direct = stream::unfold(direct, move |rx| async move {
        let mut rx = rx?;
        loop {
            match rx.recv().await {
                Ok(e) if e.seq > dernier => return Some((evenement(&e), Some(rx))),
                Ok(_) | Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return None,
            }
        }
    });
    let base = state.base().clone();
    let fin = stream::once(async move {
        let d = depot::lire(&base, id).await.ok().flatten();
        Event::default()
            .event("end")
            .data(json!({ "deployment": d }).to_string())
    });
    let flux = historique
        .chain(en_direct)
        .chain(fin)
        .map(Ok::<_, Infallible>);
    let mut r = Sse::new(flux)
        .keep_alive(KeepAlive::default())
        .into_response();
    r.headers_mut()
        .insert("cache-control", "no-store".parse().expect("en-tête"));
    r.headers_mut()
        .insert("x-accel-buffering", "no".parse().expect("en-tête"));
    Ok(r)
}
