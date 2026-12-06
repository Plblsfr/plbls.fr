use serde_json::Value;

use crate::etat::AppState;

#[derive(Debug, PartialEq, Eq)]
pub struct Auteur {
    pub sub: String,
    pub pseudo: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refus {
    NonPartage,
    Indisponible,
}

pub async fn auteur_du_partage(
    state: &AppState,
    message: i64,
    lecteur: &str,
    voyage: &str,
) -> Result<Auteur, Refus> {
    let Some((url, jeton)) = &state.config().estompe else {
        return Err(Refus::NonPartage);
    };
    let rep = state
        .http()
        .get(format!("{url}/internal/escale/partages/{message}"))
        .query(&[("lecteur", lecteur), ("voyage", voyage)])
        .bearer_auth(jeton)
        .send()
        .await
        .map_err(|_| Refus::Indisponible)?;
    match rep.status().as_u16() {
        200 => {}
        404 => return Err(Refus::NonPartage),
        s => {
            tracing::warn!("estompe : partage de voyage → HTTP {s}");
            return Err(Refus::Indisponible);
        }
    }
    let v: Value = rep.json().await.map_err(|_| Refus::Indisponible)?;
    let texte = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let auteur = Auteur {
        sub: texte("auteur"),
        pseudo: texte("pseudo"),
    };
    if auteur.sub.is_empty() {
        return Err(Refus::Indisponible);
    }
    Ok(auteur)
}
