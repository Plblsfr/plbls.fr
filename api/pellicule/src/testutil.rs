#![allow(dead_code)]
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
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
        "pellicule_test_{}_{}",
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

pub type DroitsFaux = Arc<Mutex<HashMap<String, Vec<&'static str>>>>;

pub fn droits_par_defaut() -> DroitsFaux {
    Arc::new(Mutex::new(HashMap::from([
        ("sub-personne".to_string(), vec![]),
        ("sub-alice".to_string(), vec!["access"]),
        ("sub-bruno".to_string(), vec!["access"]),
        ("sub-chloe".to_string(), vec!["access"]),
    ])))
}

pub async fn faux_gateway() -> Faux {
    faux_avec_entetes(|r| {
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
            "" | "invalide" => return (401, vec![], vec![]),
            "panne" => return (500, vec![], vec![]),
            _ => {}
        }
        (
            200,
            vec![("content-type", "application/json".to_string())],
            json!({"id": format!("sub-{qui}"), "name": qui, "email": format!("{qui}@x.fr")})
                .to_string()
                .into_bytes(),
        )
    })
    .await
}

fn comptes_faux(droits: &DroitsFaux, r: &Requete) -> (u16, EntetesFaux, Vec<u8>) {
    let droits = droits.lock().unwrap();
    if droits.contains_key("panne") {
        return (500, vec![], vec![]);
    }
    let demande = r.json();
    let corps = if r.chemin == "/v1/check" {
        let sub = demande["sub"].as_str().unwrap_or_default();
        let permis = droits.get(sub).is_some_and(|d| {
            d.iter()
                .any(|p| demande["permission"] == json!(format!("pellicule:{p}")))
        });
        json!({ "allowed": permis })
    } else {
        let comptes: Vec<Value> = droits
            .keys()
            .filter_map(|sub| {
                let email = format!("{}@x.fr", sub.strip_prefix("sub-")?);
                let dans = |champ: &str, valeur: &str| {
                    demande[champ]
                        .as_array()
                        .is_some_and(|l| l.contains(&json!(valeur)))
                };
                if dans("emails", &email) {
                    Some(json!({ "sub": sub, "email": email, "in_keycloak": true }))
                } else {
                    dans("subs", sub).then(|| json!({ "sub": sub, "in_keycloak": true }))
                }
            })
            .collect();
        json!({ "accounts": comptes })
    };
    (
        200,
        vec![("content-type", "application/json".to_string())],
        corps.to_string().into_bytes(),
    )
}

pub async fn faux_aegis(droits: DroitsFaux) -> Faux {
    faux_avec_entetes(move |r| {
        if r.chemin == "/v1/manifest" {
            return (200, vec![], b"{}".to_vec());
        }
        if r.chemin == "/v1/accounts/lookup" || r.chemin == "/v1/check" {
            return comptes_faux(&droits, r);
        }
        let sub = r.json()["sub"].as_str().unwrap_or_default().to_string();
        let perms: serde_json::Map<String, Value> = droits
            .lock()
            .unwrap()
            .get(&sub)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| {
                (
                    format!("pellicule:{p}"),
                    json!({"allow": ["*"], "deny": []}),
                )
            })
            .collect();
        (
            200,
            vec![("content-type", "application/json".to_string())],
            json!({"sub": sub, "permissions": perms})
                .to_string()
                .into_bytes(),
        )
    })
    .await
}

pub type Objets = Arc<Mutex<HashMap<String, Vec<u8>>>>;

pub async fn faux_s3(objets: Objets) -> Faux {
    faux_avec_entetes(move |r| {
        let cle = r.chemin.clone();
        let mut o = objets.lock().unwrap();
        match r.methode.as_str() {
            "PUT" => {
                assert_eq!(
                    r.entete("content-length"),
                    r.corps.len().to_string(),
                    "longueur annoncée"
                );
                assert!(r.entete("authorization").starts_with("AWS4-HMAC-SHA256 "));
                o.insert(cle, r.corps.clone());
                (200, vec![], vec![])
            }
            "DELETE" => {
                o.remove(&cle);
                (204, vec![], vec![])
            }
            "GET" => {
                let Some(contenu) = o.get(&cle) else {
                    return (404, vec![], vec![]);
                };
                let plage = r.entete("range");
                let (a, b) = plage
                    .strip_prefix("bytes=")
                    .and_then(|p| p.split_once('-'))
                    .map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()))
                    .expect("Range attendu");
                let b = b.min(contenu.len() - 1);
                (206, vec![], contenu[a..=b].to_vec())
            }
            _ => (405, vec![], vec![]),
        }
    })
    .await
}

pub struct Env {
    pub _base: BasePostgres,
    pub dossier: tempfile::TempDir,
    pub app: Router,
    pub state: AppState,
    pub droits: DroitsFaux,
    pub gateway: Faux,
    pub aegis: Faux,
    pub s3: Faux,
    pub objets: Objets,
}

pub async fn env() -> Option<Env> {
    env_avec(|_| {}).await
}

pub async fn env_avec(regler: impl FnOnce(&mut Config)) -> Option<Env> {
    let (base, url) = postgres().await?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .unwrap();
    crate::MIGRATIONS.run(&pool).await.unwrap();
    Some(monter_avec(base, &url, pool, regler).await)
}

pub async fn monter(base: BasePostgres, url: &str, pool: sqlx::PgPool) -> Env {
    monter_avec(base, url, pool, |_| {}).await
}

pub async fn monter_avec(
    base: BasePostgres,
    url: &str,
    pool: sqlx::PgPool,
    regler: impl FnOnce(&mut Config),
) -> Env {
    let droits = droits_par_defaut();
    let gateway = faux_gateway().await;
    let aegis = faux_aegis(droits.clone()).await;
    let dossier = tempfile::tempdir().unwrap();
    let objets = Objets::default();
    let s3 = faux_s3(objets.clone()).await;
    let mut cfg = Config::pour_tests(url, dossier.path(), &s3.url);
    cfg.gateway_url = gateway.url.clone();
    cfg.aegis = Some((aegis.url.clone(), "jeton-aegis".into()));
    cfg.origines = vec!["https://estompe.plbls.fr".into()];
    regler(&mut cfg);
    let state = AppState::new(cfg, pool);
    Env {
        _base: base,
        dossier,
        app: routes::routeur(state.clone()),
        state,
        droits,
        gateway,
        aegis,
        s3,
        objets,
    }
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

pub async fn appel_sur(app: &Router, qui: Option<&str>, methode: &str, chemin: &str) -> Rep {
    let mut b = axum::http::Request::builder().method(methode).uri(chemin);
    if let Some(q) = qui {
        b = b.header("authorization", format!("Bearer {q}"));
    }
    requete(app, b.body(Body::empty()).unwrap()).await
}

impl Env {
    pub async fn avec_entete(&self, qui: &str, chemin: &str, nom: &str, valeur: &str) -> Rep {
        let req = axum::http::Request::builder()
            .uri(chemin)
            .header("authorization", format!("Bearer {qui}"))
            .header(nom, valeur)
            .body(Body::empty())
            .unwrap();
        requete(&self.app, req).await
    }

    pub async fn appel(&self, qui: Option<&str>, methode: &str, chemin: &str) -> Rep {
        appel_sur(&self.app, qui, methode, chemin).await
    }

    pub async fn get(&self, qui: &str, chemin: &str) -> Rep {
        self.appel(Some(qui), "GET", chemin).await
    }

    pub async fn envoyer(&self, qui: &str, methode: &str, chemin: &str, corps: &Value) -> Rep {
        let req = axum::http::Request::builder()
            .method(methode)
            .uri(chemin)
            .header("authorization", format!("Bearer {qui}"))
            .header("content-type", "application/json")
            .body(Body::from(corps.to_string()))
            .unwrap();
        requete(&self.app, req).await
    }

    pub async fn brut(&self, qui: &str, methode: &str, chemin: &str, octets: Vec<u8>) -> Rep {
        let req = axum::http::Request::builder()
            .method(methode)
            .uri(chemin)
            .header("authorization", format!("Bearer {qui}"))
            .header("content-type", "application/octet-stream")
            .body(Body::from(octets))
            .unwrap();
        requete(&self.app, req).await
    }
}
