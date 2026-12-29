use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::rsa::{KeyPair, KeySize, PublicKeyComponents};
use aws_lc_rs::signature::KeyPair as _;
use axum::{
    Form, Json, Router,
    body::Body,
    extract::{Path, State},
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use base64::{Engine, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Semaphore, mpsc};
use tower::ServiceExt;

use crate::AppState;
use crate::identity::Identity;
use crate::session::{self, Session, Store};
use crate::settings::{self, Settings};

pub const CLIENT: &str = "gw";
pub const AUDIENCE: &str = "api";
pub const COOKIE: &str = "sid";

struct Etat {
    issuer: String,
    cle: EncodingKey,
    jwk: Value,
    reponse: Mutex<(u16, Value)>,
    demandes: Mutex<Vec<HashMap<String, String>>>,
    revocations: AtomicUsize,
    porte: Mutex<Option<Arc<Semaphore>>>,
    compte: Mutex<CompteKc>,
}

#[derive(Clone)]
pub struct CompteKc {
    pub mot_de_passe: String,
    pub email: String,
    pub otp: Option<String>,
    pub sessions: Vec<String>,
    pub moyens: Vec<Value>,
    pub connexion: u64,
    pub suivant: usize,
    pub desactive: bool,
}

pub struct FauxKeycloak {
    etat: Arc<Etat>,
    tache: tokio::task::JoinHandle<()>,
}

impl Drop for FauxKeycloak {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

fn cle_rsa() -> (EncodingKey, Value) {
    let paire = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let der = paire.as_der().unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    let publique = PublicKeyComponents::<Vec<u8>>::from(paire.public_key());
    let jwk = json!({
        "keys": [{
            "kty": "RSA", "kid": "k1", "alg": "RS256", "use": "sig",
            "n": URL_SAFE_NO_PAD.encode(&publique.n),
            "e": URL_SAFE_NO_PAD.encode(&publique.e),
        }]
    });
    (EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap(), jwk)
}

async fn decouverte(State(e): State<Arc<Etat>>) -> Json<Value> {
    let i = &e.issuer;
    Json(json!({
        "issuer": i,
        "authorization_endpoint": format!("{i}/auth"),
        "token_endpoint": format!("{i}/token"),
        "jwks_uri": format!("{i}/certs"),
        "end_session_endpoint": format!("{i}/logout"),
        "revocation_endpoint": format!("{i}/revoke"),
    }))
}

async fn certs(State(e): State<Arc<Etat>>) -> Json<Value> {
    Json(e.jwk.clone())
}

async fn jeton(State(e): State<Arc<Etat>>, Form(f): Form<HashMap<String, String>>) -> Response {
    if f.get("grant_type").map(String::as_str) == Some("client_credentials") {
        return Json(json!({ "access_token": "admin", "expires_in": 60 })).into_response();
    }
    if f.get("grant_type").map(String::as_str) == Some("password") {
        let c = e.compte.lock().unwrap();
        let juste = f["username"] == "alice"
            && f["password"] == c.mot_de_passe
            && f.get("totp") == c.otp.as_ref();
        return if juste {
            Json(json!({ "access_token": "x", "refresh_token": "verif" })).into_response()
        } else {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "invalid_grant",
                    "error_description": "Invalid user credentials",
                })),
            )
                .into_response()
        };
    }
    e.demandes.lock().unwrap().push(f);
    let porte = e.porte.lock().unwrap().clone();
    if let Some(p) = porte {
        let _ = p.acquire().await;
    }
    let (statut, corps) = e.reponse.lock().unwrap().clone();
    (StatusCode::from_u16(statut).unwrap(), Json(corps)).into_response()
}

async fn clients() -> Json<Value> {
    Json(json!([{ "clientId": "web", "defaultClientScopes": [AUDIENCE] }]))
}

async fn evenements() -> Json<Value> {
    Json(json!([
        { "time": 3_000, "type": "UPDATE_PASSWORD", "userId": "u1", "ipAddress": "1.2.3.4", "clientId": "web" },
        { "time": 2_000, "type": "LOGIN", "userId": "u1", "ipAddress": "1.2.3.4", "clientId": "web" },
        { "time": 1_500, "type": "LOGIN_ERROR", "error": "invalid_user_credentials", "ipAddress": "10.0.0.2", "details": { "grant_type": "password", "client_auth_method": "client-secret" } },
        { "time": 1_000, "type": "LOGIN", "userId": "u2" },
    ]))
}

async fn moyens(State(e): State<Arc<Etat>>) -> Json<Value> {
    let c = e.compte.lock().unwrap();
    let mut m = vec![json!({ "type": "password" })];
    if c.otp.is_some() && !c.moyens.iter().any(|m| m["type"] == "otp") {
        m.push(json!({ "type": "otp" }));
    }
    m.extend(c.moyens.iter().cloned());
    Json(m.into())
}

async fn retirer_moyen(
    State(e): State<Arc<Etat>>,
    Path((_, moyen)): Path<(String, String)>,
) -> StatusCode {
    e.compte
        .lock()
        .unwrap()
        .moyens
        .retain(|m| m["id"] != moyen.as_str());
    StatusCode::NO_CONTENT
}

async fn sessions(State(e): State<Arc<Etat>>) -> Json<Value> {
    let c = e.compte.lock().unwrap();
    Json(c.sessions.iter().map(|s| json!({ "id": s })).collect())
}

async fn fermer(State(e): State<Arc<Etat>>, Path(id): Path<String>) -> StatusCode {
    e.compte.lock().unwrap().sessions.retain(|s| *s != id);
    StatusCode::NO_CONTENT
}

async fn reinitialiser(State(e): State<Arc<Etat>>, Json(v): Json<Value>) -> StatusCode {
    if v["value"] == "refuse-moi" {
        return StatusCode::BAD_REQUEST;
    }
    e.compte.lock().unwrap().mot_de_passe = v["value"].as_str().unwrap().into();
    StatusCode::NO_CONTENT
}

async fn modifier(State(e): State<Arc<Etat>>, Json(v): Json<Value>) -> StatusCode {
    assert_eq!(v["firstName"], "Alice", "le reste du compte est renvoyé");
    if let Some(nouveaux) = v["credentials"].as_array() {
        let mut c = e.compte.lock().unwrap();
        for m in nouveaux {
            let mut m = m.clone();
            m["id"] = format!("moyen-{}", c.suivant).into();
            c.moyens.push(m);
            c.suivant += 1;
        }
        return StatusCode::NO_CONTENT;
    }
    e.compte.lock().unwrap().desactive = v["enabled"] == false;
    if v["emailVerified"].is_null() {
        return StatusCode::NO_CONTENT;
    }
    assert_eq!(v["emailVerified"], true);
    if v["email"] == "prise@example.org" {
        return StatusCode::CONFLICT;
    }
    e.compte.lock().unwrap().email = v["email"].as_str().unwrap().into();
    StatusCode::NO_CONTENT
}

async fn compte(State(e): State<Arc<Etat>>, Path(id): Path<String>) -> Response {
    match id.as_str() {
        "u1" | "a-suspendre" => {
            let c = e.compte.lock().unwrap().clone();
            Json(json!({
                "id": id, "enabled": !c.desactive, "username": "alice", "firstName": "Alice", "email": c.email,
            }))
            .into_response()
        }
        "admin-1" => Json(json!({ "id": id, "enabled": true })).into_response(),
        "desactive" => Json(json!({ "id": id, "enabled": false })).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn roles_du_compte() -> Json<Value> {
    Json(json!([{ "name": "user" }, { "name": "administrateur" }]))
}

async fn revoquer(State(e): State<Arc<Etat>>) -> StatusCode {
    e.revocations.fetch_add(1, Ordering::SeqCst);
    StatusCode::OK
}

impl FauxKeycloak {
    pub async fn demarrer() -> Self {
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://{}/realms/t", ecoute.local_addr().unwrap());
        let (cle, jwk) = cle_rsa();
        let etat = Arc::new(Etat {
            issuer,
            cle,
            jwk,
            reponse: Mutex::new((500, json!({}))),
            demandes: Mutex::default(),
            revocations: AtomicUsize::new(0),
            porte: Mutex::default(),
            compte: Mutex::new(CompteKc {
                mot_de_passe: "ancien-mdp".into(),
                email: "alice@example.org".into(),
                otp: None,
                sessions: vec!["s1".into(), "s2".into(), "s3".into()],
                moyens: vec![],
                connexion: 0,
                suivant: 0,
                desactive: false,
            }),
        });
        let app = Router::new()
            .route(
                "/realms/t/.well-known/openid-configuration",
                get(decouverte),
            )
            .route("/realms/t/certs", get(certs))
            .route("/realms/t/token", post(jeton))
            .route("/realms/t/revoke", post(revoquer))
            .route("/admin/realms/t/clients", get(clients))
            .route("/admin/realms/t/events", get(evenements))
            .route("/admin/realms/t/users/{id}", get(compte).put(modifier))
            .route("/admin/realms/t/users/{id}/credentials", get(moyens))
            .route(
                "/admin/realms/t/users/{id}/credentials/{moyen}",
                delete(retirer_moyen),
            )
            .route("/admin/realms/t/users/{id}/sessions", get(sessions))
            .route(
                "/admin/realms/t/users/{id}/reset-password",
                put(reinitialiser),
            )
            .route("/admin/realms/t/sessions/{id}", delete(fermer))
            .route(
                "/admin/realms/t/users/{id}/role-mappings/realm/composite",
                get(roles_du_compte),
            )
            .with_state(etat.clone());
        let tache = tokio::spawn(async move {
            axum::serve(ecoute, app).await.unwrap();
        });
        Self { etat, tache }
    }

    pub fn issuer(&self) -> &str {
        &self.etat.issuer
    }

    pub fn signer(&self, aud: &str, nonce: Option<&str>, exp: u64) -> String {
        self.signer_pour("u1", aud, nonce, exp)
    }

    pub fn signer_pour(&self, sub: &str, aud: &str, nonce: Option<&str>, exp: u64) -> String {
        let mut h = Header::new(Algorithm::RS256);
        h.kid = Some("k1".into());
        let mut c = json!({
            "sub": sub, "auth_time": self.compte().connexion, "iss": self.etat.issuer, "aud": aud, "azp": "web", "exp": exp, "sid": "s1",
            "preferred_username": "alice", "email": "alice@example.org",
        });
        if let Some(n) = nonce {
            c["nonce"] = n.into();
        }
        encode(&h, &c, &self.etat.cle).unwrap()
    }

    pub fn compte(&self) -> std::sync::MutexGuard<'_, CompteKc> {
        self.etat.compte.lock().unwrap()
    }

    pub fn repondre(&self, statut: u16, corps: Value) {
        *self.etat.reponse.lock().unwrap() = (statut, corps);
    }

    pub fn jetons(&self, nonce: &str, refresh: &str) -> Value {
        let exp = session::now() + 300;
        json!({
            "access_token": self.signer(AUDIENCE, None, exp),
            "id_token": self.signer(CLIENT, Some(nonce), exp),
            "refresh_token": refresh,
            "expires_in": 300,
            "refresh_expires_in": 1800,
        })
    }

    pub fn demandes(&self) -> Vec<HashMap<String, String>> {
        self.etat.demandes.lock().unwrap().clone()
    }

    pub fn revocations(&self) -> usize {
        self.etat.revocations.load(Ordering::SeqCst)
    }

    pub fn fermer_porte(&self) -> Arc<Semaphore> {
        let p = Arc::new(Semaphore::new(0));
        *self.etat.porte.lock().unwrap() = Some(p.clone());
        p
    }
}

pub async fn etat() -> Option<(AppState, FauxKeycloak)> {
    let Ok(url) = std::env::var("TEST_REDIS_URL") else {
        eprintln!("ignoré : TEST_REDIS_URL absent");
        return None;
    };
    let redis = redis::Client::open(url.as_str())
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
    let kc = FauxKeycloak::demarrer().await;
    let settings = Settings {
        comptes: crate::settings::Comptes {
            mot_de_passe_min: 8,
            mot_de_passe_max: 128,
            essais_mot_de_passe: 10,
            envois_code: 5,
            essais_code: 5,
        },
        server: settings::Server {
            bind: String::new(),
            public_url: "https://security.plbls.fr".into(),
            default_redirect: "https://plbls.fr/".into(),
            allowed_origin_suffix: "plbls.fr".into(),
            extra_origins: vec![],
            ws_max_lifetime_secs: 900,
        },
        redis: settings::Redis { url },
        oidc: settings::Oidc {
            issuer: kc.issuer().to_string(),
            internal_issuer: String::new(),
            client_id: CLIENT.into(),
            client_secret: "secret".into(),
            audience: AUDIENCE.into(),
        },
        session: settings::Session {
            cookie_name: COOKIE.into(),
            cookie_domain: String::new(),
            cookie_secure: false,
        },
        identity: settings::Identity {
            secret: String::new(),
        },
        internal: settings::Internal {
            token: String::new(),
            max_page_size: 100,
            list_all: false,
        },
        rate_limit: settings::RateLimit {
            auth_per_minute: 30,
        },
        smtp: Default::default(),
        passkeys: Default::default(),
        routes: vec![],
    };
    let state = AppState {
        oidc: Arc::new(crate::oidc::Oidc::new(settings.oidc.clone()).unwrap()),
        settings: Arc::new(settings),
        store: Store::new(redis),
        courriel: None,
        proxy_http: reqwest::Client::new(),
    };
    Some((state, kc))
}

pub async fn boite_mail() -> (crate::courriel::Courriel, mpsc::UnboundedReceiver<String>) {
    let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let courriel = crate::courriel::Courriel::depuis(&settings::Smtp {
        url: format!("smtp://{}", ecoute.local_addr().unwrap()),
        from: "plbls.fr <no-reply@example.org>".into(),
    })
    .unwrap();
    let (envoi, recus) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((flux, _)) = ecoute.accept().await {
            let mut flux = BufReader::new(flux);
            flux.write_all(b"220 test\r\n").await.unwrap();
            let (mut message, mut dans_le_corps) = (String::new(), false);
            loop {
                let mut ligne = String::new();
                if flux.read_line(&mut ligne).await.unwrap_or(0) == 0 {
                    break;
                }
                message.push_str(&ligne);
                let reponse: &[u8] = match (dans_le_corps, ligne.trim_end()) {
                    (true, ".") => {
                        dans_le_corps = false;
                        let _ = envoi.send(std::mem::take(&mut message));
                        b"250 recu\r\n"
                    }
                    (true, _) => continue,
                    (false, "DATA") => {
                        dans_le_corps = true;
                        b"354 vas-y\r\n"
                    }
                    (false, _) => b"250 ok\r\n",
                };
                flux.write_all(reponse).await.unwrap();
            }
        }
    });
    (courriel, recus)
}

pub fn session_de_test(access_exp: u64) -> Session {
    Session {
        identity: Identity {
            id: "u1".into(),
            name: "alice".into(),
            email: "alice@example.org".into(),
            roles: vec![],
            client: "web".into(),
        },
        access_token: "ancien".into(),
        access_exp,
        refresh_token: "r1".into(),
        id_token: Some("id1".into()),
    }
}

pub struct Reponse {
    pub statut: StatusCode,
    pub entetes: axum::http::HeaderMap,
    pub corps: String,
}

impl Reponse {
    pub fn entete(&self, nom: &str) -> String {
        self.entetes
            .get(nom)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default()
    }

    pub fn cookies(&self) -> Vec<String> {
        self.entetes
            .get_all("set-cookie")
            .iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect()
    }
}

pub async fn appeler(state: &AppState, req: Request<Body>) -> Reponse {
    let r = crate::routes::web::router()
        .merge(crate::routes::compte::router())
        .with_state(state.clone())
        .oneshot(req)
        .await
        .unwrap();
    let statut = r.status();
    let entetes = r.headers().clone();
    let corps = r.into_body().collect().await.unwrap().to_bytes();
    Reponse {
        statut,
        entetes,
        corps: String::from_utf8_lossy(&corps).to_string(),
    }
}
