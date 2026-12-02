use std::collections::{BTreeSet, HashMap};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
};
use chrono::Utc;
use serde_json::{Value, json};

use super::{Definition, depot};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
    proxy::route,
    services,
};

const HISTORIQUE_DEFAUT: i64 = 200;
const HISTORIQUE_MAX: i64 = 3000;

async fn valider(state: &AppState, corps: &[u8]) -> Result<Definition, Erreur> {
    let mut d: Definition = lire_json(corps)?;
    d.valider().map_err(Erreur::invalide)?;
    if let Some(s) = &d.service {
        services::depot::exiger(state.base(), s).await?;
    }
    Ok(d)
}

fn details(d: &Result<impl serde::Serialize, Erreur>, corps: &[u8]) -> Value {
    match d {
        Ok(s) => json!(s),
        Err(_) => {
            let v: Value = serde_json::from_slice(corps).unwrap_or_default();
            json!({ "url": v["url"].as_str().map(|u| u.chars().take(256).collect::<String>()) })
        }
    }
}

pub async fn lister(State(state): State<AppState>) -> Reponse {
    let maintenant = Utc::now().timestamp();
    let mut sortie = vec![];
    for s in depot::lister(state.base()).await? {
        let mut v = json!(s);
        v["uptime"] = json!(depot::disponibilite(state.base(), s.id, maintenant).await?);
        v["last_duration_ms"] = json!(depot::derniere_duree(state.base(), s.id).await?);
        sortie.push(v);
    }
    Ok(ok(&json!({ "probes": sortie })))
}

pub async fn lire(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let limite = match q.get("limit") {
        None => HISTORIQUE_DEFAUT,
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| Erreur::invalide("limit : entier positif attendu"))?
            .min(HISTORIQUE_MAX),
    };
    let s = depot::exiger(state.base(), id).await?;
    let base = state.base();
    let mut v = json!(s);
    v["uptime"] = json!(depot::disponibilite(base, id, Utc::now().timestamp()).await?);
    v["last_duration_ms"] = json!(depot::derniere_duree(base, id).await?);
    v["history"] = json!(depot::historique(base, id, limite).await?);
    v["hourly"] = json!(depot::heures(base, id).await?);
    v["certificate_alert_days"] = json!(state.config().cert_alerte_jours);
    Ok(ok(&v))
}

pub async fn creer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let d = valider(&state, &corps).await?;
        depot::creer(state.base(), &d).await
    }
    .await;
    let cible = match &r {
        Ok(s) => format!("probe:{}", s.id),
        Err(_) => "probe:new".into(),
    };
    journal::noter(
        state.base(),
        &p,
        "probe.create",
        &cible,
        details(&r, &corps),
        &r,
    )
    .await;
    Ok(cree(&r?))
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let d = valider(&state, &corps).await?;
        depot::remplacer(state.base(), id, &d).await
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "probe.update",
        &format!("probe:{id}"),
        details(&r, &corps),
        &r,
    )
    .await;
    Ok(ok(&r?))
}

pub async fn supprimer(State(state): State<AppState>, p: Personne, Path(id): Path<i64>) -> Reponse {
    let r = depot::supprimer(state.base(), id).await;
    let d = match &r {
        Ok(s) => json!({ "url": s.definition.url }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "probe.delete",
        &format!("probe:{id}"),
        d,
        &r,
    )
    .await;
    r?;
    Ok(sans_contenu())
}

pub async fn depuis_routes(State(state): State<AppState>, p: Personne) -> Reponse {
    let r = async {
        let existantes: BTreeSet<String> = depot::lister(state.base())
            .await?
            .into_iter()
            .map(|s| s.definition.url)
            .collect();
        let mut vus = BTreeSet::new();
        let mut creees = vec![];
        for rt in route::lister(state.base()).await? {
            let mut d = Definition::pour(
                format!("https://{}/", rt.definition.domaine),
                Some(rt.definition.service.clone()),
            );
            if d.valider().is_err() || existantes.contains(&d.url) || !vus.insert(d.url.clone()) {
                continue;
            }
            creees.push(depot::creer(state.base(), &d).await?);
        }
        Ok::<_, Erreur>(creees)
    }
    .await;
    let d = match &r {
        Ok(c) => json!({ "created": c.iter().map(|s| &s.definition.url).collect::<Vec<_>>() }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "probe.from_routes", "probe:routes", d, &r).await;
    Ok(ok(&json!({ "created": r? })))
}
