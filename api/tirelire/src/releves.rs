use axum::{
    extract::{Path, State},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    chiffrement::{self, Coffre},
    classement,
    cmb::Releve,
    etat::AppState,
    garde::Personne,
    http::{bd, identifiant, introuvable, ok, sans_contenu},
    personnes,
};

const RELEVE: &str = "SELECT jsonb_build_object(
        'id', r.id, 'account_id', r.compte_id, 'number', r.numero, 'year', r.annee,
        'from', r.debut, 'to', r.date_arrete,
        'old_balance', r.ancien_solde, 'new_balance', r.nouveau_solde,
        'total_debits', r.total_debits, 'total_credits', r.total_credits,
        'operations', (SELECT count(*) FROM operations o WHERE o.releve_id = r.id),
        'pages', r.pages, 'sha256', r.empreinte, 'checks', r.controle, 'imported_at', r.importe_le)
    FROM releves r
    WHERE r.sub = $1 AND ($2::bigint IS NULL OR r.id = $2)
    ORDER BY r.date_arrete DESC, r.id DESC";

pub async fn lire(pool: &PgPool, sub: &str, id: i64) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar(RELEVE)
        .bind(sub)
        .bind(Some(id))
        .fetch_one(pool)
        .await
}

pub async fn par_empreinte(
    pool: &PgPool,
    sub: &str,
    empreinte: &str,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM releves WHERE sub = $1 AND empreinte = $2 LIMIT 1")
        .bind(sub)
        .bind(empreinte)
        .fetch_optional(pool)
        .await
}

pub async fn par_identite(
    pool: &PgPool,
    coffre: &Coffre,
    sub: &str,
    r: &Releve,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT r.id FROM releves r JOIN comptes c ON c.id = r.compte_id
         WHERE c.sub = $1 AND c.iban_empreinte = $2 AND r.annee = $3 AND r.numero = $4 AND r.date_arrete = $5",
    )
    .bind(sub)
    .bind(coffre.empreinte(&r.compte.iban))
    .bind(r.annee)
    .bind(r.numero)
    .bind(r.date_arrete)
    .fetch_optional(pool)
    .await
}

pub async fn lister(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    let releves: Vec<Value> = sqlx::query_scalar(RELEVE)
        .bind(p.sub())
        .bind(None::<i64>)
        .fetch_all(state.pool())
        .await
        .map_err(bd)?;
    Ok(ok(&json!({ "statements": releves })))
}

pub async fn comptes(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    let mut comptes: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
            'id', c.id, 'bank', c.banque, 'chiffre', encode(c.iban_chiffre, 'base64'), 'bic', c.bic, 'number', c.numero,
            'reference', c.reference, 'holder', c.titulaire, 'savings', c.epargne,
            'name', c.nom, 'link_id', c.liaison_id, 'synced_from', c.synchro_debut, 'synced_through', c.synchro_fin,
            'statements', (SELECT count(*) FROM releves r WHERE r.compte_id = c.id))
         FROM comptes c WHERE c.sub = $1 ORDER BY c.id",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    for c in comptes.iter_mut() {
        chiffrement::ouvrir_json(state.coffre(), c).map_err(bd)?;
    }
    Ok(ok(&json!({ "accounts": comptes })))
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    personnes::verrouiller(&mut tx, p.sub()).await.map_err(bd)?;
    let compte: Option<i64> =
        sqlx::query_scalar("DELETE FROM releves WHERE id = $1 AND sub = $2 RETURNING compte_id")
            .bind(id)
            .bind(p.sub())
            .fetch_optional(&mut *tx)
            .await
            .map_err(bd)?;
    let Some(compte) = compte else {
        return Err(introuvable());
    };
    sqlx::query(
        "DELETE FROM comptes c WHERE c.id = $1 AND c.sub = $2
         AND NOT EXISTS (SELECT 1 FROM releves r WHERE r.compte_id = c.id)
         AND NOT EXISTS (SELECT 1 FROM operations o WHERE o.compte_id = c.id)
         AND c.liaison_id IS NULL",
    )
    .bind(compte)
    .bind(p.sub())
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    classement::classer_personne(&mut tx, state.coffre(), p.sub())
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(sans_contenu())
}

pub const OPERATION: &str = "jsonb_build_object(
    'id', o.id, 'statement_id', o.releve_id, 'account_id', o.compte_id,
    'date', o.date_operation, 'value_date', o.date_valeur, 'purchase_date', o.date_achat,
    'counted_date', o.date_comptee, 'section', o.section, 'type', o.type, 'label', o.libelle,
    'details', o.details, 'merchant', o.commercant_brut, 'amount', o.montant, 'direction', o.sens,
    'merchant_id', o.commercant_id, 'merchant_name', m.nom, 'merchant_ambiguous', m.ambigu,
    'merchant_category', m.categorie,
    'category', o.categorie, 'category_source', o.origine)";

pub const OPERATIONS: &str =
    "operations o LEFT JOIN commercants m ON m.id = o.commercant_id AND m.sub = o.sub";

pub async fn une(pool: &PgPool, sub: &str, id: i64) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {OPERATION} FROM {OPERATIONS} WHERE o.sub = $1 AND o.id = $2"
    )))
    .bind(sub)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn operation(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let operation = une(state.pool(), p.sub(), id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    Ok(ok(&json!({ "operation": operation })))
}
