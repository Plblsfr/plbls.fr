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

#[derive(Default)]
pub struct EtatCloudflare {
    pub zones: Vec<Value>,
    pub enregistrements: Vec<(String, Value)>,
    pub compteur: u64,
    pub erreur: Option<(u16, Value)>,
}

pub struct FauxCloudflare {
    pub faux: Faux,
    pub etat: Arc<Mutex<EtatCloudflare>>,
}

fn echec(statut: u16, code: u32, message: &str) -> (u16, Value) {
    (
        statut,
        json!({"success": false, "errors": [{"code": code, "message": message}], "result": null}),
    )
}

fn page(r: &Requete, tout: Vec<Value>) -> (u16, Value) {
    let lire = |k: &str, d: usize| {
        r.requete
            .split('&')
            .find_map(|p| p.strip_prefix(&format!("{k}=")))
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let par_page = lire("per_page", 20).max(1);
    let n = lire("page", 1).max(1);
    let total_pages = tout.len().div_ceil(par_page).max(1);
    let lot: Vec<Value> = tout
        .iter()
        .skip((n - 1) * par_page)
        .take(par_page)
        .cloned()
        .collect();
    (
        200,
        json!({"success": true, "errors": [], "result": lot,
               "result_info": {"page": n, "per_page": par_page, "count": lot.len(), "total_count": tout.len(), "total_pages": total_pages}}),
    )
}

pub async fn faux_cloudflare(jeton: &'static str, zones: &[(&str, &str)]) -> FauxCloudflare {
    let etat = Arc::new(Mutex::new(EtatCloudflare {
        zones: zones
            .iter()
            .map(|(id, nom)| json!({"id": id, "name": nom, "status": "active"}))
            .collect(),
        ..Default::default()
    }));
    let e = etat.clone();
    let faux = faux(move |r| {
        if r.entete("authorization") != format!("Bearer {jeton}") {
            return echec(403, 10000, "Authentication error");
        }
        let mut e = e.lock().unwrap();
        if let Some(x) = e.erreur.clone() {
            return x;
        }
        let segments: Vec<&str> = r.chemin.trim_start_matches('/').split('/').collect();
        match (r.methode.as_str(), segments.as_slice()) {
            ("GET", ["zones"]) => page(r, e.zones.clone()),
            (m, ["zones", z, "dns_records", reste @ ..]) => {
                if !e.zones.iter().any(|x| x["id"] == *z) {
                    return echec(
                        404,
                        7003,
                        "Could not route to /zones, perhaps your object identifier is invalid?",
                    );
                }
                let z = z.to_string();
                match (m, reste) {
                    ("GET", []) => {
                        let tout = e
                            .enregistrements
                            .iter()
                            .filter(|(zz, _)| *zz == z)
                            .map(|(_, v)| v.clone())
                            .collect();
                        page(r, tout)
                    }
                    ("POST", []) => {
                        e.compteur += 1;
                        let mut v = r.json();
                        v["id"] = json!(format!("cf{:030}", e.compteur));
                        v["proxiable"] = json!(true);
                        if v.get("proxied").is_none() {
                            v["proxied"] = json!(false);
                        }
                        e.enregistrements.push((z, v.clone()));
                        (200, json!({"success": true, "errors": [], "result": v}))
                    }
                    ("PUT", [id]) => {
                        let mut v = r.json();
                        v["id"] = json!(id);
                        match e
                            .enregistrements
                            .iter_mut()
                            .find(|(zz, x)| *zz == z && x["id"] == *id)
                        {
                            Some((_, x)) => {
                                *x = v.clone();
                                (200, json!({"success": true, "errors": [], "result": v}))
                            }
                            None => echec(404, 81044, "Record does not exist."),
                        }
                    }
                    ("DELETE", [id]) => {
                        let avant = e.enregistrements.len();
                        e.enregistrements
                            .retain(|(zz, x)| !(*zz == z && x["id"] == *id));
                        if e.enregistrements.len() == avant {
                            return echec(404, 81044, "Record does not exist.");
                        }
                        (
                            200,
                            json!({"success": true, "errors": [], "result": {"id": id}}),
                        )
                    }
                    _ => echec(405, 10405, "Method not allowed"),
                }
            }
            _ => echec(404, 7000, "No route for that URI"),
        }
    })
    .await;
    FauxCloudflare { faux, etat }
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
    pub stockage: Arc<crate::sauvegarde::StockageMemoire>,
    pub alertes: Arc<crate::alertes::Memoire>,
    pub hote: Arc<crate::metriques::hote::Simule>,
}

pub async fn env_avec(regler: impl FnOnce(&mut Config)) -> Env {
    env_sur(regler, None).await
}

pub async fn env_sur(
    regler: impl FnOnce(&mut Config),
    aiguillage: Option<Arc<dyn crate::proxy::controle::Aiguillage>>,
) -> Env {
    construire(regler, aiguillage, false, |s| s).await
}

pub async fn env_fichier() -> Env {
    construire(|_| {}, None, true, |s| s).await
}

pub async fn env_etat(
    regler: impl FnOnce(&mut Config),
    aiguillage: Option<Arc<dyn crate::proxy::controle::Aiguillage>>,
    etat: impl FnOnce(AppState) -> AppState,
) -> Env {
    construire(regler, aiguillage, true, etat).await
}

async fn construire(
    regler: impl FnOnce(&mut Config),
    aiguillage: Option<Arc<dyn crate::proxy::controle::Aiguillage>>,
    fichier: bool,
    regler_etat: impl FnOnce(AppState) -> AppState,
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
    cfg.dossier_fichiers = secrets.path().join("fichiers");
    cfg.dossier_dumps = secrets.path().join("dumps");
    cfg.dossier_sauvegardes = secrets.path().join("sauvegardes");
    cfg.trace_v4 = "http://127.0.0.1:9/cdn-cgi/trace".into();
    cfg.trace_v6 = "http://127.0.0.1:9/cdn-cgi/trace".into();
    cfg.cloudflare_api = "http://127.0.0.1:9/client/v4".into();
    cfg.github_api_url = "http://127.0.0.1:9".into();
    regler(&mut cfg);
    let moteur = Arc::new(Memoire::default());
    let stockage = Arc::new(crate::sauvegarde::StockageMemoire::new());
    let alertes = Arc::new(crate::alertes::Memoire::default());
    let hote = Arc::new(crate::metriques::hote::Simule::default());
    let partage = stockage.clone();
    let base = if fichier {
        crate::base::ouvrir(&secrets.path().join("quai.db"))
            .await
            .expect("base sur fichier")
    } else {
        crate::base::memoire().await
    };
    let mut state = AppState::new(cfg, base, moteur.clone())
        .avec_coffre(crate::coffre::chiffrement::Coffre::pour_tests())
        .avec_stockage(Arc::new(move |c| {
            crate::sauvegarde::StockageS3::new(c)?;
            Ok(partage.clone() as Arc<dyn crate::sauvegarde::Stockage>)
        }))
        .avec_alerteur(alertes.clone())
        .avec_lecteur_hote(hote.clone());
    if let Some(a) = aiguillage {
        state = state.avec_aiguillage(a);
    }
    let state = regler_etat(state);
    Env {
        app: routes::routeur(state.clone()),
        state,
        moteur,
        droits,
        gateway,
        aegis,
        secrets,
        stockage,
        alertes,
        hote,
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

    pub async fn put(&self, qui: &str, chemin: &str, corps: Value) -> Rep {
        self.appel(qui, "PUT", chemin, Some(corps)).await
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
