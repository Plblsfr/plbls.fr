use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    entree::Auteur,
    etat::AppState,
    http::{bd, corps, cree, erreur, introuvable, ok, sans_contenu},
};

const LOGS_MAX: usize = 40_000;
const CATEGORIES: [&str; 9] = [
    "",
    "messages",
    "vocal",
    "ecran",
    "notifications",
    "autre",
    "interface",
    "compte",
    "personne",
];
const PLATEFORMES: [&str; 5] = ["", "web", "pwa", "desktop", "android"];
const STATUTS: [&str; 5] = ["new", "in_progress", "resolved", "rejected", "duplicate"];

static SECRETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)eyJ[\w-]+\.[\w-]+\.[\w-]*|\bBearer\s+[\w.~+/=-]+|(?:token|password|passwd|mot_de_passe|secret|authorization|apikey|api_key)["']?\s*[:=]\s*(?:"[^"]*"|'[^']*'|[^\s&,;}]+)"#,
    )
    .expect("expression des secrets")
});

fn trop_long(s: &str, n: usize) -> bool {
    s.chars().count() > n
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Nouveau {
    service: String,
    title: String,
    description: String,
    category: String,
    platform: String,
    tech: Option<BTreeMap<String, Option<String>>>,
    logs: String,
}

impl Nouveau {
    fn valide(&self) -> bool {
        let tech = self.tech.iter().flatten();
        !self.title.is_empty()
            && !trop_long(&self.title, 120)
            && !self.description.is_empty()
            && !trop_long(&self.description, 4000)
            && self.service.len() <= 30
            && self
                .service
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-')
            && CATEGORIES.contains(&self.category.as_str())
            && PLATEFORMES.contains(&self.platform.as_str())
            && self.logs.len() <= LOGS_MAX
            && tech.clone().count() <= 20
            && tech.clone().all(|(k, v)| {
                !k.is_empty()
                    && !trop_long(k, 40)
                    && !trop_long(v.as_deref().unwrap_or_default(), 300)
            })
    }
}

fn refuse(message: &str) -> Response {
    erreur(StatusCode::BAD_REQUEST, "invalid_report", message)
}

pub async fn creer(
    State(state): State<AppState>,
    auteur: Auteur,
    octets: Bytes,
) -> Result<Response, Response> {
    let mut n: Nouveau = corps(&octets, "JSON invalide")?;
    n.title = n.title.trim().to_string();
    n.description = n.description.trim().to_string();
    if !n.valide() {
        return Err(refuse(
            "signalement : titre (120 car.) et description (4000 car.) obligatoires, catégorie et plateforme connues, 40 000 caractères de logs au plus",
        ));
    }
    let mut tx = state.pool().begin().await.map_err(bd)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&auteur.sub)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    let recents: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM signalements WHERE auteur = $1 AND cree_a > now() - interval '1 hour'",
    )
    .bind(&auteur.sub)
    .fetch_one(&mut *tx)
    .await
    .map_err(bd)?;
    if recents >= state.config().signalements_heure {
        return Err(erreur(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_reports",
            &format!(
                "{} signalements par heure au maximum",
                state.config().signalements_heure
            ),
        ));
    }
    let tech: BTreeMap<String, String> = n
        .tech
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, v.unwrap_or_default()))
        .collect();
    let (id, statut): (String, String) = sqlx::query_as(
        "INSERT INTO signalements (auteur, auteur_nom, service, titre, description, categorie, plateforme, technique, logs)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id::text, statut",
    )
    .bind(&auteur.sub)
    .bind(&auteur.nom)
    .bind(&n.service)
    .bind(&n.title)
    .bind(&n.description)
    .bind(&n.category)
    .bind(&n.platform)
    .bind(json!(tech))
    .bind(SECRETS.replace_all(&n.logs, "[masqué]").as_ref())
    .fetch_one(&mut *tx)
    .await
    .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(cree(&json!({ "id": id, "status": statut })))
}

fn type_image(o: &[u8]) -> Option<&'static str> {
    match o {
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

pub async fn joindre(
    State(state): State<AppState>,
    auteur: Auteur,
    Path(id): Path<String>,
    image: Bytes,
) -> Result<Response, Response> {
    let Some(genre) = type_image(&image) else {
        return Err(erreur(
            StatusCode::BAD_REQUEST,
            "invalid_files",
            "une capture est une image PNG, JPEG, GIF ou WebP",
        ));
    };
    let mut tx = state.pool().begin().await.map_err(bd)?;
    let ouvert: Option<i64> = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM captures c WHERE c.signalement = s.id) FROM signalements s
         WHERE s.id::text = $1 AND s.auteur = $2 AND s.cree_a > now() - interval '1 hour' FOR UPDATE",
    )
    .bind(&id)
    .bind(&auteur.sub)
    .fetch_optional(&mut *tx)
    .await
    .map_err(bd)?;
    let max = state.config().captures_max;
    match ouvert {
        None => return Err(introuvable()),
        Some(n) if n >= max as i64 => {
            return Err(erreur(
                StatusCode::BAD_REQUEST,
                "invalid_files",
                &format!("{max} captures au plus par signalement"),
            ));
        }
        Some(_) => {}
    }
    sqlx::query("INSERT INTO captures (signalement, type, contenu) VALUES ($1::uuid, $2, $3)")
        .bind(&id)
        .bind(genre)
        .bind(image.as_ref())
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(sans_contenu())
}

#[derive(Serialize, sqlx::FromRow)]
struct Resume {
    id: String,
    created_at: DateTime<Utc>,
    service: String,
    title: String,
    category: String,
    platform: String,
    status: String,
    duplicate_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replies: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    seen: bool,
}

const RESUME: &str = "id::text, cree_a AS created_at, service, titre AS title, categorie AS category, plateforme AS platform,
    statut AS status, doublon_de::text AS duplicate_of";

pub async fn les_miens(
    State(state): State<AppState>,
    auteur: Auteur,
) -> Result<Response, Response> {
    let l: Vec<Resume> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {RESUME}, reponses AS replies, NULL AS author, false AS seen FROM signalements
         WHERE auteur = $1 ORDER BY cree_a DESC LIMIT 100"
    )))
    .bind(&auteur.sub)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&l))
}

async fn trouver(pool: &PgPool, q: &HashMap<String, String>) -> Result<Vec<Resume>, sqlx::Error> {
    let filtre = |nom: &str| q.get(nom).cloned().unwrap_or_default();
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {RESUME}, NULL::jsonb AS replies, auteur_nom AS author, vu AS seen FROM signalements
         WHERE ($1 = '' OR statut = $1) AND ($2 = '' OR categorie = $2) AND ($3 = '' OR plateforme = $3)
           AND ($4 = '' OR service = $4) AND ($5 = '' OR auteur = $5)
           AND ($6 = '' OR position(lower($6) in lower(titre || ' ' || description || ' ' || auteur_nom)) > 0)
         ORDER BY cree_a DESC LIMIT 200"
    )))
    .bind(filtre("status"))
    .bind(filtre("category"))
    .bind(filtre("platform"))
    .bind(filtre("service"))
    .bind(filtre("author_sub"))
    .bind(filtre("q"))
    .fetch_all(pool)
    .await
}

pub async fn nouveaux(state: &AppState) -> Option<Value> {
    let q = HashMap::from([("status".to_string(), "new".to_string())]);
    trouver(state.pool(), &q).await.ok().map(|l| json!(l))
}

pub async fn lister(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    Ok(ok(&trouver(state.pool(), &q).await.map_err(bd)?))
}

async fn detail(pool: &PgPool, id: &str) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT jsonb_build_object('id', s.id, 'author', s.auteur_nom, 'author_sub', s.auteur, 'created_at', s.cree_a,
             'service', s.service, 'title', s.titre, 'description', s.description, 'category', s.categorie,
             'platform', s.plateforme, 'tech', s.technique, 'logs', s.logs, 'status', s.statut,
             'duplicate_of', s.doublon_de, 'notes', s.notes, 'replies', s.reponses, 'seen', s.vu,
             'attachments', (SELECT coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'mime', c.type) ORDER BY c.cree_a), '[]')
                             FROM captures c WHERE c.signalement = s.id))
         FROM signalements s WHERE s.id::text = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn lire(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    sqlx::query("UPDATE signalements SET vu = true WHERE id::text = $1")
        .bind(&id)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    let v = detail(state.pool(), &id).await.map_err(bd)?;
    v.map(|v| ok(&v)).ok_or_else(introuvable)
}

#[derive(Deserialize)]
struct Suite {
    status: String,
    duplicate_of: Option<String>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    reply: String,
}

pub async fn modifier(
    State(state): State<AppState>,
    Path(id): Path<String>,
    octets: Bytes,
) -> Result<Response, Response> {
    let s: Suite = corps(&octets, "JSON invalide")?;
    if !STATUTS.contains(&s.status.as_str())
        || trop_long(&s.notes, 4000)
        || trop_long(&s.reply, 4000)
    {
        return Err(refuse(
            "statut inconnu ; notes et réponse de 4000 caractères au plus",
        ));
    }
    let origine = s.duplicate_of.filter(|_| s.status == "duplicate");
    if s.status == "duplicate" {
        let existe: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM signalements WHERE id::text = $1 AND id::text <> $2)",
        )
        .bind(&origine)
        .bind(&id)
        .fetch_one(state.pool())
        .await
        .map_err(bd)?;
        if !existe {
            return Err(erreur(
                StatusCode::BAD_REQUEST,
                "invalid_duplicate",
                "un doublon renvoie vers un autre signalement existant",
            ));
        }
    }
    sqlx::query(
        "UPDATE signalements SET statut = $2, doublon_de = $3::uuid, notes = $4, vu = true,
             reponses = CASE WHEN $5 = '' THEN reponses ELSE reponses || jsonb_build_object('text', $5, 'at', now()) END
         WHERE id::text = $1",
    )
    .bind(&id)
    .bind(&s.status)
    .bind(&origine)
    .bind(s.notes.trim())
    .bind(s.reply.trim())
    .execute(state.pool())
    .await
    .map_err(bd)?;
    let v = detail(state.pool(), &id).await.map_err(bd)?;
    v.map(|v| ok(&v)).ok_or_else(introuvable)
}

pub async fn supprimer(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let n = sqlx::query("DELETE FROM signalements WHERE id::text = $1")
        .bind(&id)
        .execute(state.pool())
        .await
        .map_err(bd)?
        .rows_affected();
    if n == 0 {
        return Err(introuvable());
    }
    Ok(sans_contenu())
}

pub async fn capture(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let (genre, contenu): (String, Vec<u8>) =
        sqlx::query_as("SELECT type, contenu FROM captures WHERE id::text = $1")
            .bind(&id)
            .fetch_optional(state.pool())
            .await
            .map_err(bd)?
            .ok_or_else(introuvable)?;
    let mut r = Response::new(Body::from(contenu));
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&genre)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    Ok(r)
}
