use axum::{http::StatusCode, response::Response};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{garde::Personne, http::erreur};

pub const VERROU_ECRITURE: i64 = 0x0067_7269_6666_6f6e;
pub const LECTURE: i32 = 1;
pub const ECRITURE: i32 = 2;
pub const PROPRIETAIRE: i32 = 3;

pub const TITRE_MAX: usize = 300;
pub const NOM_MAX: usize = 200;
pub const CONTENU_MAX: usize = 1_000_000;
pub const SANS_TITRE: &str = "Sans titre";

pub fn role(rang: i32) -> &'static str {
    match rang {
        PROPRIETAIRE => "owner",
        ECRITURE => "write",
        _ => "read",
    }
}

pub fn courriel(p: &Personne) -> String {
    p.identite.email.trim().to_lowercase()
}

pub fn id_chemin(texte: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(texte).map_err(|_| crate::http::introuvable())
}

pub fn id_corps(texte: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(texte).map_err(|_| crate::http::invalide("identifiant invalide (UUID attendu)"))
}

pub fn interdit_ecriture() -> Response {
    erreur(StatusCode::FORBIDDEN, "read_only", "lecture seule")
}

pub fn reserve_au_proprietaire() -> Response {
    erreur(
        StatusCode::FORBIDDEN,
        "owner_only",
        "réservé au propriétaire",
    )
}

pub async fn verrouiller(c: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(VERROU_ECRITURE)
        .execute(c)
        .await
        .map(|_| ())
}

pub async fn rang_note(
    c: &mut PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT rang FROM acces_notes($1, $2) WHERE id = $3")
        .bind(p.sub())
        .bind(courriel(p))
        .bind(id)
        .fetch_optional(c)
        .await
}

pub async fn rang_dossier(
    c: &mut PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT rang FROM acces_dossiers($1, $2) WHERE id = $3")
        .bind(p.sub())
        .bind(courriel(p))
        .bind(id)
        .fetch_optional(c)
        .await
}

pub struct Cible {
    pub proprietaire: String,
}

pub async fn dossier_cible(
    c: &mut PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<Result<Cible, Response>, sqlx::Error> {
    if rang_dossier(c, p, id).await?.unwrap_or(0) < ECRITURE {
        return Ok(Err(erreur(
            StatusCode::NOT_FOUND,
            "folder_not_found",
            "dossier introuvable ou en lecture seule",
        )));
    }
    let (proprietaire, supprime): (String, bool) =
        sqlx::query_as("SELECT proprietaire, supprime_le IS NOT NULL FROM dossiers WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *c)
            .await?;
    if supprime {
        return Ok(Err(erreur(
            StatusCode::CONFLICT,
            "folder_deleted",
            "dossier dans la corbeille",
        )));
    }
    Ok(Ok(Cible { proprietaire }))
}

pub fn titre(brut: &str) -> Result<String, Response> {
    let t = brut.trim();
    if t.chars().count() > TITRE_MAX {
        return Err(crate::http::invalide(
            "titre trop long (300 caractères au plus)",
        ));
    }
    if t.chars().any(char::is_control) {
        return Err(crate::http::invalide("titre invalide"));
    }
    Ok(if t.is_empty() {
        SANS_TITRE.into()
    } else {
        t.into()
    })
}

pub fn nom_dossier(brut: &str) -> Result<String, Response> {
    let t = brut.trim();
    if t.is_empty() || t.chars().count() > NOM_MAX || t.chars().any(char::is_control) {
        return Err(crate::http::invalide(
            "nom de dossier invalide (1 à 200 caractères)",
        ));
    }
    Ok(t.into())
}

pub fn contenu(brut: &str) -> Result<(), Response> {
    if brut.len() > CONTENU_MAX {
        return Err(crate::http::erreur(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "note trop longue (1 Mo au plus)",
        ));
    }
    if brut.contains('\0') {
        return Err(crate::http::invalide("contenu invalide"));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Note {
    pub id: Uuid,
    pub folder_id: Option<Uuid>,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub version: i32,
    pub revision: i64,
    #[serde(skip)]
    pub owner: String,
    pub updated_by: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub rang: i32,
    #[sqlx(skip)]
    pub role: &'static str,
}

pub const COLONNES_NOTE: &str = "n.id, n.dossier_id AS folder_id, n.titre AS title, n.contenu AS content, \
     n.tags, n.liens AS links, n.version, n.revision, n.proprietaire AS owner, n.modifie_par AS updated_by, \
     n.cree_le AS created_at, n.modifie_le AS updated_at, n.supprime_le AS deleted_at, a.rang";

impl Note {
    pub fn avec_role(mut self) -> Self {
        self.role = role(self.rang);
        self
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Dossier {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub rang: i32,
    #[sqlx(skip)]
    pub role: &'static str,
}

pub const COLONNES_DOSSIER: &str = "d.id, d.parent_id, d.nom AS name, d.revision, d.cree_le AS created_at, \
     d.modifie_le AS updated_at, d.supprime_le AS deleted_at, a.rang";

impl Dossier {
    pub fn avec_role(mut self) -> Self {
        self.role = role(self.rang);
        self
    }
}

pub async fn note(
    c: &mut PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<Option<Note>, sqlx::Error> {
    let sql = format!(
        "SELECT {COLONNES_NOTE} FROM notes n JOIN acces_notes($1, $2) a ON a.id = n.id WHERE n.id = $3"
    );
    Ok(sqlx::query_as::<_, Note>(sqlx::AssertSqlSafe(sql))
        .bind(p.sub())
        .bind(courriel(p))
        .bind(id)
        .fetch_optional(c)
        .await?
        .map(Note::avec_role))
}

pub async fn dossier(
    c: &mut PgConnection,
    p: &Personne,
    id: Uuid,
) -> Result<Option<Dossier>, sqlx::Error> {
    let sql = format!(
        "SELECT {COLONNES_DOSSIER} FROM dossiers d JOIN acces_dossiers($1, $2) a ON a.id = d.id WHERE d.id = $3"
    );
    Ok(sqlx::query_as::<_, Dossier>(sqlx::AssertSqlSafe(sql))
        .bind(p.sub())
        .bind(courriel(p))
        .bind(id)
        .fetch_optional(c)
        .await?
        .map(Dossier::avec_role))
}

pub async fn transaction(
    pool: &PgPool,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    verrouiller(&mut tx).await?;
    Ok(tx)
}
