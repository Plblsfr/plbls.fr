#![allow(dead_code)]
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde_json::Value;
use tokio::{net::TcpListener, task::JoinHandle};
use tower::ServiceExt;

use crate::{config::Config, etat::AppState, routes};

#[derive(Clone, Debug)]
pub struct Requete {
    pub methode: String,
    pub chemin: String,
    pub query: String,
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

    pub fn texte(&self) -> String {
        String::from_utf8_lossy(&self.corps).into_owned()
    }
}

pub type EntetesFaux = Vec<(&'static str, String)>;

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

pub async fn faux_avec_entetes(
    reponse: impl Fn(&Requete) -> (u16, EntetesFaux, Vec<u8>) + Send + Sync + 'static,
) -> Faux {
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
                query: parts.uri.query().unwrap_or_default().to_string(),
                entetes: parts.headers,
                corps: to_bytes(body, usize::MAX)
                    .await
                    .unwrap_or_default()
                    .to_vec(),
            };
            let (statut, entetes, corps) = reponse(&requete);
            enregistre.lock().unwrap().push(requete);
            let mut rep = (StatusCode::from_u16(statut).expect("statut"), corps).into_response();
            for (nom, valeur) in entetes {
                rep.headers_mut()
                    .insert(nom, valeur.parse().expect("en-tête"));
            }
            rep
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

pub async fn faux(reponse: impl Fn(&Requete) -> (u16, Vec<u8>) + Send + Sync + 'static) -> Faux {
    faux_avec_entetes(move |r| {
        let (s, c) = reponse(r);
        (s, Vec::new(), c)
    })
    .await
}

pub async fn faux_json(reponse: impl Fn(&Requete) -> (u16, Value) + Send + Sync + 'static) -> Faux {
    faux(move |r| {
        let (s, v) = reponse(r);
        (s, v.to_string().into_bytes())
    })
    .await
}

pub struct Env {
    pub app: Router,
    pub state: AppState,
}

pub async fn env_avec(regler: impl FnOnce(&mut Config)) -> Env {
    let mut cfg =
        Config::from_env(|k| (k != "REGIE_DEPOTS").then(|| commun::env::reglage_du_depot(k))?)
            .expect("configuration de test");
    cfg.jeton_taniere = "admin".into();
    regler(&mut cfg);
    let state = AppState::new(cfg).expect("outils");
    Env {
        app: routes::routeur(state.clone()),
        state,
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
) -> Rep {
    let mut b = axum::http::Request::builder().method(methode).uri(chemin);
    if let Some(q) = qui {
        b = b
            .header("authorization", format!("Bearer {q}"))
            .header(commun::taniere::SUB, "sub-admin");
    }
    for (k, v) in entetes {
        b = b.header(*k, *v);
    }
    let r = app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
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
    pub async fn appel(&self, qui: Option<&str>, methode: &str, chemin: &str) -> Rep {
        appel_sur(&self.app, qui, methode, chemin, &[]).await
    }

    pub async fn get(&self, qui: &str, chemin: &str) -> Rep {
        self.appel(Some(qui), "GET", chemin).await
    }
}
