use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::Caller,
    error::{ApiError, ApiResult, ErrorBody},
    journal, stockage,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(lister))
        .routes(routes!(refuser))
}

pub fn router_service() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(demander, siennes))
}

#[derive(Debug, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
pub struct DemandeAcces {
    pub id: Uuid,
    pub sub: String,
    pub permission: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[utoipa::path(get, path = "/v1/admin/access-requests", tag = "admin",
    summary = "Demandes d'accès sans réponse, les plus anciennes d'abord",
    description = "Une demande dont l'accès a été donné entre-temps est effacée ; celles d'un compte suspendu ne sont pas rendues.",
    responses((status = 200, body = Vec<DemandeAcces>), (status = 403, body = ErrorBody)))]
async fn lister(
    State(state): State<AppState>,
    caller: Caller,
) -> ApiResult<Json<Vec<DemandeAcces>>> {
    caller.exiger_admin(&state).await?;
    let lues: Vec<DemandeAcces> = sqlx::query_as(
        "SELECT d.id, d.sub, d.permission, d.name, d.created_at FROM access_requests d LEFT JOIN accounts a ON a.sub = d.sub
         WHERE d.refused_at IS NULL AND NOT coalesce(a.suspended, false) ORDER BY d.created_at LIMIT 200",
    )
    .fetch_all(&state.db)
    .await?;
    let (mut ouvertes, mut reglees) = (Vec::new(), Vec::new());
    for d in lues {
        if stockage::effectifs(&state, &d.sub)
            .await?
            .autorise(&d.permission, None)
        {
            reglees.push(d.id);
        } else {
            ouvertes.push(d);
        }
    }
    if !reglees.is_empty() {
        sqlx::query("DELETE FROM access_requests WHERE id = ANY($1)")
            .bind(reglees)
            .execute(&state.db)
            .await?;
    }
    Ok(Json(ouvertes))
}

#[utoipa::path(delete, path = "/v1/admin/access-requests/{id}", tag = "admin", params(("id" = Uuid, Path)),
    summary = "Refuser une demande d'accès : la personne le lit sur sa page",
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn refuser(
    State(state): State<AppState>,
    caller: Caller,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let acteur = caller.exiger_admin(&state).await?;
    let mut tx = state.db.begin().await?;
    let (sub, permission): (String, String) = sqlx::query_as(
        "UPDATE access_requests SET refused_at = now() WHERE id = $1 AND refused_at IS NULL RETURNING sub, permission",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound("demande"))?;
    journal::ecrire(
        &mut tx,
        &acteur,
        journal::Entree {
            action: "access.refuse",
            target_kind: "account",
            target_id: &sub,
            subject: Some(&sub),
            detail: json!({"permission": permission}),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NouvelleDemande {
    pub sub: String,
    pub permission: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct EtatDemande {
    pub state: String,
    pub created: bool,
}

#[utoipa::path(post, path = "/v1/access-requests", tag = "service", request_body = NouvelleDemande,
    summary = "Demander un accès au nom d'une personne (Estompe seulement)",
    description = "`state` : `granted` si le compte a déjà la permission, sinon `pending` ou `refused`. Une demande par compte et par \
permission ; `created: true` la première fois.",
    security(("serviceToken" = [])),
    responses((status = 200, body = EtatDemande), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn demander(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<NouvelleDemande>,
) -> ApiResult<Json<EtatDemande>> {
    caller.service_estompe()?;
    if d.sub.trim().is_empty()
        || d.sub.len() > 200
        || d.permission.len() > 100
        || d.name.chars().count() > 100
    {
        return Err(ApiError::BadRequest("demande invalide".into()));
    }
    let etat = |state: &str, created| {
        Ok(Json(EtatDemande {
            state: state.into(),
            created,
        }))
    };
    if stockage::effectifs(&state, &d.sub)
        .await?
        .autorise(&d.permission, None)
    {
        return etat("granted", false);
    }
    let creees = sqlx::query(
        "INSERT INTO access_requests (sub, permission, name) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(&d.sub)
    .bind(&d.permission)
    .bind(&d.name)
    .execute(&state.db)
    .await?
    .rows_affected();
    if creees > 0 {
        return etat("pending", true);
    }
    let refusee: bool = sqlx::query_scalar(
        "SELECT coalesce(bool_or(refused_at IS NOT NULL), false) FROM access_requests WHERE sub = $1 AND permission = $2",
    )
    .bind(&d.sub)
    .bind(&d.permission)
    .fetch_one(&state.db)
    .await?;
    etat(if refusee { "refused" } else { "pending" }, false)
}

#[derive(Deserialize, IntoParams)]
struct DeQui {
    sub: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DemandesDe {
    #[schema(value_type = std::collections::HashMap<String, String>)]
    pub requests: serde_json::Map<String, serde_json::Value>,
}

#[utoipa::path(get, path = "/v1/access-requests", tag = "service", params(DeQui),
    summary = "Demandes d'accès d'un compte, par permission : `pending` ou `refused` (Estompe seulement)",
    security(("serviceToken" = [])),
    responses((status = 200, body = DemandesDe), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn siennes(
    State(state): State<AppState>,
    caller: Caller,
    Query(q): Query<DeQui>,
) -> ApiResult<Json<DemandesDe>> {
    caller.service_estompe()?;
    let l: Vec<(String, bool)> = sqlx::query_as(
        "SELECT permission, refused_at IS NOT NULL FROM access_requests WHERE sub = $1",
    )
    .bind(&q.sub)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(DemandesDe {
        requests: l
            .into_iter()
            .map(|(p, r)| (p, json!(if r { "refused" } else { "pending" })))
            .collect(),
    }))
}
