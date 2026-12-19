use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, facultatif, introuvable, invalide, ok, sans_contenu},
    medias::{COLONNES, Media, email, id_chemin},
};

const NOM_MAX: usize = 200;
const AJOUT_MAX: usize = 5000;

#[derive(Serialize, sqlx::FromRow)]
pub struct Album {
    id: Uuid,
    owner: String,
    name: String,
    cover_id: Option<Uuid>,
    count: i64,
    role: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Partage {
    id: Uuid,
    email: String,
    role: String,
    created_at: DateTime<Utc>,
}

const ALBUM: &str = "SELECT a.id, a.proprietaire AS owner, a.nom AS name, \
     COALESCE(a.couverture, (SELECT am.media_id FROM album_medias am JOIN medias m ON m.id = am.media_id \
        WHERE am.album_id = a.id AND m.supprime_le IS NULL ORDER BY m.pris_le DESC LIMIT 1)) AS cover_id, \
     (SELECT count(*) FROM album_medias am JOIN medias m ON m.id = am.media_id \
        WHERE am.album_id = a.id AND m.supprime_le IS NULL) AS count, \
     CASE WHEN a.proprietaire = $1 THEN 'owner' ELSE s.role END AS role, \
     a.cree_le AS created_at, a.modifie_le AS updated_at \
     FROM albums a LEFT JOIN album_partages s ON s.album_id = a.id AND s.email = $2 \
     WHERE (a.proprietaire = $1 OR s.id IS NOT NULL)";

fn nom_valide(nom: &str) -> Result<String, Response> {
    let n = nom.trim();
    if n.is_empty() || n.chars().count() > NOM_MAX || n.chars().any(char::is_control) {
        return Err(invalide("name : 1 à 200 caractères"));
    }
    Ok(n.to_string())
}

fn reserve_au_proprietaire() -> Response {
    erreur(
        StatusCode::FORBIDDEN,
        "forbidden",
        "réservé au propriétaire de l'album",
    )
}

async fn album(state: &AppState, p: &Personne, id: &str) -> Result<Album, Response> {
    let id = id_chemin(id)?;
    sqlx::query_as::<_, Album>(sqlx::AssertSqlSafe(format!("{ALBUM} AND a.id = $3")))
        .bind(p.sub())
        .bind(email(p))
        .bind(id)
        .fetch_optional(state.pool())
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)
}

pub async fn lister(State(state): State<AppState>, p: Personne) -> Response {
    match sqlx::query_as::<_, Album>(sqlx::AssertSqlSafe(format!(
        "{ALBUM} ORDER BY a.modifie_le DESC"
    )))
    .bind(p.sub())
    .bind(email(&p))
    .fetch_all(state.pool())
    .await
    {
        Ok(a) => ok(&a),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
struct Creation {
    #[serde(default)]
    id: Option<Uuid>,
    name: String,
}

pub async fn creer(State(state): State<AppState>, p: Personne, octets: Bytes) -> Response {
    let c: Creation = match corps(&octets, "corps JSON attendu : {id, name}") {
        Ok(c) => c,
        Err(r) => return r,
    };
    let nom = match nom_valide(&c.name) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let id = c.id.unwrap_or_else(Uuid::new_v4);
    let insere = sqlx::query(
        "INSERT INTO albums (id, proprietaire, nom) VALUES ($1, $2, $3) ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .bind(p.sub())
    .bind(nom)
    .execute(state.pool())
    .await;
    let nouveau = match insere {
        Ok(r) => r.rows_affected() == 1,
        Err(e) => return bd(e),
    };
    match album(&state, &p, &id.to_string()).await {
        Ok(a) if nouveau => cree(&a),
        Ok(a) => ok(&a),
        Err(r) => r,
    }
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let medias = sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m JOIN album_medias am ON am.media_id = m.id
         WHERE am.album_id = $1 AND m.supprime_le IS NULL ORDER BY m.pris_le DESC, m.id DESC"
    )))
    .bind(a.id)
    .fetch_all(state.pool())
    .await;
    let medias = match medias {
        Ok(m) => m,
        Err(e) => return bd(e),
    };
    let partages = if a.role == "owner" {
        match sqlx::query_as::<_, Partage>(
            "SELECT id, email, role, cree_le AS created_at FROM album_partages
             WHERE album_id = $1 ORDER BY cree_le",
        )
        .bind(a.id)
        .fetch_all(state.pool())
        .await
        {
            Ok(s) => s,
            Err(e) => return bd(e),
        }
    } else {
        Vec::new()
    };
    ok(&json!({ "album": a, "media": medias, "shares": partages }))
}

#[derive(Deserialize)]
struct Modification {
    #[serde(default)]
    name: Option<String>,
    #[serde(default, deserialize_with = "facultatif")]
    cover_id: Option<Option<Uuid>>,
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let m: Modification = match corps(&octets, "corps JSON attendu") {
        Ok(m) => m,
        Err(r) => return r,
    };
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    if a.role != "owner" {
        return reserve_au_proprietaire();
    }
    let nom = match m.name.as_deref().map(nom_valide).transpose() {
        Ok(n) => n,
        Err(r) => return r,
    };
    if let Some(Some(c)) = m.cover_id {
        let dedans: bool = match sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM album_medias WHERE album_id = $1 AND media_id = $2)",
        )
        .bind(a.id)
        .bind(c)
        .fetch_one(state.pool())
        .await
        {
            Ok(d) => d,
            Err(e) => return bd(e),
        };
        if !dedans {
            return invalide("cover_id : média absent de l'album");
        }
    }
    let r = sqlx::query(
        "UPDATE albums SET nom = COALESCE($2, nom),
             couverture = CASE WHEN $3 THEN $4 ELSE couverture END, modifie_le = now()
         WHERE id = $1",
    )
    .bind(a.id)
    .bind(nom)
    .bind(m.cover_id.is_some())
    .bind(m.cover_id.flatten())
    .execute(state.pool())
    .await;
    if let Err(e) = r {
        return bd(e);
    }
    match album(&state, &p, &id).await {
        Ok(a) => ok(&a),
        Err(r) => r,
    }
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    if a.role != "owner" {
        return reserve_au_proprietaire();
    }
    match sqlx::query("DELETE FROM albums WHERE id = $1")
        .bind(a.id)
        .execute(state.pool())
        .await
    {
        Ok(_) => sans_contenu(),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
struct Ajout {
    ids: Vec<Uuid>,
}

pub async fn ajouter(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let c: Ajout = match corps(&octets, "corps JSON attendu : {ids}") {
        Ok(c) => c,
        Err(r) => return r,
    };
    if c.ids.is_empty() || c.ids.len() > AJOUT_MAX {
        return invalide("ids : de 1 à 5000 médias");
    }
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    if a.role == "read" {
        return erreur(
            StatusCode::FORBIDDEN,
            "forbidden",
            "album partagé en lecture seule",
        );
    }
    let r = sqlx::query(
        "INSERT INTO album_medias (album_id, media_id, ajoute_par)
         SELECT $1, m.id, $2 FROM medias m
         WHERE m.id = ANY($3) AND m.proprietaire = $2 AND m.supprime_le IS NULL
         ON CONFLICT DO NOTHING",
    )
    .bind(a.id)
    .bind(p.sub())
    .bind(&c.ids)
    .execute(state.pool())
    .await;
    let n = match r {
        Ok(r) => r.rows_affected(),
        Err(e) => return bd(e),
    };
    if let Err(e) = sqlx::query("UPDATE albums SET modifie_le = now() WHERE id = $1")
        .bind(a.id)
        .execute(state.pool())
        .await
    {
        return bd(e);
    }
    ok(&json!({ "added": n }))
}

pub async fn retirer(
    State(state): State<AppState>,
    p: Personne,
    Path((id, media)): Path<(String, String)>,
) -> Response {
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let media = match id_chemin(&media) {
        Ok(m) => m,
        Err(r) => return r,
    };
    let r = sqlx::query(
        "DELETE FROM album_medias WHERE album_id = $1 AND media_id = $2 AND ($3 OR ajoute_par = $4)",
    )
    .bind(a.id)
    .bind(media)
    .bind(a.role == "owner")
    .bind(p.sub())
    .execute(state.pool())
    .await;
    match r {
        Ok(r) if r.rows_affected() == 1 => sans_contenu(),
        Ok(_) => introuvable(),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
struct NouveauPartage {
    email: String,
    role: String,
}

pub async fn partager(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let c: NouveauPartage = match corps(&octets, "corps JSON attendu : {email, role}") {
        Ok(c) => c,
        Err(r) => return r,
    };
    let adresse = c.email.trim().to_lowercase();
    let valide = adresse.len() <= 254
        && adresse
            .split_once('@')
            .is_some_and(|(u, d)| !u.is_empty() && d.contains('.') && !d.starts_with('.'))
        && !adresse.chars().any(|c| c.is_whitespace() || c.is_control());
    if !valide {
        return invalide("email invalide");
    }
    if !matches!(c.role.as_str(), "read" | "add") {
        return invalide("role : read ou add");
    }
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    if a.role != "owner" {
        return reserve_au_proprietaire();
    }
    if adresse == email(&p) {
        return invalide("l'album vous appartient déjà");
    }
    match sqlx::query_as::<_, Partage>(
        "INSERT INTO album_partages (id, album_id, email, role) VALUES ($1, $2, $3, $4)
         ON CONFLICT (album_id, email) DO UPDATE SET role = EXCLUDED.role
         RETURNING id, email, role, cree_le AS created_at",
    )
    .bind(Uuid::new_v4())
    .bind(a.id)
    .bind(adresse)
    .bind(c.role)
    .fetch_one(state.pool())
    .await
    {
        Ok(s) => cree(&s),
        Err(e) => bd(e),
    }
}

pub async fn departager(
    State(state): State<AppState>,
    p: Personne,
    Path((id, partage)): Path<(String, String)>,
) -> Response {
    let a = match album(&state, &p, &id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let partage = match id_chemin(&partage) {
        Ok(s) => s,
        Err(r) => return r,
    };
    match sqlx::query(
        "DELETE FROM album_partages WHERE id = $1 AND album_id = $2 AND ($3 OR email = $4)",
    )
    .bind(partage)
    .bind(a.id)
    .bind(a.role == "owner")
    .bind(email(&p))
    .execute(state.pool())
    .await
    {
        Ok(r) if r.rows_affected() == 1 => sans_contenu(),
        Ok(_) => introuvable(),
        Err(e) => bd(e),
    }
}
