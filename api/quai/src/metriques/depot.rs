use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{Row, SqlitePool};

use super::evenements::{Evenement, GenreEvenement};
use crate::http::Erreur;

pub const RETENTION_MINUTES: i64 = 48 * 3600;
pub const RETENTION_HEURES: i64 = 30 * 86400;
pub const RETENTION_EVENEMENTS: i64 = 30 * 86400;

const AJOUT_MINUTE: &str = "INSERT INTO metriques_minute (cible, serie, debut, moyenne, maximum, n) VALUES (?, ?, ?, ?, ?, 1)
    ON CONFLICT (cible, serie, debut) DO UPDATE SET moyenne = (moyenne * n + excluded.moyenne) / (n + 1), maximum = max(maximum, excluded.maximum), n = n + 1";
const AJOUT_HEURE: &str = "INSERT INTO metriques_heure (cible, serie, debut, moyenne, maximum, n) VALUES (?, ?, ?, ?, ?, 1)
    ON CONFLICT (cible, serie, debut) DO UPDATE SET moyenne = (moyenne * n + excluded.moyenne) / (n + 1), maximum = max(maximum, excluded.maximum), n = n + 1";
const SERIES_MINUTE: &str = "SELECT serie, (debut / ?) * ? AS t, SUM(moyenne * n) / SUM(n) AS moyenne, MAX(maximum) AS maximum
    FROM metriques_minute WHERE cible = ? AND debut > ? GROUP BY serie, t ORDER BY serie, t";
const SERIES_HEURE: &str = "SELECT serie, (debut / ?) * ? AS t, SUM(moyenne * n) / SUM(n) AS moyenne, MAX(maximum) AS maximum
    FROM metriques_heure WHERE cible = ? AND debut > ? GROUP BY serie, t ORDER BY serie, t";

#[derive(Clone, Debug, PartialEq)]
pub struct Mesure {
    pub cible: String,
    pub serie: String,
    pub valeur: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Minute,
    Heure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plage {
    pub nom: &'static str,
    pub duree: i64,
    pub pas: i64,
    pub table: Table,
}

pub const PLAGES: [Plage; 6] = [
    Plage {
        nom: "1h",
        duree: 3600,
        pas: 60,
        table: Table::Minute,
    },
    Plage {
        nom: "6h",
        duree: 6 * 3600,
        pas: 60,
        table: Table::Minute,
    },
    Plage {
        nom: "24h",
        duree: 86400,
        pas: 300,
        table: Table::Minute,
    },
    Plage {
        nom: "48h",
        duree: 2 * 86400,
        pas: 600,
        table: Table::Minute,
    },
    Plage {
        nom: "7d",
        duree: 7 * 86400,
        pas: 3600,
        table: Table::Heure,
    },
    Plage {
        nom: "30d",
        duree: 30 * 86400,
        pas: 3 * 3600,
        table: Table::Heure,
    },
];

pub fn plage(v: Option<&str>) -> Result<Plage, Erreur> {
    let v = v.unwrap_or("1h");
    PLAGES.into_iter().find(|p| p.nom == v).ok_or_else(|| {
        Erreur::invalide(format!(
            "range : {} attendu",
            PLAGES.map(|p| p.nom).join(", ")
        ))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Point {
    pub t: i64,
    #[serde(rename = "avg")]
    pub moyenne: f64,
    #[serde(rename = "max")]
    pub maximum: f64,
}

pub type Series = BTreeMap<String, Vec<Point>>;

pub async fn enregistrer(
    base: &SqlitePool,
    le: i64,
    mesures: &[Mesure],
    evenements: &[Evenement],
) -> Result<(), sqlx::Error> {
    let mut tx = base.begin().await?;
    for (requete, pas) in [(AJOUT_MINUTE, 60), (AJOUT_HEURE, 3600)] {
        let debut = le - le.rem_euclid(pas);
        for m in mesures.iter().filter(|m| m.valeur.is_finite()) {
            sqlx::query(requete)
                .bind(&m.cible)
                .bind(&m.serie)
                .bind(debut)
                .bind(m.valeur)
                .bind(m.valeur)
                .execute(&mut *tx)
                .await?;
        }
    }
    for e in evenements {
        sqlx::query("INSERT INTO surveillance_evenements (le, genre, cible, conteneur, mesure, valeur, seuil, message) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(e.le.timestamp())
            .bind(e.genre.cle())
            .bind(&e.cible)
            .bind(&e.conteneur)
            .bind(&e.mesure)
            .bind(e.valeur)
            .bind(e.seuil)
            .bind(&e.message)
            .execute(&mut *tx)
            .await?;
    }
    purger(&mut tx, le).await?;
    tx.commit().await
}

async fn purger(tx: &mut sqlx::SqliteConnection, le: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM metriques_minute WHERE debut < ?")
        .bind(le - RETENTION_MINUTES)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM metriques_heure WHERE debut < ?")
        .bind(le - RETENTION_HEURES)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM surveillance_evenements WHERE le < ?")
        .bind(le - RETENTION_EVENEMENTS)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub async fn series(
    base: &SqlitePool,
    cible: &str,
    p: Plage,
    maintenant: i64,
) -> Result<Series, sqlx::Error> {
    let requete = match p.table {
        Table::Minute => SERIES_MINUTE,
        Table::Heure => SERIES_HEURE,
    };
    let lignes = sqlx::query(requete)
        .bind(p.pas)
        .bind(p.pas)
        .bind(cible)
        .bind(maintenant - p.duree)
        .fetch_all(base)
        .await?;
    let mut s = Series::new();
    for l in lignes {
        s.entry(l.try_get("serie")?).or_default().push(Point {
            t: l.try_get("t")?,
            moyenne: l.try_get("moyenne")?,
            maximum: l.try_get("maximum")?,
        });
    }
    Ok(s)
}

fn evenement(l: &sqlx::sqlite::SqliteRow) -> Result<Option<Evenement>, sqlx::Error> {
    let genre: String = l.try_get("genre")?;
    let Some(genre) = GenreEvenement::lire(&genre) else {
        return Ok(None);
    };
    Ok(Some(Evenement {
        le: DateTime::<Utc>::from_timestamp(l.try_get("le")?, 0).unwrap_or_default(),
        genre,
        cible: l.try_get("cible")?,
        conteneur: l.try_get("conteneur")?,
        mesure: l.try_get("mesure")?,
        valeur: l.try_get("valeur")?,
        seuil: l.try_get("seuil")?,
        message: l.try_get("message")?,
    }))
}

pub async fn evenements(
    base: &SqlitePool,
    cible: &str,
    limite: i64,
) -> Result<Vec<Evenement>, sqlx::Error> {
    let lignes = sqlx::query(
        "SELECT * FROM surveillance_evenements WHERE cible = ? ORDER BY le DESC, id DESC LIMIT ?",
    )
    .bind(cible)
    .bind(limite)
    .fetch_all(base)
    .await?;
    let mut r = vec![];
    for l in &lignes {
        r.extend(evenement(l)?);
    }
    Ok(r)
}

pub async fn recents(base: &SqlitePool, limite: i64) -> Result<Vec<Evenement>, sqlx::Error> {
    let lignes =
        sqlx::query("SELECT * FROM surveillance_evenements ORDER BY le DESC, id DESC LIMIT ?")
            .bind(limite)
            .fetch_all(base)
            .await?;
    let mut r = vec![];
    for l in &lignes {
        r.extend(evenement(l)?);
    }
    Ok(r)
}

pub async fn dernier(
    base: &SqlitePool,
    cible: &str,
    genre: GenreEvenement,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    let le: Option<i64> = sqlx::query_scalar(
        "SELECT max(le) FROM surveillance_evenements WHERE cible = ? AND genre = ?",
    )
    .bind(cible)
    .bind(genre.cle())
    .fetch_one(base)
    .await?;
    Ok(le.and_then(|t| DateTime::<Utc>::from_timestamp(t, 0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(cible: &str, serie: &str, valeur: f64) -> Mesure {
        Mesure {
            cible: cible.into(),
            serie: serie.into(),
            valeur,
        }
    }

    async fn compte(base: &SqlitePool, table: &str) -> i64 {
        let q = match table {
            "minute" => "SELECT count(*) FROM metriques_minute",
            "heure" => "SELECT count(*) FROM metriques_heure",
            _ => "SELECT count(*) FROM surveillance_evenements",
        };
        sqlx::query_scalar(q).fetch_one(base).await.unwrap()
    }

    #[test]
    fn plages_et_resolution() {
        assert_eq!(plage(None).unwrap().nom, "1h");
        assert_eq!(plage(Some("24h")).unwrap().pas, 300);
        assert_eq!(plage(Some("7d")).unwrap().table, Table::Heure);
        let e = plage(Some("2h")).unwrap_err();
        assert!(
            e.message.contains("1h, 6h, 24h, 48h, 7d, 30d"),
            "{}",
            e.message
        );
        for p in PLAGES {
            assert!(p.duree / p.pas <= 360, "{}", p.nom);
        }
    }

    #[tokio::test]
    async fn agregation_par_minute_et_par_heure() {
        let base = crate::base::memoire().await;
        let t0: i64 = 1_800_000_000;
        for (dt, v) in [(0, 10.0), (10, 20.0), (20, 60.0), (60, 5.0), (70, 15.0)] {
            enregistrer(
                &base,
                t0 + dt,
                &[m("host", "cpu_percent", v), m("host", "nan", f64::NAN)],
                &[],
            )
            .await
            .unwrap();
        }
        let s = series(&base, "host", plage(Some("1h")).unwrap(), t0 + 80)
            .await
            .unwrap();
        assert_eq!(s.keys().collect::<Vec<_>>(), ["cpu_percent"]);
        assert_eq!(
            s["cpu_percent"],
            [
                Point {
                    t: t0,
                    moyenne: 30.0,
                    maximum: 60.0
                },
                Point {
                    t: t0 + 60,
                    moyenne: 10.0,
                    maximum: 15.0
                },
            ]
        );
        let s = series(&base, "host", plage(Some("24h")).unwrap(), t0 + 80)
            .await
            .unwrap();
        assert_eq!(
            s["cpu_percent"],
            [Point {
                t: t0,
                moyenne: 22.0,
                maximum: 60.0
            }]
        );
        let s = series(&base, "host", plage(Some("7d")).unwrap(), t0 + 80)
            .await
            .unwrap();
        assert_eq!(
            s["cpu_percent"],
            [Point {
                t: t0,
                moyenne: 22.0,
                maximum: 60.0
            }]
        );
        assert!(
            series(&base, "service:web", plage(None).unwrap(), t0)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            series(&base, "host", plage(None).unwrap(), t0 + 7200)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn purge_selon_les_retentions() {
        let base = crate::base::memoire().await;
        let t0 = 1_800_000_000;
        let e = Evenement {
            le: DateTime::<Utc>::from_timestamp(t0, 0).unwrap(),
            genre: GenreEvenement::Oom,
            cible: "service:web".into(),
            conteneur: Some("quai-web".into()),
            mesure: None,
            valeur: None,
            seuil: None,
            message: "OOM".into(),
        };
        enregistrer(
            &base,
            t0,
            &[m("host", "cpu_percent", 1.0)],
            std::slice::from_ref(&e),
        )
        .await
        .unwrap();
        assert_eq!(
            evenements(&base, "service:web", 10).await.unwrap(),
            std::slice::from_ref(&e)
        );
        assert_eq!(recents(&base, 10).await.unwrap(), std::slice::from_ref(&e));
        assert!(evenements(&base, "host", 10).await.unwrap().is_empty());
        assert_eq!(
            dernier(&base, "service:web", GenreEvenement::Oom)
                .await
                .unwrap(),
            Some(e.le)
        );
        assert_eq!(
            dernier(&base, "service:web", GenreEvenement::Redemarrage)
                .await
                .unwrap(),
            None
        );
        enregistrer(&base, t0 + RETENTION_MINUTES - 60, &[], &[])
            .await
            .unwrap();
        assert_eq!(
            (compte(&base, "minute").await, compte(&base, "heure").await),
            (1, 1)
        );
        enregistrer(&base, t0 + RETENTION_MINUTES + 60, &[], &[])
            .await
            .unwrap();
        assert_eq!(
            (compte(&base, "minute").await, compte(&base, "heure").await),
            (0, 1)
        );
        assert_eq!(compte(&base, "evenements").await, 1);
        enregistrer(&base, t0 + RETENTION_HEURES + 3600, &[], &[])
            .await
            .unwrap();
        assert_eq!(
            (
                compte(&base, "heure").await,
                compte(&base, "evenements").await
            ),
            (0, 0)
        );
    }
}
