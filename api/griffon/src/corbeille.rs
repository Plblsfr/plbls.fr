use axum::{extract::State, response::Response};
use uuid::Uuid;

use crate::{
    acces,
    etat::AppState,
    garde::Personne,
    http::{bd, sans_contenu},
};

enum Portee {
    Anciens(i32),
    De(String),
}

impl Portee {
    fn condition(&self) -> &'static str {
        match self {
            Portee::Anciens(_) => "supprime_le < now() - make_interval(days => $1)",
            Portee::De(_) => "proprietaire = $1 AND supprime_le IS NOT NULL",
        }
    }
}

macro_rules! lier {
    ($q:expr, $portee:expr) => {
        match $portee {
            Portee::Anciens(j) => $q.bind(*j),
            Portee::De(s) => $q.bind(s.clone()),
        }
    };
}

async fn effacer(state: &AppState, portee: Portee) -> Result<usize, sqlx::Error> {
    let c = portee.condition();
    let notes = format!("SELECT id FROM notes WHERE {c}");
    let dossiers = format!("SELECT id FROM dossiers WHERE {c}");
    let mut tx = acces::transaction(state.pool()).await?;
    let q = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "SELECT f.id FROM fichiers f JOIN notes n ON n.id = f.note_id
         WHERE n.id IN ({notes}) OR n.dossier_id IN ({dossiers})"
    )));
    let fichiers = lier!(q, &portee).fetch_all(&mut *tx).await?;
    let q = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "DELETE FROM notes WHERE id IN ({notes}) OR dossier_id IN ({dossiers}) RETURNING id"
    )));
    let n = lier!(q, &portee).fetch_all(&mut *tx).await?.len();
    let q = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "DELETE FROM dossiers WHERE id IN ({dossiers}) RETURNING id"
    )));
    let d = lier!(q, &portee).fetch_all(&mut *tx).await?.len();
    tx.commit().await?;
    for f in fichiers {
        crate::fichiers::effacer_du_disque(state, f).await;
    }
    Ok(n + d)
}

pub async fn purger(state: &AppState) -> Result<usize, sqlx::Error> {
    effacer(state, Portee::Anciens(state.config().corbeille_jours)).await
}

pub async fn vider(State(state): State<AppState>, p: Personne) -> Response {
    match effacer(&state, Portee::De(p.sub().to_string())).await {
        Ok(_) => sans_contenu(),
        Err(e) => bd(e),
    }
}
