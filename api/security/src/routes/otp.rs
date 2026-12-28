use aws_lc_rs::hmac;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::compte::{OTP, Preuve, Refus, connecte, moyens, panne, prouver};
use crate::AppState;
use crate::routes::secours;
use crate::session;

const PERIODE: u64 = 30;
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Serialize, Deserialize)]
struct DemandeOtp {
    secret: String,
}

fn cle(id: &str) -> String {
    format!("otp:{id}")
}

fn base32(octets: &[u8]) -> String {
    let bits: String = octets.iter().map(|o| format!("{o:08b}")).collect();
    bits.as_bytes()
        .chunks(5)
        .map(|c| {
            let v = (0..5).fold(0, |v, i| v * 2 + usize::from(c.get(i) == Some(&b'1')));
            char::from(ALPHABET[v])
        })
        .collect()
}

fn code_a(secret: &str, pas: u64) -> String {
    let k = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret.as_bytes());
    let h = hmac::sign(&k, &pas.to_be_bytes());
    let h = h.as_ref();
    let i = usize::from(h[h.len() - 1] & 15);
    let n = u32::from_be_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]) & 0x7fff_ffff;
    format!("{:06}", n % 1_000_000)
}

fn code_juste(secret: &str, code: &str, maintenant: u64) -> bool {
    let pas = maintenant / PERIODE;
    let code: String = code.split_whitespace().collect();
    (pas - 1..=pas + 1).any(|p| code_a(secret, p) == code)
}

pub async fn demander(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(preuve): Json<Preuve>,
) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    if moyens(&state, &moi.id)
        .await?
        .iter()
        .any(|m| m["type"] == OTP)
    {
        return Err(Refus(
            StatusCode::CONFLICT,
            "otp_active",
            "La double authentification est déjà active.",
        ));
    }
    let compte = prouver(&state, &moi.id, &preuve).await?;
    let demande = DemandeOtp {
        secret: session::random_token(15),
    };
    state
        .store
        .put_demande(&cle(&moi.id), &demande)
        .await
        .map_err(|e| panne("redis", e))?;
    let secret = base32(demande.secret.as_bytes());
    let nom = compte["username"].as_str().unwrap_or_default();
    let nom = utf8_percent_encode(nom, NON_ALPHANUMERIC);
    Ok(Json(json!({
        "uri": format!("otpauth://totp/plbls.fr:{nom}?secret={secret}&issuer=plbls.fr&algorithm=SHA1&digits=6&period={PERIODE}"),
        "secret": secret,
    }))
    .into_response())
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn confirmer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<Code>,
) -> Result<Response, Refus> {
    const EXPIRE: Refus = Refus(
        StatusCode::GONE,
        "otp_expired",
        "Ce QR code a expiré. Recommence l’activation.",
    );
    let moi = connecte(&state, &headers, Method::POST).await?;
    let demande: DemandeOtp = state
        .store
        .get_demande(&cle(&moi.id))
        .await
        .map_err(|e| panne("redis", e))?
        .ok_or(EXPIRE)?;
    if !code_juste(&demande.secret, &corps.code, session::now()) {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "code_wrong",
            "Ce code est incorrect. Vérifie aussi que l’heure de ton téléphone est automatique.",
        ));
    }
    if !state
        .store
        .delete_demande(&cle(&moi.id))
        .await
        .map_err(|e| panne("redis", e))?
    {
        return Err(EXPIRE);
    }
    let moyen = json!({
        "type": OTP,
        "userLabel": "plbls.fr",
        "secretData": json!({ "value": demande.secret }).to_string(),
        "credentialData": json!({
            "subType": "totp", "digits": 6, "counter": 0, "period": PERIODE, "algorithm": "HmacSHA1",
        }).to_string(),
    });
    state
        .oidc
        .ajouter_moyen(&moi.id, moyen)
        .await
        .map_err(|e| panne("activation de la double authentification", e))?;
    tracing::info!(user = %moi.id, "double authentification activée");
    let codes = secours::remplacer(&state, &moi.id)
        .await
        .unwrap_or_default();
    Ok(Json(json!({ "recovery_codes": codes })).into_response())
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Retrait {
    Preuve(Preuve),
    ConnexionRecente {},
}

pub async fn retirer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<Retrait>,
) -> Result<StatusCode, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    match corps {
        Retrait::Preuve(preuve) => {
            prouver(&state, &moi.id, &preuve).await?;
        }
        Retrait::ConnexionRecente {} if moi.recent => {}
        Retrait::ConnexionRecente {} => {
            return Err(Refus(
                StatusCode::FORBIDDEN,
                "login_too_old",
                "Ta connexion date de plus de dix minutes. Déconnecte-toi puis reconnecte-toi.",
            ));
        }
    }
    for m in moyens(&state, &moi.id).await? {
        if (m["type"] == OTP || m["type"] == secours::SECOURS)
            && let Some(id) = m["id"].as_str()
        {
            state
                .oidc
                .retirer_moyen(&moi.id, id)
                .await
                .map_err(|e| panne("retrait de la double authentification", e))?;
        }
    }
    tracing::info!(user = %moi.id, "double authentification retirée");
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::compte::tests::{SEUL, envoyer, vider};
    use crate::testutil::etat;

    #[test]
    fn codes_de_la_rfc_6238() {
        let secret = "12345678901234567890";
        assert_eq!(
            base32(secret.as_bytes()),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(base32(b"ab"), "MFRA");
        assert_eq!(code_a(secret, 59 / PERIODE), "287082");
        assert_eq!(code_a(secret, 1_111_111_109 / PERIODE), "081804");
        assert!(code_juste(secret, "081 804", 1_111_111_109 + PERIODE));
        assert!(!code_juste(secret, "081804", 1_111_111_109 + 2 * PERIODE));
    }

    #[tokio::test]
    async fn activee_apres_un_code_juste_et_retiree_avec_preuve() {
        let _seul = SEUL.lock().await;
        let Some((state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let appel = async |chemin: &str, corps| {
            envoyer(&state, &kc, &format!("/auth/account/otp{chemin}"), corps).await
        };
        assert_eq!(appel("/confirm", json!({ "code": "000000" })).await.0, 410);
        assert_eq!(
            appel("", json!({ "current_password": "faux" })).await.0,
            403
        );
        let (s, v) = appel("", json!({ "current_password": "ancien-mdp" })).await;
        assert_eq!(s, 200);
        let base = v["secret"].as_str().unwrap();
        assert!(v["uri"].as_str().unwrap().contains(base), "{v}");
        let demande: DemandeOtp = state.store.get_demande("otp:u1").await.unwrap().unwrap();
        assert_eq!(base32(demande.secret.as_bytes()), base);

        assert_eq!(appel("/confirm", json!({ "code": "abc" })).await.0, 400);
        assert!(kc.compte().moyens.is_empty());
        let code = code_a(&demande.secret, session::now() / PERIODE);
        let (s, v) = appel("/confirm", json!({ "code": code })).await;
        assert_eq!(
            (s, v["recovery_codes"].as_array().unwrap().len()),
            (200, 12)
        );
        assert_eq!(appel("/confirm", json!({ "code": code })).await.0, 410);
        assert_eq!(kc.compte().moyens.len(), 2);
        assert_eq!(kc.compte().moyens[0]["type"], "otp");

        kc.compte().otp = Some("123456".into());
        let preuve = json!({ "current_password": "ancien-mdp", "otp": "123456" });
        assert_eq!(appel("", preuve.clone()).await.0, 409);
        assert_eq!(
            appel("/remove", json!({ "current_password": "ancien-mdp" }))
                .await
                .0,
            403
        );
        assert_eq!(appel("/remove", json!({})).await.0, 403);
        let moyens = kc.compte().moyens.clone();
        assert_eq!(appel("/remove", preuve).await.0, 204);
        assert!(kc.compte().moyens.is_empty(), "codes de secours compris");

        kc.compte().moyens = moyens;
        kc.compte().connexion = session::now() - 60;
        assert_eq!(appel("/remove", json!({})).await.0, 204);
        assert!(kc.compte().moyens.is_empty());
    }
}
