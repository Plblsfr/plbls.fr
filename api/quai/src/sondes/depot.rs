use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row, SqlitePool, sqlite::SqliteRow};

use super::{Constat, Definition, EtatSonde, Methode, Sonde, jours_restants};
use crate::http::Erreur;

pub const RETENTION_BRUTE: i64 = 48 * 3600;
pub const RETENTION_HEURES: i64 = 30 * 86_400;

const COLONNES: &str = "id, url, methode, attendu, delai_ms, intervalle, mot_cle, echecs_max, active, service, cree_le, modifie_le, etat, echecs, dernier_le, cert_expire, cert_alerte";

fn date(t: Option<i64>) -> Option<DateTime<Utc>> {
    t.and_then(|t| DateTime::from_timestamp(t, 0))
}

fn sonde(r: &SqliteRow) -> Sonde {
    let cert: Option<i64> = r.get("cert_expire");
    Sonde {
        id: r.get("id"),
        definition: Definition {
            url: r.get("url"),
            method: Methode::lire(r.get::<&str, _>("methode")).unwrap_or(Methode::Get),
            expected_status: r.get("attendu"),
            timeout_ms: r.get("delai_ms"),
            interval_s: r.get("intervalle"),
            keyword: r.get("mot_cle"),
            failures_before_down: r.get("echecs_max"),
            enabled: r.get::<i64, _>("active") == 1,
            service: r.get("service"),
        },
        etat: EtatSonde::lire(r.get::<&str, _>("etat")),
        echecs: r.get("echecs"),
        dernier_le: date(r.get("dernier_le")),
        cert_expire: date(cert),
        cert_jours: cert.map(|c| jours_restants(c, Utc::now().timestamp())),
        cert_alerte: r.get::<i64, _>("cert_alerte") == 1,
        cree_le: r.get("cree_le"),
        modifie_le: r.get("modifie_le"),
    }
}

fn conflit(e: sqlx::Error, url: &str) -> Erreur {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Erreur::conflit("probe_exists", format!("une sonde surveille déjà {url}"))
        }
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => {
            Erreur::invalide("service inconnu")
        }
        _ => e.into(),
    }
}

pub async fn lister(base: &SqlitePool) -> Result<Vec<Sonde>, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM sondes ORDER BY url"
    )))
    .fetch_all(base)
    .await?;
    Ok(r.iter().map(sonde).collect())
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Sonde>, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM sondes WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(base)
    .await?;
    Ok(r.as_ref().map(sonde))
}

pub async fn exiger(base: &SqlitePool, id: i64) -> Result<Sonde, Erreur> {
    lire(base, id)
        .await?
        .ok_or_else(|| Erreur::introuvable(format!("sonde {id} inconnue")))
}

pub async fn creer(base: &SqlitePool, d: &Definition) -> Result<Sonde, Erreur> {
    let maintenant = Utc::now().to_rfc3339();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO sondes (url, methode, attendu, delai_ms, intervalle, mot_cle, echecs_max, active, service, cree_le, modifie_le)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&d.url)
    .bind(d.method.cle())
    .bind(&d.expected_status)
    .bind(d.timeout_ms)
    .bind(d.interval_s)
    .bind(&d.keyword)
    .bind(d.failures_before_down)
    .bind(i64::from(d.enabled))
    .bind(&d.service)
    .bind(&maintenant)
    .bind(&maintenant)
    .fetch_one(base)
    .await
    .map_err(|e| conflit(e, &d.url))?;
    exiger(base, id).await
}

pub async fn remplacer(base: &SqlitePool, id: i64, d: &Definition) -> Result<Sonde, Erreur> {
    let ancienne = exiger(base, id).await?;
    let change = ancienne.definition.url != d.url || ancienne.definition.method != d.method;
    sqlx::query(
        "UPDATE sondes SET url = ?, methode = ?, attendu = ?, delai_ms = ?, intervalle = ?, mot_cle = ?, echecs_max = ?, active = ?, service = ?, modifie_le = ?,
         etat = CASE WHEN ? THEN 'unknown' ELSE etat END, echecs = CASE WHEN ? THEN 0 ELSE echecs END,
         cert_expire = CASE WHEN ? THEN NULL ELSE cert_expire END, cert_alerte = CASE WHEN ? THEN 0 ELSE cert_alerte END
         WHERE id = ?",
    )
    .bind(&d.url)
    .bind(d.method.cle())
    .bind(&d.expected_status)
    .bind(d.timeout_ms)
    .bind(d.interval_s)
    .bind(&d.keyword)
    .bind(d.failures_before_down)
    .bind(i64::from(d.enabled))
    .bind(&d.service)
    .bind(Utc::now().to_rfc3339())
    .bind(change)
    .bind(change)
    .bind(change)
    .bind(change)
    .bind(id)
    .execute(base)
    .await
    .map_err(|e| conflit(e, &d.url))?;
    exiger(base, id).await
}

pub async fn supprimer(base: &SqlitePool, id: i64) -> Result<Sonde, Erreur> {
    let s = exiger(base, id).await?;
    sqlx::query("DELETE FROM sondes WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?;
    Ok(s)
}

pub async fn dues(base: &SqlitePool, maintenant: i64) -> Result<Vec<Sonde>, sqlx::Error> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM sondes WHERE active = 1 AND (dernier_le IS NULL OR dernier_le + intervalle <= ?) ORDER BY id"
    )))
    .bind(maintenant)
    .fetch_all(base)
    .await?;
    Ok(r.iter().map(sonde).collect())
}

pub struct Mise {
    pub etat: EtatSonde,
    pub echecs: i64,
    pub cert_expire: Option<i64>,
    pub cert_alerte: bool,
}

pub async fn noter(
    base: &SqlitePool,
    id: i64,
    le: i64,
    c: &Constat,
    m: &Mise,
) -> Result<(), sqlx::Error> {
    let mut tx = base.begin().await?;
    sqlx::query(
        "INSERT OR REPLACE INTO sondes_resultats (sonde, le, ok, code, duree_ms, erreur) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(le)
    .bind(i64::from(c.ok))
    .bind(c.code.map(i64::from))
    .bind(c.duree_ms)
    .bind(&c.erreur)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO sondes_heures (sonde, debut, total, ok, duree_ms) VALUES (?, ?, 1, ?, ?)
         ON CONFLICT (sonde, debut) DO UPDATE SET total = total + 1, ok = ok + excluded.ok, duree_ms = duree_ms + excluded.duree_ms",
    )
    .bind(id)
    .bind(le - le.rem_euclid(3600))
    .bind(i64::from(c.ok))
    .bind(c.duree_ms)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE sondes SET etat = ?, echecs = ?, dernier_le = ?, cert_expire = ?, cert_alerte = ? WHERE id = ?",
    )
    .bind(m.etat.cle())
    .bind(m.echecs)
    .bind(le)
    .bind(m.cert_expire)
    .bind(i64::from(m.cert_alerte))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub async fn purger(base: &SqlitePool, maintenant: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sondes_resultats WHERE le < ?")
        .bind(maintenant - RETENTION_BRUTE)
        .execute(base)
        .await?;
    sqlx::query("DELETE FROM sondes_heures WHERE debut < ?")
        .bind(maintenant - RETENTION_HEURES)
        .execute(base)
        .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Disponibilite {
    #[serde(rename = "24h")]
    pub jour: Option<f64>,
    #[serde(rename = "7d")]
    pub semaine: Option<f64>,
    #[serde(rename = "30d")]
    pub mois: Option<f64>,
}

async fn part(base: &SqlitePool, id: i64, depuis: i64) -> Result<Option<f64>, sqlx::Error> {
    let (total, ok): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(total), 0), COALESCE(SUM(ok), 0) FROM sondes_heures WHERE sonde = ? AND debut >= ?",
    )
    .bind(id)
    .bind(depuis)
    .fetch_one(base)
    .await?;
    Ok((total > 0).then(|| (ok as f64 * 10_000.0 / total as f64).round() / 100.0))
}

pub async fn disponibilite(
    base: &SqlitePool,
    id: i64,
    maintenant: i64,
) -> Result<Disponibilite, sqlx::Error> {
    let heure = maintenant - maintenant.rem_euclid(3600);
    Ok(Disponibilite {
        jour: part(base, id, heure - 23 * 3600).await?,
        semaine: part(base, id, heure - (7 * 24 - 1) * 3600).await?,
        mois: part(base, id, heure - (30 * 24 - 1) * 3600).await?,
    })
}

pub async fn derniere_duree(base: &SqlitePool, id: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT duree_ms FROM sondes_resultats WHERE sonde = ? ORDER BY le DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(base)
    .await
}

type Controle = (i64, i64, Option<i64>, i64, Option<String>);

pub async fn historique(
    base: &SqlitePool,
    id: i64,
    limite: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    let r: Vec<Controle> = sqlx::query_as(
        "SELECT le, ok, code, duree_ms, erreur FROM sondes_resultats WHERE sonde = ? ORDER BY le DESC LIMIT ?",
    )
    .bind(id)
    .bind(limite)
    .fetch_all(base)
    .await?;
    Ok(r.into_iter()
        .map(|(le, ok, code, duree, erreur)| {
            json!({"at": date(Some(le)), "ok": ok == 1, "status_code": code, "duration_ms": duree, "error": erreur})
        })
        .collect())
}

pub async fn heures(base: &SqlitePool, id: i64) -> Result<Vec<Value>, sqlx::Error> {
    let r: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT debut, total, ok, duree_ms FROM sondes_heures WHERE sonde = ? ORDER BY debut",
    )
    .bind(id)
    .fetch_all(base)
    .await?;
    Ok(r.into_iter()
        .map(|(debut, total, ok, duree)| {
            json!({"start": date(Some(debut)), "checks": total, "ok": ok, "avg_duration_ms": duree / total.max(1)})
        })
        .collect())
}
