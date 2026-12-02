use axum::http::StatusCode;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{Row, SqlitePool};
use zeroize::Zeroizing;

use super::{ConfigS3, Depot, ErreurDepot, ErreurStockage};
use crate::{coffre::chiffrement::Coffre, etat::AppState, http::Erreur};

const DOMAINE: &[u8] = b"quai:sauvegarde:destination";
const DOMAINE_SECRET: &[u8] = b"secret_access_key";
const DOMAINE_CLE: &[u8] = b"backup_key";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Destination {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    #[serde(rename = "prefix")]
    pub prefixe: String,
    pub access_key_id: String,
    #[serde(rename = "key_fingerprint")]
    pub empreinte: String,
    #[serde(rename = "storage_size")]
    pub occupation: Option<i64>,
    #[serde(rename = "storage_measured_at")]
    pub occupation_le: Option<String>,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

pub fn vue(d: Option<&Destination>) -> Value {
    match d {
        Some(d) => {
            let mut v = json!(d);
            v["configured"] = json!(true);
            v
        }
        None => json!({
            "configured": false, "endpoint": null, "region": null, "bucket": null, "prefix": null,
            "access_key_id": null, "key_fingerprint": null, "storage_size": null,
            "storage_measured_at": null, "updated_at": null,
        }),
    }
}

pub fn non_configuree() -> Erreur {
    Erreur::conflit(
        "backup_not_configured",
        "destination des sauvegardes non configurée",
    )
}

pub fn erreur_stockage(e: &ErreurStockage) -> Erreur {
    match e {
        ErreurStockage::Refuse(_) => {
            Erreur::new(StatusCode::BAD_REQUEST, "storage_denied", e.to_string())
        }
        ErreurStockage::Indisponible(_) => Erreur::new(
            StatusCode::BAD_GATEWAY,
            "storage_unavailable",
            e.to_string(),
        ),
        ErreurStockage::Introuvable(_) | ErreurStockage::Invalide(_) => {
            Erreur::invalide(e.to_string())
        }
    }
}

pub fn erreur_depot(e: ErreurDepot) -> Erreur {
    match e {
        ErreurDepot::Stockage(s) => erreur_stockage(&s),
        ErreurDepot::CleIncorrecte => Erreur::conflit("backup_key_mismatch", e.to_string()),
        ErreurDepot::NonInitialise => Erreur::conflit("backup_not_initialized", e.to_string()),
        ErreurDepot::Introuvable(m) => Erreur::introuvable(m),
        ErreurDepot::Invalide(m) => Erreur::invalide(m),
        ErreurDepot::Corrompu(_) => Erreur::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "backup_corrupted",
            e.to_string(),
        ),
        ErreurDepot::Fichier(m) => {
            tracing::error!("sauvegarde : {m}");
            Erreur::interne()
        }
    }
}

pub fn coffre(state: &AppState) -> Result<&Coffre, Erreur> {
    state
        .coffre()
        .ok_or_else(crate::coffre::injection::indisponible)
}

pub fn sceller_secret(c: &Coffre, secret: &str) -> Vec<u8> {
    c.sceller(
        &[DOMAINE, DOMAINE_SECRET],
        DOMAINE_SECRET,
        secret.as_bytes(),
    )
}

pub fn sceller_cle(c: &Coffre, cle: &[u8; 32]) -> Vec<u8> {
    c.sceller(&[DOMAINE, DOMAINE_CLE], DOMAINE_CLE, cle)
}

fn illisible(quoi: &str) -> Erreur {
    tracing::error!("sauvegarde : {quoi} de la destination illisible");
    Erreur::interne()
}

pub fn ouvrir_secret(c: &Coffre, scelle: &[u8]) -> Result<Zeroizing<String>, Erreur> {
    let clair = c
        .ouvrir(&[DOMAINE, DOMAINE_SECRET], DOMAINE_SECRET, scelle)
        .map_err(|_| illisible("secret"))?;
    let texte = std::str::from_utf8(&clair).map_err(|_| illisible("secret"))?;
    Ok(Zeroizing::new(texte.to_string()))
}

pub fn ouvrir_cle(c: &Coffre, scelle: &[u8]) -> Result<Zeroizing<[u8; 32]>, Erreur> {
    let clair = c
        .ouvrir(&[DOMAINE, DOMAINE_CLE], DOMAINE_CLE, scelle)
        .map_err(|_| illisible("clé"))?;
    let mut cle = Zeroizing::new([0u8; 32]);
    if clair.len() != 32 {
        return Err(illisible("clé"));
    }
    cle.copy_from_slice(&clair);
    Ok(cle)
}

pub async fn lire(base: &SqlitePool) -> Result<Option<Destination>, Erreur> {
    let l = sqlx::query(
        "SELECT endpoint, region, bucket, prefixe, access_key_id, empreinte_cle, occupation, occupation_le, modifie_le
         FROM sauvegarde_destination WHERE id = 1",
    )
    .fetch_optional(base)
    .await?;
    Ok(l.map(|l| Destination {
        endpoint: l.get("endpoint"),
        region: l.get("region"),
        bucket: l.get("bucket"),
        prefixe: l.get("prefixe"),
        access_key_id: l.get("access_key_id"),
        empreinte: l.get("empreinte_cle"),
        occupation: l.get("occupation"),
        occupation_le: l.get("occupation_le"),
        modifie_le: l.get("modifie_le"),
    }))
}

pub struct Scelles {
    pub secret: Vec<u8>,
    pub cle: Vec<u8>,
}

pub async fn scelles(base: &SqlitePool) -> Result<Option<Scelles>, Erreur> {
    let l: Option<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT secret_chiffre, cle_chiffree FROM sauvegarde_destination WHERE id = 1",
    )
    .fetch_optional(base)
    .await?;
    Ok(l.map(|(secret, cle)| Scelles { secret, cle }))
}

pub fn config_s3(d: &Destination, secret: Zeroizing<String>) -> ConfigS3 {
    ConfigS3 {
        endpoint: d.endpoint.clone(),
        region: d.region.clone(),
        bucket: d.bucket.clone(),
        access_key_id: d.access_key_id.clone(),
        secret_access_key: secret,
    }
}

pub fn construire(
    state: &AppState,
    c: ConfigS3,
    prefixe: &str,
    cle: Zeroizing<[u8; 32]>,
) -> Result<Depot, Erreur> {
    let stockage = state
        .sauvegardes()
        .stockage(c)
        .map_err(|e| erreur_stockage(&e))?;
    Depot::new(stockage, prefixe, cle).map_err(erreur_depot)
}

pub async fn ouvrir(state: &AppState) -> Result<Depot, Erreur> {
    let k = coffre(state)?;
    let (Some(d), Some(s)) = (lire(state.base()).await?, scelles(state.base()).await?) else {
        return Err(non_configuree());
    };
    let secret = ouvrir_secret(k, &s.secret)?;
    let cle = ouvrir_cle(k, &s.cle)?;
    construire(state, config_s3(&d, secret), &d.prefixe, cle)
}

pub async fn cle(state: &AppState) -> Result<(Zeroizing<[u8; 32]>, String), Erreur> {
    let k = coffre(state)?;
    let (Some(d), Some(s)) = (lire(state.base()).await?, scelles(state.base()).await?) else {
        return Err(non_configuree());
    };
    Ok((ouvrir_cle(k, &s.cle)?, d.empreinte))
}

pub struct Enregistrement<'a> {
    pub d: &'a Destination,
    pub secret: Vec<u8>,
    pub cle: Vec<u8>,
}

pub async fn enregistrer(base: &SqlitePool, e: Enregistrement<'_>) -> Result<(), Erreur> {
    sqlx::query(
        "INSERT INTO sauvegarde_destination (id, endpoint, region, bucket, prefixe, access_key_id, secret_chiffre, cle_chiffree, empreinte_cle, occupation, occupation_le, modifie_le)
         VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (id) DO UPDATE SET endpoint = excluded.endpoint, region = excluded.region, bucket = excluded.bucket,
           prefixe = excluded.prefixe, access_key_id = excluded.access_key_id, secret_chiffre = excluded.secret_chiffre,
           cle_chiffree = excluded.cle_chiffree, empreinte_cle = excluded.empreinte_cle, occupation = excluded.occupation,
           occupation_le = excluded.occupation_le, modifie_le = excluded.modifie_le",
    )
    .bind(&e.d.endpoint)
    .bind(&e.d.region)
    .bind(&e.d.bucket)
    .bind(&e.d.prefixe)
    .bind(&e.d.access_key_id)
    .bind(e.secret)
    .bind(e.cle)
    .bind(&e.d.empreinte)
    .bind(e.d.occupation)
    .bind(&e.d.occupation_le)
    .bind(&e.d.modifie_le)
    .execute(base)
    .await?;
    Ok(())
}

pub async fn mesurer(state: &AppState, depot: &Depot) {
    match depot.occupation().await {
        Ok(n) => {
            let r = sqlx::query(
                "UPDATE sauvegarde_destination SET occupation = ?, occupation_le = ? WHERE id = 1",
            )
            .bind(i64::try_from(n).unwrap_or(i64::MAX))
            .bind(chrono::Utc::now().to_rfc3339())
            .execute(state.base())
            .await;
            if let Err(e) = r {
                tracing::warn!("occupation du dépôt non notée : {e}");
            }
        }
        Err(e) => tracing::warn!("occupation du dépôt non mesurée : {e}"),
    }
}
