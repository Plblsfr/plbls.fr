#![allow(dead_code)]
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use testcontainers::{ContainerAsync, ImageExt, runners::AsyncRunner};
use testcontainers_modules::postgres::Postgres;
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

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.corps).unwrap_or_default()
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

    pub fn appels(&self) -> usize {
        self.requetes.lock().unwrap().len()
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

pub struct BasePostgres {
    _conteneur: Option<ContainerAsync<Postgres>>,
    suppression: Option<(String, String)>,
}

impl Drop for BasePostgres {
    fn drop(&mut self) {
        let Some((admin, nom)) = self.suppression.take() else {
            return;
        };
        let _ = std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async {
                use sqlx::Connection;
                if let Ok(mut c) = sqlx::PgConnection::connect(&admin).await {
                    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
                        "DROP DATABASE IF EXISTS \"{nom}\" WITH (FORCE)"
                    )))
                    .execute(&mut c)
                    .await;
                }
            });
        })
        .join();
    }
}

static COMPTEUR: AtomicUsize = AtomicUsize::new(0);

pub async fn postgres() -> Option<(BasePostgres, String)> {
    let Ok(admin) = std::env::var("TEST_DATABASE_URL") else {
        let conteneur = match Postgres::default().with_tag("17-alpine").start().await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ignoré : TEST_DATABASE_URL absent et Docker indisponible ({e})");
                return None;
            }
        };
        let hote = conteneur.get_host().await.unwrap();
        let port = conteneur.get_host_port_ipv4(5432).await.unwrap();
        return Some((
            BasePostgres {
                _conteneur: Some(conteneur),
                suppression: None,
            },
            format!("postgres://postgres:postgres@{hote}:{port}/postgres"),
        ));
    };
    use sqlx::Connection;
    let nom = format!(
        "taniere_test_{}_{}",
        std::process::id(),
        COMPTEUR.fetch_add(1, Ordering::Relaxed)
    );
    let (debut, requete) = match admin.split_once('?') {
        Some((d, r)) => (d.to_string(), format!("?{r}")),
        None => (admin.clone(), String::new()),
    };
    let racine = debut
        .rsplit_once('/')
        .map(|(r, _)| r.to_string())
        .expect("TEST_DATABASE_URL en /<base>");
    let url = format!("{racine}/{nom}{requete}");
    let mut c = sqlx::PgConnection::connect(&admin)
        .await
        .expect("connexion à TEST_DATABASE_URL");
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{nom}\"")))
        .execute(&mut c)
        .await
        .expect("création de la base de test");
    Some((
        BasePostgres {
            _conteneur: None,
            suppression: Some((admin, nom)),
        },
        url,
    ))
}

pub const URL: &str = "https://taniere.test";
pub const PLBLS: &str = "https://plbls.test";

pub struct Env {
    pub _base: BasePostgres,
    pub dossier: tempfile::TempDir,
    pub app: Router,
    pub public: Router,
    pub state: AppState,
    pub gateway: Faux,
    pub service: Faux,
}

pub async fn faux_gateway() -> Faux {
    faux(|r| {
        let qui = r.entete("cookie").replace("__Secure-plbls_sid=", "")
            + &r.entete("authorization").replace("Bearer ", "");
        if r.chemin == "/auth/me" {
            return match qui.as_str() {
                "" | "inconnu" => (401, vec![]),
                _ => (
                    200,
                    json!({"id": format!("sub-{qui}"), "name": qui})
                        .to_string()
                        .into_bytes(),
                ),
            };
        }
        if r.entete("authorization") != "Bearer jeton-gateway" {
            return (401, vec![]);
        }
        if r.chemin.ends_with("/proof/challenge") {
            return (200, br#"{"passkey":null,"otp":true}"#.to_vec());
        }
        if r.chemin.ends_with("/proof") {
            return match r.json()["otp"].as_str() {
                Some("123456") => (204, vec![]),
                Some("panne") => (404, vec![]),
                _ => (
                    403,
                    br#"{"error":"wrong_password","message":"faux"}"#.to_vec(),
                ),
            };
        }
        let roles = if r.chemin.contains("alice") {
            vec!["user"]
        } else {
            vec!["user", "administrateur"]
        };
        (
            200,
            json!({"roles": roles, "second_factor": !r.chemin.contains("sansotp")})
                .to_string()
                .into_bytes(),
        )
    })
    .await
}

pub async fn env_avec(
    service: impl Fn(&Requete) -> (u16, EntetesFaux, Vec<u8>) + Send + Sync + 'static,
) -> Option<Env> {
    let (base, url) = postgres().await?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .unwrap();
    crate::MIGRATIONS.run(&pool).await.unwrap();
    let dossier = tempfile::tempdir().unwrap();
    std::fs::write(dossier.path().join("index.html"), "<p>taniere</p>").unwrap();
    let gateway = faux_gateway().await;
    let service = faux_avec_entetes(service).await;
    let web = dossier.path().to_string_lossy().into_owned();
    let mut cfg = Config::from_env(|k| {
        let v = match k {
            "DATABASE_URL" => "postgres://test",
            "GATEWAY_INTERNE_URL" => &gateway.url,
            "TANIERE_CAPTURES_MAX" => "5",
            "GATEWAY_COOKIE" => "__Secure-plbls_sid",
            "GATEWAY_INTERNE_TOKEN" => "jeton-gateway",
            "TANIERE_TOKEN" => "jeton-taniere",
            "TANIERE_URL" => URL,
            "TANIERE_ALLOWED_ORIGINS" => PLBLS,
            "GATEWAY_URL"
            | "WEB_PUBLIC_URL"
            | "TANIERE_API_URL"
            | "TANIERE_COOLIFY_URL"
            | "ENTRACTE_INTERNE_URL" => &service.url,
            "TANIERE_DEPOT_TOKEN" => "jeton-depot",
            "COOLIFY_TOKEN" => "jeton-coolify",
            "TANIERE_WEB_DIR" => &web,
            _ if k.starts_with("TANIERE_") && k.ends_with("_URL") => &service.url,
            _ => return commun::env::reglage_du_depot(k),
        };
        Some(v.to_string())
    })
    .ok()
    .unwrap();
    cfg.postgres[0].options = url.parse().unwrap();
    cfg.essai.port = cfg.postgres[0].options.get_port();
    cfg.essai.disque_go = 0;
    cfg.database_url = url;
    let ms = std::time::Duration::from_millis;
    let state = AppState::avec_delais(
        cfg,
        pool,
        crate::deploiement::Delais {
            sante: ms(5),
            sondages: 1,
            sans_changement: ms(60_000),
            demarrage: ms(60_000),
        },
    );
    let env = Env {
        _base: base,
        dossier,
        app: routes::routeur(state.clone()),
        public: routes::routeur_public(state.clone()),
        state,
        gateway,
        service,
    };
    let r = env.ouvrir("root", "123456").await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    Some(env)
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

pub async fn requete(app: &Router, req: axum::http::Request<Body>) -> Rep {
    let r = app.clone().oneshot(req).await.unwrap();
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
    pub async fn ouvrir(&self, qui: &str, otp: &str) -> Rep {
        let corps = json!({"current_password": "mdp", "otp": otp});
        self.envoyer(qui, "POST", "/api/verrou", &corps).await
    }

    pub async fn lus(&self, qui: &str) -> Rep {
        self.appel(qui, "GET", "/api/signalements", Some(PLBLS), None)
            .await
    }

    pub async fn get(&self, qui: &str, chemin: &str) -> Rep {
        self.appel(qui, "GET", chemin, None, None).await
    }

    pub async fn envoyer(&self, qui: &str, methode: &str, chemin: &str, corps: &Value) -> Rep {
        self.appel(qui, methode, chemin, Some(URL), Some(corps))
            .await
    }

    pub async fn appel(
        &self,
        qui: &str,
        methode: &str,
        chemin: &str,
        origine: Option<&str>,
        corps: Option<&Value>,
    ) -> Rep {
        let mut b = axum::http::Request::builder().method(methode).uri(chemin);
        if !qui.is_empty() {
            b = b.header("cookie", format!("__Secure-plbls_sid={qui}"));
        }
        if let Some(o) = origine {
            b = b.header("origin", o);
        }
        let corps = corps.map_or_else(Body::empty, |c| Body::from(c.to_string()));
        let app = if origine == Some(PLBLS) {
            &self.public
        } else {
            &self.app
        };
        requete(app, b.body(corps).unwrap()).await
    }
}
