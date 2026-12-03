use axum::{
    extract::{Query, State},
    response::Response,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    acces::{self, COLONNES_DOSSIER, COLONNES_NOTE, Dossier, Note},
    etat::AppState,
    garde::Personne,
    http::{bd, ok},
};

#[derive(Deserialize)]
pub struct Depuis {
    #[serde(default)]
    since: i64,
}

#[derive(Serialize)]
struct Visibles {
    folders: Vec<Uuid>,
    notes: Vec<Uuid>,
}

#[derive(Serialize)]
struct Reponse {
    cursor: i64,
    folders: Vec<Dossier>,
    notes: Vec<Note>,
    visible: Visibles,
}

pub async fn synchroniser(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<Depuis>,
) -> Response {
    match synchroniser_(&state, &p, q.since.max(0)).await {
        Ok(r) => ok(&r),
        Err(e) => bd(e),
    }
}

async fn synchroniser_(
    state: &AppState,
    p: &Personne,
    depuis: i64,
) -> Result<Reponse, sqlx::Error> {
    let mut tx = state.pool().begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let courriel = acces::courriel(p);
    let sql = format!(
        "SELECT {COLONNES_DOSSIER} FROM dossiers d JOIN acces_dossiers($1, $2) a ON a.id = d.id
         WHERE d.revision > $3 ORDER BY d.revision"
    );
    let folders: Vec<Dossier> = sqlx::query_as::<_, Dossier>(sqlx::AssertSqlSafe(sql))
        .bind(p.sub())
        .bind(&courriel)
        .bind(depuis)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(Dossier::avec_role)
        .collect();
    let sql = format!(
        "SELECT {COLONNES_NOTE} FROM notes n JOIN acces_notes($1, $2) a ON a.id = n.id
         WHERE n.revision > $3 ORDER BY n.revision"
    );
    let notes: Vec<Note> = sqlx::query_as::<_, Note>(sqlx::AssertSqlSafe(sql))
        .bind(p.sub())
        .bind(&courriel)
        .bind(depuis)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(Note::avec_role)
        .collect();
    let visible = Visibles {
        folders: sqlx::query_scalar("SELECT id FROM acces_dossiers($1, $2) ORDER BY id")
            .bind(p.sub())
            .bind(&courriel)
            .fetch_all(&mut *tx)
            .await?,
        notes: sqlx::query_scalar("SELECT id FROM acces_notes($1, $2) ORDER BY id")
            .bind(p.sub())
            .bind(&courriel)
            .fetch_all(&mut *tx)
            .await?,
    };
    tx.commit().await?;
    let cursor = folders
        .iter()
        .map(|d| d.revision)
        .chain(notes.iter().map(|n| n.revision))
        .fold(depuis, i64::max);
    Ok(Reponse {
        cursor,
        folders,
        notes,
        visible,
    })
}
