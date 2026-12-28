use serde_json::json;
use sqlx::Row;

use crate::{
    etat::AppState,
    regles::{phrase, sujet_est_un_compte},
};

const PAR_MESSAGE: i64 = 15;

pub async fn envoyer(state: &AppState) -> Result<(), String> {
    let cfg = state.config();
    if cfg.estompe_url.is_empty() || cfg.jeton_journaux.is_empty() {
        return Ok(());
    }
    let lignes = sqlx::query(
        "SELECT id, regle, sujet, precision, nombre FROM anomalies WHERE NOT prevenue ORDER BY id LIMIT $1",
    )
    .bind(PAR_MESSAGE)
    .fetch_all(state.pool())
    .await
    .map_err(|e| e.to_string())?;
    if lignes.is_empty() {
        return Ok(());
    }
    let mut texte = String::from("**Alerte de sécurité**");
    let mut comptes: Vec<String> = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    for l in &lignes {
        let (regle, sujet): (String, String) = (l.get("regle"), l.get("sujet"));
        let (titre, detail) = phrase(
            &regle,
            &sujet,
            &l.get::<String, _>("precision"),
            l.get("nombre"),
        );
        let ligne: String = [titre, detail]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
            .replace(['\n', '`', '@'], " ")
            .chars()
            .take(200)
            .collect();
        texte.push_str(&format!("\n- {ligne}"));
        if sujet_est_un_compte(&regle) {
            comptes.push(sujet);
        }
        ids.push(l.get("id"));
    }
    texte.push_str("\nDétail dans Administration › Sécurité.");
    let r = state
        .http()
        .post(format!("{}/internal/sentinelle/alertes", cfg.estompe_url))
        .bearer_auth(&cfg.jeton_journaux)
        .json(&json!({ "text": texte, "accounts": comptes }))
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    sqlx::query("UPDATE anomalies SET prevenue = true WHERE id = ANY($1)")
        .bind(ids)
        .execute(state.pool())
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}
