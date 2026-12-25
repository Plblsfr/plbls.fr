use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use commun::comptes;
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
    owner_name: String,
    shared_with: serde_json::Value,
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
    account: Option<String>,
    name: String,
    email: String,
    role: String,
    created_at: DateTime<Utc>,
}

const ALBUM: &str = "SELECT a.id, a.proprietaire AS owner, COALESCE(s.proprietaire_nom, '') AS owner_name, a.nom AS name, \
     CASE WHEN a.proprietaire = $1 THEN COALESCE((SELECT jsonb_agg(jsonb_build_object('account', p.compte, 'name', \
        CASE WHEN p.nom = '' AND p.email NOT LIKE 'compte:%' THEN p.email ELSE p.nom END) ORDER BY p.cree_le) \
        FROM album_partages p WHERE p.album_id = a.id), '[]') ELSE '[]' END AS shared_with, \
     COALESCE(a.couverture, (SELECT am.media_id FROM album_medias am JOIN medias m ON m.id = am.media_id \
        WHERE am.album_id = a.id AND m.supprime_le IS NULL ORDER BY m.pris_le DESC LIMIT 1)) AS cover_id, \
     (SELECT count(*) FROM album_medias am JOIN medias m ON m.id = am.media_id \
        WHERE am.album_id = a.id AND m.supprime_le IS NULL) AS count, \
     CASE WHEN a.proprietaire = $1 THEN 'owner' ELSE s.role END AS role, \
     a.cree_le AS created_at, a.modifie_le AS updated_at \
     FROM albums a LEFT JOIN album_partages s ON s.album_id = a.id \
        AND (s.compte = $1 OR (s.compte IS NULL AND s.email = $2)) \
     WHERE (a.proprietaire = $1 OR s.id IS NOT NULL)";

const PARTAGE: &str = "p.id, p.compte AS account, p.nom AS name, \
     CASE WHEN p.email = 'compte:' || p.compte THEN p.nom ELSE p.email END AS email, p.role, p.cree_le AS created_at";

async fn rattacher(state: &AppState, p: &Personne) -> Result<(), Response> {
    let adresses: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT s.email FROM album_partages s JOIN albums a ON a.id = s.album_id
         WHERE a.proprietaire = $1 AND s.compte IS NULL LIMIT 500",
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
    for (adresse, sub) in comptes {
        sqlx::query(
            "UPDATE album_partages s SET compte = $3 FROM albums a
             WHERE a.id = s.album_id AND a.proprietaire = $1 AND s.email = $2 AND s.compte IS NULL
             AND NOT EXISTS (SELECT 1 FROM album_partages x WHERE x.album_id = s.album_id AND x.compte = $3)",
        )
        .bind(p.sub())
        .bind(adresse)
        .bind(sub)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    }
    Ok(())
}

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
    if let Err(r) = rattacher(&state, &p).await {
        return r;
    }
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
        if let Err(r) = rattacher(&state, &p).await {
            return r;
        }
        match sqlx::query_as::<_, Partage>(sqlx::AssertSqlSafe(format!(
            "SELECT {PARTAGE} FROM album_partages p WHERE p.album_id = $1 ORDER BY p.cree_le"
        )))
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
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    name: String,
    role: String,
}

pub async fn partager(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    match partager_(&state, &p, &id, &octets).await {
        Ok(s) => cree(&s),
        Err(r) => r,
    }
}

async fn partager_(
    state: &AppState,
    p: &Personne,
    id: &str,
    octets: &[u8],
) -> Result<Partage, Response> {
    let c: NouveauPartage = corps(
        octets,
        "corps JSON attendu : {account ou email, name, role}",
    )?;
    if !matches!(c.role.as_str(), "read" | "add") {
        return Err(invalide("role : read ou add"));
    }
    let nom =
        comptes::nom_valide(&c.name).ok_or_else(|| invalide("name : 100 caractères au plus"))?;
    let a = album(state, p, id).await?;
    if a.role != "owner" {
        return Err(reserve_au_proprietaire());
    }
    let compte = state
        .destinataire(p.sub(), c.account.as_deref(), c.email.as_deref())
        .await?;
    rattacher(state, p).await?;
    let adresse = c.email.as_deref().and_then(comptes::courriel_valide);
    if let Some(adresse) = &adresse {
        sqlx::query(
            "UPDATE album_partages s SET compte = $3 WHERE s.album_id = $1 AND s.email = $2 AND s.compte IS NULL
             AND NOT EXISTS (SELECT 1 FROM album_partages x WHERE x.album_id = $1 AND x.compte = $3)",
        )
            .bind(a.id)
            .bind(adresse)
            .bind(&compte)
            .execute(state.pool())
            .await
            .map_err(bd)?;
    }
    let etiquette = match (nom, &adresse) {
        ("", Some(adresse)) => adresse.as_str(),
        _ => nom,
    };
    sqlx::query_as::<_, Partage>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO album_partages AS p (id, album_id, email, role, compte, nom, proprietaire_nom)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (album_id, compte) WHERE compte IS NOT NULL
         DO UPDATE SET role = EXCLUDED.role, nom = COALESCE(NULLIF($8, ''), p.nom), proprietaire_nom = EXCLUDED.proprietaire_nom
         RETURNING {PARTAGE}"
    )))
    .bind(Uuid::new_v4())
    .bind(a.id)
    .bind(format!("compte:{compte}"))
    .bind(c.role)
    .bind(&compte)
    .bind(etiquette)
    .bind(&p.identite.nom)
    .bind(nom)
    .fetch_one(state.pool())
    .await
    .map_err(bd)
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
        "DELETE FROM album_partages WHERE id = $1 AND album_id = $2
         AND ($3 OR compte = $5 OR (compte IS NULL AND email = $4))",
    )
    .bind(partage)
    .bind(a.id)
    .bind(a.role == "owner")
    .bind(email(&p))
    .bind(p.sub())
    .execute(state.pool())
    .await
    {
        Ok(r) if r.rows_affected() == 1 => sans_contenu(),
        Ok(_) => introuvable(),
        Err(e) => bd(e),
    }
}
