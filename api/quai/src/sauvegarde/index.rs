use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::{Genre, Manifeste, Resume};
use crate::http::Erreur;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum EtatVerification {
    #[serde(rename = "unverified")]
    NonVerifie,
    #[serde(rename = "verified")]
    Verifie,
    #[serde(rename = "failed")]
    Echec,
}

impl EtatVerification {
    pub fn texte(self) -> &'static str {
        match self {
            EtatVerification::NonVerifie => "non_verifie",
            EtatVerification::Verifie => "verifie",
            EtatVerification::Echec => "echec",
        }
    }

    fn lire(v: &str) -> Self {
        match v {
            "verifie" => EtatVerification::Verifie,
            "echec" => EtatVerification::Echec,
            _ => EtatVerification::NonVerifie,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementIndex {
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "kind")]
    pub genre: Genre,
    #[serde(rename = "size")]
    pub taille: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Instantane {
    pub id: String,
    #[serde(rename = "target")]
    pub cible: String,
    pub date: String,
    #[serde(rename = "total_size")]
    pub taille_totale: i64,
    #[serde(rename = "uploaded_size")]
    pub taille_envoyee: i64,
    pub elements: Vec<ElementIndex>,
    pub verification: EtatVerification,
    #[serde(rename = "verified_at")]
    pub verifie_le: Option<String>,
    #[serde(rename = "verification_message")]
    pub message: Option<String>,
}

impl Instantane {
    pub fn element(&self, nom: &str) -> Option<&ElementIndex> {
        self.elements.iter().find(|e| e.nom == nom)
    }
}

pub struct Ajout {
    pub cible: String,
    pub id: String,
    pub date: DateTime<Utc>,
    pub taille_totale: u64,
    pub taille_envoyee: u64,
    pub elements: Vec<ElementIndex>,
}

impl From<&Resume> for Ajout {
    fn from(r: &Resume) -> Self {
        Self {
            cible: r.cible.clone(),
            id: r.id.clone(),
            date: r.date,
            taille_totale: r.taille_totale,
            taille_envoyee: r.taille_envoyee,
            elements: r
                .elements
                .iter()
                .map(|e| ElementIndex {
                    nom: e.nom.clone(),
                    genre: e.genre,
                    taille: e.taille,
                })
                .collect(),
        }
    }
}

impl From<&Manifeste> for Ajout {
    fn from(m: &Manifeste) -> Self {
        Self {
            cible: m.cible.clone(),
            id: m.id.clone(),
            date: m.date,
            taille_totale: m.taille_totale,
            taille_envoyee: m.taille_envoyee,
            elements: m
                .elements
                .iter()
                .map(|e| ElementIndex {
                    nom: e.nom.clone(),
                    genre: e.genre,
                    taille: e.taille,
                })
                .collect(),
        }
    }
}

type Verif = (EtatVerification, Option<String>, Option<String>);

fn entier(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT cible, id, date, taille_totale, taille_envoyee, elements, verification, verifie_le, message FROM sauvegarde_instantanes ", $fin)
    };
}

fn ligne(l: &SqliteRow) -> Instantane {
    Instantane {
        id: l.get("id"),
        cible: l.get("cible"),
        date: l.get("date"),
        taille_totale: l.get("taille_totale"),
        taille_envoyee: l.get("taille_envoyee"),
        elements: serde_json::from_str(l.get("elements")).unwrap_or_default(),
        verification: EtatVerification::lire(l.get("verification")),
        verifie_le: l.get("verifie_le"),
        message: l.get("message"),
    }
}

async fn inserer_sur(
    c: &mut sqlx::SqliteConnection,
    a: &Ajout,
    verification: Verif,
) -> Result<(), Erreur> {
    sqlx::query(
        "INSERT OR REPLACE INTO sauvegarde_instantanes (cible, id, date, taille_totale, taille_envoyee, elements, verification, verifie_le, message)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&a.cible)
    .bind(&a.id)
    .bind(a.date.to_rfc3339())
    .bind(entier(a.taille_totale))
    .bind(entier(a.taille_envoyee))
    .bind(serde_json::to_string(&a.elements).expect("éléments JSON"))
    .bind(verification.0.texte())
    .bind(verification.1)
    .bind(verification.2)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn inserer(base: &SqlitePool, a: &Ajout) -> Result<(), Erreur> {
    let mut c = base.acquire().await?;
    inserer_sur(&mut c, a, (EtatVerification::NonVerifie, None, None)).await
}

pub async fn lister(base: &SqlitePool, cible: Option<&str>) -> Result<Vec<Instantane>, Erreur> {
    Ok(sqlx::query(choisir!(
        "WHERE (? IS NULL OR cible = ?) ORDER BY date DESC, id DESC"
    ))
    .bind(cible)
    .bind(cible)
    .fetch_all(base)
    .await?
    .iter()
    .map(ligne)
    .collect())
}

pub async fn lire(base: &SqlitePool, id: &str) -> Result<Option<Instantane>, Erreur> {
    Ok(sqlx::query(choisir!("WHERE id = ? ORDER BY cible LIMIT 1"))
        .bind(id)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne))
}

pub fn introuvable(id: &str) -> Erreur {
    Erreur::introuvable(format!("instantané {id} inconnu"))
}

pub async fn exiger(base: &SqlitePool, id: &str) -> Result<Instantane, Erreur> {
    lire(base, id).await?.ok_or_else(|| introuvable(id))
}

pub async fn dernier(base: &SqlitePool, cible: &str) -> Result<Option<Instantane>, Erreur> {
    Ok(lister(base, Some(cible)).await?.into_iter().next())
}

pub async fn cibles(base: &SqlitePool) -> Result<Vec<String>, Erreur> {
    Ok(
        sqlx::query_scalar("SELECT DISTINCT cible FROM sauvegarde_instantanes ORDER BY cible")
            .fetch_all(base)
            .await?,
    )
}

pub async fn compter(base: &SqlitePool) -> Result<i64, Erreur> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM sauvegarde_instantanes")
            .fetch_one(base)
            .await?,
    )
}

pub async fn supprimer(base: &SqlitePool, cible: &str, id: &str) -> Result<(), Erreur> {
    sqlx::query("DELETE FROM sauvegarde_instantanes WHERE cible = ? AND id = ?")
        .bind(cible)
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

pub async fn marquer(
    base: &SqlitePool,
    cible: &str,
    id: &str,
    etat: EtatVerification,
    message: Option<&str>,
) -> Result<(), Erreur> {
    sqlx::query(
        "UPDATE sauvegarde_instantanes SET verification = ?, verifie_le = ?, message = ? WHERE cible = ? AND id = ?",
    )
    .bind(etat.texte())
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(message)
    .bind(cible)
    .bind(id)
    .execute(base)
    .await?;
    Ok(())
}

pub async fn remplacer_tout(base: &SqlitePool, manifestes: &[Manifeste]) -> Result<usize, Erreur> {
    let mut t = base.begin().await?;
    let anciens: HashMap<(String, String), Verif> = sqlx::query(
        "SELECT cible, id, verification, verifie_le, message FROM sauvegarde_instantanes",
    )
    .fetch_all(&mut *t)
    .await?
    .iter()
    .map(|l| {
        (
            (l.get("cible"), l.get("id")),
            (
                EtatVerification::lire(l.get("verification")),
                l.get("verifie_le"),
                l.get("message"),
            ),
        )
    })
    .collect();
    sqlx::query("DELETE FROM sauvegarde_instantanes")
        .execute(&mut *t)
        .await?;
    for m in manifestes {
        let v = anciens
            .get(&(m.cible.clone(), m.id.clone()))
            .cloned()
            .unwrap_or((EtatVerification::NonVerifie, None, None));
        inserer_sur(&mut t, &Ajout::from(m), v).await?;
    }
    t.commit().await?;
    Ok(manifestes.len())
}
