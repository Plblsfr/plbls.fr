use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents, UnparsedPublicKey,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

use super::compte::{Preuve, Refus, connecte, moyens, panne, prouver};
use crate::AppState;
use crate::session;

pub(super) const CLE: &str = "webauthn-passwordless";
const NOM_MAX: usize = 60;
const PRESENT_ET_VERIFIE: u8 = 0b0000_0101;
const PRESENT_VERIFIE_ET_CLE: u8 = 0b0100_0101;
const ES256: &[u8] = &[0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20];
const RS256: &[u8] = &[
    0xa4, 0x01, 0x03, 0x03, 0x39, 0x01, 0x00, 0x20, 0x59, 0x01, 0x00,
];

#[derive(Serialize, Deserialize)]
struct DemandeCle {
    defi: String,
}

fn cle_redis(id: &str) -> String {
    format!("cle:{id}")
}

fn rp_id(state: &AppState) -> Result<&str, Refus> {
    match state.settings.passkeys.rp_id.as_str() {
        "" => Err(Refus(
            StatusCode::SERVICE_UNAVAILABLE,
            "passkeys_disabled",
            "Les clés d’accès ne sont pas disponibles pour le moment.",
        )),
        rp => Ok(rp),
    }
}

fn identifiant(moyen: &Value) -> Option<String> {
    let donnees: Value = serde_json::from_str(moyen["credentialData"].as_str()?).ok()?;
    let octets = STANDARD.decode(donnees["credentialId"].as_str()?).ok()?;
    Some(URL_SAFE_NO_PAD.encode(octets))
}

pub fn liste(state: &AppState, id: &str, moyens: &[Value]) -> Value {
    let Ok(rp) = rp_id(state) else {
        return Value::Null;
    };
    let cles: Vec<Value> = moyens
        .iter()
        .filter(|m| m["type"] == CLE)
        .map(|m| {
            json!({
                "id": m["id"],
                "credential_id": identifiant(m),
                "name": m["userLabel"].as_str().unwrap_or("Clé d’accès"),
                "created_at": m["createdDate"],
            })
        })
        .collect();
    json!({ "rp_id": rp, "user_id": URL_SAFE_NO_PAD.encode(id), "keys": cles })
}

pub async fn demander(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(preuve): Json<Preuve>,
) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    let rp = rp_id(&state)?;
    let compte = prouver(&state, &moi.id, &preuve).await?;
    let deja: Vec<Value> = moyens(&state, &moi.id)
        .await?
        .iter()
        .filter(|m| m["type"] == CLE)
        .filter_map(identifiant)
        .map(|id| json!({ "type": "public-key", "id": id }))
        .collect();
    let defi = session::random_token(32);
    state
        .store
        .put_demande(&cle_redis(&moi.id), &DemandeCle { defi: defi.clone() })
        .await
        .map_err(|e| panne("redis", e))?;
    let nom = compte["username"].as_str().unwrap_or_default();
    Ok(Json(json!({
        "challenge": defi,
        "rp": { "id": rp, "name": "plbls.fr" },
        "user": { "id": URL_SAFE_NO_PAD.encode(&moi.id), "name": nom, "displayName": nom },
        "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }, { "type": "public-key", "alg": -257 }],
        "excludeCredentials": deja,
        "authenticatorSelection": {
            "residentKey": "required", "requireResidentKey": true, "userVerification": "required",
        },
        "attestation": "none",
    }))
    .into_response())
}

struct NouvelleCle {
    aaguid: String,
    id: String,
    publique: String,
    compteur: u32,
}

fn cle_preuve(id: &str) -> String {
    format!("cle-preuve:{id}")
}

pub(super) async fn defier(
    state: &AppState,
    id: &str,
    moyens: &[Value],
) -> Result<Option<Value>, Refus> {
    let Ok(rp) = rp_id(state) else {
        return Ok(None);
    };
    let permises: Vec<Value> = moyens
        .iter()
        .filter(|m| m["type"] == CLE)
        .filter_map(identifiant)
        .map(|id| json!({ "type": "public-key", "id": id }))
        .collect();
    if permises.is_empty() {
        return Ok(None);
    }
    let defi = session::random_token(32);
    state
        .store
        .put_demande(&cle_preuve(id), &DemandeCle { defi: defi.clone() })
        .await
        .map_err(|e| panne("redis", e))?;
    Ok(Some(json!({
        "challenge": defi,
        "rpId": rp,
        "allowCredentials": permises,
        "userVerification": "required",
    })))
}

#[derive(Deserialize)]
pub(super) struct Assertion {
    id: String,
    client_data: String,
    authenticator_data: String,
    signature: String,
}

pub(super) async fn prouver_par_cle(
    state: &AppState,
    id: &str,
    moyens: &[Value],
    assertion: &Assertion,
) -> Result<(), Refus> {
    let rp = rp_id(state)?;
    let defi = prendre_defi(
        state,
        &cle_preuve(id),
        "Cette demande a expiré. Recommence.",
    )
    .await?;
    let publique = moyens
        .iter()
        .filter(|m| m["type"] == CLE)
        .find(|m| identifiant(m).is_some_and(|i| i == assertion.id))
        .and_then(publique);
    if publique
        .and_then(|p| signature_juste(state, rp, &defi, &p, assertion))
        .is_none()
    {
        return Err(Refus(
            StatusCode::FORBIDDEN,
            "passkey_refused",
            "Cette clé d’accès n’est pas acceptée.",
        ));
    }
    Ok(())
}

fn publique(moyen: &Value) -> Option<Vec<u8>> {
    let donnees: Value = serde_json::from_str(moyen["credentialData"].as_str()?).ok()?;
    URL_SAFE_NO_PAD
        .decode(donnees["credentialPublicKey"].as_str()?)
        .ok()
}

fn signature_juste(
    state: &AppState,
    rp: &str,
    defi: &str,
    publique: &[u8],
    assertion: &Assertion,
) -> Option<()> {
    let client = URL_SAFE_NO_PAD.decode(&assertion.client_data).ok()?;
    let lu: DonneesClient = serde_json::from_slice(&client).ok()?;
    let d = URL_SAFE_NO_PAD.decode(&assertion.authenticator_data).ok()?;
    if lu.genre != "webauthn.get"
        || lu.challenge != defi
        || !origine_juste(state, rp, &lu.origin)
        || d.get(..32)? != Sha256::digest(rp).as_slice()
        || d.get(32)? & PRESENT_ET_VERIFIE != PRESENT_ET_VERIFIE
    {
        return None;
    }
    let signature = URL_SAFE_NO_PAD.decode(&assertion.signature).ok()?;
    let signe = [d.as_slice(), Sha256::digest(&client).as_slice()].concat();
    if publique.starts_with(ES256) && publique.get(42..45)? == [0x22, 0x58, 0x20] {
        let point = [&[4], publique.get(10..42)?, publique.get(45..77)?].concat();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, point)
            .verify(&signe, &signature)
            .ok()
    } else if publique.starts_with(RS256) && publique.get(267..269)? == [0x21, 0x43] {
        RsaPublicKeyComponents {
            n: publique.get(11..267)?,
            e: publique.get(269..272)?,
        }
        .verify(&RSA_PKCS1_2048_8192_SHA256, &signe, &signature)
        .ok()
    } else {
        None
    }
}

async fn prendre_defi(state: &AppState, cle: &str, expire: &'static str) -> Result<String, Refus> {
    let demande: Option<DemandeCle> = state
        .store
        .get_demande(cle)
        .await
        .map_err(|e| panne("redis", e))?;
    let prise = state
        .store
        .delete_demande(cle)
        .await
        .map_err(|e| panne("redis", e))?;
    demande.filter(|_| prise).map(|d| d.defi).ok_or(Refus(
        StatusCode::GONE,
        "passkey_expired",
        expire,
    ))
}

#[derive(Deserialize)]
struct DonneesClient {
    #[serde(rename = "type")]
    genre: String,
    challenge: String,
    origin: String,
}

fn origine_android(certificat: &str) -> Option<String> {
    let octets = certificat
        .split(':')
        .map(|o| u8::from_str_radix(o, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    Some(format!(
        "android:apk-key-hash:{}",
        URL_SAFE_NO_PAD.encode(octets)
    ))
}

fn origine_juste(state: &AppState, rp: &str, origine: &str) -> bool {
    let s = &state.settings;
    if s.server.extra_origins.iter().any(|o| o == origine)
        || [&s.passkeys.android_cert, &s.passkeys.taniere_cert]
            .iter()
            .any(|c| origine_android(c).is_some_and(|o| o == origine))
    {
        return true;
    }
    let Ok(url) = Url::parse(origine) else {
        return false;
    };
    let hote = url.host_str().unwrap_or_default();
    let du_site = hote == rp || hote.strip_suffix(rp).is_some_and(|h| h.ends_with('.'));
    du_site && (url.scheme() == "https" || hote == "localhost")
}

fn donnees_authentificateur(attestation: &[u8]) -> Option<&[u8]> {
    const CLE_CBOR: &[u8] = b"\x68authData";
    let i = attestation
        .windows(CLE_CBOR.len())
        .position(|f| f == CLE_CBOR)?;
    let (taille, reste) = match attestation.get(i + CLE_CBOR.len()..)? {
        [0x58, n, reste @ ..] => (usize::from(*n), reste),
        [0x59, a, b, reste @ ..] => (usize::from(u16::from_be_bytes([*a, *b])), reste),
        _ => return None,
    };
    reste.get(..taille)
}

fn lire_cle(
    state: &AppState,
    rp: &str,
    defi: &str,
    client: &str,
    attestation: &str,
) -> Option<NouvelleCle> {
    let client: DonneesClient =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(client).ok()?).ok()?;
    if client.genre != "webauthn.create"
        || client.challenge != defi
        || !origine_juste(state, rp, &client.origin)
    {
        return None;
    }
    let attestation = URL_SAFE_NO_PAD.decode(attestation).ok()?;
    let d = donnees_authentificateur(&attestation)?;
    let (hachage, reste) = d.split_at_checked(32)?;
    let (entete, reste) = reste.split_at_checked(23)?;
    if hachage != Sha256::digest(rp).as_slice()
        || entete[0] & PRESENT_VERIFIE_ET_CLE != PRESENT_VERIFIE_ET_CLE
    {
        return None;
    }
    let taille = usize::from(u16::from_be_bytes([entete[21], entete[22]]));
    let (id, publique) = reste.split_at_checked(taille)?;
    let longueur = if publique.starts_with(ES256) {
        77
    } else if publique.starts_with(RS256) {
        272
    } else {
        return None;
    };
    let hexa: String = entete[5..21].iter().map(|o| format!("{o:02x}")).collect();
    Some(NouvelleCle {
        aaguid: format!(
            "{}-{}-{}-{}-{}",
            &hexa[..8],
            &hexa[8..12],
            &hexa[12..16],
            &hexa[16..20],
            &hexa[20..]
        ),
        id: STANDARD.encode(id),
        publique: URL_SAFE_NO_PAD.encode(publique.get(..longueur)?),
        compteur: u32::from_be_bytes([entete[1], entete[2], entete[3], entete[4]]),
    })
}

#[derive(Deserialize)]
pub struct Creation {
    name: String,
    client_data: String,
    attestation_object: String,
}

pub async fn confirmer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<Creation>,
) -> Result<StatusCode, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    let rp = rp_id(&state)?;
    let nom = corps.name.trim();
    if nom.is_empty() || nom.chars().count() > NOM_MAX {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "name_invalid",
            "Donne à cette clé un nom de 60 caractères au plus.",
        ));
    }
    let defi = prendre_defi(
        &state,
        &cle_redis(&moi.id),
        "Cette demande a expiré. Recommence l’ajout.",
    )
    .await?;
    let Some(cle) = lire_cle(
        &state,
        rp,
        &defi,
        &corps.client_data,
        &corps.attestation_object,
    ) else {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "passkey_refused",
            "Cette clé d’accès n’est pas acceptée.",
        ));
    };
    let moyen = json!({
        "type": CLE,
        "userLabel": nom,
        "secretData": "{}",
        "credentialData": json!({
            "aaguid": cle.aaguid,
            "credentialId": cle.id,
            "counter": cle.compteur,
            "credentialPublicKey": cle.publique,
            "attestationStatementFormat": "none",
            "transports": [],
        }).to_string(),
    });
    if !state
        .oidc
        .ajouter_moyen(&moi.id, moyen)
        .await
        .map_err(|e| panne("ajout d'une clé d'accès", e))?
    {
        return Err(Refus(
            StatusCode::CONFLICT,
            "name_taken",
            "Une de tes clés porte déjà ce nom.",
        ));
    }
    tracing::info!(user = %moi.id, "clé d'accès ajoutée");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Retrait {
    #[serde(flatten)]
    preuve: Preuve,
    id: String,
}

pub async fn retirer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<Retrait>,
) -> Result<StatusCode, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    prouver(&state, &moi.id, &corps.preuve).await?;
    if moyens(&state, &moi.id)
        .await?
        .iter()
        .any(|m| m["type"] == CLE && m["id"] == corps.id.as_str())
    {
        state
            .oidc
            .retirer_moyen(&moi.id, &corps.id)
            .await
            .map_err(|e| panne("retrait d'une clé d'accès", e))?;
        tracing::info!(user = %moi.id, "clé d'accès retirée");
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::compte::tests::{SEUL, envoyer, vider};
    use crate::testutil::etat;

    fn client(origine: &str, defi: &str) -> String {
        URL_SAFE_NO_PAD.encode(
            json!({ "type": "webauthn.create", "challenge": defi, "origin": origine }).to_string(),
        )
    }

    fn donnees(rp: &str, drapeaux: u8) -> Vec<u8> {
        let mut d = Sha256::digest(rp).to_vec();
        d.push(drapeaux);
        d.extend([0, 0, 0, 7]);
        d.extend([0xab; 16]);
        d.extend([0, 3, 0xfb, 0xff, 0xfe]);
        d.extend(ES256);
        d.extend([1; 32]);
        d.extend([0x22, 0x58, 0x20]);
        d.extend([2; 32]);
        d
    }

    fn attestation(donnees: &[u8]) -> String {
        let mut a = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58".to_vec();
        a.push(donnees.len() as u8);
        a.extend(donnees);
        URL_SAFE_NO_PAD.encode(a)
    }

    #[tokio::test]
    async fn cle_lue_seulement_pour_ce_site_et_ce_defi() {
        let Some((mut state, _kc)) = etat().await else {
            return;
        };
        let s = std::sync::Arc::make_mut(&mut state.settings);
        s.server.extra_origins = vec!["https://tauri.localhost".into()];
        s.passkeys.android_cert = "FB:FF:0A".into();
        s.passkeys.taniere_cert = "FB:FF:0B".into();
        let lire = |origine: &str, defi: &str, d: &[u8]| {
            lire_cle(
                &state,
                "plbls.fr",
                "defi",
                &client(origine, defi),
                &attestation(d),
            )
        };
        let bon = donnees("plbls.fr", 0x45);
        let c = lire("https://plbls.fr", "defi", &bon).unwrap();
        assert_eq!(c.aaguid, "abababab-abab-abab-abab-abababababab");
        assert_eq!((c.id.as_str(), c.compteur), ("+//+", 7));
        let publique = URL_SAFE_NO_PAD.decode(&c.publique).unwrap();
        assert_eq!(publique.len(), 77);
        let mut etendu = donnees("plbls.fr", 0xc5);
        etendu.extend([0xa1, 0x01, 0x02]);
        let e = lire("https://beta.plbls.fr", "defi", &etendu).unwrap();
        assert_eq!(e.publique, c.publique, "extensions laissées de côté");

        for origine in [
            "https://tauri.localhost",
            "android:apk-key-hash:-_8K",
            "android:apk-key-hash:-_8L",
        ] {
            assert!(lire(origine, "defi", &bon).is_some(), "{origine}");
        }
        assert!(lire("https://plbls.fr", "autre", &bon).is_none());
        for origine in [
            "https://faux-plbls.fr",
            "http://plbls.fr",
            "https://x.fr",
            "android:apk-key-hash:AAAA",
        ] {
            assert!(lire(origine, "defi", &bon).is_none(), "{origine}");
        }
        assert!(lire("https://plbls.fr", "defi", &donnees("x.fr", 0x45)).is_none());
        assert!(lire("https://plbls.fr", "defi", &donnees("plbls.fr", 0x41)).is_none());
        for n in 0..bon.len() {
            assert!(lire("https://plbls.fr", "defi", &bon[..n]).is_none(), "{n}");
        }
    }

    #[tokio::test]
    async fn ajoutee_listee_puis_retiree() {
        let _seul = SEUL.lock().await;
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let preuve = json!({ "current_password": "ancien-mdp" });
        assert_eq!(
            envoyer(&state, &kc, "/auth/account/passkey", preuve.clone())
                .await
                .0,
            503
        );
        std::sync::Arc::make_mut(&mut state.settings).passkeys.rp_id = "plbls.fr".into();
        let appel = async |chemin: &str, corps| {
            envoyer(
                &state,
                &kc,
                &format!("/auth/account/passkey{chemin}"),
                corps,
            )
            .await
        };
        assert_eq!(
            appel("", json!({ "current_password": "faux" })).await.0,
            403
        );
        let ajouter = async |origine: &str| {
            let (s, v) = appel("", preuve.clone()).await;
            assert_eq!(s, 200);
            let corps = json!({
                "name": " Téléphone ",
                "client_data": client(origine, v["challenge"].as_str().unwrap()),
                "attestation_object": attestation(&donnees("plbls.fr", 0x45)),
            });
            (v, appel("/confirm", corps.clone()).await.0, corps)
        };
        assert_eq!(ajouter("https://x.fr").await.1, 400);
        assert!(kc.compte().moyens.is_empty());
        let (_, s, corps) = ajouter("https://plbls.fr").await;
        assert_eq!(s, 204);
        assert_eq!(appel("/confirm", corps).await.0, 410, "défi à usage unique");
        let (v, _, _) = ajouter("https://x.fr").await;
        assert_eq!(v["excludeCredentials"][0]["id"], "-__-");

        let moyens = moyens(&state, "u1").await.unwrap_or_default();
        let l = liste(&state, "u1", &moyens);
        assert_eq!(l["keys"][0]["name"], "Téléphone");
        assert_eq!(l["keys"][0]["credential_id"], "-__-");
        let id = l["keys"][0]["id"].clone();
        let retrait = json!({ "current_password": "ancien-mdp", "id": id });
        let autre = json!({ "current_password": "ancien-mdp", "id": "../../clients" });
        assert_eq!(appel("/remove", autre).await.0, 204);
        assert_eq!(kc.compte().moyens.len(), 1);
        assert_eq!(appel("/remove", retrait).await.0, 204);
        assert!(kc.compte().moyens.is_empty());
    }
}
