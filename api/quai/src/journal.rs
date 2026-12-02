use std::collections::HashMap;

use axum::extract::{Query, State};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{Row, SqlitePool};

use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, ok},
};

const LIMITE_DEFAUT: i64 = 50;
const LIMITE_MAX: i64 = 200;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entree {
    pub id: i64,
    #[serde(rename = "at")]
    pub le: String,
    pub sub: String,
    #[serde(rename = "name")]
    pub nom: String,
    pub action: String,
    #[serde(rename = "target")]
    pub cible: String,
    pub details: Value,
    #[serde(rename = "result")]
    pub resultat: String,
    pub message: Option<String>,
}

pub async fn noter<T>(
    base: &SqlitePool,
    p: &Personne,
    action: &str,
    cible: &str,
    details: Value,
    issue: &Result<T, Erreur>,
) {
    let (resultat, message) = match issue {
        Ok(_) => ("ok", None),
        Err(e) => ("echec", Some(format!("{} : {}", e.code, e.message))),
    };
    let r = sqlx::query(
        "INSERT INTO journal (le, sub, nom, action, cible, details, resultat, message)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(p.sub())
    .bind(&p.identite.nom)
    .bind(action)
    .bind(cible)
    .bind(details.to_string())
    .bind(resultat)
    .bind(message)
    .execute(base)
    .await;
    if let Err(e) = r {
        tracing::error!("journal d'audit non écrit ({action} {cible}) : {e}");
    }
    tracing::info!(sub = p.sub(), action, cible, resultat, "audit");
}

pub async fn lister(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let entier = |k: &str| -> Result<Option<i64>, Erreur> {
        q.get(k)
            .map(|v| {
                v.parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| Erreur::invalide(format!("{k} : entier positif attendu")))
            })
            .transpose()
    };
    let limite = entier("limit")?.unwrap_or(LIMITE_DEFAUT).min(LIMITE_MAX);
    let avant = entier("before")?.unwrap_or(i64::MAX);
    let cible = q.get("target").filter(|c| !c.is_empty());
    let lignes = sqlx::query(
        "SELECT id, le, sub, nom, action, cible, details, resultat, message FROM journal
         WHERE id < ? AND (? IS NULL OR cible = ?) ORDER BY id DESC LIMIT ?",
    )
    .bind(avant)
    .bind(cible)
    .bind(cible)
    .bind(limite + 1)
    .fetch_all(state.base())
    .await?;
    let mut entrees: Vec<Entree> = lignes
        .iter()
        .map(|l| Entree {
            id: l.get("id"),
            le: l.get("le"),
            sub: l.get("sub"),
            nom: l.get("nom"),
            action: l.get("action"),
            cible: l.get("cible"),
            details: serde_json::from_str(l.get::<&str, _>("details")).unwrap_or(Value::Null),
            resultat: if l.get::<&str, _>("resultat") == "ok" {
                "ok".into()
            } else {
                "failed".into()
            },
            message: l.get("message"),
        })
        .collect();
    let suivant = if entrees.len() as i64 > limite {
        entrees.truncate(limite as usize);
        entrees.last().map(|e| e.id)
    } else {
        None
    };
    Ok(ok(&json!({ "entries": entrees, "next": suivant })))
}
