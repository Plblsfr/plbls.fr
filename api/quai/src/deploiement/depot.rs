use serde_json::Value;
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::{Auteur, Demande, Deploiement, Evenement, Resultat, introuvable};
use crate::{http::Erreur, services::Strategie};

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT id, genre, service, image, tag, digest, strategie, sub, nom, retour_de, debut, fin, resultat, message, bascule FROM deploiements ", $fin)
    };
}

fn ligne(l: &SqliteRow) -> Result<Deploiement, Erreur> {
    Ok(Deploiement {
        id: l.get("id"),
        genre: super::Genre::lire(l.get("genre")),
        service: l.get("service"),
        image: l.get("image"),
        tag: l.get("tag"),
        digest: l.get("digest"),
        strategie: Strategie::lire(l.get("strategie")).ok_or_else(|| {
            tracing::error!("colonne strategie illisible");
            Erreur::interne()
        })?,
        auteur: Auteur {
            sub: l.get("sub"),
            nom: l.get("nom"),
        },
        retour_de: l.get("retour_de"),
        debut: l.get("debut"),
        fin: l.get("fin"),
        resultat: Resultat::lire(l.get("resultat")),
        message: l.get("message"),
        bascule: l.get::<i64, _>("bascule") == 1,
    })
}

pub async fn creer(
    base: &SqlitePool,
    d: &Demande,
    strategie: Strategie,
) -> Result<Deploiement, Erreur> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO deploiements (genre, service, image, tag, digest, strategie, sub, nom, retour_de, debut, resultat)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'en_cours') RETURNING id",
    )
    .bind(d.genre.texte())
    .bind(&d.service)
    .bind(&d.version.image)
    .bind(&d.version.tag)
    .bind(&d.version.digest)
    .bind(strategie.texte())
    .bind(&d.auteur.sub)
    .bind(&d.auteur.nom)
    .bind(d.retour_de)
    .bind(chrono::Utc::now().to_rfc3339())
    .fetch_one(base)
    .await?;
    lire(base, id).await?.ok_or_else(Erreur::interne)
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Deploiement>, Erreur> {
    sqlx::query(choisir!("WHERE id = ?"))
        .bind(id)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne)
        .transpose()
}

pub async fn exiger(base: &SqlitePool, service: &str, id: i64) -> Result<Deploiement, Erreur> {
    lire(base, id)
        .await?
        .filter(|d| d.service == service)
        .ok_or_else(|| introuvable(id))
}

pub async fn lister(
    base: &SqlitePool,
    service: &str,
    limite: i64,
    avant: i64,
) -> Result<Vec<Deploiement>, Erreur> {
    sqlx::query(choisir!(
        "WHERE service = ? AND id < ? ORDER BY id DESC LIMIT ?"
    ))
    .bind(service)
    .bind(avant)
    .bind(limite)
    .fetch_all(base)
    .await?
    .iter()
    .map(ligne)
    .collect()
}

pub async fn ajouter_evenement(
    base: &SqlitePool,
    deploiement: i64,
    e: &Evenement,
) -> Result<(), Erreur> {
    sqlx::query(
        "INSERT INTO deploiement_evenements (deploiement, seq, le, genre, donnees) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(deploiement)
    .bind(e.seq)
    .bind(&e.le)
    .bind(&e.genre)
    .bind(e.donnees.to_string())
    .execute(base)
    .await?;
    Ok(())
}

pub async fn evenements(base: &SqlitePool, deploiement: i64) -> Result<Vec<Evenement>, Erreur> {
    let lignes: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT seq, le, genre, donnees FROM deploiement_evenements WHERE deploiement = ? ORDER BY seq",
    )
    .bind(deploiement)
    .fetch_all(base)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(seq, le, genre, d)| Evenement {
            seq,
            le,
            genre,
            donnees: serde_json::from_str(&d).unwrap_or(Value::Null),
        })
        .collect())
}

pub async fn regler_digest(base: &SqlitePool, id: i64, digest: &str) -> Result<(), Erreur> {
    sqlx::query("UPDATE deploiements SET digest = ? WHERE id = ?")
        .bind(digest)
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

pub async fn marquer_bascule(base: &SqlitePool, id: i64) -> Result<(), Erreur> {
    sqlx::query("UPDATE deploiements SET bascule = 1 WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

pub async fn terminer(
    base: &SqlitePool,
    id: i64,
    resultat: Resultat,
    message: &str,
) -> Result<(), Erreur> {
    sqlx::query("UPDATE deploiements SET resultat = ?, message = ?, fin = ? WHERE id = ?")
        .bind(resultat.texte())
        .bind(message)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(id)
        .execute(base)
        .await?;
    Ok(())
}

pub async fn clore_interrompus(base: &SqlitePool) -> Result<u64, Erreur> {
    Ok(sqlx::query(
        "UPDATE deploiements SET resultat = 'echec', message = 'interrompu par l''arrêt de Quai', fin = ?
         WHERE resultat = 'en_cours'",
    )
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(base)
    .await?
    .rows_affected())
}

pub async fn digests_reussis(base: &SqlitePool) -> Result<Vec<(String, String)>, Erreur> {
    Ok(sqlx::query_as(
        "SELECT service, digest FROM deploiements WHERE resultat = 'reussi' AND digest IS NOT NULL ORDER BY id DESC",
    )
    .fetch_all(base)
    .await?)
}

pub async fn dernier_digest(base: &SqlitePool, service: &str) -> Result<Option<String>, Erreur> {
    Ok(sqlx::query_scalar(
        "SELECT digest FROM deploiements WHERE service = ? AND resultat = 'reussi' AND digest IS NOT NULL ORDER BY id DESC LIMIT 1",
    )
    .bind(service)
    .fetch_optional(base)
    .await?)
}
