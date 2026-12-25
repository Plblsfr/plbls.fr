use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use commun::comptes::{courriel_valide, nom_valide};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    acces::{self, PROPRIETAIRE},
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, introuvable, invalide, ok, sans_contenu},
};

pub const PARTAGES_MAX: i64 = 200;

#[derive(Deserialize)]
struct Creation {
    kind: String,
    target_id: String,
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    name: String,
    role: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Donne {
    id: Uuid,
    kind: String,
    target_id: Uuid,
    account: Option<String>,
    name: String,
    email: String,
    role: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Recu {
    id: Uuid,
    kind: String,
    target_id: Uuid,
    owner: String,
    owner_name: String,
    role: String,
    created_at: DateTime<Utc>,
}

const COLONNES: &str = "p.id, CASE WHEN p.note_id IS NULL THEN 'folder' ELSE 'note' END AS kind,
     COALESCE(p.note_id, p.dossier_id) AS target_id, p.role, p.cree_le AS created_at";

const DESTINATAIRE: &str = "p.compte AS account, p.nom AS name,
     CASE WHEN p.email = 'compte:' || p.compte THEN p.nom ELSE p.email END AS email";

async fn rattacher(state: &AppState, p: &Personne) -> Result<(), Response> {
    let adresses: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT email FROM partages WHERE proprietaire = $1 AND compte IS NULL",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let Some(annuaire) = state.annuaire().filter(|_| !adresses.is_empty()) else {
        return Ok(());
    };
    let Ok(comptes) = annuaire.par_courriel(&adresses).await else {
        return Ok(());
    };
    for (email, sub) in comptes {
        sqlx::query(
            "UPDATE partages p SET compte = $3 WHERE p.proprietaire = $1 AND p.email = $2 AND p.compte IS NULL
             AND NOT EXISTS (SELECT 1 FROM partages a WHERE a.compte = $3
                 AND (a.note_id = p.note_id OR a.dossier_id = p.dossier_id))",
        )
        .bind(p.sub())
        .bind(email)
        .bind(sub)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    }
    Ok(())
}

pub async fn lister(State(state): State<AppState>, p: Personne) -> Response {
    if let Err(r) = rattacher(&state, &p).await {
        return r;
    }
    let donnes = sqlx::query_as::<_, Donne>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, {DESTINATAIRE} FROM partages p WHERE p.proprietaire = $1 ORDER BY p.cree_le"
    )))
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    let recus = sqlx::query_as::<_, Recu>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, p.proprietaire AS owner, p.proprietaire_nom AS owner_name FROM partages p
         LEFT JOIN notes n ON n.id = p.note_id LEFT JOIN dossiers d ON d.id = p.dossier_id
         WHERE (p.compte = $2 OR (p.compte IS NULL AND p.email = $1)) AND p.proprietaire <> $2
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
    let c: Creation = corps(
        octets,
        "corps attendu : {kind, target_id, account ou email, name, role}",
    )?;
    let cible = acces::id_corps(&c.target_id)?;
    if !matches!(c.role.as_str(), "read" | "write") {
        return Err(invalide("role : read ou write"));
    }
    if !matches!(c.kind.as_str(), "note" | "folder") {
        return Err(invalide("kind : note ou folder"));
    }
    let nom = nom_valide(&c.name).ok_or_else(|| invalide("name : 100 caractères au plus"))?;
    let compte = state
        .destinataire(p.sub(), c.account.as_deref(), c.email.as_deref())
        .await?;
    rattacher(state, p).await?;
    let adresse = c.email.as_deref().and_then(courriel_valide);
    let etiquette = match (nom, &adresse) {
        ("", Some(adresse)) => adresse.as_str(),
        _ => nom,
    };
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
        _ => None,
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
        "SELECT id FROM partages WHERE (compte = $1 OR (compte IS NULL AND email = $4)) AND (note_id = $2 OR dossier_id = $3)
         ORDER BY compte IS NULL LIMIT 1",
    )
    .bind(&compte)
    .bind(note)
    .bind(dossier)
    .bind(&adresse)
    .fetch_optional(&mut *tx)
    .await
    .map_err(bd)?;
    let id = match existant {
        Some(id) => {
            sqlx::query(
                "UPDATE partages SET role = $2, compte = $3, nom = COALESCE(NULLIF($4, ''), nom) WHERE id = $1",
            )
            .bind(id)
            .bind(&c.role)
            .bind(&compte)
            .bind(nom)
            .execute(&mut *tx)
            .await
            .map_err(bd)?;
            id
        }
        None => sqlx::query_scalar(
            "INSERT INTO partages (proprietaire, proprietaire_nom, note_id, dossier_id, email, role, compte, nom)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(p.sub())
        .bind(&p.identite.nom)
        .bind(note)
        .bind(dossier)
        .bind(format!("compte:{compte}"))
        .bind(&c.role)
        .bind(&compte)
        .bind(etiquette)
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?,
    };
    let partage = sqlx::query_as::<_, Donne>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, {DESTINATAIRE} FROM partages p WHERE p.id = $1"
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
    match sqlx::query(
        "DELETE FROM partages WHERE id = $1
         AND (proprietaire = $2 OR compte = $2 OR (compte IS NULL AND email = $3))",
    )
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
