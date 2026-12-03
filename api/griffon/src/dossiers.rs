use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;

use crate::{
    acces::{self, ECRITURE, PROPRIETAIRE},
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, facultatif, introuvable, invalide, ok, sans_contenu},
};

#[derive(Deserialize)]
struct Creation {
    id: String,
    #[serde(default)]
    parent_id: Option<String>,
    name: String,
}

#[derive(Deserialize)]
struct Modification {
    #[serde(default)]
    name: Option<String>,
    #[serde(default, deserialize_with = "facultatif")]
    parent_id: Option<Option<String>>,
}

pub async fn creer(State(state): State<AppState>, p: Personne, octets: Bytes) -> Response {
    match creer_(&state, &p, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn creer_(state: &AppState, p: &Personne, octets: &[u8]) -> Result<Response, Response> {
    let c: Creation = corps(octets, "corps attendu : {id, name, parent_id?}")?;
    let id = acces::id_corps(&c.id)?;
    let nom = acces::nom_dossier(&c.name)?;
    let parent = c.parent_id.as_deref().map(acces::id_corps).transpose()?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    if let Some(d) = acces::dossier(&mut tx, p, id).await.map_err(bd)? {
        return Ok(ok(&d));
    }
    let existe: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM dossiers WHERE id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?;
    if existe {
        return Err(erreur(
            StatusCode::CONFLICT,
            "id_taken",
            "identifiant déjà utilisé",
        ));
    }
    let proprietaire = match parent {
        Some(pid) => {
            acces::dossier_cible(&mut tx, p, pid)
                .await
                .map_err(bd)??
                .proprietaire
        }
        None => p.sub().to_string(),
    };
    sqlx::query("INSERT INTO dossiers (id, proprietaire, parent_id, nom) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(&proprietaire)
        .bind(parent)
        .bind(&nom)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(cree(&d))
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    match modifier_(&state, &p, &id, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn modifier_(
    state: &AppState,
    p: &Personne,
    id: &str,
    octets: &[u8],
) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let m: Modification = corps(octets, "corps attendu : {name?, parent_id?}")?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if d.rang < ECRITURE {
        return Err(acces::interdit_ecriture());
    }
    if d.deleted_at.is_some() {
        return Err(erreur(
            StatusCode::CONFLICT,
            "folder_deleted",
            "dossier dans la corbeille",
        ));
    }
    let nom = m.name.as_deref().map(acces::nom_dossier).transpose()?;
    let parent = match m.parent_id {
        None => d.parent_id,
        Some(None) => {
            if d.rang < PROPRIETAIRE {
                return Err(acces::reserve_au_proprietaire());
            }
            None
        }
        Some(Some(texte)) => {
            let cible = acces::id_corps(&texte)?;
            if cible == id {
                return Err(invalide("un dossier ne peut pas se contenir"));
            }
            let c = acces::dossier_cible(&mut tx, p, cible)
                .await
                .map_err(bd)??;
            let proprietaire: String =
                sqlx::query_scalar("SELECT proprietaire FROM dossiers WHERE id = $1")
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(bd)?;
            if c.proprietaire != proprietaire {
                return Err(invalide(
                    "déplacement vers les dossiers d'une autre personne impossible",
                ));
            }
            let boucle: bool = sqlx::query_scalar(
                "WITH RECURSIVE a (id, parent_id, n) AS (
                    SELECT id, parent_id, 0 FROM dossiers WHERE id = $1
                    UNION ALL
                    SELECT d.id, d.parent_id, a.n + 1 FROM dossiers d JOIN a ON d.id = a.parent_id WHERE a.n < 64
                 ) SELECT EXISTS (SELECT 1 FROM a WHERE id = $2)",
            )
            .bind(cible)
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(bd)?;
            if boucle {
                return Err(invalide(
                    "un dossier ne peut pas aller dans un de ses sous-dossiers",
                ));
            }
            Some(cible)
        }
    };
    sqlx::query(
        "UPDATE dossiers SET nom = COALESCE($2, nom), parent_id = $3,
             revision = nextval('revisions'), modifie_le = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(nom)
    .bind(parent)
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&d))
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    match supprimer_(&state, &p, &id).await {
        Ok(r) | Err(r) => r,
    }
}

const SOUS_ARBRE: &str = "WITH RECURSIVE arbre (id, n) AS (
        SELECT id, 0 FROM dossiers WHERE id = $1
        UNION ALL
        SELECT d.id, arbre.n + 1 FROM dossiers d JOIN arbre ON d.parent_id = arbre.id WHERE arbre.n < 64
    )";

async fn supprimer_(state: &AppState, p: &Personne, id: &str) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if d.rang < ECRITURE {
        return Err(acces::interdit_ecriture());
    }
    if d.deleted_at.is_some() {
        return Ok(sans_contenu());
    }
    let sql = format!(
        "{SOUS_ARBRE}, d AS (
            UPDATE dossiers SET supprime_le = now(), revision = nextval('revisions')
            WHERE id IN (SELECT id FROM arbre) AND supprime_le IS NULL RETURNING id
        )
        UPDATE notes SET supprime_le = now(), revision = nextval('revisions')
        WHERE dossier_id IN (SELECT id FROM arbre) AND supprime_le IS NULL"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn restaurer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    match restaurer_(&state, &p, &id).await {
        Ok(r) | Err(r) => r,
    }
}

async fn restaurer_(state: &AppState, p: &Personne, id: &str) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if d.rang < PROPRIETAIRE {
        return Err(acces::reserve_au_proprietaire());
    }
    let Some(quand) = d.deleted_at else {
        return Ok(ok(&d));
    };
    let sql = format!(
        "{SOUS_ARBRE}, d AS (
            UPDATE dossiers SET supprime_le = NULL, revision = nextval('revisions')
            WHERE id IN (SELECT id FROM arbre) AND supprime_le = $2 RETURNING id
        )
        UPDATE notes SET supprime_le = NULL, revision = nextval('revisions')
        WHERE dossier_id IN (SELECT id FROM arbre) AND supprime_le = $2"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(quand)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    sqlx::query(
        "UPDATE dossiers SET parent_id = NULL
         WHERE id = $1 AND parent_id IN (SELECT id FROM dossiers WHERE supprime_le IS NOT NULL)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    let d = acces::dossier(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&d))
}
