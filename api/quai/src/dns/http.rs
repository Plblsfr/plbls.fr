use std::collections::HashMap;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
};
use serde_json::{Value, json};

use super::{
    ENTREE_JETON, FOURNISSEUR, depot, exiger,
    service::{self, CorpsDns},
};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, lire_json, ok, sans_contenu},
    journal,
};

pub async fn etat(State(state): State<AppState>) -> Reponse {
    let ip = state.ip_publique().await;
    let (configure, mut zones, erreur) = match state.fournisseur_dns().await {
        Ok(None) => (false, vec![], None),
        Err(e) => (false, vec![], Some(e.message)),
        Ok(Some(f)) => match f.zones().await {
            Ok(z) => (true, z, None),
            Err(e) => {
                tracing::warn!("fournisseur DNS : {}", e.0);
                (true, vec![], Some(e.0))
            }
        },
    };
    zones.sort_by(|a, b| a.nom.cmp(&b.nom));
    Ok(ok(&json!({
        "provider": FOURNISSEUR,
        "configured": configure,
        "token_key": ENTREE_JETON,
        "ip": ip.vue(),
        "zones": zones,
        "error": erreur,
    })))
}

pub async fn zone(State(state): State<AppState>, Path(nom): Path<String>) -> Reponse {
    let f = exiger(&state).await?;
    let nom = nom.trim().trim_end_matches('.').to_ascii_lowercase();
    let zone = f
        .zones()
        .await?
        .into_iter()
        .find(|z| z.nom == nom)
        .ok_or_else(|| Erreur::introuvable(format!("zone {nom} inconnue du compte Cloudflare")))?;
    let mut enregistrements = f.enregistrements(&zone.id).await?;
    service::trier(&mut enregistrements);
    let geres: HashMap<_, _> = depot::de_zone(state.base(), &zone.id)
        .await?
        .into_iter()
        .map(|g| (g.enregistrement_id, g.genre))
        .collect();
    let services = service::services_par_domaine(&state).await?;
    Ok(ok(&json!({
        "zone": zone,
        "records": enregistrements
            .iter()
            .map(|e| service::vue_enregistrement(e, &geres, &services))
            .collect::<Vec<Value>>(),
    })))
}

pub async fn domaine(
    State(state): State<AppState>,
    Path(domaine): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let proxied = match q.get("proxied").map(String::as_str) {
        None | Some("") => None,
        Some("true") => Some(true),
        Some("false") => Some(false),
        Some(v) => {
            return Err(Erreur::invalide(format!(
                "proxied : true ou false attendu ({v})"
            )));
        }
    };
    Ok(ok(&service::plan(&state, &domaine, proxied).await?))
}

pub async fn appliquer(
    State(state): State<AppState>,
    p: Personne,
    Path(domaine): Path<String>,
    corps: Bytes,
) -> Reponse {
    let c: CorpsDns = match lire_json(&corps) {
        Ok(c) => c,
        Err(e) => {
            let r: Result<(), Erreur> = Err(e.clone());
            journal::noter(
                state.base(),
                &p,
                "dns.upsert",
                &format!("dns:{domaine}"),
                json!({}),
                &r,
            )
            .await;
            return Err(e);
        }
    };
    let (r, _) = service::appliquer(&state, &p, &domaine, c).await;
    Ok(ok(&r?.vue()))
}

pub async fn retirer(
    State(state): State<AppState>,
    p: Personne,
    Path(domaine): Path<String>,
) -> Reponse {
    service::retirer(&state, &p, &domaine).await?;
    Ok(sans_contenu())
}
