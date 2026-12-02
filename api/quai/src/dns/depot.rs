use std::collections::BTreeMap;

use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::Enregistrement;
use crate::http::Erreur;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenreGere {
    Domaine,
    Acme,
}

impl GenreGere {
    pub fn texte(self) -> &'static str {
        match self {
            GenreGere::Domaine => "domaine",
            GenreGere::Acme => "acme",
        }
    }

    pub fn vue(self) -> &'static str {
        match self {
            GenreGere::Domaine => "domain",
            GenreGere::Acme => "acme",
        }
    }

    fn lire(s: &str) -> Option<Self> {
        [GenreGere::Domaine, GenreGere::Acme]
            .into_iter()
            .find(|g| g.texte() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gere {
    pub zone_id: String,
    pub enregistrement_id: String,
    pub nom: String,
    pub type_dns: String,
    pub genre: GenreGere,
    pub proxied: bool,
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!(
            "SELECT zone_id, enregistrement_id, nom, type, genre, proxied FROM dns_enregistrements ",
            $fin
        )
    };
}

fn ligne(l: &SqliteRow) -> Result<Gere, Erreur> {
    let genre: String = l.get("genre");
    Ok(Gere {
        zone_id: l.get("zone_id"),
        enregistrement_id: l.get("enregistrement_id"),
        nom: l.get("nom"),
        type_dns: l.get("type"),
        genre: GenreGere::lire(&genre).ok_or_else(|| {
            tracing::error!("dns_enregistrements : genre {genre} illisible");
            Erreur::interne()
        })?,
        proxied: l.get::<i64, _>("proxied") == 1,
    })
}

pub async fn marquer(
    base: &SqlitePool,
    zone_id: &str,
    e: &Enregistrement,
    genre: GenreGere,
    proxied: bool,
) -> Result<(), Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO dns_enregistrements (zone_id, enregistrement_id, nom, type, genre, proxied, cree_le, modifie_le)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (zone_id, enregistrement_id) DO UPDATE SET nom = excluded.nom, type = excluded.type,
         genre = excluded.genre, proxied = excluded.proxied, modifie_le = excluded.modifie_le",
    )
    .bind(zone_id)
    .bind(&e.id)
    .bind(&e.nom)
    .bind(e.genre.texte())
    .bind(genre.texte())
    .bind(i64::from(proxied))
    .bind(&maintenant)
    .bind(&maintenant)
    .execute(base)
    .await?;
    Ok(())
}

pub async fn oublier(base: &SqlitePool, zone_id: &str, id: &str) -> Result<(), Erreur> {
    sqlx::query("DELETE FROM dns_enregistrements WHERE zone_id = ? AND enregistrement_id = ?")
        .bind(zone_id)
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

pub async fn par_nom(base: &SqlitePool, nom: &str) -> Result<Vec<Gere>, Erreur> {
    sqlx::query(choisir!("WHERE nom = ? ORDER BY type, enregistrement_id"))
        .bind(nom)
        .fetch_all(base)
        .await?
        .iter()
        .map(ligne)
        .collect()
}

pub async fn de_zone(base: &SqlitePool, zone_id: &str) -> Result<Vec<Gere>, Erreur> {
    sqlx::query(choisir!("WHERE zone_id = ?"))
        .bind(zone_id)
        .fetch_all(base)
        .await?
        .iter()
        .map(ligne)
        .collect()
}

pub async fn proxied(base: &SqlitePool, domaine: &str) -> Result<bool, Erreur> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM dns_enregistrements WHERE nom = ? AND genre = 'domaine' AND proxied = 1",
    )
    .bind(domaine)
    .fetch_one(base)
    .await?;
    Ok(n > 0)
}

pub async fn domaines(base: &SqlitePool) -> Result<BTreeMap<String, bool>, Erreur> {
    let lignes: Vec<(String, i64)> = sqlx::query_as(
        "SELECT nom, max(proxied) FROM dns_enregistrements WHERE genre = 'domaine' GROUP BY nom",
    )
    .fetch_all(base)
    .await?;
    Ok(lignes.into_iter().map(|(n, p)| (n, p == 1)).collect())
}
