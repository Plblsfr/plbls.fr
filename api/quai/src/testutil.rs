#![allow(dead_code)]
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::JoinHandle};
use tower::ServiceExt;

use crate::{config::Config, etat::AppState, moteur::memoire::Memoire, routes};

#[derive(Clone, Debug)]
pub struct Requete {
    pub methode: String,
    pub chemin: String,
    pub requete: String,
    pub entetes: HeaderMap,
    pub corps: Vec<u8>,
}

impl Requete {
    pub fn entete(&self, nom: &str) -> String {
        self.entetes
            .get(nom)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.corps).unwrap_or_default()
    }
}

pub struct Faux {
    pub url: String,
    requetes: Arc<Mutex<Vec<Requete>>>,
    tache: JoinHandle<()>,
}

impl Faux {
    pub fn requetes(&self) -> Vec<Requete> {
        self.requetes.lock().unwrap().clone()
    }
}

impl Drop for Faux {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

pub async fn faux(reponse: impl Fn(&Requete) -> (u16, Value) + Send + Sync + 'static) -> Faux {
    let requetes: Arc<Mutex<Vec<Requete>>> = Arc::default();
    let enregistre = requetes.clone();
    let reponse = Arc::new(reponse);
    let app = Router::new().fallback(move |req: Request| {
        let enregistre = enregistre.clone();
        let reponse = reponse.clone();
        async move {
            let (parts, body) = req.into_parts();
            let requete = Requete {
                methode: parts.method.to_string(),
                chemin: parts.uri.path().to_string(),
                requete: parts.uri.query().unwrap_or_default().to_string(),
                entetes: parts.headers,
                corps: to_bytes(body, usize::MAX)
                    .await
                    .unwrap_or_default()
                    .to_vec(),
            };
            let (statut, corps) = reponse(&requete);
            enregistre.lock().unwrap().push(requete);
            (
                StatusCode::from_u16(statut).expect("statut"),
                [("content-type", "application/json")],
                corps.to_string(),
            )
                .into_response()
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let tache = tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    Faux {
        url,
        requetes,
        tache,
    }
}

pub type DroitsFaux = Arc<Mutex<HashMap<String, Vec<&'static str>>>>;

pub fn droits_par_defaut() -> DroitsFaux {
    Arc::new(Mutex::new(HashMap::from([
        ("sub-personne".to_string(), vec![]),
        ("sub-lecteur".to_string(), vec!["read"]),
        ("sub-operateur".to_string(), vec!["read", "operate"]),
        ("sub-admin".to_string(), vec!["read", "operate", "admin"]),
        ("sub-sauf-read".to_string(), vec!["operate", "admin"]),
        ("sub-sauf-operate".to_string(), vec!["read", "admin"]),
        ("sub-sauf-admin".to_string(), vec!["read", "operate"]),
    ])))
}

pub async fn faux_gateway() -> Faux {
    faux(|r| {
        let qui = r
            .entete("authorization")
            .strip_prefix("Bearer ")
            .unwrap_or_default()
            .to_string();
        let qui = if qui.is_empty() {
            r.entete("cookie")
                .split("plbls_sid=")
                .nth(1)
                .unwrap_or_default()
                .to_string()
        } else {
            qui
        };
        match qui.as_str() {
            "" | "invalide" => (401, json!({})),
            "panne" => (500, json!({})),
            _ => (
                200,
                json!({"id": format!("sub-{qui}"), "name": qui, "email": format!("{qui}@x.fr")}),
            ),
        }
    })
    .await
}

pub async fn faux_aegis(droits: DroitsFaux) -> Faux {
    faux(move |r| {
        if r.chemin == "/v1/manifest" {
            return (200, json!({}));
        }
        let sub = r.json()["sub"].as_str().unwrap_or_default().to_string();
        let perms: serde_json::Map<String, Value> = droits
            .lock()
            .unwrap()
            .get(&sub)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| (format!("quai:{p}"), json!({"allow": ["*"], "deny": []})))
            .collect();
        (200, json!({"sub": sub, "permissions": perms}))
    })
    .await
}

pub struct Env {
    pub app: Router,
    pub state: AppState,
    pub moteur: Arc<Memoire>,
    pub droits: DroitsFaux,
    pub gateway: Faux,
    pub aegis: Faux,
    pub secrets: tempfile::TempDir,
}

pub async fn env_avec(regler: impl FnOnce(&mut Config)) -> Env {
    env_sur(regler, None).await
}

pub async fn env_sur(
    regler: impl FnOnce(&mut Config),
    aiguillage: Option<Arc<dyn crate::proxy::controle::Aiguillage>>,
) -> Env {
    let droits = droits_par_defaut();
    let gateway = faux_gateway().await;
    let aegis = faux_aegis(droits.clone()).await;
    let mut cfg = Config::from_env(|_| None).expect("configuration de test");
    cfg.gateway_url = gateway.url.clone();
    cfg.aegis = Some((aegis.url.clone(), "jeton-aegis".into()));
    cfg.origines = vec!["https://estompe.plbls.fr".into()];
    let secrets = tempfile::tempdir().expect("dossier des secrets");
    cfg.dossier_secrets = secrets.path().join("secrets");
    regler(&mut cfg);
    let moteur = Arc::new(Memoire::default());
    let mut state = AppState::new(cfg, crate::base::memoire().await, moteur.clone())
        .avec_coffre(crate::coffre::chiffrement::Coffre::pour_tests());
    if let Some(a) = aiguillage {
        state = state.avec_aiguillage(a);
    }
    Env {
        app: routes::routeur(state.clone()),
        state,
        moteur,
        droits,
        gateway,
        aegis,
        secrets,
    }
}

pub async fn env() -> Env {
    env_avec(|_| {}).await
}

pub struct Rep {
    pub statut: StatusCode,
    pub entetes: HeaderMap,
    pub corps: Vec<u8>,
}

impl Rep {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.corps).unwrap_or(Value::Null)
    }

    pub fn texte(&self) -> String {
        String::from_utf8_lossy(&self.corps).into_owned()
    }
}

pub async fn appel_sur(
    app: &Router,
    qui: Option<&str>,
    methode: &str,
    chemin: &str,
    entetes: &[(&str, &str)],
    corps: Option<Value>,
) -> Rep {
    let mut b = axum::http::Request::builder().method(methode).uri(chemin);
    if let Some(q) = qui {
        b = b.header("authorization", format!("Bearer {q}"));
    }
    for (k, v) in entetes {
        b = b.header(*k, *v);
    }
    let corps = match corps {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let r = app.clone().oneshot(b.body(corps).unwrap()).await.unwrap();
    let statut = r.status();
    let entetes = r.headers().clone();
    let corps = to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec();
    Rep {
        statut,
        entetes,
        corps,
    }
}

impl Env {
    pub async fn appel(&self, qui: &str, methode: &str, chemin: &str, corps: Option<Value>) -> Rep {
        appel_sur(&self.app, Some(qui), methode, chemin, &[], corps).await
    }

    pub async fn get(&self, qui: &str, chemin: &str) -> Rep {
        self.appel(qui, "GET", chemin, None).await
    }

    pub async fn post(&self, qui: &str, chemin: &str, corps: Value) -> Rep {
        self.appel(qui, "POST", chemin, Some(corps)).await
    }

    pub async fn delete(&self, qui: &str, chemin: &str) -> Rep {
        self.appel(qui, "DELETE", chemin, None).await
    }
}

#[derive(Clone, Default)]
pub struct Tampon(pub Arc<Mutex<Vec<u8>>>);

impl Tampon {
    pub fn texte(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl std::io::Write for Tampon {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Tampon {
    type Writer = Tampon;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

pub fn journaux() -> Tampon {
    static GLOBAL: std::sync::OnceLock<Tampon> = std::sync::OnceLock::new();
    GLOBAL
        .get_or_init(|| {
            let t = Tampon::default();
            let abonne = tracing_subscriber::fmt()
                .with_writer(t.clone())
                .with_max_level(tracing::Level::TRACE)
                .with_ansi(false)
                .finish();
            tracing::subscriber::set_global_default(abonne).expect("abonné global des tests");
            t
        })
        .clone()
}
