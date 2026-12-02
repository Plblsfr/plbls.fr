use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

use crate::http::Erreur;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, FromRow)]
pub struct Ligne {
    pub id: i64,
    #[serde(rename = "from")]
    pub de: String,
    #[serde(rename = "to")]
    pub vers: String,
    pub sub: String,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "started_at")]
    pub debut: String,
    #[serde(rename = "finished_at")]
    pub fin: Option<String>,
    #[serde(rename = "state")]
    pub etat: String,
    #[serde(rename = "step")]
    pub etape: Option<String>,
    pub proxy: Option<String>,
    pub message: Option<String>,
    #[serde(rename = "state_copy")]
    pub copie_etat: Option<String>,
}

fn maintenant() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn interne(e: sqlx::Error) -> Erreur {
    tracing::error!("mises à jour : {e}");
    Erreur::interne()
}

pub async fn creer(
    base: &SqlitePool,
    de: &str,
    vers: &str,
    sub: &str,
    nom: &str,
) -> Result<i64, Erreur> {
    sqlx::query_scalar(
        "INSERT INTO mises_a_jour (de, vers, sub, nom, debut, etat, etape)
         VALUES (?, ?, ?, ?, ?, 'en_cours', 'telechargement') RETURNING id",
    )
    .bind(de)
    .bind(vers)
    .bind(sub)
    .bind(nom)
    .bind(maintenant())
    .fetch_one(base)
    .await
    .map_err(interne)
}

pub async fn etape(base: &SqlitePool, id: i64, etape: &str) {
    let r = sqlx::query("UPDATE mises_a_jour SET etape = ? WHERE id = ?")
        .bind(etape)
        .bind(id)
        .execute(base)
        .await;
    if let Err(e) = r {
        tracing::warn!("mise à jour {id} : étape non enregistrée ({e})");
    }
}

pub async fn copie(base: &SqlitePool, id: i64, chemin: &str) {
    let r = sqlx::query("UPDATE mises_a_jour SET copie_etat = ? WHERE id = ?")
        .bind(chemin)
        .bind(id)
        .execute(base)
        .await;
    if let Err(e) = r {
        tracing::warn!("mise à jour {id} : copie non enregistrée ({e})");
    }
}

pub async fn redemarrage(base: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE mises_a_jour SET etat = 'redemarrage', etape = 'redemarrage' WHERE id = ?")
        .bind(id)
        .execute(base)
        .await
        .map(|_| ())
}

pub async fn terminer(base: &SqlitePool, id: i64, etat: &str, message: Option<&str>) {
    let r = sqlx::query(
        "UPDATE mises_a_jour SET etat = ?, fin = ?, message = coalesce(?, message) WHERE id = ?",
    )
    .bind(etat)
    .bind(maintenant())
    .bind(message)
    .bind(id)
    .execute(base)
    .await;
    if let Err(e) = r {
        tracing::error!("mise à jour {id} : issue {etat} non enregistrée ({e})");
    }
}

pub async fn proxy(base: &SqlitePool, id: i64, issue: &str, message: Option<&str>) {
    let r = sqlx::query(
        "UPDATE mises_a_jour SET proxy = ?, message = coalesce(?, message) WHERE id = ?",
    )
    .bind(issue)
    .bind(message)
    .bind(id)
    .execute(base)
    .await;
    if let Err(e) = r {
        tracing::warn!("mise à jour {id} : issue du proxy non enregistrée ({e})");
    }
}

pub async fn clore_interrompues(base: &SqlitePool, sauf: Option<i64>) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "UPDATE mises_a_jour SET etat = 'echec', fin = ?,
             message = coalesce(message, 'interrompue par l''arrêt de Quai')
         WHERE etat IN ('en_cours', 'redemarrage') AND id IS NOT ?",
    )
    .bind(maintenant())
    .bind(sauf)
    .execute(base)
    .await
    .map(|r| r.rows_affected())
}

pub async fn lister(base: &SqlitePool, limite: i64) -> Result<Vec<Ligne>, Erreur> {
    sqlx::query_as("SELECT * FROM mises_a_jour ORDER BY id DESC LIMIT ?")
        .bind(limite)
        .fetch_all(base)
        .await
        .map_err(interne)
}
