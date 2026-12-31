use axum::{
    extract::State,
    http::StatusCode,
    response::Response,
    routing::{get, put},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    api::ActiveUser,
    http::{write_err, write_json},
    messages::SYSTEME,
    openapi,
    servers::{Params, bd, non_trouve, param, pool, sans_contenu, uuid_valide},
    state::AppState,
};

type Doc = (
    HttpMethod,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/me/blocked-users",
        "Personnes bloquées par l'utilisateur",
        &[("200", "ok — [{id, pseudo}]")],
    ),
    (
        HttpMethod::Put,
        "/me/blocked-users/{uid}",
        "Bloquer une personne (idempotent) : plus de message privé dans les deux sens, plus de mention ni de notification venant d'elle. Elle n'est pas prévenue",
        &[
            ("204", "ok"),
            ("400", "`self_block` ou `system_user`"),
            ("404", "Introuvable"),
        ],
    ),
    (
        HttpMethod::Delete,
        "/me/blocked-users/{uid}",
        "Débloquer une personne (idempotent)",
        &[("204", "ok"), ("404", "Introuvable")],
    ),
];

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new()
        .route("/me/blocked-users", get(lister))
        .route("/me/blocked-users/{uid}", put(bloquer).delete(debloquer));
    for (methode, chemin, resume, reponses) in DOC {
        let op = openapi::operation("comptes", resume, reponses, chemin);
        routeur = openapi::documenter(routeur, chemin, methode.clone(), op);
    }
    routeur
}

pub async fn entre(pool: &PgPool, a: &str, b: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM user_blocks WHERE (user_id=$1::uuid AND blocked_id=$2::uuid) OR (user_id=$2::uuid AND blocked_id=$1::uuid))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(pool)
    .await
}

pub async fn dans_le_dm(pool: &PgPool, dm: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM dm_conversations d JOIN user_blocks b
             ON (b.user_id = d.user_a AND b.blocked_id = d.user_b) OR (b.user_id = d.user_b AND b.blocked_id = d.user_a)
         WHERE d.id=$1::uuid)",
    )
    .bind(dm)
    .fetch_one(pool)
    .await
}

pub async fn qui_bloquent<'e>(
    base: impl sqlx::PgExecutor<'e>,
    auteur: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT user_id::text FROM user_blocks WHERE blocked_id::text=$1")
        .bind(auteur)
        .fetch_all(base)
        .await
}

async fn lister(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
) -> Result<Response, Response> {
    let lignes: Vec<(String, String)> = sqlx::query_as(
        "SELECT u.id::text, u.pseudo FROM user_blocks b JOIN users u ON u.id = b.blocked_id
         WHERE b.user_id=$1::uuid ORDER BY lower(u.pseudo)",
    )
    .bind(&u.id)
    .fetch_all(pool(&state)?)
    .await
    .map_err(bd)?;
    let sortie: Vec<Value> = lignes
        .into_iter()
        .map(|(id, pseudo)| json!({ "id": id, "pseudo": pseudo }))
        .collect();
    Ok(write_json(StatusCode::OK, &Value::Array(sortie)))
}

async fn bloquer(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    p: Params,
) -> Result<Response, Response> {
    let pool = pool(&state)?;
    let cible = param(&p.0, "uid");
    if !uuid_valide(cible) {
        return Err(non_trouve("introuvable"));
    }
    let (id, pseudo): (String, String) =
        sqlx::query_as("SELECT id::text, pseudo FROM users WHERE id=$1::uuid")
            .bind(cible)
            .fetch_optional(pool)
            .await
            .map_err(bd)?
            .ok_or_else(|| non_trouve("introuvable"))?;
    if id == u.id {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "self_block",
            "impossible de se bloquer soi-même",
        ));
    }
    if id == SYSTEME {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "system_user",
            "ce compte ne peut pas être bloqué",
        ));
    }
    sqlx::query(
        "INSERT INTO user_blocks (user_id, blocked_id) VALUES ($1::uuid,$2::uuid) ON CONFLICT DO NOTHING",
    )
    .bind(&u.id)
    .bind(&id)
    .execute(pool)
    .await
    .map_err(bd)?;
    state.publier(
        &[u.id],
        "blocked.updated",
        &json!({ "user_id": id, "pseudo": pseudo, "blocked": true }),
    );
    Ok(sans_contenu())
}

async fn debloquer(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    p: Params,
) -> Result<Response, Response> {
    let cible = param(&p.0, "uid");
    if !uuid_valide(cible) {
        return Err(non_trouve("introuvable"));
    }
    sqlx::query("DELETE FROM user_blocks WHERE user_id=$1::uuid AND blocked_id=$2::uuid")
        .bind(&u.id)
        .bind(cible)
        .execute(pool(&state)?)
        .await
        .map_err(bd)?;
    state.publier(
        &[u.id],
        "blocked.updated",
        &json!({ "user_id": cible.to_lowercase(), "pseudo": "", "blocked": false }),
    );
    Ok(sans_contenu())
}
