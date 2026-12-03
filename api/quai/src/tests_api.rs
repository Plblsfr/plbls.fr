use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    garde::Garde,
    moteur::{Conteneur, Etat, LABEL_SERVICE, Labels, Montage, Sante, TypeMontage},
    routes,
    testutil::{Env, appel_sur, env, env_avec},
};

fn exemple(chemin: &str) -> String {
    chemin
        .split('/')
        .map(|s| match s {
            "{name}" => "web",
            s if s.starts_with('{') => "1",
            s => s,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn definition() -> Value {
    json!({
        "name": "web",
        "image": "ghcr.io/plblsfr/web",
        "tag": "1.2.0",
        "env": {"RUST_LOG": "info"},
        "volumes": [{"source": "web-donnees", "target": "/data"}],
        "networks": ["plbls"],
        "ports": [{"host": 8080, "container": 80}],
        "healthcheck": {"test": ["CMD", "true"]},
        "stop_timeout_s": 20,
    })
}

async fn avec_service(e: &Env) {
    let r = e.post("admin", "/services", definition()).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
}

fn externe(nom: &str, etat: Etat) -> Conteneur {
    Conteneur {
        id: format!("id-{nom}"),
        nom: nom.into(),
        image: "postgres:17".into(),
        etat,
        statut: String::new(),
        sante: None,
        cree: 0,
        labels: Labels::from([(
            "com.docker.compose.project".to_string(),
            "plbls".to_string(),
        )]),
        reseaux: vec![],
        montages: vec![Montage {
            genre: TypeMontage::Volume,
            source: "pg-donnees".into(),
            cible: "/var/lib/postgresql".into(),
            lecture_seule: false,
        }],
        ports: vec![],
    }
}

fn actions(r: &Value) -> Vec<(String, String, String)> {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|e| {
            (
                e["action"].as_str().unwrap().to_string(),
                e["target"].as_str().unwrap().to_string(),
                e["result"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let e = env().await;
    let mut protegees = 0;
    for (route, _) in routes::table() {
        let chemin = exemple(route.chemin);
        let m = route.methode.as_str();
        let appel = |qui: Option<&'static str>| appel_sur(&e.app, qui, m, &chemin, &[], None);
        match route.garde {
            Garde::Droit(d) => {
                protegees += 1;
                for qui in [None, Some("invalide")] {
                    assert_eq!(
                        appel(qui).await.statut,
                        StatusCode::UNAUTHORIZED,
                        "{m} {chemin} pour {qui:?}"
                    );
                }
                let sauf: &'static str = match d.cle() {
                    "read" => "sauf-read",
                    "operate" => "sauf-operate",
                    _ => "sauf-admin",
                };
                for qui in ["personne", sauf] {
                    let r = appel(Some(qui)).await;
                    assert_eq!(r.statut, StatusCode::FORBIDDEN, "{m} {chemin} pour {qui}");
                    assert!(r.texte().contains(&d.nom()), "{m} {chemin} : {}", r.texte());
                }
                let r = appel(Some("admin")).await;
                assert_ne!(r.statut, StatusCode::UNAUTHORIZED, "{m} {chemin}");
                assert_ne!(r.statut, StatusCode::FORBIDDEN, "{m} {chemin}");
            }
            Garde::Session(_) => {
                for qui in [None, Some("invalide")] {
                    assert_eq!(
                        appel(qui).await.statut,
                        StatusCode::UNAUTHORIZED,
                        "{m} {chemin} pour {qui:?}"
                    );
                }
                assert_eq!(appel(Some("personne")).await.statut, StatusCode::OK);
            }
            Garde::Public(_) => {
                assert_eq!(appel(None).await.statut, StatusCode::OK, "{m} {chemin}");
            }
            Garde::Jeton(_) => {
                for qui in [None, Some("admin")] {
                    assert_eq!(
                        appel(qui).await.statut,
                        StatusCode::NOT_FOUND,
                        "{m} {chemin} désactivé par défaut"
                    );
                }
            }
        }
    }
    assert_eq!(protegees, 111);
}

#[tokio::test]
async fn moi_annonce_les_trois_permissions() {
    let e = env().await;
    assert_eq!(
        e.get("admin", "/me").await.json(),
        json!({"sub": "sub-admin", "name": "admin", "email": "admin@x.fr",
               "permissions": {"read": true, "operate": true, "admin": true}})
    );
    assert_eq!(
        e.get("lecteur", "/me").await.json()["permissions"],
        json!({"read": true, "operate": false, "admin": false})
    );
    assert_eq!(
        e.get("personne", "/me").await.json()["permissions"],
        json!({"read": false, "operate": false, "admin": false})
    );
    assert_eq!(e.get("panne", "/me").await.statut, StatusCode::BAD_GATEWAY);
}

async fn appel_console(
    e: &Env,
    jeton: &str,
    methode: &str,
    chemin: &str,
    pair: Option<&str>,
    relais: bool,
    corps: Option<Value>,
) -> (StatusCode, Value) {
    use tower::ServiceExt;
    let mut b = axum::http::Request::builder()
        .method(methode)
        .uri(chemin)
        .header("authorization", format!("Bearer {jeton}"));
    if relais {
        b = b.header("x-forwarded-for", "203.0.113.5");
    }
    let corps = match corps {
        Some(v) => {
            b = b.header("content-type", "application/json");
            axum::body::Body::from(v.to_string())
        }
        None => axum::body::Body::empty(),
    };
    let mut req = b.body(corps).unwrap();
    if let Some(p) = pair {
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo::<std::net::SocketAddr>(
                p.parse().unwrap(),
            ));
    }
    let r = e.app.clone().oneshot(req).await.unwrap();
    let statut = r.status();
    let octets = axum::body::to_bytes(r.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        statut,
        serde_json::from_slice(&octets).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn console_locale_par_jeton_en_acces_direct_seulement() {
    let d = tempfile::tempdir().unwrap();
    let fichier = d.path().join("console.hash");
    let f = fichier.clone();
    let e = env_avec(move |c| c.console = Some(f)).await;
    let local = Some("127.0.0.1:41000");
    let (statut, v) = appel_console(&e, "qc_absent", "GET", "/me", local, false, None).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
    assert_eq!(v["error"], "console_disabled");
    let jeton = crate::console::generer(&fichier).unwrap();
    let (statut, v) = appel_console(&e, &jeton, "GET", "/me", local, false, None).await;
    assert_eq!(statut, StatusCode::OK, "{v}");
    assert_eq!(v["sub"], "console");
    assert_eq!(
        v["permissions"],
        json!({"read": true, "operate": true, "admin": true})
    );
    let (statut, v) = appel_console(&e, &jeton, "GET", "/me", local, true, None).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
    assert_eq!(v["error"], "console_local_only");
    for pair in [None, Some("198.51.100.7:5000")] {
        let (statut, _) = appel_console(&e, &jeton, "GET", "/services", pair, false, None).await;
        assert_eq!(statut, StatusCode::UNAUTHORIZED, "{pair:?}");
    }
    let (statut, _) = appel_console(&e, "qc_faux", "GET", "/services", local, false, None).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
    let (statut, v) = appel_console(
        &e,
        &jeton,
        "POST",
        "/services",
        local,
        false,
        Some(definition()),
    )
    .await;
    assert_eq!(statut, StatusCode::CREATED, "{v}");
    assert!(e.gateway.requetes().is_empty());
    let (_, v) = appel_console(&e, &jeton, "GET", "/audit", local, false, None).await;
    let premiere = &v["entries"][0];
    assert_eq!(premiere["sub"], "console");
    assert_eq!(premiere["name"], "console locale");
    std::fs::remove_file(&fichier).unwrap();
    let (statut, _) = appel_console(&e, &jeton, "GET", "/services", local, false, None).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn console_servie_sans_connexion_avec_une_csp_stricte() {
    let e = env().await;
    let index = crate::console::fichiers::trouver("index.html").unwrap();
    for chemin in [
        "/console",
        "/console/",
        "/console/index.html",
        "/console/services/web",
    ] {
        let r = appel_sur(&e.app, None, "GET", chemin, &[], None).await;
        assert_eq!(r.statut, StatusCode::OK, "{chemin}");
        assert!(
            r.entetes["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        assert_eq!(r.corps, index, "{chemin}");
        assert_eq!(r.entetes["cache-control"], "no-cache");
        assert_eq!(r.entetes["x-frame-options"], "DENY");
        let csp = r.entetes["content-security-policy"].to_str().unwrap();
        assert!(
            csp.starts_with("default-src 'none'")
                && csp.contains("script-src 'self'")
                && csp.contains("style-src 'self'")
                && !csp.contains("unsafe"),
            "{csp}"
        );
    }
    for (nom, contenu) in crate::console::fichiers::FICHIERS {
        let r = appel_sur(&e.app, None, "GET", &format!("/console/{nom}"), &[], None).await;
        assert_eq!(r.statut, StatusCode::OK, "{nom}");
        assert_eq!(&r.corps, contenu, "{nom}");
        assert_eq!(
            r.entetes["content-type"],
            crate::console::fichiers::type_mime(nom),
            "{nom}"
        );
        let immuable =
            nom.starts_with("assets/") && crate::console::fichiers::ORIGINE == "construite";
        assert_eq!(
            r.entetes["cache-control"],
            if immuable {
                crate::console::fichiers::IMMUABLE
            } else {
                "no-cache"
            },
            "{nom}"
        );
    }
    for chemin in [
        "/console/assets/absent-1234.js",
        "/console/absent.css",
        "/console/../quai.db",
    ] {
        let r = appel_sur(&e.app, None, "GET", chemin, &[], None).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{chemin}");
    }
}

#[tokio::test]
async fn console_fermee_quand_la_gateway_et_aegis_repondent() {
    let d = tempfile::tempdir().unwrap();
    let fichier = d.path().join("console.hash");
    let f = fichier.clone();
    let e = env_avec(move |c| {
        c.console = Some(f);
        c.estompe_public = Some("https://estompe.plbls.fr".into());
    })
    .await;
    let local = Some("127.0.0.1:41000");
    let statut = || async {
        appel_sur(&e.app, None, "GET", "/console/status", &[], None)
            .await
            .json()
    };
    let v = statut().await;
    assert_eq!(
        (v["open"].as_bool(), v["reason"].as_str()),
        (Some(true), Some("probing"))
    );
    assert_eq!(v["token"], false);
    assert_eq!(v["estompe"], "https://estompe.plbls.fr");
    let jeton = crate::console::generer(&fichier).unwrap();
    crate::console::ouverture::tour(&e.state).await;
    let v = statut().await;
    assert_eq!(v["open"], false, "{v}");
    assert_eq!(v["reason"], "connected");
    assert_eq!(
        (
            v["gateway"].as_bool(),
            v["aegis"].as_bool(),
            v["token"].as_bool()
        ),
        (Some(true), Some(true), Some(true))
    );
    assert!(v["checked_at"].is_string() && v["forced_until"].is_null());
    let (code, v) = appel_console(&e, &jeton, "GET", "/services", local, false, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(v["error"], "console_closed");
    assert_eq!(v["reason"], "connected");
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("quai console ouvrir")
    );
    let (code, v) = appel_console(&e, "qc_faux", "GET", "/services", local, false, None).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthorized"))
    );
    assert_eq!(e.get("admin", "/services").await.statut, StatusCode::OK);
    let jusqu_a = crate::console::ouverture::ouvrir(
        &fichier,
        chrono::TimeDelta::hours(1),
        chrono::Utc::now(),
    )
    .unwrap();
    let v = statut().await;
    assert_eq!(
        (v["open"].as_bool(), v["reason"].as_str()),
        (Some(true), Some("forced"))
    );
    assert_eq!(
        chrono::DateTime::parse_from_rfc3339(v["forced_until"].as_str().unwrap()).unwrap(),
        jusqu_a
    );
    let (code, _) = appel_console(&e, &jeton, "GET", "/services", local, false, None).await;
    assert_eq!(code, StatusCode::OK);
    crate::console::ouverture::tour(&e.state).await;
    crate::console::ouverture::ouvrir(
        &fichier,
        chrono::TimeDelta::hours(1),
        chrono::Utc::now() - chrono::TimeDelta::hours(2),
    )
    .unwrap();
    assert_eq!(statut().await["reason"], "connected");
    crate::console::ouverture::tour(&e.state).await;
    crate::console::ouverture::tour(&e.state).await;
    let (_, v) = appel_console(&e, &jeton, "GET", "/audit", local, false, None).await;
    assert_eq!(v["error"], "console_closed");
    let v = e.get("admin", "/audit?target=console").await.json();
    let entrees: Vec<(&str, &str, &str)> = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["action"].as_str().unwrap(),
                x["details"]["reason"].as_str().unwrap(),
                x["sub"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        entrees,
        [
            ("console.close", "connected", "quai"),
            ("console.open", "forced", "quai"),
            ("console.close", "connected", "quai"),
        ]
    );
}

#[tokio::test]
async fn console_rouverte_quand_la_gateway_ou_aegis_tombe() {
    let d = tempfile::tempdir().unwrap();
    let fichier = d.path().join("console.hash");
    let jeton = crate::console::generer(&fichier).unwrap();
    let local = Some("127.0.0.1:41000");
    for (regler, raison) in [
        (
            Box::new(|c: &mut crate::Config| c.gateway_url = "http://127.0.0.1:9".into())
                as Box<dyn FnOnce(&mut crate::Config)>,
            "gateway_unreachable",
        ),
        (
            Box::new(|c: &mut crate::Config| {
                c.aegis = Some(("http://127.0.0.1:9".into(), "j".into()))
            }),
            "aegis_unreachable",
        ),
        (
            Box::new(|c: &mut crate::Config| c.aegis = None),
            "aegis_not_configured",
        ),
    ] {
        let f = fichier.clone();
        let e = env_avec(move |c| {
            c.console = Some(f);
            regler(c);
        })
        .await;
        crate::console::ouverture::tour(&e.state).await;
        let v = appel_sur(&e.app, None, "GET", "/console/status", &[], None)
            .await
            .json();
        assert_eq!(
            (v["open"].as_bool(), v["reason"].as_str()),
            (Some(true), Some(raison)),
            "{v}"
        );
        let (code, _) = appel_console(&e, &jeton, "GET", "/services", local, false, None).await;
        assert_eq!(code, StatusCode::OK, "{raison}");
    }
    let e = env_avec(|c| c.console = None).await;
    crate::console::ouverture::tour(&e.state).await;
    let v = appel_sur(&e.app, None, "GET", "/console/status", &[], None)
        .await
        .json();
    assert_eq!(
        (v["open"].as_bool(), v["reason"].as_str()),
        (Some(false), Some("disabled"))
    );
    assert!(v["estompe"].is_null(), "{v}");
    assert!(e.gateway.requetes().is_empty());
}

#[tokio::test]
async fn droits_injoignables_refuses_sur_une_route_protegee() {
    let e = env_avec(|c| c.aegis = Some(("http://127.0.0.1:1".into(), "j".into()))).await;
    let r = e.get("admin", "/services").await;
    assert_eq!(r.statut, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        e.get("admin", "/me").await.json()["permissions"]["admin"],
        false
    );
    let e = env_avec(|c| c.aegis = None).await;
    assert_eq!(
        e.get("admin", "/services").await.statut,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn origine_inconnue_refusee_avec_un_cookie() {
    let e = env().await;
    avec_service(&e).await;
    let demarrer = |entetes: &'static [(&'static str, &'static str)]| {
        appel_sur(&e.app, None, "POST", "/services/web/start", entetes, None)
    };
    let r = demarrer(&[
        ("cookie", "__Secure-plbls_sid=admin"),
        ("origin", "https://ailleurs.fr"),
    ])
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["error"], "bad_origin");
    assert!(e.moteur.operations().is_empty());
    let r = demarrer(&[
        ("cookie", "__Secure-plbls_sid=admin"),
        ("origin", "https://estompe.plbls.fr"),
    ])
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        r.entetes.get("access-control-allow-origin").unwrap(),
        "https://estompe.plbls.fr"
    );
}

#[tokio::test]
async fn service_declare_demarre_s_arrete_et_redemarre() {
    let e = env().await;
    avec_service(&e).await;
    let r = e.get("lecteur", "/services/web").await;
    assert_eq!(r.statut, StatusCode::OK);
    let s = r.json();
    assert_eq!(s["name"], "web");
    assert_eq!(s["strategy"], "recreation");
    assert_eq!(s["restart"], "unless-stopped");
    assert_eq!(s["desired_state"], "stopped");
    assert_eq!(s["containers"], json!([]));

    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["desired_state"], "running");
    assert_eq!(r.json()["action"]["created"], json!(["quai-web"]));
    assert_eq!(r.json()["containers"][0]["state"], "running");
    assert_eq!(r.json()["containers"][0]["up_to_date"], true);
    assert_eq!(
        e.moteur.operations(),
        [
            "tirer ghcr.io/plblsfr/web:1.2.0",
            "creer_reseau plbls",
            "creer_volume web-donnees",
            "creer quai-web",
            "demarrer quai-web",
        ]
    );
    let c = e.moteur.conteneur("quai-web").unwrap();
    assert_eq!(c.labels[LABEL_SERVICE], "web");
    assert_eq!(c.reseaux, ["plbls"]);
    assert_eq!(c.ports[0].ip, "127.0.0.1");
    let r = e.get("lecteur", "/reconciliation").await;
    assert_eq!(r.json()["drifts"], json!([]), "{}", r.texte());

    let r = e.post("operateur", "/services/web/stop", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["action"]["stopped"], json!(["quai-web"]));
    assert_eq!(r.json()["desired_state"], "stopped");
    assert_eq!(e.moteur.conteneur("quai-web").unwrap().etat, Etat::Arrete);
    assert_eq!(
        e.moteur.operations().last().unwrap(),
        "arreter(20s) quai-web"
    );
    assert_eq!(
        e.get("lecteur", "/reconciliation").await.json()["drifts"],
        json!([])
    );

    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.json()["action"]["created"], json!([]));
    assert_eq!(r.json()["action"]["started"], json!(["quai-web"]));
    let r = e
        .post("operateur", "/services/web/restart", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["action"]["restarted"], json!(["quai-web"]));
    assert_eq!(
        e.moteur.operations().last().unwrap(),
        "redemarrer(20s) quai-web"
    );
    assert_eq!(
        e.moteur
            .operations()
            .iter()
            .filter(|o| o.starts_with("creer quai"))
            .count(),
        1
    );

    let mut d = definition();
    d["tag"] = json!("1.3.0");
    let r = e.appel("admin", "PUT", "/services/web", Some(d)).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["containers"][0]["up_to_date"], false);
    let ecarts = e.get("lecteur", "/reconciliation").await.json()["drifts"].clone();
    assert_eq!(ecarts[0]["kind"], "outdated", "{ecarts}");

    let r = e.appel("admin", "DELETE", "/services/web", None).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "service_running");
    e.post("operateur", "/services/web/stop", json!({})).await;
    let r = e.appel("admin", "DELETE", "/services/web", None).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    assert!(e.moteur.conteneur("quai-web").is_none());
    assert_eq!(
        e.get("lecteur", "/services/web").await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.post("operateur", "/services/web/start", json!({}))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );

    let journal = e.get("lecteur", "/audit").await.json();
    assert_eq!(
        actions(&journal),
        [
            ("service.create", "service:web", "ok"),
            ("service.start", "service:web", "ok"),
            ("service.stop", "service:web", "ok"),
            ("service.start", "service:web", "ok"),
            ("service.restart", "service:web", "ok"),
            ("service.update", "service:web", "ok"),
            ("service.delete", "service:web", "failed"),
            ("service.stop", "service:web", "ok"),
            ("service.delete", "service:web", "ok"),
            ("service.start", "service:web", "failed"),
        ]
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
    );
    let premiere = &journal["entries"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(premiere["sub"], "sub-admin");
    assert_eq!(premiere["name"], "admin");
    assert_eq!(premiere["details"]["image"], "ghcr.io/plblsfr/web:1.2.0");
    let modif = &journal["entries"][4];
    assert_eq!(modif["action"], "service.update");
    assert_eq!(
        modif["details"]["previous_image"],
        "ghcr.io/plblsfr/web:1.2.0"
    );
    assert_eq!(modif["details"]["fingerprint_changed"], true);
}

#[tokio::test]
async fn definitions_refusees_et_journalisees() {
    let e = env().await;
    let mut d = definition();
    d["privileged"] = json!(true);
    let r = e.post("admin", "/services", d).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("privileged"), "{}", r.texte());
    let mut d = definition();
    d["volumes"] = json!([{"source": "/var/run/docker.sock", "target": "/s"}]);
    assert_eq!(
        e.post("admin", "/services", d).await.statut,
        StatusCode::BAD_REQUEST
    );
    let mut d = definition();
    d["name"] = json!("Web");
    assert_eq!(
        e.post("admin", "/services", d).await.statut,
        StatusCode::BAD_REQUEST
    );
    avec_service(&e).await;
    let r = e.post("admin", "/services", definition()).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "service_exists");
    let mut d = definition();
    d["name"] = json!("autre");
    let r = e.appel("admin", "PUT", "/services/web", Some(d)).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .appel("admin", "PUT", "/services/web", Some(json!({"image": "x"})))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let journal = e.get("lecteur", "/audit").await.json();
    assert_eq!(
        actions(&journal),
        [
            ("service.create", "service:web", "failed"),
            ("service.create", "service:web", "failed"),
            ("service.create", "service:?", "failed"),
            ("service.create", "service:web", "ok"),
            ("service.create", "service:web", "failed"),
            ("service.update", "service:web", "failed"),
            ("service.update", "service:web", "failed"),
        ]
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
    );
    assert!(
        journal["entries"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("invalid")
    );
}

#[tokio::test]
async fn seuls_les_conteneurs_quai_sont_touches() {
    let e = env().await;
    e.moteur
        .ajouter_conteneur(externe("postgres", Etat::EnCours));
    avec_service(&e).await;
    e.post("operateur", "/services/web/start", json!({})).await;
    e.post("operateur", "/services/web/restart", json!({}))
        .await;
    e.post("operateur", "/services/web/stop", json!({})).await;
    assert!(
        e.moteur
            .operations()
            .iter()
            .all(|o| !o.contains("postgres")),
        "{:?}",
        e.moteur.operations()
    );
    assert_eq!(e.moteur.conteneur("postgres").unwrap().etat, Etat::EnCours);
    let r = e.get("lecteur", "/reconciliation").await.json();
    assert_eq!(r["ignored_containers"], 1);
    assert_eq!(r["managed_containers"], 1);
    assert_eq!(r["drifts"], json!([]));
    let r = e.get("lecteur", "/containers").await.json();
    let gere = |nom: &str| {
        r["containers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == nom)
            .unwrap()["managed"]
            .clone()
    };
    assert_eq!(
        (gere("postgres"), gere("quai-web")),
        (json!(false), json!(true))
    );

    let e = env().await;
    e.moteur
        .ajouter_conteneur(externe("quai-web", Etat::Arrete));
    avec_service(&e).await;
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::CONFLICT, "{}", r.texte());
    assert_eq!(r.json()["error"], "docker_conflict");
    assert_eq!(e.moteur.conteneur("quai-web").unwrap().image, "postgres:17");
}

#[tokio::test]
async fn ecarts_et_sante() {
    let e = env().await;
    avec_service(&e).await;
    e.post("operateur", "/services/web/start", json!({})).await;
    e.moteur.regler_sante("quai-web", Some(Sante::Malsaine));
    let mut orphelin = externe("quai-ancien", Etat::Arrete);
    orphelin.labels = Labels::from([(LABEL_SERVICE.to_string(), "ancien".to_string())]);
    e.moteur.ajouter_conteneur(orphelin);
    let r = e.get("lecteur", "/reconciliation").await.json();
    let genres: Vec<&str> = r["drifts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["kind"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["orphan", "unhealthy"]);
    assert!(e.state.dernier_rapport().is_some());
    assert_eq!(
        e.moteur.conteneur("quai-ancien").unwrap().etat,
        Etat::Arrete
    );
}

#[tokio::test]
async fn volumes_et_reseaux() {
    let e = env().await;
    e.moteur
        .ajouter_conteneur(externe("postgres", Etat::Arrete));
    let r = e
        .post("admin", "/volumes", json!({"name": "pg-donnees"}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(r.json()["labels"]["fr.plbls.quai.gere"], "true");
    let r = e
        .post("admin", "/volumes", json!({"name": "pg-donnees"}))
        .await;
    assert_eq!(r.json()["error"], "volume_exists");
    assert_eq!(
        e.post("admin", "/volumes", json!({"name": "../x"}))
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    let r = e.get("lecteur", "/volumes").await.json();
    assert_eq!(r["volumes"][0]["mounted_by"], json!(["postgres"]));
    assert_eq!(r["volumes"][0]["managed"], true);
    let r = e
        .appel("admin", "DELETE", "/volumes/pg-donnees", None)
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert!(r.texte().contains("postgres"), "{}", r.texte());
    e.post("admin", "/volumes", json!({"name": "libre"})).await;
    let r = e.appel("admin", "DELETE", "/volumes/libre", None).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        e.appel("admin", "DELETE", "/volumes/libre", None)
            .await
            .statut,
        StatusCode::NOT_FOUND
    );

    avec_service(&e).await;
    e.post("operateur", "/services/web/start", json!({})).await;
    let r = e.get("lecteur", "/volumes").await.json();
    let web = r["volumes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "web-donnees")
        .unwrap()
        .clone();
    assert_eq!(web["labels"]["fr.plbls.quai.service"], "web");

    let r = e
        .post(
            "admin",
            "/networks",
            json!({"name": "interne", "internal": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(r.json()["internal"], true);
    let r = e
        .post("admin", "/networks", json!({"name": "interne"}))
        .await;
    assert_eq!(r.json()["error"], "network_exists");
    assert_eq!(
        e.post("admin", "/networks", json!({"name": "host"}))
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    let r = e.get("lecteur", "/networks").await.json();
    let plbls = r["networks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "plbls")
        .unwrap()
        .clone();
    assert_eq!(plbls["containers"], json!(["quai-web"]));
    assert_eq!(
        e.get("lecteur", "/images").await.json()["images"][0]["tags"][0],
        "ghcr.io/plblsfr/web:1.2.0"
    );
    let id = e.moteur.conteneur("quai-web").unwrap().id;
    let r = e.get("lecteur", &format!("/containers/{id}")).await.json();
    assert_eq!(r["name"], "quai-web");
    assert_eq!(r["service"], "web");
    assert_eq!(r["restart_policy"], "unless-stopped");
    assert!(r.get("env").is_none());
    assert_eq!(
        e.get("lecteur", "/containers/inconnu").await.statut,
        StatusCode::NOT_FOUND
    );

    let journal = e
        .get("lecteur", "/audit?target=volume:pg-donnees")
        .await
        .json();
    assert_eq!(
        actions(&journal),
        [
            ("volume.create", "volume:pg-donnees", "ok"),
            ("volume.create", "volume:pg-donnees", "failed"),
            ("volume.delete", "volume:pg-donnees", "failed"),
        ]
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
    );
}

#[tokio::test]
async fn volume_externe_jamais_supprime() {
    let e = env().await;
    e.moteur.creer_volume_externe("donnees-dokploy");
    let r = e
        .appel("admin", "DELETE", "/volumes/donnees-dokploy", None)
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "not_managed");
}

#[tokio::test]
async fn docker_injoignable() {
    let e = env().await;
    avec_service(&e).await;
    e.moteur.en_panne(true);
    let r = e.get("lecteur", "/containers").await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "docker_unavailable");
    let r = e.get("lecteur", "/services").await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["docker_available"], false);
    assert_eq!(r.json()["services"][0]["containers"], Value::Null);
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(
        e.get("lecteur", "/services/web").await.json()["desired_state"],
        "stopped"
    );
    assert_eq!(
        e.get("lecteur", "/reconciliation").await.statut,
        StatusCode::BAD_GATEWAY
    );
}

#[tokio::test]
async fn journal_pagine() {
    let e = env().await;
    for i in 0..5 {
        e.post("admin", "/networks", json!({"name": format!("r{i}")}))
            .await;
    }
    let r = e.get("lecteur", "/audit?limit=2").await.json();
    assert_eq!(r["entries"].as_array().unwrap().len(), 2);
    assert_eq!(r["entries"][0]["target"], "network:r4");
    let suivant = r["next"].as_i64().unwrap();
    let r = e
        .get("lecteur", &format!("/audit?limit=10&before={suivant}"))
        .await
        .json();
    assert_eq!(r["entries"].as_array().unwrap().len(), 3);
    assert_eq!(r["entries"][0]["target"], "network:r2");
    assert_eq!(r["next"], Value::Null);
    assert_eq!(
        e.get("lecteur", "/audit?limit=x").await.statut,
        StatusCode::BAD_REQUEST
    );
}

#[test]
fn socket_systemd() {
    use crate::ecoute_systemd;
    let moi = std::process::id().to_string();
    assert_eq!(ecoute_systemd(None, None), Ok(None));
    assert_eq!(ecoute_systemd(Some(&moi), Some("1")), Ok(Some(3)));
    assert_eq!(ecoute_systemd(None, Some("1")), Ok(Some(3)));
    assert_eq!(ecoute_systemd(Some("1"), Some("1")), Ok(None));
    assert!(ecoute_systemd(Some(&moi), Some("2")).is_err());
}

#[tokio::test]
async fn dependances_interpolation_et_fichiers_de_configuration() {
    let e = env().await;
    const MDP: &str = "r3dis-MDP-secret";
    const CLE: &str = "l1vekit-CLE-secrete";
    e.moteur.ajouter_image("redis", "7");
    e.moteur.ajouter_image("livekit/livekit-server", "v1.8");
    e.moteur.regler_image(
        "redis:7",
        crate::moteur::memoire::Regle {
            sante: Some(Sante::Saine),
            ..Default::default()
        },
    );
    let redis = json!({
        "name": "redis",
        "image": "redis",
        "tag": "7",
        "command": ["redis-server", "--requirepass", "${REDIS_PASSWORD}"],
        "healthcheck": {"test": ["CMD", "redis-cli", "ping"]},
        "cap_drop": ["ALL"],
        "no_new_privileges": true,
        "read_only": true,
        "tmpfs": ["/tmp:size=64m"],
        "user": "999:999",
        "origin": {"project": "plbls", "service": "redis"},
    });
    let livekit = json!({
        "name": "livekit",
        "image": "livekit/livekit-server",
        "tag": "v1.8",
        "command": ["--config", "/etc/livekit.yaml"],
        "env": {"LIVEKIT_KEYS": "estompe: ${LIVEKIT_API_SECRET}"},
        "ports": [{"host": 50000, "host_end": 50009, "container": 50000, "container_end": 50009, "protocol": "udp", "ip": "0.0.0.0"}],
        "files": [{"target": "/etc/livekit.yaml", "content": "port: 7880\n"}],
        "depends_on": [{"service": "redis", "condition": "healthy"}],
    });
    for d in [&redis, &livekit] {
        let r = e.post("admin", "/services", d.clone()).await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
    let r = e.get("lecteur", "/services/redis").await.json();
    assert_eq!(r["cap_drop"], json!(["ALL"]));
    assert_eq!(r["origin"]["project"], "plbls");
    assert_eq!(r["command"][2], "${REDIS_PASSWORD}");
    let r = e
        .post(
            "admin",
            "/vault/draft",
            json!({"operations": [
                {"op": "set", "scope": "redis", "key": "REDIS_PASSWORD", "value": MDP, "secret": true},
                {"op": "set", "scope": "livekit", "key": "LIVEKIT_API_SECRET", "value": CLE, "secret": true, "injection": "file"},
            ]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());

    let r = e
        .post("operateur", "/services/livekit/start", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["action"]["dependencies_started"], json!(["redis"]));
    let creations: Vec<String> = e
        .moteur
        .operations()
        .into_iter()
        .filter(|o| o.starts_with("creer quai") || o.starts_with("demarrer"))
        .collect();
    assert_eq!(
        creations,
        [
            "creer quai-redis",
            "demarrer quai-redis",
            "creer quai-livekit",
            "demarrer quai-livekit"
        ]
    );
    let sr = e.moteur.spec_creee("quai-redis").unwrap();
    assert_eq!(
        sr.commande.as_deref().unwrap(),
        ["redis-server", "--requirepass", MDP]
    );
    assert_eq!(sr.cap_drop, ["ALL"]);
    assert!(sr.sans_nouveaux_privileges && sr.racine_lecture_seule);
    assert_eq!(sr.tmpfs["/tmp"], "size=64m");
    assert_eq!(sr.utilisateur.as_deref(), Some("999:999"));
    let sl = e.moteur.spec_creee("quai-livekit").unwrap();
    assert!(
        sl.env
            .contains(&("LIVEKIT_KEYS".to_string(), format!("estompe: {CLE}")))
    );
    assert!(!sl.env.iter().any(|(k, _)| k == "LIVEKIT_API_SECRET"));
    assert_eq!(sl.ports.len(), 10);
    let conf = sl
        .montages
        .iter()
        .find(|m| m.cible == "/etc/livekit.yaml")
        .unwrap();
    assert!(conf.lecture_seule);
    assert!(
        conf.source.starts_with(
            &*e.state
                .config()
                .dossier_fichiers
                .join("livekit")
                .to_string_lossy()
        )
    );
    assert_eq!(
        std::fs::read_to_string(&conf.source).unwrap(),
        "port: 7880\n"
    );
    assert_eq!(
        e.get("lecteur", "/services/redis").await.json()["desired_state"],
        "running"
    );

    let id = e.moteur.conteneur("quai-redis").unwrap().id;
    let mut textes = vec![
        e.get("lecteur", "/services").await.texte(),
        e.get("lecteur", &format!("/containers/{id}")).await.texte(),
        e.get("lecteur", "/audit").await.texte(),
        r.texte(),
    ];
    assert!(textes[1].contains("${REDIS_PASSWORD}"), "{}", textes[1]);
    let r = e
        .post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "redis", "key": "REDIS_PASSWORD", "value": "autre-mdp"}]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    textes.push(
        e.post("admin", "/vault/draft/apply", json!({}))
            .await
            .texte(),
    );
    let r = e.get("lecteur", "/services/redis").await;
    assert_eq!(r.json()["containers"][0]["up_to_date"], false);
    assert_eq!(
        e.get("lecteur", "/services/livekit").await.json()["containers"][0]["up_to_date"],
        true
    );
    textes.push(r.texte());
    for t in &textes {
        assert!(!t.contains(MDP) && !t.contains(CLE), "{t}");
    }

    let r = e
        .post(
            "admin",
            "/services",
            json!({"name": "seul", "image": "redis", "tag": "7", "command": ["x", "${ABSENTE}"]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let r = e.post("operateur", "/services/seul/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    assert!(r.texte().contains("ABSENTE"), "{}", r.texte());
    assert!(e.moteur.conteneur("quai-seul").is_none());
}

#[tokio::test]
async fn dependances_refusees() {
    let e = env().await;
    e.moteur.ajouter_image("redis", "7");
    let service = |nom: &str, deps: Value| json!({"name": nom, "image": "redis", "tag": "7", "depends_on": deps});
    let r = e
        .post(
            "admin",
            "/services",
            service("a", json!([{"service": "a"}])),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("lui-même"));
    for (nom, dep) in [("a", "b"), ("b", "c"), ("c", "a"), ("d", "inconnu")] {
        let r = e
            .post(
                "admin",
                "/services",
                service(nom, json!([{"service": dep}])),
            )
            .await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
    let r = e.post("operateur", "/services/a/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "dependency_failed");
    assert!(r.texte().contains("a → b → c → a"), "{}", r.texte());
    let r = e.post("operateur", "/services/d/start", json!({})).await;
    assert!(
        r.texte().contains("dépendance inconnue : inconnu"),
        "{}",
        r.texte()
    );
    let r = e
        .post(
            "admin",
            "/services",
            service("e", json!([{"service": "f", "condition": "healthy"}])),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    e.post("admin", "/services", service("f", json!([]))).await;
    let r = e.post("operateur", "/services/e/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert!(
        r.texte().contains("f n'a pas de healthcheck"),
        "{}",
        r.texte()
    );
    assert!(e.moteur.conteneur("quai-e").is_none());
    assert!(e.moteur.conteneur("quai-f").is_some());
}

async fn envoyer_dump(e: &Env, qui: &str, chemin: &str, corps: Vec<u8>) -> crate::testutil::Rep {
    use tower::ServiceExt;
    let req = axum::http::Request::builder()
        .method("PUT")
        .uri(chemin)
        .header("authorization", format!("Bearer {qui}"))
        .header("content-type", "application/octet-stream")
        .body(axum::body::Body::from(corps))
        .unwrap();
    let r = e.app.clone().oneshot(req).await.unwrap();
    let statut = r.status();
    let entetes = r.headers().clone();
    let corps = axum::body::to_bytes(r.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    crate::testutil::Rep {
        statut,
        entetes,
        corps,
    }
}

#[tokio::test]
async fn dump_d_initialisation_envoye_monte_puis_supprime() {
    let e = env().await;
    let sql = b"CREATE ROLE postgres;\nALTER ROLE postgres WITH SUPERUSER;\nCREATE DATABASE app;\n"
        .to_vec();
    let r = envoyer_dump(&e, "admin", "/services/web/init-dump", sql.clone()).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    avec_service(&e).await;
    assert_eq!(
        e.get("admin", "/services/web/init-dump").await.statut,
        StatusCode::NOT_FOUND
    );
    let r = envoyer_dump(
        &e,
        "admin",
        "/services/web/init-dump?filename=prod.sql",
        sql.clone(),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let m = r.json();
    assert_eq!(m["filename"], "prod.sql");
    assert_eq!(m["format"], "sql");
    assert_eq!(m["size"], sql.len());
    assert_eq!(m["mounted_at"], "/quai-init/dump.sql");
    assert!(!r.texte().contains("CREATE ROLE"));
    assert_eq!(e.get("admin", "/services/web/init-dump").await.json(), m);
    let r = envoyer_dump(
        &e,
        "admin",
        "/services/web/init-dump",
        b"PGDMP\x01".to_vec(),
    )
    .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("-Fc"), "{}", r.texte());
    let r = envoyer_dump(&e, "admin", "/services/web/init-dump", vec![]).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert_eq!(e.get("admin", "/services/web/init-dump").await.json(), m);

    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let spec = e.moteur.spec_creee("quai-web").unwrap();
    let dump = spec
        .montages
        .iter()
        .find(|x| x.cible == "/quai-init/dump.sql")
        .unwrap();
    assert!(dump.lecture_seule);
    assert_eq!(std::fs::read(&dump.source).unwrap(), sql);
    let script = spec
        .montages
        .iter()
        .find(|x| x.cible == crate::services::dump::SCRIPT_CIBLE)
        .unwrap();
    assert!(
        std::fs::read_to_string(&script.source)
            .unwrap()
            .contains("cat /quai-init/dump.sql")
    );

    let r = e
        .appel("admin", "DELETE", "/services/web/init-dump", None)
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        e.appel("admin", "DELETE", "/services/web/init-dump", None)
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert!(
        crate::services::dump::montages(&e.state.config().dossier_dumps, "web")
            .unwrap()
            .is_empty()
    );
    let audit = e.get("lecteur", "/audit?limit=50").await;
    let a = actions(&audit.json());
    assert!(a.contains(&(
        "service.init_dump".into(),
        "service:web".into(),
        "ok".into()
    )));
    assert!(a.contains(&(
        "service.init_dump".into(),
        "service:web".into(),
        "failed".into()
    )));
    assert!(a.contains(&(
        "service.init_dump.delete".into(),
        "service:web".into(),
        "ok".into()
    )));
    assert!(!audit.texte().contains("CREATE ROLE"));
}

#[tokio::test]
async fn dump_d_initialisation_trop_gros() {
    let e = env_avec(|c| c.dump_max_octets = 16).await;
    avec_service(&e).await;
    let r = envoyer_dump(
        &e,
        "admin",
        "/services/web/init-dump",
        b"SELECT 1;\n".repeat(4),
    )
    .await;
    assert_eq!(r.statut, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.json()["error"], "too_large");
    assert_eq!(
        e.get("admin", "/services/web/init-dump").await.statut,
        StatusCode::NOT_FOUND
    );
    let restes: Vec<_> = std::fs::read_dir(e.state.config().dossier_dumps.join("web"))
        .unwrap()
        .collect();
    assert!(restes.is_empty());
    let r = envoyer_dump(
        &e,
        "admin",
        "/services/web/init-dump",
        b"SELECT 1;\n".to_vec(),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
}
