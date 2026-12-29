#![allow(clippy::result_large_err)]

use std::{sync::Arc, time::Duration};

use axum::{
    Extension,
    body::{Body, to_bytes},
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use estompe_core::{
    api::ActiveUser,
    http::{champ_texte, decode, internal, write_err, write_json},
    openapi,
    ratelimit::RateLimiter,
    roles,
    servers::{self, Params, acces, bd, evenement_serveur, mauvais, param, pool, sans_contenu},
    sniff,
    state::AppState,
};
use serde_json::{Value, json};
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

const LECTURES_MAX: usize = 5;
const FENETRE: Duration = Duration::from_secs(10);

type Doc<'a> = (HttpMethod, &'a str, &'a str, &'a [(&'a str, &'a str)]);
type Requete = Query<Vec<(String, String)>>;

#[derive(Default)]
struct Contexte {
    lectures: RateLimiter,
}

pub fn mount(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router.merge(routes().layer(Extension(Arc::new(Contexte::default()))))
}

fn routes() -> OpenApiRouter<AppState> {
    let mut r = OpenApiRouter::new()
        .route("/sounds", get(lister))
        .route("/servers/{id}/sounds", post(creer))
        .route(
            "/servers/{id}/sounds/{sid}",
            patch(renommer).delete(supprimer),
        )
        .route("/sounds/{sid}/audio", get(audio))
        .route("/voice/{cid}/sounds/{sid}", post(jouer));
    let doc: [Doc; 6] = [
        (
            HttpMethod::Get,
            "/sounds",
            "Sons de la soundboard de tous les serveurs de l'utilisateur",
            &[("200", "ok")],
        ),
        (
            HttpMethod::Post,
            "/servers/{id}/sounds",
            "Ajouter un son (corps = MP3, OGG ou WAV de 1 Mo au plus ; ?name=1 à 32 caractères)",
            &[
                ("201", "ok (évènement `sound.updated`)"),
                ("400", "invalid_name ou invalid_sound"),
                ("404", "serveur introuvable"),
                ("409", "sound_taken ou too_many_sounds (30 par serveur)"),
                ("413", "too_large"),
            ],
        ),
        (
            HttpMethod::Patch,
            "/servers/{id}/sounds/{sid}",
            "Renommer un son (propriétaire du serveur ou auteur du son)",
            &[
                ("204", "ok (évènement `sound.updated`)"),
                ("400", "invalid_name"),
                ("404", "introuvable ou non modifiable"),
                ("409", "sound_taken"),
            ],
        ),
        (
            HttpMethod::Delete,
            "/servers/{id}/sounds/{sid}",
            "Supprimer un son (propriétaire du serveur ou auteur du son)",
            &[
                ("204", "ok (évènement `sound.updated`)"),
                ("404", "introuvable ou non modifiable"),
            ],
        ),
        (
            HttpMethod::Get,
            "/sounds/{sid}/audio",
            "Fichier audio d'un son (membres du serveur)",
            &[("200", "audio"), ("404", "introuvable")],
        ),
        (
            HttpMethod::Post,
            "/voice/{cid}/sounds/{sid}",
            "Jouer un son du serveur dans le salon vocal rejoint",
            &[
                ("204", "ok (évènement `sound.played` aux participants)"),
                ("400", "not_voice_channel"),
                ("403", "forbidden, muted ou not_in_voice"),
                ("404", "salon ou son introuvable"),
                ("429", "rate_limited"),
                ("501", "no_voice"),
                ("502", "voice_unavailable"),
            ],
        ),
    ];
    for (methode, chemin, resume, reponses) in doc {
        let etiquette = if chemin.starts_with("/voice") {
            "vocal"
        } else {
            "serveurs"
        };
        r = openapi::documenter(
            r,
            chemin,
            methode,
            openapi::operation(etiquette, resume, reponses, chemin),
        );
    }
    r
}

fn nom_valide(nom: &str) -> bool {
    (1..=32).contains(&nom.chars().count())
        && nom.trim() == nom
        && !nom.chars().any(char::is_control)
}

fn nom_invalide() -> Response {
    write_err(
        StatusCode::BAD_REQUEST,
        "invalid_name",
        "nom : 1 à 32 caractères, sans espace au début ni à la fin",
    )
}

fn pris() -> Response {
    write_err(
        StatusCode::CONFLICT,
        "sound_taken",
        "ce nom de son existe déjà dans ce serveur",
    )
}

fn introuvable() -> Response {
    write_err(StatusCode::NOT_FOUND, "not_found", "introuvable")
}

fn non_modifiable() -> Response {
    write_err(
        StatusCode::NOT_FOUND,
        "not_found",
        "son introuvable ou non modifiable par toi",
    )
}

fn format_audio(octets: &[u8]) -> Option<&'static str> {
    match sniff::detecter(octets) {
        "audio/mpeg" => return Some("audio/mpeg"),
        "application/ogg" => return Some("audio/ogg"),
        "audio/wave" => return Some("audio/wav"),
        _ => {}
    }
    match octets {
        [0xFF, b, _, _, ..] if b & 0xE0 == 0xE0 && b & 0x06 != 0 => Some("audio/mpeg"),
        _ => None,
    }
}

async fn changement(state: &AppState, pool: &sqlx::PgPool, serveur: &str) {
    evenement_serveur(
        state,
        pool,
        serveur,
        "sound.updated",
        &json!({ "server_id": serveur }),
    )
    .await;
}

async fn lister(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
) -> Result<Response, Response> {
    let lignes: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT s.id::text, s.server_id::text, s.name, s.created_by::text FROM server_sounds s
         JOIN server_members m ON m.server_id = s.server_id WHERE m.user_id=$1::uuid ORDER BY lower(s.name)",
    )
    .bind(&u.id)
    .fetch_all(pool(&state)?)
    .await
    .map_err(bd)?;
    let liste: Vec<Value> = lignes
        .into_iter()
        .map(|(id, server_id, name, created_by)| {
            json!({ "id": id, "server_id": server_id, "name": name, "created_by": created_by })
        })
        .collect();
    Ok(write_json(StatusCode::OK, &Value::Array(liste)))
}

async fn creer(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(p): Params,
    Query(q): Requete,
    body: Body,
) -> Result<Response, Response> {
    let pool = pool(&state)?;
    let (sv, _) = acces(&state, &u, param(&p, "id"), 0).await?;
    let nom = q.iter().find(|(k, _)| k == "name").map_or("", |(_, v)| v);
    if !nom_valide(nom) {
        return Ok(nom_invalide());
    }
    let Ok(octets) = to_bytes(body, state.config().max_son_octets).await else {
        return Ok(write_err(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            &format!(
                "son trop lourd ({} Ko maximum)",
                state.config().max_son_octets >> 10
            ),
        ));
    };
    let Some(mime) = format_audio(&octets) else {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "invalid_sound",
            "son MP3, OGG ou WAV attendu",
        ));
    };
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM server_sounds WHERE server_id=$1::uuid")
        .bind(&sv.id)
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    let max = state.config().max_sons;
    if n >= max {
        return Ok(write_err(
            StatusCode::CONFLICT,
            "too_many_sounds",
            &format!("{max} sons au maximum par serveur"),
        ));
    }
    let id = match sqlx::query_scalar::<_, String>(
        "INSERT INTO server_sounds (server_id, name, mime, data, created_by) VALUES ($1::uuid,$2,$3,$4,$5::uuid) RETURNING id::text",
    )
    .bind(&sv.id)
    .bind(nom)
    .bind(mime)
    .bind(&octets[..])
    .bind(&u.id)
    .fetch_one(pool)
    .await
    {
        Ok(id) => id,
        Err(e) if servers::unique(&e) => return Ok(pris()),
        Err(e) => return Err(bd(e)),
    };
    changement(&state, pool, &sv.id).await;
    Ok(write_json(
        StatusCode::CREATED,
        &json!({ "id": id, "server_id": sv.id, "name": nom, "created_by": u.id }),
    ))
}

async fn renommer(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(p): Params,
    body: Body,
) -> Result<Response, Response> {
    let pool = pool(&state)?;
    let (sv, _) = acces(&state, &u, param(&p, "id"), 0).await?;
    let sid = param(&p, "sid");
    if !servers::uuid_valide(sid) {
        return Ok(introuvable());
    }
    let entree = decode(body).await?;
    let nom = champ_texte(&entree, "name").ok_or_else(mauvais)?;
    if !nom_valide(&nom) {
        return Ok(nom_invalide());
    }
    let r = sqlx::query(
        "UPDATE server_sounds s SET name=$4 FROM servers sv WHERE s.id=$1::uuid AND s.server_id=$2::uuid
         AND sv.id = s.server_id AND (sv.owner_id=$3::uuid OR s.created_by=$3::uuid)",
    )
    .bind(sid)
    .bind(&sv.id)
    .bind(&u.id)
    .bind(&nom)
    .execute(pool)
    .await;
    match r {
        Err(e) if servers::unique(&e) => return Ok(pris()),
        Err(e) => return Err(bd(e)),
        Ok(r) if r.rows_affected() == 0 => return Ok(non_modifiable()),
        Ok(_) => {}
    }
    changement(&state, pool, &sv.id).await;
    Ok(sans_contenu())
}

async fn supprimer(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(p): Params,
) -> Result<Response, Response> {
    let pool = pool(&state)?;
    let (sv, _) = acces(&state, &u, param(&p, "id"), 0).await?;
    let sid = param(&p, "sid");
    if !servers::uuid_valide(sid) {
        return Ok(introuvable());
    }
    let r = sqlx::query(
        "DELETE FROM server_sounds s USING servers sv WHERE s.id=$1::uuid AND s.server_id=$2::uuid
         AND sv.id = s.server_id AND (sv.owner_id=$3::uuid OR s.created_by=$3::uuid)",
    )
    .bind(sid)
    .bind(&sv.id)
    .bind(&u.id)
    .execute(pool)
    .await
    .map_err(bd)?;
    if r.rows_affected() == 0 {
        return Ok(non_modifiable());
    }
    changement(&state, pool, &sv.id).await;
    Ok(sans_contenu())
}

async fn audio(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(p): Params,
) -> Result<Response, Response> {
    let sid = param(&p, "sid");
    if !servers::uuid_valide(sid) {
        return Ok(introuvable());
    }
    let Some((donnees, mime)) = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT s.data, s.mime FROM server_sounds s JOIN server_members m ON m.server_id = s.server_id
         WHERE s.id=$1::uuid AND m.user_id=$2::uuid",
    )
    .bind(sid)
    .bind(&u.id)
    .fetch_optional(pool(&state)?)
    .await
    .map_err(bd)?
    else {
        return Ok(introuvable());
    };
    let Ok(type_contenu) = HeaderValue::from_str(&mime) else {
        return Ok(internal());
    };
    let longueur = HeaderValue::from(donnees.len());
    let mut r = donnees.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, type_contenu);
    h.insert(header::CONTENT_LENGTH, longueur);
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400, immutable"),
    );
    Ok(r)
}

async fn jouer(
    State(state): State<AppState>,
    Extension(ctx): Extension<Arc<Contexte>>,
    ActiveUser(u): ActiveUser,
    Path(p): Params,
) -> Result<Response, Response> {
    if !state.vocal_branche() {
        return Ok(write_err(
            StatusCode::NOT_IMPLEMENTED,
            "no_voice",
            "vocal indisponible",
        ));
    }
    let salon = servers::salon_visible(&state, param(&p, "cid"), &u.id).await?;
    if salon.kind != "voice" {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "not_voice_channel",
            "ce salon n'est pas un salon vocal",
        ));
    }
    if !roles::contient(salon.perms, roles::SPEAK) {
        return Ok(write_err(
            StatusCode::FORBIDDEN,
            "forbidden",
            "tu ne peux pas parler dans ce salon",
        ));
    }
    let pool = pool(&state)?;
    let coupe: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM voice_mod WHERE channel_id=$1::uuid AND user_id=$2::uuid AND mic_off)",
    )
    .bind(&salon.id)
    .bind(&u.id)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    if coupe {
        return Ok(write_err(
            StatusCode::FORBIDDEN,
            "muted",
            "ton micro a été coupé par la modération",
        ));
    }
    let sid = param(&p, "sid");
    if !servers::uuid_valide(sid) {
        return Ok(introuvable());
    }
    let existe: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM server_sounds WHERE id=$1::uuid AND server_id=$2::uuid)",
    )
    .bind(sid)
    .bind(&salon.serveur)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    if !existe {
        return Ok(introuvable());
    }
    let presents: Vec<String> = match state.participants_vocal(&salon.id).await {
        Some(Ok(l)) => l
            .iter()
            .filter_map(|p| p["user_id"].as_str().map(str::to_string))
            .collect(),
        Some(Err(_)) => {
            return Ok(write_err(
                StatusCode::BAD_GATEWAY,
                "voice_unavailable",
                "serveur vocal injoignable",
            ));
        }
        None => Vec::new(),
    };
    if !presents.contains(&u.id) {
        return Ok(write_err(
            StatusCode::FORBIDDEN,
            "not_in_voice",
            "rejoins le salon vocal pour jouer un son",
        ));
    }
    if !ctx.lectures.allow(&u.id, LECTURES_MAX, FENETRE) {
        let mut r = write_err(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "trop de sons, patiente un instant",
        );
        r.headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(FENETRE.as_secs()));
        return Ok(r);
    }
    state.publier(
        &presents,
        "sound.played",
        &json!({
            "server_id": salon.serveur,
            "channel_id": salon.id,
            "sound_id": sid,
            "user_id": u.id,
        }),
    );
    Ok(sans_contenu())
}

#[cfg(test)]
mod tests;
