use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    acces::{self, PROPRIETAIRE},
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, introuvable, invalide, ok, sans_contenu},
};

pub const COURRIEL_MAX: usize = 254;
pub const PARTAGES_MAX: i64 = 200;

#[derive(Deserialize)]
struct Creation {
    kind: String,
    target_id: String,
    email: String,
    role: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Donne {
    id: Uuid,
    kind: String,
    target_id: Uuid,
    email: String,
    role: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Recu {
    id: Uuid,
    kind: String,
    target_id: Uuid,
    owner_name: String,
    role: String,
    created_at: DateTime<Utc>,
}

const COLONNES: &str = "p.id, CASE WHEN p.note_id IS NULL THEN 'folder' ELSE 'note' END AS kind,
     COALESCE(p.note_id, p.dossier_id) AS target_id, p.role, p.cree_le AS created_at";

pub fn courriel_valide(brut: &str) -> Option<String> {
    let c = brut.trim().to_lowercase();
    let (local, domaine) = c.split_once('@')?;
    (!local.is_empty()
        && domaine.contains('.')
        && !domaine.starts_with('.')
        && !domaine.ends_with('.')
        && !domaine.contains('@')
        && c.len() <= COURRIEL_MAX
        && !c.chars().any(|x| x.is_whitespace() || x.is_control()))
    .then_some(c)
}

pub async fn lister(State(state): State<AppState>, p: Personne) -> Response {
    let donnes = sqlx::query_as::<_, Donne>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, p.email FROM partages p WHERE p.proprietaire = $1 ORDER BY p.cree_le"
    )))
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    let recus = sqlx::query_as::<_, Recu>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, p.proprietaire_nom AS owner_name FROM partages p
         LEFT JOIN notes n ON n.id = p.note_id LEFT JOIN dossiers d ON d.id = p.dossier_id
         WHERE p.email = $1 AND p.proprietaire <> $2
           AND COALESCE(n.supprime_le, d.supprime_le) IS NULL
         ORDER BY p.cree_le"
    )))
    .bind(acces::courriel(&p))
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    match (donnes, recus) {
        (Ok(given), Ok(received)) => {
            ok(&serde_json::json!({ "given": given, "received": received }))
        }
        (Err(e), _) | (_, Err(e)) => bd(e),
    }
}

pub async fn creer(State(state): State<AppState>, p: Personne, octets: Bytes) -> Response {
    match creer_(&state, &p, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn creer_(state: &AppState, p: &Personne, octets: &[u8]) -> Result<Response, Response> {
    let c: Creation = corps(octets, "corps attendu : {kind, target_id, email, role}")?;
    let cible = acces::id_corps(&c.target_id)?;
    let email = courriel_valide(&c.email).ok_or_else(|| invalide("adresse e-mail invalide"))?;
    if email == acces::courriel(p) {
        return Err(invalide("impossible de partager avec soi-même"));
    }
    if !matches!(c.role.as_str(), "read" | "write") {
        return Err(invalide("role : read ou write"));
    }
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let (rang, supprime) = match c.kind.as_str() {
        "note" => acces::note(&mut tx, p, cible)
            .await
            .map_err(bd)?
            .map(|n| (n.rang, n.deleted_at.is_some())),
        "folder" => acces::dossier(&mut tx, p, cible)
            .await
            .map_err(bd)?
            .map(|d| (d.rang, d.deleted_at.is_some())),
        _ => return Err(invalide("kind : note ou folder")),
    }
    .ok_or_else(introuvable)?;
    if rang < PROPRIETAIRE {
        return Err(acces::reserve_au_proprietaire());
    }
    if supprime {
        return Err(erreur(
            StatusCode::CONFLICT,
            "deleted",
            "élément dans la corbeille",
        ));
    }
    let nombre: i64 = sqlx::query_scalar("SELECT count(*) FROM partages WHERE proprietaire = $1")
        .bind(p.sub())
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?;
    if nombre >= PARTAGES_MAX {
        return Err(erreur(
            StatusCode::CONFLICT,
            "too_many_shares",
            "trop de partages (200 au plus)",
        ));
    }
    let (note, dossier) = if c.kind == "note" {
        (Some(cible), None)
    } else {
        (None, Some(cible))
    };
    let existant: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM partages WHERE email = $1 AND (note_id = $2 OR dossier_id = $3)",
    )
    .bind(&email)
    .bind(note)
    .bind(dossier)
    .fetch_optional(&mut *tx)
    .await
    .map_err(bd)?;
    let id = match existant {
        Some(id) => {
            sqlx::query("UPDATE partages SET role = $2 WHERE id = $1")
                .bind(id)
                .bind(&c.role)
                .execute(&mut *tx)
                .await
                .map_err(bd)?;
            id
        }
        None => sqlx::query_scalar(
            "INSERT INTO partages (proprietaire, proprietaire_nom, note_id, dossier_id, email, role)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(p.sub())
        .bind(&p.identite.nom)
        .bind(note)
        .bind(dossier)
        .bind(&email)
        .bind(&c.role)
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?,
    };
    let partage = sqlx::query_as::<_, Donne>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, p.email FROM partages p WHERE p.id = $1"
    )))
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(if existant.is_some() {
        ok(&partage)
    } else {
        cree(&partage)
    })
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let Ok(id) = acces::id_chemin(&id) else {
        return introuvable();
    };
    match sqlx::query("DELETE FROM partages WHERE id = $1 AND (proprietaire = $2 OR email = $3)")
        .bind(id)
        .bind(p.sub())
        .bind(acces::courriel(&p))
        .execute(state.pool())
        .await
    {
        Ok(r) if r.rows_affected() == 0 => introuvable(),
        Ok(_) => sans_contenu(),
        Err(e) => bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courriels() {
        assert_eq!(
            courriel_valide(" Bruno@X.fr ").as_deref(),
            Some("bruno@x.fr")
        );
        for faux in [
            "", "bruno", "@x.fr", "b@x", "b@.fr", "b@x.", "b c@x.fr", "a@b@c.fr",
        ] {
            assert_eq!(courriel_valide(faux), None, "{faux}");
        }
    }
}
