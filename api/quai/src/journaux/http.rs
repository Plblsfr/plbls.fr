use std::{collections::HashMap, convert::Infallible, sync::Arc, time::Duration};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use chrono::Utc;
use futures_util::{StreamExt, stream};
use serde::Deserialize;
use serde_json::json;
use tokio::{sync::broadcast::error::RecvError, time::Instant};

use super::{
    Ligne, PLAGE_JOURS, PLAGE_LIGNES,
    analyse::Niveau,
    depot::{self, Curseur, Filtres, NS},
    rendre,
};
use crate::{
    coffre::masquage::Masque,
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, lire_json, ok},
    journal, services,
};

pub const LIMITE_DEFAUT: i64 = 200;
pub const LIMITE_MAX: i64 = 1000;
pub const HISTORIQUE_SSE: i64 = 100;
pub const DEBIT_SSE: u32 = 200;
const TEXTE_MAX: usize = 200;

type Parametres = Query<HashMap<String, String>>;

pub fn instant(v: &str, nom: &str, maintenant: i64) -> Result<i64, Erreur> {
    let invalide = || {
        Erreur::invalide(format!(
            "{nom} : date RFC 3339, secondes Unix ou durée (30s, 15m, 2h, 7d) attendue"
        ))
    };
    if let Ok(d) = chrono::DateTime::parse_from_rfc3339(v) {
        return d.timestamp_nanos_opt().ok_or_else(invalide);
    }
    if let Ok(s) = v.parse::<i64>() {
        return s.checked_mul(NS).ok_or_else(invalide);
    }
    let unite = match v.chars().last() {
        Some('s') => 1,
        Some('m') => 60,
        Some('h') => 3600,
        Some('d') => 86_400,
        _ => return Err(invalide()),
    };
    let n: i64 = v[..v.len() - 1]
        .parse()
        .ok()
        .filter(|n| *n >= 0 && *n <= 3650 * 86_400)
        .ok_or_else(invalide)?;
    Ok((maintenant - n * unite) * NS)
}

pub fn filtres(q: &HashMap<String, String>) -> Result<Filtres, Erreur> {
    let maintenant = Utc::now().timestamp();
    let texte = q
        .get("q")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    if texte
        .as_ref()
        .is_some_and(|t| t.chars().count() > TEXTE_MAX)
    {
        return Err(Erreur::invalide(format!(
            "q : {TEXTE_MAX} caractères au plus"
        )));
    }
    let niveau = q
        .get("level")
        .filter(|v| !v.is_empty())
        .map(|v| {
            Niveau::lire(v).ok_or_else(|| {
                Erreur::invalide("level : trace, debug, info, warn ou error attendu")
            })
        })
        .transpose()?;
    Ok(Filtres {
        depuis: q
            .get("since")
            .map(|v| instant(v, "since", maintenant))
            .transpose()?,
        jusqu: q
            .get("until")
            .map(|v| instant(v, "until", maintenant))
            .transpose()?,
        texte,
        niveau,
        conteneur: q.get("container").filter(|c| !c.is_empty()).cloned(),
    })
}

fn limite(q: &HashMap<String, String>, cle: &str, defaut: i64) -> Result<i64, Erreur> {
    match q.get(cle) {
        None => Ok(defaut),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| *n >= 0)
            .map(|n| n.min(LIMITE_MAX))
            .ok_or_else(|| Erreur::invalide(format!("{cle} : entier positif attendu"))),
    }
}

pub async fn lister(
    State(state): State<AppState>,
    Path(nom): Path<String>,
    Query(q): Parametres,
) -> Reponse {
    services::depot::exiger(state.base(), &nom).await?;
    let f = filtres(&q)?;
    let n = limite(&q, "limit", LIMITE_DEFAUT)?.max(1);
    let avant = q
        .get("before")
        .map(|v| Curseur::lire(v).ok_or_else(|| Erreur::invalide("before : curseur invalide")))
        .transpose()?;
    let mut lignes = depot::lister(state.base(), &nom, &f, avant, n + 1).await?;
    let suivant = if lignes.len() as i64 > n {
        lignes.truncate(n as usize);
        lignes.last().map(|l| Curseur { t: l.t, id: l.id }.texte())
    } else {
        None
    };
    let masque = Masque::du_coffre(&state).await.unwrap_or_default();
    let c = state.config();
    let retention = depot::retention(state.base(), &nom, (c.logs_lignes_max, c.logs_jours)).await?;
    Ok(ok(&json!({
        "service": nom,
        "lines": lignes.iter().map(|l| rendre(l, &masque)).collect::<Vec<_>>(),
        "next": suivant,
        "retention": retention,
    })))
}

fn evenement(l: &Ligne, m: &Masque) -> Event {
    Event::default()
        .id(l.id.to_string())
        .event("line")
        .data(rendre(l, m).to_string())
}

fn perdues(n: u64) -> Event {
    Event::default()
        .event("dropped")
        .data(json!({ "count": n }).to_string())
}

struct Direct {
    state: AppState,
    service: String,
    filtres: Filtres,
    rx: tokio::sync::broadcast::Receiver<Arc<Ligne>>,
    dernier: i64,
    fenetre: Instant,
    envoyees: u32,
    perdues: u64,
}

async fn suivant(mut d: Direct) -> Option<(Vec<Event>, Direct)> {
    loop {
        let l = match d.rx.recv().await {
            Ok(l) => l,
            Err(RecvError::Lagged(n)) => {
                d.perdues += n;
                continue;
            }
            Err(RecvError::Closed) => return None,
        };
        if l.service != d.service || l.id <= d.dernier || !d.filtres.retient(&l) {
            continue;
        }
        d.dernier = l.id;
        if d.fenetre.elapsed() >= Duration::from_secs(1) {
            d.fenetre = Instant::now();
            d.envoyees = 0;
        }
        if d.envoyees >= DEBIT_SSE {
            d.perdues += 1;
            continue;
        }
        d.envoyees += 1;
        let mut evenements = vec![];
        if d.perdues > 0 {
            evenements.push(perdues(std::mem::take(&mut d.perdues)));
        }
        let m = d.state.journaux().masque(&d.state).await;
        evenements.push(evenement(&l, &m));
        return Some((evenements, d));
    }
}

pub async fn suivre(
    State(state): State<AppState>,
    Path(nom): Path<String>,
    entetes: HeaderMap,
    Query(q): Parametres,
) -> Result<Response, Erreur> {
    services::depot::exiger(state.base(), &nom).await?;
    let f = filtres(&q)?;
    let rx = state.journaux().abonner();
    let reprise = entetes
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok());
    let passes = match reprise {
        Some(id) => depot::apres(state.base(), &nom, &f, id, LIMITE_MAX).await?,
        None => {
            let n = limite(&q, "tail", HISTORIQUE_SSE)?;
            let mut l = depot::lister(state.base(), &nom, &f, None, n).await?;
            l.reverse();
            l
        }
    };
    let dernier = passes.iter().map(|l| l.id).max().or(reprise).unwrap_or(0);
    let masque = state.journaux().masque(&state).await;
    let historique = stream::iter(
        passes
            .iter()
            .map(|l| evenement(l, &masque))
            .collect::<Vec<_>>(),
    );
    let direct = Direct {
        state: state.clone(),
        service: nom,
        filtres: Filtres {
            depuis: None,
            jusqu: None,
            ..f
        },
        rx,
        dernier,
        fenetre: Instant::now(),
        envoyees: 0,
        perdues: 0,
    };
    let en_direct = stream::unfold(direct, suivant).flat_map(stream::iter);
    let flux = historique.chain(en_direct).map(Ok::<_, Infallible>);
    let mut r = Sse::new(flux)
        .keep_alive(KeepAlive::default())
        .into_response();
    r.headers_mut()
        .insert("cache-control", "no-store".parse().expect("en-tête"));
    r.headers_mut()
        .insert("x-accel-buffering", "no".parse().expect("en-tête"));
    Ok(r)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NouvelleRetention {
    #[serde(default)]
    max_lines: Option<i64>,
    #[serde(default)]
    days: Option<i64>,
}

fn dans(v: Option<i64>, plage: (i64, i64), cle: &str) -> Result<(), Erreur> {
    match v {
        Some(n) if !(plage.0..=plage.1).contains(&n) => Err(Erreur::invalide(format!(
            "{cle} : de {} à {}",
            plage.0, plage.1
        ))),
        _ => Ok(()),
    }
}

pub async fn regler_retention(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let n: NouvelleRetention = lire_json(&corps)?;
        dans(n.max_lines, PLAGE_LIGNES, "max_lines")?;
        dans(n.days, PLAGE_JOURS, "days")?;
        services::depot::exiger(state.base(), &nom).await?;
        depot::regler_retention(state.base(), &nom, n.max_lines, n.days).await?;
        let c = state.config();
        Ok(depot::retention(state.base(), &nom, (c.logs_lignes_max, c.logs_jours)).await?)
    }
    .await;
    let details = match &r {
        Ok(rt) => json!({ "max_lines": rt.lignes_max, "days": rt.jours, "custom": rt.propre }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "logs.retention",
        &format!("service:{nom}"),
        details,
        &r,
    )
    .await;
    let rt = r?;
    super::purger(&state).await;
    Ok(ok(&json!({ "service": nom, "retention": rt })))
}
