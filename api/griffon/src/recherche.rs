use axum::{
    extract::{Query, State},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    acces,
    etat::AppState,
    garde::Personne,
    http::{bd, invalide, ok},
};

pub const REQUETE_MAX: usize = 200;
pub const RESULTATS_MAX: i64 = 50;
pub const DEBUT: &str = "\u{e000}";
pub const FIN: &str = "\u{e001}";

#[derive(Deserialize)]
pub struct Requete {
    #[serde(default)]
    q: String,
    #[serde(default)]
    tag: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Resultat {
    id: Uuid,
    folder_id: Option<Uuid>,
    title: String,
    snippet: String,
    tags: Vec<String>,
    updated_at: DateTime<Utc>,
}

pub async fn chercher(
    State(state): State<AppState>,
    p: Personne,
    Query(r): Query<Requete>,
) -> Response {
    let q = r.q.trim();
    let tag = r
        .tag
        .as_deref()
        .map(|t| t.trim().trim_start_matches('#').to_lowercase())
        .filter(|t| !t.is_empty());
    if q.chars().count() > REQUETE_MAX {
        return invalide("recherche trop longue (200 caractères au plus)");
    }
    if q.is_empty() && tag.is_none() {
        return ok(&serde_json::json!({ "results": [] }));
    }
    let sql = format!(
        "WITH q AS (SELECT websearch_to_tsquery('french', $3) AS t)
         SELECT n.id, n.dossier_id AS folder_id, n.titre AS title,
                CASE WHEN $3 = '' THEN left(n.contenu, 200)
                     ELSE ts_headline('french', n.contenu, q.t,
                          'StartSel={DEBUT}, StopSel={FIN}, MaxWords=30, MinWords=10, MaxFragments=2, FragmentDelimiter=\" … \"')
                END AS snippet,
                n.tags, n.modifie_le AS updated_at
         FROM notes n JOIN acces_notes($1, $2) a ON a.id = n.id, q
         WHERE n.supprime_le IS NULL
           AND ($3 = '' OR n.recherche @@ q.t OR n.titre ILIKE $4 ESCAPE '\\')
           AND ($5::text IS NULL OR $5 = ANY (n.tags))
         ORDER BY CASE WHEN $3 = '' THEN 0 ELSE ts_rank_cd(n.recherche, q.t) END DESC,
                  (n.titre ILIKE $4 ESCAPE '\\') DESC, n.modifie_le DESC
         LIMIT {RESULTATS_MAX}"
    );
    match sqlx::query_as::<_, Resultat>(sqlx::AssertSqlSafe(sql))
        .bind(p.sub())
        .bind(acces::courriel(&p))
        .bind(q)
        .bind(commun::sql::contient(q))
        .bind(tag)
        .fetch_all(state.pool())
        .await
    {
        Ok(r) => ok(&serde_json::json!({ "results": r })),
        Err(e) => bd(e),
    }
}
