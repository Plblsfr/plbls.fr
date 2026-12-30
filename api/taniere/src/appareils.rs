use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    entree::{self, Empreinte, Entrant},
    etat::AppState,
    http::{bd, corps, cree, erreur, interne, introuvable, invalide, ok, sans_contenu},
    verrou,
};

const POINT: usize = 65;
const NOM_MAX: usize = 80;

struct Defi {
    appareil: String,
    texte: String,
    cree: Instant,
}

#[derive(Default)]
pub struct Defis(Mutex<HashMap<Empreinte, Defi>>);

impl Defis {
    fn poser(&self, session: Empreinte, appareil: String, texte: String, duree: Duration) {
        let mut defis = self.0.lock().unwrap();
        defis.retain(|_, d| d.cree.elapsed() < duree);
        defis.insert(
            session,
            Defi {
                appareil,
                texte,
                cree: Instant::now(),
            },
        );
    }

    fn prendre(&self, session: &Empreinte, appareil: &str, duree: Duration) -> Option<String> {
        let d = self.0.lock().unwrap().remove(session)?;
        (d.appareil == appareil && d.cree.elapsed() < duree).then_some(d.texte)
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct Appareil {
    id: String,
    name: String,
    created_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
}

pub async fn lister(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
) -> Result<Response, Response> {
    let appareils: Vec<Appareil> = sqlx::query_as(
        "SELECT id::text AS id, nom AS name, cree_a AS created_at, utilise_a AS used_at FROM appareils WHERE sub = $1 ORDER BY cree_a DESC",
    )
    .bind(&admin.sub)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&appareils))
}

#[derive(Deserialize)]
struct Nouveau {
    name: String,
    key: String,
}

pub async fn ajouter(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    octets: Bytes,
) -> Result<Response, Response> {
    let n: Nouveau = corps(&octets, "JSON invalide")?;
    let nom = n.name.trim();
    if nom.is_empty() || nom.chars().count() > NOM_MAX {
        return Err(invalide("nom d'appareil invalide"));
    }
    let cle = STANDARD
        .decode(&n.key)
        .ok()
        .filter(|c| c.len() == POINT && c[0] == 4)
        .ok_or_else(|| invalide("clé d'appareil invalide"))?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO appareils (sub, nom, cle) VALUES ($1, $2, $3) RETURNING id::text",
    )
    .bind(&admin.sub)
    .bind(nom)
    .bind(cle)
    .fetch_one(state.pool())
    .await
    .map_err(bd)?;
    tracing::info!(appareil = %id, "appareil ajouté au verrou");
    Ok(cree(&json!({ "id": id })))
}

pub async fn retirer(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let retires = sqlx::query("DELETE FROM appareils WHERE id::text = $1 AND sub = $2")
        .bind(&id)
        .bind(&admin.sub)
        .execute(state.pool())
        .await
        .map_err(bd)?
        .rows_affected();
    if retires == 0 {
        return Err(introuvable());
    }
    tracing::info!(appareil = %id, "appareil retiré du verrou");
    Ok(sans_contenu())
}

async fn cle(state: &AppState, id: &str, sub: &str) -> Result<Vec<u8>, Response> {
    sqlx::query_scalar("SELECT cle FROM appareils WHERE id::text = $1 AND sub = $2")
        .bind(id)
        .bind(sub)
        .fetch_optional(state.pool())
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)
}

fn duree(state: &AppState) -> Duration {
    Duration::from_secs(state.config().defi_secondes)
}

pub async fn defier(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    Path(id): Path<String>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    cle(&state, &id, &admin.sub).await?;
    let session = entree::empreinte(&state, &entetes).ok_or_else(interne)?;
    let mut hasard = [0u8; 32];
    SystemRandom::new()
        .fill(&mut hasard)
        .map_err(|_| interne())?;
    let texte = STANDARD.encode(hasard);
    state
        .defis()
        .poser(session, id, texte.clone(), duree(&state));
    Ok(ok(&json!({ "challenge": texte })))
}

#[derive(Deserialize)]
struct Preuve {
    signature: String,
}

pub async fn ouvrir(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    Path(id): Path<String>,
    entetes: HeaderMap,
    octets: Bytes,
) -> Result<Response, Response> {
    let refus = || {
        erreur(
            StatusCode::FORBIDDEN,
            "device_refused",
            "ce téléphone n'a pas pu ouvrir le verrou",
        )
    };
    let preuve: Preuve = corps(&octets, "JSON invalide")?;
    let cle = cle(&state, &id, &admin.sub).await?;
    let session = entree::empreinte(&state, &entetes).ok_or_else(interne)?;
    let defi = state
        .defis()
        .prendre(&session, &id, duree(&state))
        .ok_or_else(refus)?;
    let signature = STANDARD.decode(&preuve.signature).map_err(|_| refus())?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &cle)
        .verify(defi.as_bytes(), &signature)
        .map_err(|_| {
            tracing::warn!(appareil = %id, "signature d'appareil refusée");
            refus()
        })?;
    sqlx::query("UPDATE appareils SET utilise_a = now() WHERE id::text = $1")
        .bind(&id)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    verrou::deverrouiller(&state, &entetes, &admin);
    tracing::info!(appareil = %id, "Tanière déverrouillée par un téléphone");
    Ok(sans_contenu())
}
