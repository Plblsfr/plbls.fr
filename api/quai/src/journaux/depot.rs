use std::collections::HashMap;

use serde::Serialize;
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool, sqlite::SqliteRow};

use super::{Ligne, analyse::Niveau};
use crate::moteur::Flux;

pub const NS: i64 = 1_000_000_000;
pub const JOUR: i64 = 86_400;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filtres {
    pub depuis: Option<i64>,
    pub jusqu: Option<i64>,
    pub texte: Option<String>,
    pub niveau: Option<Niveau>,
    pub conteneur: Option<String>,
}

impl Filtres {
    pub fn retient(&self, l: &Ligne) -> bool {
        self.depuis.is_none_or(|d| l.t >= d)
            && self.jusqu.is_none_or(|j| l.t <= j)
            && self.niveau.is_none_or(|n| l.niveau.is_some_and(|m| m >= n))
            && self
                .conteneur
                .as_deref()
                .is_none_or(|c| conteneur_vise(c, &l.nom, &l.conteneur))
            && self
                .texte
                .as_deref()
                .is_none_or(|q| l.texte.to_lowercase().contains(&q.to_lowercase()))
    }
}

pub fn conteneur_vise(filtre: &str, nom: &str, id: &str) -> bool {
    filtre == nom || filtre == id || (filtre.len() >= 12 && id.starts_with(filtre))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Curseur {
    pub t: i64,
    pub id: i64,
}

impl Curseur {
    pub fn lire(v: &str) -> Option<Self> {
        let (t, id) = v.split_once(':')?;
        Some(Self {
            t: t.parse().ok()?,
            id: id.parse().ok()?,
        })
    }

    pub fn texte(self) -> String {
        format!("{}:{}", self.t, self.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Retention {
    #[serde(rename = "max_lines")]
    pub lignes_max: i64,
    #[serde(rename = "days")]
    pub jours: i64,
    #[serde(rename = "custom")]
    pub propre: bool,
}

fn ligne(r: &SqliteRow) -> Ligne {
    Ligne {
        id: r.get("id"),
        service: r.get("service"),
        conteneur: r.get("conteneur"),
        nom: r.get("nom"),
        t: r.get("t"),
        flux: Flux::lire(r.get::<&str, _>("flux")),
        niveau: r.get::<Option<i64>, _>("niveau").and_then(Niveau::de_rang),
        texte: r.get("texte"),
    }
}

pub async fn curseur(
    base: &SqlitePool,
    conteneur: &str,
) -> Result<Option<(i64, i64)>, sqlx::Error> {
    sqlx::query_as("SELECT t, n FROM journaux_curseurs WHERE conteneur = ?")
        .bind(conteneur)
        .fetch_optional(base)
        .await
}

pub async fn ajouter(
    base: &SqlitePool,
    lignes: &mut [Ligne],
    curseur: (&str, &str, i64, i64),
) -> Result<(), sqlx::Error> {
    let mut tx = base.begin().await?;
    for l in lignes.iter_mut() {
        l.id = sqlx::query_scalar(
            "INSERT INTO journaux_lignes (service, conteneur, nom, t, flux, niveau, texte) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(&l.service)
        .bind(&l.conteneur)
        .bind(&l.nom)
        .bind(l.t)
        .bind(l.flux.cle())
        .bind(l.niveau.map(Niveau::rang))
        .bind(&l.texte)
        .fetch_one(&mut *tx)
        .await?;
    }
    let (conteneur, service, t, n) = curseur;
    sqlx::query(
        "INSERT INTO journaux_curseurs (conteneur, service, t, n) VALUES (?, ?, ?, ?)
         ON CONFLICT (conteneur) DO UPDATE SET service = excluded.service, t = excluded.t, n = excluded.n",
    )
    .bind(conteneur)
    .bind(service)
    .bind(t)
    .bind(n)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

fn filtrer(q: &mut QueryBuilder<Sqlite>, service: &str, f: &Filtres) {
    q.push(" WHERE service = ").push_bind(service.to_string());
    if let Some(d) = f.depuis {
        q.push(" AND t >= ").push_bind(d);
    }
    if let Some(j) = f.jusqu {
        q.push(" AND t <= ").push_bind(j);
    }
    if let Some(n) = f.niveau {
        q.push(" AND niveau >= ").push_bind(n.rang());
    }
    if let Some(c) = f.conteneur.as_deref() {
        q.push(" AND (nom = ")
            .push_bind(c.to_string())
            .push(" OR conteneur = ")
            .push_bind(c.to_string());
        if c.len() >= 12 {
            q.push(" OR conteneur LIKE ")
                .push_bind(format!("{}%", commun::sql::echapper_like(c)))
                .push(" ESCAPE '\\'");
        }
        q.push(")");
    }
    if let Some(t) = f.texte.as_deref().filter(|t| !t.is_empty()) {
        if t.chars().count() >= 3 {
            q.push(" AND id IN (SELECT rowid FROM journaux_fts WHERE journaux_fts MATCH ")
                .push_bind(format!("\"{}\"", t.replace('"', "\"\"")))
                .push(")");
        } else {
            q.push(" AND texte LIKE ")
                .push_bind(commun::sql::contient(t))
                .push(" ESCAPE '\\'");
        }
    }
}

pub async fn lister(
    base: &SqlitePool,
    service: &str,
    f: &Filtres,
    avant: Option<Curseur>,
    limite: i64,
) -> Result<Vec<Ligne>, sqlx::Error> {
    let mut q = QueryBuilder::new(
        "SELECT id, service, conteneur, nom, t, flux, niveau, texte FROM journaux_lignes",
    );
    filtrer(&mut q, service, f);
    if let Some(c) = avant {
        q.push(" AND (t < ")
            .push_bind(c.t)
            .push(" OR (t = ")
            .push_bind(c.t)
            .push(" AND id < ")
            .push_bind(c.id)
            .push("))");
    }
    q.push(" ORDER BY t DESC, id DESC LIMIT ").push_bind(limite);
    let r: Vec<SqliteRow> = q.build().fetch_all(base).await?;
    Ok(r.iter().map(ligne).collect())
}

pub async fn apres(
    base: &SqlitePool,
    service: &str,
    f: &Filtres,
    id: i64,
    limite: i64,
) -> Result<Vec<Ligne>, sqlx::Error> {
    let mut q = QueryBuilder::new(
        "SELECT id, service, conteneur, nom, t, flux, niveau, texte FROM journaux_lignes",
    );
    filtrer(&mut q, service, f);
    q.push(" AND id > ").push_bind(id);
    q.push(" ORDER BY id DESC LIMIT ").push_bind(limite);
    let r: Vec<SqliteRow> = q.build().fetch_all(base).await?;
    let mut l: Vec<Ligne> = r.iter().map(ligne).collect();
    l.reverse();
    Ok(l)
}

pub async fn retentions(
    base: &SqlitePool,
) -> Result<HashMap<String, (Option<i64>, Option<i64>)>, sqlx::Error> {
    let r: Vec<(String, Option<i64>, Option<i64>)> =
        sqlx::query_as("SELECT service, lignes_max, jours FROM journaux_retention")
            .fetch_all(base)
            .await?;
    Ok(r.into_iter().map(|(s, l, j)| (s, (l, j))).collect())
}

pub async fn retention(
    base: &SqlitePool,
    service: &str,
    defaut: (i64, i64),
) -> Result<Retention, sqlx::Error> {
    let r: Option<(Option<i64>, Option<i64>)> =
        sqlx::query_as("SELECT lignes_max, jours FROM journaux_retention WHERE service = ?")
            .bind(service)
            .fetch_optional(base)
            .await?;
    Ok(Retention {
        lignes_max: r.and_then(|r| r.0).unwrap_or(defaut.0),
        jours: r.and_then(|r| r.1).unwrap_or(defaut.1),
        propre: r.is_some(),
    })
}

pub async fn regler_retention(
    base: &SqlitePool,
    service: &str,
    lignes_max: Option<i64>,
    jours: Option<i64>,
) -> Result<(), sqlx::Error> {
    if lignes_max.is_none() && jours.is_none() {
        sqlx::query("DELETE FROM journaux_retention WHERE service = ?")
            .bind(service)
            .execute(base)
            .await?;
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO journaux_retention (service, lignes_max, jours) VALUES (?, ?, ?)
         ON CONFLICT (service) DO UPDATE SET lignes_max = excluded.lignes_max, jours = excluded.jours",
    )
    .bind(service)
    .bind(lignes_max)
    .bind(jours)
    .execute(base)
    .await?;
    Ok(())
}

pub async fn purger(
    base: &SqlitePool,
    maintenant: i64,
    defaut: (i64, i64),
) -> Result<u64, sqlx::Error> {
    let propres = retentions(base).await?;
    let mut tx = base.begin().await?;
    let mut n =
        sqlx::query("DELETE FROM journaux_lignes WHERE service NOT IN (SELECT nom FROM services)")
            .execute(&mut *tx)
            .await?
            .rows_affected();
    n += sqlx::query(
        "DELETE FROM journaux_lignes WHERE t < ? AND service NOT IN (SELECT service FROM journaux_retention WHERE jours IS NOT NULL)",
    )
    .bind((maintenant - defaut.1 * JOUR) * NS)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    for (service, (_, jours)) in &propres {
        if let Some(j) = jours {
            n += sqlx::query("DELETE FROM journaux_lignes WHERE service = ? AND t < ?")
                .bind(service)
                .bind((maintenant - j * JOUR) * NS)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        }
    }
    let services: Vec<String> = sqlx::query_scalar("SELECT DISTINCT service FROM journaux_lignes")
        .fetch_all(&mut *tx)
        .await?;
    for s in services {
        let max = propres.get(&s).and_then(|r| r.0).unwrap_or(defaut.0);
        n += sqlx::query(
            "DELETE FROM journaux_lignes WHERE id IN (SELECT id FROM journaux_lignes WHERE service = ?1 ORDER BY t DESC, id DESC LIMIT -1 OFFSET ?2)",
        )
        .bind(&s)
        .bind(max)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    let jours_max = propres
        .values()
        .filter_map(|r| r.1)
        .chain([defaut.1])
        .max()
        .unwrap_or(defaut.1);
    sqlx::query("DELETE FROM journaux_curseurs WHERE t < ?")
        .bind((maintenant - jours_max * JOUR) * NS)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(n)
}
