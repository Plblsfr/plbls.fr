//! Routes internes (jamais exposées par le reverse proxy public), protégées par un token statique
//! (`GATEWAY_INTERNE_TOKEN`, 404 si vide) pour les micro-services du réseau Docker.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use crate::{
    AppState,
    routes::{
        cles::{self, Assertion, CLE},
        compte::{self, OTP, Preuve, Refus},
    },
};

const DEFAULT_MAX: u32 = 20;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/internal/users", get(users))
        .route("/internal/users/{id}/roles", get(roles))
        .route(
            "/internal/users/{id}/suspension",
            put(suspendre).delete(retablir),
        )
        .route("/internal/users/{id}/proof", post(prouver))
        .route("/internal/users/{id}/proof/challenge", post(defier))
}

/// Compare le Bearer reçu au token statique, à temps constant.
fn bearer_matches(headers: &HeaderMap, token: &[u8]) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split_once(' '))
        .filter(|(s, _)| s.eq_ignore_ascii_case("bearer"))
        .is_some_and(|(_, t)| bool::from(t.trim().as_bytes().ct_eq(token)))
}

fn refus(state: &AppState, headers: &HeaderMap) -> Option<Response> {
    let token = state.settings.internal.token.as_bytes();
    if token.is_empty() {
        return Some(StatusCode::NOT_FOUND.into_response());
    }
    if !bearer_matches(headers, token) {
        return Some(
            (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Bearer")],
            )
                .into_response(),
        );
    }
    None
}

fn id_valide(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn protege(moyen: &Value) -> bool {
    [OTP, CLE].iter().any(|t| moyen["type"] == *t)
}

async fn roles(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
    }
    if !id_valide(&id) {
        return (StatusCode::BAD_REQUEST, "id invalide").into_response();
    }
    let (roles, moyens) = tokio::join!(state.oidc.realm_roles(&id), state.oidc.moyens(&id));
    match roles {
        Ok(Some(roles)) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({
                "roles": roles,
                "second_factor": moyens.is_ok_and(|m| m.iter().any(protege)),
            })),
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::warn!("rôles d'un compte: {e:#}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

async fn defier(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Some(r) = refus(&state, &headers).or_else(|| mal_forme(&id)) {
        return r;
    }
    let lire = async {
        let moyens = compte::moyens(&state, &id).await?;
        let passkey = cles::defier(&state, &id, &moyens).await?;
        let otp = moyens.iter().any(|m| m["type"] == OTP);
        Ok::<_, Refus>(json!({ "passkey": passkey, "otp": otp }))
    };
    match lire.await {
        Ok(corps) => ([(header::CACHE_CONTROL, "no-store")], Json(corps)).into_response(),
        Err(r) => r.into_response(),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Facteur {
    Cle(Assertion),
    Code(Preuve),
}

async fn prouver(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(facteur): Json<Facteur>,
) -> Response {
    if let Some(r) = refus(&state, &headers).or_else(|| mal_forme(&id)) {
        return r;
    }
    let verifier = async {
        let moyens = compte::moyens(&state, &id).await?;
        match &facteur {
            Facteur::Cle(a) => cles::prouver_par_cle(&state, &id, &moyens, a).await,
            Facteur::Code(p) if p.avec_code() && moyens.iter().any(|m| m["type"] == OTP) => {
                compte::prouver(&state, &id, p).await.map(|_| ())
            }
            Facteur::Code(_) => Err(Refus(
                StatusCode::FORBIDDEN,
                "otp_required",
                "Il faut aussi un code de double authentification.",
            )),
        }
    };
    verifier
        .await
        .map_or_else(IntoResponse::into_response, |()| {
            StatusCode::NO_CONTENT.into_response()
        })
}

fn mal_forme(id: &str) -> Option<Response> {
    (!id_valide(id)).then(|| (StatusCode::BAD_REQUEST, "id invalide").into_response())
}

async fn suspendre(state: State<AppState>, headers: HeaderMap, id: Path<String>) -> Response {
    activer(state, headers, id, false).await
}

async fn retablir(state: State<AppState>, headers: HeaderMap, id: Path<String>) -> Response {
    activer(state, headers, id, true).await
}

async fn activer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    actif: bool,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
    }
    if !id_valide(&id) {
        return (StatusCode::BAD_REQUEST, "id invalide").into_response();
    }
    match changer_etat(&state, &id, actif).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::warn!("suspension d'un compte: {e:#}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

async fn changer_etat(state: &AppState, id: &str, actif: bool) -> anyhow::Result<bool> {
    if !state.oidc.activer(id, actif).await? {
        return Ok(false);
    }
    if actif {
        state.store.retablir(id).await?;
    } else {
        state.store.suspendre(id).await?;
        if let Err(e) = state.oidc.fermer_autres_sessions(id, None).await {
            tracing::warn!("sessions d'un compte suspendu: {e:#}");
        }
    }
    Ok(true)
}

fn page_suivante(trouves: usize, first: u32, max: u32) -> Option<u32> {
    (trouves == max as usize)
        .then(|| first.checked_add(max))
        .flatten()
}

fn commence_par(email: Option<&str>, prefix: &str) -> bool {
    prefix.is_empty() || email.is_some_and(|e| e.to_lowercase().starts_with(prefix))
}

#[derive(Deserialize)]
struct Params {
    /// Début d'e-mail. Vide : tous les comptes, seulement si `GATEWAY__INTERNAL__LIST_ALL=true` (synchronisation d'aegis).
    #[serde(default)]
    email: String,
    #[serde(default)]
    first: u32,
    max: Option<u32>,
}

/// `GET /internal/users?email=jean&first=0&max=20` → `{users: [{id, email, name, enabled}], first, max, next}`.
/// `next` = valeur de `first` de la page suivante, `null` en dernière page. Une page peut contenir moins de
/// `max` comptes (ceux dont seul le nom correspond sont écartés) : on s'arrête quand `next` est `null`.
async fn users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(p): Query<Params>,
) -> Response {
    if let Some(r) = refus(&state, &headers) {
        return r;
    }
    let prefix = p.email.trim().to_lowercase();
    if prefix.is_empty() && !state.settings.internal.list_all {
        return (StatusCode::BAD_REQUEST, "email requis").into_response();
    }
    let max = p
        .max
        .unwrap_or(DEFAULT_MAX)
        .clamp(1, state.settings.internal.max_page_size.max(1));
    let found = match state.oidc.search_users(&prefix, p.first, max).await {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("recherche de comptes: {e:#}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let next = page_suivante(found.len(), p.first, max);
    let users: Vec<_> = found
        .into_iter()
        .filter(|u| commence_par(u.email.as_deref(), &prefix))
        .map(|u| json!({"id": u.id, "email": u.email, "name": u.nom(), "enabled": u.enabled.unwrap_or(true)}))
        .collect();
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"users": users, "first": p.first, "max": max, "next": next})),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::etat;
    use axum::{body::to_bytes, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn roles_d_un_compte_a_jour_et_reserves_au_jeton() {
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        let mut reglages = (*state.settings).clone();
        let lire = |state: AppState, id: &'static str, jeton: &'static str| async move {
            let r = Request::get(format!("/internal/users/{id}/roles"))
                .header("authorization", format!("Bearer {jeton}"))
                .body(axum::body::Body::empty())
                .unwrap();
            let rep = router().with_state(state).oneshot(r).await.unwrap();
            let statut = rep.status().as_u16();
            let corps = to_bytes(rep.into_body(), 1 << 16).await.unwrap();
            (statut, String::from_utf8(corps.to_vec()).unwrap())
        };
        assert_eq!(lire(state.clone(), "admin-1", "interne").await.0, 404);
        reglages.internal.token = "interne".into();
        state.settings = std::sync::Arc::new(reglages);
        assert_eq!(lire(state.clone(), "admin-1", "autre").await.0, 401);
        assert_eq!(
            lire(state.clone(), "admin-1", "interne").await,
            (
                200,
                r#"{"roles":["user","administrateur"],"second_factor":false}"#.into()
            )
        );
        kc.compte().otp = Some("123456".into());
        assert_eq!(
            lire(state.clone(), "admin-1", "interne").await,
            (
                200,
                r#"{"roles":["user","administrateur"],"second_factor":true}"#.into()
            )
        );
        assert_eq!(lire(state.clone(), "desactive", "interne").await.0, 404);
        assert_eq!(lire(state.clone(), "inconnu", "interne").await.0, 404);
        assert_eq!(lire(state, "a%2Fb", "interne").await.0, 400);
    }

    #[tokio::test]
    async fn suspension_coupe_keycloak_les_sessions_et_redis() {
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        let mut reglages = (*state.settings).clone();
        reglages.internal.token = "interne".into();
        state.settings = std::sync::Arc::new(reglages);
        let appeler = |methode: &'static str, id: &'static str, jeton: &'static str| {
            let r = Request::builder()
                .method(methode)
                .uri(format!("/internal/users/{id}/suspension"))
                .header("authorization", format!("Bearer {jeton}"))
                .body(axum::body::Body::empty())
                .unwrap();
            let app = router().with_state(state.clone());
            async move { app.oneshot(r).await.unwrap().status().as_u16() }
        };
        assert_eq!(appeler("PUT", "a-suspendre", "autre").await, 401);
        assert_eq!(appeler("PUT", "inconnu", "interne").await, 404);
        assert_eq!(appeler("PUT", "a-suspendre", "interne").await, 204);
        assert!(kc.compte().desactive);
        assert!(kc.compte().sessions.is_empty());
        let suspendu = state.store.suspendu("a-suspendre").await.unwrap();
        assert_eq!(appeler("DELETE", "a-suspendre", "interne").await, 204);
        assert!(suspendu);
        assert!(!kc.compte().desactive);
        assert!(!state.store.suspendu("a-suspendre").await.unwrap());
    }

    #[tokio::test]
    async fn preuve_par_cle_ou_par_code_jamais_par_mot_de_passe_seul() {
        use aws_lc_rs::{
            rand::SystemRandom,
            rsa::{KeyPair as Rsa, KeySize, PublicKeyComponents},
            signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256},
        };
        use base64::{
            Engine,
            engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64},
        };
        use sha2::{Digest, Sha256};

        let _seul = compte::tests::SEUL.lock().await;
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        compte::tests::vider(&state).await;
        let mut reglages = (*state.settings).clone();
        reglages.internal.token = "interne".into();
        reglages.passkeys.rp_id = "plbls.fr".into();
        state.settings = std::sync::Arc::new(reglages);
        let appel = async |chemin: &str, jeton: &str, corps: Value| {
            let r = Request::post(format!("/internal/users/u1/proof{chemin}"))
                .header("authorization", format!("Bearer {jeton}"))
                .header("content-type", "application/json")
                .body(axum::body::Body::from(corps.to_string()))
                .unwrap();
            let r = router().with_state(state.clone()).oneshot(r).await.unwrap();
            let statut = r.status().as_u16();
            let corps = to_bytes(r.into_body(), 1 << 16).await.unwrap();
            (
                statut,
                serde_json::from_slice::<Value>(&corps).unwrap_or_default(),
            )
        };
        assert_eq!(appel("/challenge", "autre", json!({})).await.0, 401);
        let vide = json!({ "passkey": null, "otp": false });
        assert_eq!(appel("/challenge", "interne", json!({})).await, (200, vide));
        let code = |mdp: &str, otp: &str| json!({ "current_password": mdp, "otp": otp });
        for otp in ["", "123456"] {
            let r = appel("", "interne", code("ancien-mdp", otp)).await;
            assert_eq!((r.0, &r.1["error"]), (403, &json!("otp_required")));
        }
        kc.compte().otp = Some("123456".into());
        assert_eq!(
            appel("", "interne", code("ancien-mdp", " ")).await.1["error"],
            "otp_required"
        );
        assert_eq!(appel("", "interne", code("faux", "123456")).await.0, 403);
        assert_eq!(
            appel("", "interne", code("ancien-mdp", "000000")).await.0,
            403
        );
        assert_eq!(
            appel("", "autre", code("ancien-mdp", "123456")).await.0,
            401
        );
        assert_eq!(
            appel("", "interne", code("ancien-mdp", "123456")).await.0,
            204
        );

        let hasard = SystemRandom::new();
        let ec = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).unwrap();
        let point = ec.public_key().as_ref();
        let cose_ec = [
            &[0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 0x20],
            &point[1..33],
            &[0x22, 0x58, 0x20],
            &point[33..],
        ]
        .concat();
        let rsa = Rsa::generate(KeySize::Rsa2048).unwrap();
        let c = PublicKeyComponents::<Vec<u8>>::from(rsa.public_key());
        let cose_rsa = [
            &[0xa4, 1, 3, 3, 0x39, 1, 0, 0x20, 0x59, 1, 0],
            c.n.as_slice(),
            &[0x21, 0x43],
            &c.e,
        ]
        .concat();
        let signer_ec = |m: &[u8]| ec.sign(&hasard, m).unwrap().as_ref().to_vec();
        let signer_rsa = |m: &[u8]| {
            let mut s = vec![0; rsa.public_modulus_len()];
            rsa.sign(&RSA_PKCS1_SHA256, &hasard, m, &mut s).unwrap();
            s
        };
        for (id, publique) in [(b"cle-ec1", &cose_ec), (b"cle-rsa", &cose_rsa)] {
            let donnees = json!({
                "credentialId": STANDARD.encode(id), "credentialPublicKey": B64.encode(publique),
            });
            kc.compte().moyens.push(
                json!({ "id": B64.encode(id), "type": CLE, "credentialData": donnees.to_string() }),
            );
        }
        let assertion = |id: &[u8],
                         defi: &Value,
                         genre: &str,
                         origine: &str,
                         rp: &str,
                         drapeaux: u8,
                         signer: &dyn Fn(&[u8]) -> Vec<u8>| {
            let client = json!({ "type": genre, "challenge": defi, "origin": origine }).to_string();
            let mut d = Sha256::digest(rp).to_vec();
            d.extend([drapeaux, 0, 0, 0, 1]);
            let signe = [d.as_slice(), Sha256::digest(&client).as_slice()].concat();
            json!({
                "id": B64.encode(id), "client_data": B64.encode(&client),
                "authenticator_data": B64.encode(&d), "signature": B64.encode(signer(&signe)),
            })
        };
        let defier = async || {
            let (s, v) = appel("/challenge", "interne", json!({})).await;
            assert_eq!((s, &v["otp"]), (200, &json!(true)));
            assert_eq!(
                v["passkey"]["allowCredentials"].as_array().unwrap().len(),
                2
            );
            v["passkey"]["challenge"].clone()
        };
        let site = "https://taniere.plbls.fr";
        let get = "webauthn.get";
        for (id, signer) in [
            (b"cle-ec1", &signer_ec as &dyn Fn(&[u8]) -> Vec<u8>),
            (b"cle-rsa", &signer_rsa),
        ] {
            let juste = assertion(id, &defier().await, get, site, "plbls.fr", 5, signer);
            assert_eq!(appel("", "interne", juste.clone()).await.0, 204);
            assert_eq!(appel("", "interne", juste).await.0, 410, "défi rejoué");
        }
        for (id, genre, origine, rp, drapeaux) in [
            (b"cle-rsa", get, site, "plbls.fr", 5),
            (b"inconnu", get, site, "plbls.fr", 5),
            (b"cle-ec1", "webauthn.create", site, "plbls.fr", 5),
            (b"cle-ec1", get, "https://x.fr", "plbls.fr", 5),
            (b"cle-ec1", get, site, "x.fr", 5),
            (b"cle-ec1", get, site, "plbls.fr", 1),
        ] {
            let a = assertion(
                id,
                &defier().await,
                genre,
                origine,
                rp,
                drapeaux,
                &signer_ec,
            );
            let r = appel("", "interne", a.clone()).await;
            assert_eq!(
                (r.0, &r.1["error"]),
                (403, &json!("passkey_refused")),
                "{a}"
            );
        }
        defier().await;
        let a = assertion(
            b"cle-ec1",
            &json!("autre"),
            get,
            site,
            "plbls.fr",
            5,
            &signer_ec,
        );
        assert_eq!(appel("", "interne", a).await.0, 403);
    }

    #[test]
    fn compte_sans_email_seulement_dans_la_liste_complete() {
        assert!(commence_par(None, ""));
        assert!(!commence_par(None, "jean"));
        assert!(commence_par(Some("Jean@plbls.fr"), "jean"));
        assert!(!commence_par(Some("anne@plbls.fr"), "jean"));
    }

    #[test]
    fn next_page_without_overflow() {
        assert_eq!(page_suivante(20, 0, 20), Some(20));
        assert_eq!(page_suivante(19, 0, 20), None);
        assert_eq!(page_suivante(20, u32::MAX - 10, 20), None);
    }
}
