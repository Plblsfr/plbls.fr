use aws_lc_rs::digest;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::RngExt;
use serde_json::{Value, json};

use super::compte::{OTP, Preuve, Refus, connecte, moyens, panne, prouver};
use crate::AppState;

pub const SECOURS: &str = "recovery-authn-codes";
const NOMBRE: usize = 12;
const LONGUEUR: usize = 12;
const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNPQRSTUVWXYZ123456789";

pub fn restants(moyens: &[Value]) -> Option<u64> {
    let m = moyens.iter().find(|m| m["type"] == SECOURS)?;
    let donnees: Value = serde_json::from_str(m["credentialData"].as_str()?).ok()?;
    donnees["remainingCodes"]
        .as_u64()
        .or_else(|| donnees["remaining"].as_u64())
}

fn tirer() -> String {
    let mut hasard = rand::rng();
    (0..LONGUEUR)
        .map(|_| char::from(ALPHABET[hasard.random_range(0..ALPHABET.len())]))
        .collect()
}

pub async fn remplacer(state: &AppState, id: &str) -> Result<Vec<String>, Refus> {
    let anciens = moyens(state, id).await?;
    let codes: Vec<String> = (0..NOMBRE).map(|_| tirer()).collect();
    let haches: Vec<Value> = codes
        .iter()
        .zip(1..)
        .map(|(c, n): (_, u32)| {
            let h = digest::digest(&digest::SHA512, c.as_bytes());
            json!({ "number": n, "encodedHashedValue": STANDARD.encode(h) })
        })
        .collect();
    let moyen = json!({
        "type": SECOURS,
        "secretData": json!({ "codes": haches }).to_string(),
        "credentialData": json!({
            "algorithm": "SHA-512", "remaining": NOMBRE, "total": NOMBRE,
        }).to_string(),
    });
    for m in anciens.iter().filter(|m| m["type"] == SECOURS) {
        if let Some(ancien) = m["id"].as_str() {
            state
                .oidc
                .retirer_moyen(id, ancien)
                .await
                .map_err(|e| panne("retrait des codes de secours", e))?;
        }
    }
    state
        .oidc
        .ajouter_moyen(id, moyen)
        .await
        .map_err(|e| panne("codes de secours", e))?;
    tracing::info!(user = %id, "codes de secours créés");
    Ok(codes)
}

pub async fn refaire(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(preuve): Json<Preuve>,
) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    if !moyens(&state, &moi.id)
        .await?
        .iter()
        .any(|m| m["type"] == OTP)
    {
        return Err(Refus(
            StatusCode::CONFLICT,
            "otp_inactive",
            "Active d’abord la double authentification.",
        ));
    }
    prouver(&state, &moi.id, &preuve).await?;
    let codes = remplacer(&state, &moi.id).await?;
    Ok(Json(json!({ "recovery_codes": codes })).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::compte::tests::{SEUL, envoyer, vider};
    use crate::testutil::etat;

    #[tokio::test]
    async fn refaits_seulement_avec_la_double_authentification() {
        let _seul = SEUL.lock().await;
        let Some((state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let refaire =
            async |preuve| envoyer(&state, &kc, "/auth/account/recovery-codes", preuve).await;
        let preuve = json!({ "current_password": "ancien-mdp", "otp": "123456" });
        assert_eq!(refaire(preuve.clone()).await.0, 409);
        kc.compte().otp = Some("123456".into());
        assert_eq!(
            refaire(json!({ "current_password": "ancien-mdp" })).await.0,
            403
        );
        assert_eq!(refaire(preuve.clone()).await.0, 200);
        let (s, v) = refaire(preuve).await;
        assert_eq!(s, 200);
        let codes = v["recovery_codes"].as_array().unwrap();
        let m = kc.compte().moyens.clone();
        assert_eq!(m.len(), 1, "les anciens codes sont remplacés");
        assert_eq!(restants(&m), Some(12));
        let entame = json!({ "type": SECOURS, "credentialData": r#"{"totalCodes":12,"remainingCodes":11}"# });
        assert_eq!(restants(&[entame]), Some(11), "forme réécrite par Keycloak");
        let secret: Value = serde_json::from_str(m[0]["secretData"].as_str().unwrap()).unwrap();
        let premier = codes[0].as_str().unwrap();
        assert_eq!(premier.len(), LONGUEUR);
        assert_eq!(secret["codes"][0]["number"], 1);
        assert_eq!(
            secret["codes"][0]["encodedHashedValue"],
            STANDARD.encode(digest::digest(&digest::SHA512, premier.as_bytes()))
        );
    }
}
