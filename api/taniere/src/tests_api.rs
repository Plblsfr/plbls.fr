use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::testutil::{EntetesFaux, Env, PLBLS, Rep, Requete, URL, env_avec, faux, requete};

type Reponse = (u16, EntetesFaux, Vec<u8>);

fn rend(v: &Value) -> Reponse {
    let h = vec![("content-type", "application/json".to_string())];
    (200, h, v.to_string().into_bytes())
}

async fn env() -> Option<Env> {
    env_avec(|r| rend(&json!({"chemin": r.chemin, "sub": r.entete("x-taniere-sub")}))).await
}

#[tokio::test]
async fn seul_un_administrateur_avec_double_authentification_entre() {
    let Some(e) = env().await else { return };
    for chemin in [
        "/api/moi",
        "/api/attente",
        "/api/aegis/v1/admin/roles",
        "/api/admin/signalements",
    ] {
        for (qui, statut, code) in [
            ("", StatusCode::UNAUTHORIZED, "unauthorized"),
            ("inconnu", StatusCode::UNAUTHORIZED, "unauthorized"),
            ("alice", StatusCode::FORBIDDEN, "not_admin"),
            ("sansotp", StatusCode::FORBIDDEN, "second_factor"),
        ] {
            let r = e.get(qui, chemin).await;
            assert_eq!(
                (r.statut, r.json()["error"].as_str()),
                (statut, Some(code)),
                "{qui}"
            );
        }
        assert_eq!(
            e.get("root", chemin).await.statut,
            StatusCode::OK,
            "{chemin}"
        );
    }
    assert_eq!(e.get("root", "/api/moi").await.json()["name"], "root");
    assert_eq!(e.get("", "/personnes/x").await.texte(), "<p>taniere</p>");
}

#[tokio::test]
async fn une_session_ouverte_ne_suffit_pas_sans_deverrouiller() {
    let Some(e) = env().await else { return };
    let ferme = async |qui: &str| {
        for (methode, chemin) in [
            ("GET", "/api/moi"),
            ("GET", "/api/variables"),
            ("GET", "/api/composes"),
            ("POST", "/api/composes"),
            ("POST", "/api/deploiement/arreter"),
            ("GET", "/api/aegis/v1/admin/roles"),
            ("DELETE", "/api/aegis/v1/admin/bindings/1"),
        ] {
            let r = e.appel(qui, methode, chemin, Some(URL), None).await;
            let code = r.json()["error"].as_str().map(str::to_string);
            assert_eq!(
                (r.statut, code.as_deref()),
                (StatusCode::UNAUTHORIZED, Some("locked")),
                "{qui} {chemin}"
            );
        }
    };
    ferme("camille").await;
    assert_eq!(e.service.appels(), 0);
    let defi = e
        .envoyer("camille", "POST", "/api/verrou/defi", &json!({}))
        .await;
    assert_eq!(defi.json(), json!({"passkey": null, "otp": true}));
    let r = e.ouvrir("camille", "000000").await;
    assert_eq!(
        (r.statut, r.json()["message"].clone()),
        (StatusCode::FORBIDDEN, json!("faux"))
    );
    assert_eq!(
        e.ouvrir("camille", "panne").await.statut,
        StatusCode::BAD_GATEWAY
    );
    ferme("camille").await;
    assert_eq!(
        e.ouvrir("alice", "123456").await.json()["error"],
        "not_admin"
    );
    assert_eq!(
        e.appel("camille", "POST", "/api/verrou", Some("https://x.fr"), None)
            .await
            .json()["error"],
        "bad_origin"
    );

    assert_eq!(
        e.ouvrir("camille", "123456").await.statut,
        StatusCode::NO_CONTENT
    );
    let moi = e.get("camille", "/api/moi").await;
    assert_eq!(moi.json()["lock_minutes"], 10);
    ferme("dominique").await;
    let r = e
        .appel("camille", "DELETE", "/api/verrou", Some(URL), None)
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    ferme("camille").await;
}

#[tokio::test]
async fn le_verrou_se_ferme_sans_activite() {
    let Some(mut e) = env().await else { return };
    let mut cfg = e.state.config().clone();
    cfg.verrou_minutes = 0;
    let state = crate::AppState::new(cfg, e.state.pool().clone());
    e.app = crate::routes::routeur(state);
    assert_eq!(
        e.ouvrir("root", "123456").await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(e.get("root", "/api/moi").await.json()["error"], "locked");
}

#[tokio::test]
async fn un_telephone_enregistre_ouvre_le_verrou_par_sa_signature() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
    };
    let Some(e) = env().await else { return };
    let hasard = SystemRandom::new();
    let paire = || {
        let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &hasard).unwrap();
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, der.as_ref(), &hasard).unwrap()
    };
    let (bonne, autre) = (paire(), paire());
    let signer = |p: &EcdsaKeyPair, defi: &str| json!({"signature": STANDARD.encode(p.sign(&hasard, defi.as_bytes()).unwrap())});
    let nouveau = json!({"name": "Pixel", "key": STANDARD.encode(bonne.public_key())});
    let base = "/api/verrou/appareils";
    let ferme = e.envoyer("camille", "POST", base, &nouveau).await;
    assert_eq!(ferme.json()["error"], "locked");
    for faux in [
        json!({"name": "Pixel", "key": "AAAA"}),
        json!({"name": " ", "key": nouveau["key"]}),
    ] {
        let r = e.envoyer("root", "POST", base, &faux).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    }
    let r = e.envoyer("root", "POST", base, &nouveau).await;
    assert_eq!(r.statut, StatusCode::CREATED);
    let id = r.json()["id"].as_str().unwrap().to_string();
    let (chemin_defi, chemin_ouvrir) = (format!("{base}/{id}/defi"), format!("{base}/{id}/ouvrir"));
    let defier = async || {
        let r = e.envoyer("root", "POST", &chemin_defi, &json!({})).await;
        r.json()["challenge"].as_str().unwrap().to_string()
    };
    let ouvrir = async |preuve: &Value| {
        let r = e.envoyer("root", "POST", &chemin_ouvrir, preuve).await;
        (r.statut, r.json()["error"].as_str().map(str::to_string))
    };
    let refus = (StatusCode::FORBIDDEN, Some("device_refused".to_string()));

    e.appel("root", "DELETE", "/api/verrou", Some(URL), None)
        .await;
    assert_eq!(e.get("root", base).await.json()["error"], "locked");
    assert_eq!(ouvrir(&signer(&bonne, "sans défi")).await, refus);
    let defi = defier().await;
    assert_eq!(ouvrir(&signer(&autre, &defi)).await, refus);
    assert_eq!(ouvrir(&signer(&bonne, &defi)).await, refus);
    assert_eq!(e.get("root", "/api/moi").await.json()["error"], "locked");
    let preuve = signer(&bonne, &defier().await);
    assert_eq!(ouvrir(&preuve).await, (StatusCode::NO_CONTENT, None));
    assert_eq!(e.get("root", "/api/moi").await.statut, StatusCode::OK);
    assert_eq!(ouvrir(&preuve).await, refus);

    e.ouvrir("camille", "123456").await;
    assert_eq!(e.get("camille", base).await.json(), json!([]));
    for (methode, chemin) in [("POST", &chemin_defi), ("DELETE", &format!("{base}/{id}"))] {
        let r = e.envoyer("camille", methode, chemin, &json!({})).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{chemin}");
    }
    let liste = e.get("root", base).await.json();
    assert_eq!(liste[0]["name"], "Pixel");
    assert!(liste[0]["used_at"].is_string());
    let r = e
        .envoyer("root", "DELETE", &format!("{base}/{id}"), &json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let r = e.envoyer("root", "POST", &chemin_defi, &json!({})).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn le_relais_porte_le_jeton_et_rien_du_navigateur() {
    let Some(e) = env().await else { return };
    let v = json!({"a": 1});
    let r = e
        .envoyer("root", "POST", "/api/regie/admin/deposits?x=1", &v)
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        r.json(),
        json!({"chemin": "/admin/deposits", "sub": "sub%2Droot"})
    );
    assert!(
        r.entetes["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("sandbox")
    );
    let recue = e.service.requetes().pop().unwrap();
    assert_eq!(recue.entete("authorization"), "Bearer jeton-taniere");
    assert_eq!((recue.query.as_str(), recue.json()), ("x=1", v));
    assert_eq!(recue.entete("cookie") + &recue.entete("origin"), "");
    for chemin in [
        "/api/regie/me",
        "/api/aegis/v1/admin/../check",
        "/api/aegis/v1/administrators",
        "/api/estompe/admin/users",
    ] {
        let s = e.get("root", chemin).await.statut;
        assert!(
            s == StatusCode::NOT_FOUND || s == StatusCode::BAD_REQUEST,
            "{chemin}"
        );
    }
}

#[tokio::test]
async fn une_ecriture_vient_forcement_de_taniere() {
    let Some(e) = env().await else { return };
    for origine in [None, Some("https://plbls.fr"), Some("null")] {
        for chemin in ["/api/deploiement/arreter", "/api/regie/admin/deposits"] {
            let r = e.appel("root", "POST", chemin, origine, None).await;
            assert_eq!(r.json()["error"], "bad_origin", "{origine:?} {chemin}");
        }
    }
    let r = e
        .appel("root", "POST", "/api/deploiement/arreter", Some(URL), None)
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn ce_qui_attend_est_compte_meme_si_un_service_manque() {
    let Some(e) = env_avec(|r| match r.chemin.as_str() {
        "/v1/admin/access-requests" => rend(&json!([{"id": "1"}])),
        "/admin/requests" if r.query == "state=en_attente" => {
            rend(&json!({"items": [{"id": "d"}]}))
        }
        "/api/monitors" => rend(&json!([{"state": "up"}, {"state": "down"}])),
        _ => (500, vec![], vec![]),
    })
    .await
    else {
        return;
    };
    for titre in ["a", "b"] {
        signaler(&e, "alice", titre).await;
    }
    let v = e.get("root", "/api/attente").await.json();
    assert_eq!(
        (v["total"].as_u64(), &v["missing"]),
        (Some(5), &json!(["alerts"]))
    );
    assert_eq!(v["monitors"].as_array().unwrap().len(), 1);
    let r = e
        .appel("root", "GET", "/api/attente/nombre", Some(PLBLS), None)
        .await;
    assert_eq!(r.json(), json!({"total": 5}));
    assert_eq!(r.entetes["access-control-allow-credentials"], "true");
}

async fn signaler(e: &Env, qui: &str, titre: &str) -> Rep {
    let corps = json!({"title": titre, "description": "Ça coupe", "service": "entracte", "platform": "web",
        "tech": {"navigateur": "Firefox"}, "logs": "token=abc Bearer xyz fin"});
    e.appel(qui, "POST", "/api/signalements", Some(PLBLS), Some(&corps))
        .await
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

async fn joindre(e: &Env, qui: &str, id: &str, image: &[u8]) -> StatusCode {
    let r = axum::http::Request::post(format!("/api/signalements/{id}/captures"))
        .header("authorization", format!("Bearer {qui}"))
        .body(axum::body::Body::from(image.to_vec()))
        .unwrap();
    requete(&e.public, r).await.statut
}

#[tokio::test]
async fn tout_compte_connecte_signale_et_lit_la_reponse() {
    let Some(e) = env().await else { return };
    assert_eq!(signaler(&e, "", "x").await.statut, StatusCode::UNAUTHORIZED);
    assert_eq!(
        signaler(&e, "alice", " ").await.statut,
        StatusCode::BAD_REQUEST
    );
    let r = signaler(&e, "alice", "La vidéo coupe").await;
    assert_eq!(r.statut, StatusCode::CREATED);
    assert_eq!(r.entetes["access-control-allow-origin"], PLBLS);
    let id = r.json()["id"].as_str().unwrap().to_string();
    let r = axum::http::Request::post("/api/signalements")
        .header("cookie", "__Secure-plbls_sid=alice")
        .header("origin", "https://ailleurs.test")
        .body(axum::body::Body::empty())
        .unwrap();
    let r = requete(&e.public, r).await;
    assert_eq!(r.json()["error"], "bad_origin");
    assert!(!r.entetes.contains_key("access-control-allow-origin"));

    assert_eq!(joindre(&e, "bruno", &id, PNG).await, StatusCode::NOT_FOUND);
    assert_eq!(
        joindre(&e, "alice", &id, b"<svg>").await,
        StatusCode::BAD_REQUEST
    );
    let trop = vec![0; (10 << 20) + 1];
    assert_eq!(
        joindre(&e, "alice", &id, &trop).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    for _ in 0..5 {
        assert_eq!(joindre(&e, "alice", &id, PNG).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(
        joindre(&e, "alice", &id, PNG).await,
        StatusCode::BAD_REQUEST
    );

    let lien = format!("/api/admin/signalements/{id}");
    assert_eq!(e.get("alice", &lien).await.statut, StatusCode::FORBIDDEN);
    let l = e
        .get("root", "/api/admin/signalements?q=VIDÉO&service=entracte")
        .await
        .json();
    assert_eq!(
        (&l[0]["author"], &l[0]["seen"]),
        (&json!("alice"), &json!(false))
    );
    let v = e.get("root", &lien).await.json();
    assert_eq!(v["logs"], "[masqué] [masqué] fin");
    assert_eq!(
        (&v["seen"], &v["tech"]["navigateur"]),
        (&json!(true), &json!("Firefox"))
    );
    let image = format!(
        "/api/admin/captures/{}",
        v["attachments"][0]["id"].as_str().unwrap()
    );
    let r = e.get("root", &image).await;
    assert_eq!(
        (
            r.entetes["content-type"].to_str().unwrap(),
            r.corps.as_slice()
        ),
        ("image/png", PNG)
    );
    assert_eq!(e.get("alice", &image).await.statut, StatusCode::FORBIDDEN);

    let suite = |corps: Value| {
        let (e, lien) = (&e, &lien);
        async move { e.envoyer("root", "PATCH", lien, &corps).await }
    };
    for faux in [
        json!({"status": "x"}),
        json!({"status": "duplicate"}),
        json!({"status": "duplicate", "duplicate_of": id}),
    ] {
        assert_eq!(suite(faux).await.statut, StatusCode::BAD_REQUEST);
    }
    let v = suite(json!({"status": "resolved", "notes": "interne", "reply": "C'est réparé"}))
        .await
        .json();
    assert_eq!(v["replies"][0]["text"], "C'est réparé");
    let l = e.lus("alice").await;
    assert!(!l.texte().contains("interne"));
    assert_eq!(
        (&l.json()[0]["status"], &l.json()[0]["replies"][0]["text"]),
        (&json!("resolved"), &json!("C'est réparé"))
    );
    assert_eq!(e.lus("bruno").await.json(), json!([]));

    assert_eq!(
        e.envoyer("root", "DELETE", &lien, &json!({})).await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(e.get("root", &image).await.statut, StatusCode::NOT_FOUND);
    assert_eq!(e.get("root", &lien).await.statut, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cinq_signalements_par_heure_et_preflight_reserve_a_plbls() {
    let Some(e) = env().await else { return };
    for i in 0..5 {
        assert_eq!(
            signaler(&e, "alice", &i.to_string()).await.statut,
            StatusCode::CREATED
        );
    }
    assert_eq!(
        signaler(&e, "alice", "6").await.statut,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(signaler(&e, "bruno", "1").await.statut, StatusCode::CREATED);
    let suppression =
        json!({"title": "Supprimer mon compte", "description": "Demande", "category": "compte"});
    let r = e
        .appel(
            "bruno",
            "POST",
            "/api/signalements",
            Some(PLBLS),
            Some(&suppression),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    let options = |chemin: &'static str, origine: &'static str| {
        let e = &e;
        async move { e.appel("", "OPTIONS", chemin, Some(origine), None).await }
    };
    assert_eq!(
        options("/api/signalements", PLBLS).await.statut,
        StatusCode::NO_CONTENT
    );
    let r = axum::http::Request::options("/api/signalements")
        .header("origin", "https://ailleurs.test")
        .body(axum::body::Body::empty())
        .unwrap();
    let r = requete(&e.public, r).await;
    assert!(!r.entetes.contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn la_porte_publique_ne_connait_que_les_signalements_et_le_nombre() {
    let Some(e) = env().await else { return };
    for chemin in [
        "/",
        "/index.html",
        "/api/moi",
        "/api/attente",
        "/api/deploiement",
        "/api/admin/signalements",
        "/api/aegis/v1/admin/roles",
        "/api/regie/admin/deposits",
    ] {
        let r = e.appel("root", "GET", chemin, Some(PLBLS), None).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{chemin}");
    }
    let nombre = |qui: &'static str| {
        let r = axum::http::Request::get("/api/attente/nombre")
            .header("authorization", format!("Bearer {qui}"))
            .body(axum::body::Body::empty())
            .unwrap();
        requete(&e.public, r)
    };
    for (qui, code) in [
        ("inconnu", "unauthorized"),
        ("alice", "not_admin"),
        ("sansotp", "second_factor"),
    ] {
        assert_eq!(nombre(qui).await.json()["error"], code);
    }
    assert_eq!(nombre("root").await.statut, StatusCode::OK);
}

#[derive(Default)]
struct Machine {
    lances: Vec<String>,
    releves: usize,
}

fn coolify(m: &Arc<Mutex<Machine>>, r: &Requete) -> Reponse {
    let mut m = m.lock().unwrap();
    let service = |u: &str, n: &str, s: &str| json!({"uuid": u, "name": n, "status": s});
    if let Some(u) = r.chemin.strip_prefix("/api/v1/services/") {
        m.lances.push(u.replace("/restart", ""));
        m.releves = 0;
        return rend(&json!({}));
    }
    match r.chemin.as_str() {
        "/api/v1/services" => {
            m.releves += 1;
            let s = if m.releves == 1 {
                "restarting"
            } else {
                "running:healthy"
            };
            rend(&json!([
                service("u1", "plbls-auth-gateway", s),
                service("u2", "aegis", s),
                service("u3", "taniere", s)
            ]))
        }
        "/api/v1/applications" => rend(&json!([])),
        _ => (404, vec![], vec![]),
    }
}

async fn attendre_la_fin(e: &Env) -> Value {
    for _ in 0..400 {
        let v = e.get("root", "/api/deploiement").await.json()["current"].clone();
        if v["finished"] == true {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("déploiement sans fin");
}

#[tokio::test]
async fn les_etapes_se_suivent_et_l_ordre_est_garde() {
    let machine = Arc::<Mutex<Machine>>::default();
    let m = machine.clone();
    let Some(e) = env_avec(move |r| coolify(&m, r)).await else {
        return;
    };
    let v = e.get("root", "/api/deploiement/services").await.json();
    let noms: Vec<&str> = v["services"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(noms, ["aegis", "security", "taniere"]);
    assert_eq!(v["order"], Value::Null);
    let lancer = |steps: Value| {
        let e = &e;
        async move {
            e.envoyer(
                "root",
                "POST",
                "/api/deploiement/lancer",
                &json!({"steps": steps}),
            )
            .await
            .statut
        }
    };
    for faux in [json!([]), json!([["inconnu"]]), json!([["u1", "u1"]])] {
        assert_eq!(lancer(faux).await, StatusCode::BAD_REQUEST);
    }
    assert_eq!(
        lancer(json!([["u1"], ["u2"]])).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(lancer(json!([["u2"]])).await, StatusCode::CONFLICT);
    let fin = attendre_la_fin(&e).await;
    let etats: Vec<&str> = fin["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["state"].as_str().unwrap())
        .collect();
    assert_eq!(etats, ["ok", "ok"], "{fin}");
    assert!(fin["seconds"].is_u64(), "{fin}");
    assert!(fin["tasks"][1]["seconds"].is_u64(), "{fin}");
    assert_eq!(machine.lock().unwrap().lances, ["u1", "u2"]);
    let v = e.get("root", "/api/deploiement/services").await.json();
    assert_eq!(v["order"], json!([["u1"], ["u2"]]));
}

#[tokio::test]
async fn un_echec_arrete_la_suite() {
    let Some(e) = env_avec(|r| match r.chemin.as_str() {
        "/api/v1/services" => rend(&json!([
            {"uuid": "u1", "name": "aegis", "status": "running"},
            {"uuid": "u2", "name": "vigie", "status": "running"}
        ])),
        "/api/v1/applications" => rend(&json!([])),
        _ => (401, vec![], vec![]),
    })
    .await
    else {
        return;
    };
    let steps = json!({"steps": [["u1"], ["u2"]]});
    e.envoyer("root", "POST", "/api/deploiement/lancer", &steps)
        .await;
    let fin = attendre_la_fin(&e).await;
    assert_eq!(fin["tasks"][0]["state"], "echec");
    assert!(
        fin["tasks"][0]["message"]
            .as_str()
            .unwrap()
            .contains("jeton")
    );
    assert_eq!(fin["tasks"][1]["state"], "non-lance");
}

#[derive(Default)]
struct Coffre {
    envs: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    relances: Vec<String>,
    lus: Vec<String>,
    panne: bool,
}

fn coolify_et_depot(c: &Arc<Mutex<Coffre>>, r: &Requete) -> Reponse {
    let mut c = c.lock().unwrap();
    if r.methode == "GET" {
        c.lus.push(r.chemin.clone());
    }
    match r.chemin.as_str() {
        "/contents/variables.toml" if r.entete("authorization") == "Bearer jeton-depot" => {
            assert_eq!(r.query, "ref=main");
            let t = "[A_TOKEN]\nrole = \"Jeton\"\nservices = [\"aegis\", \"vigie\"]\nsecret = true\n\
                     [A_JOURS]\nrole = \"Durée\"\nservices = [\"aegis\"]\nperte = \"Tout\"\n";
            return (200, vec![], t.into());
        }
        "/contents/plbls.env" => return (200, vec![], b"A_JOURS=30\n".to_vec()),
        "/api/v1/applications" => return rend(&json!([])),
        "/api/v1/services" => {
            let s: Vec<Value> = ["aegis", "vigie", "taniere"]
                .iter()
                .map(|n| json!({"uuid": n, "name": format!("plbls-{n}"), "status": "restarting"}))
                .collect();
            return rend(&json!(s));
        }
        _ => {}
    }
    let Some(reste) = r.chemin.strip_prefix("/api/v1/services/") else {
        return (404, vec![], vec![]);
    };
    let (uuid, action) = reste.split_once('/').unwrap();
    if action == "restart" {
        c.relances.push(format!("{uuid}?{}", r.query));
        return rend(&json!({}));
    }
    if c.panne && uuid == "vigie" && r.methode != "GET" {
        return (500, vec![], vec![]);
    }
    let envs = c.envs.entry(uuid.to_string()).or_default();
    match r.methode.as_str() {
        "PATCH" => {
            for e in r.json()["data"].as_array().unwrap() {
                let t = |k: &str| e[k].as_str().unwrap().to_string();
                envs.insert(t("key"), t("value"));
            }
        }
        "DELETE" => {
            envs.remove(action.rsplit('/').next().unwrap());
        }
        _ => {}
    }
    let l: Vec<Value> = envs
        .iter()
        .map(|(k, v)| json!({"uuid": k, "key": k, "value": v, "updated_at": "2026-01-02T03:04:05.000000Z"}))
        .collect();
    rend(&json!(l))
}

#[tokio::test]
async fn les_variables_se_lisent_s_ecrivent_et_relancent_leurs_services() {
    let coffre = Arc::<Mutex<Coffre>>::default();
    for s in ["aegis", "vigie"] {
        let mut c = coffre.lock().unwrap();
        let envs = c.envs.entry(s.into()).or_default();
        envs.insert("A_TOKEN".into(), "tres-secret".into());
        envs.insert("COOLIFY_URL".into(), "x".into());
    }
    let c = coffre.clone();
    let Some(e) = env_avec(move |r| coolify_et_depot(&c, r)).await else {
        return;
    };
    assert_eq!(
        e.get("alice", "/api/variables").await.statut,
        StatusCode::FORBIDDEN
    );
    let r = e.get("root", "/api/variables").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert!(!r.texte().contains("tres-secret") && !r.texte().contains("COOLIFY_URL"));
    let v = r.json();
    let (jours, jeton) = (&v["variables"][0], &v["variables"][1]);
    assert_eq!(
        (&jours["value"], &jours["loss"]),
        (&json!("30"), &json!("Tout"))
    );
    assert_eq!(jeton["filled"], true);
    assert_eq!(jeton["changed_at"], "2026-01-02T03:04:05Z");
    let poster = |chemin: &'static str, corps: Value| {
        let e = &e;
        async move { e.envoyer("root", "POST", chemin, &corps).await }
    };
    let lue = poster("/api/variables/reveler", json!({"name": "A_TOKEN"})).await;
    assert_eq!(lue.json()["value"], "tres-secret");

    coffre.lock().unwrap().panne = true;
    let tout = json!({"changes": [{"name": "A_TOKEN", "value": "neuf", "to": ["aegis", "vigie"]}]});
    let r = poster("/api/variables/appliquer", tout.clone()).await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert!(r.texte().contains("Déjà enregistré dans aegis"));
    assert!(coffre.lock().unwrap().relances.is_empty());
    let attendent = || async { e.get("root", "/api/variables").await.json()["pending"].clone() };
    assert_eq!(attendent().await, json!(["aegis"]));

    coffre.lock().unwrap().panne = false;
    let seul = json!({"save_only": true, "changes": [{"name": "A_TOKEN", "value": "neuf", "to": ["taniere"]}]});
    let r = poster("/api/variables/appliquer", seul).await;
    assert_eq!(r.json()["restarting"], json!([]), "{}", r.texte());
    assert!(coffre.lock().unwrap().relances.is_empty());
    assert_eq!(attendent().await, json!(["aegis", "taniere"]));
    let r = poster("/api/variables/appliquer", tout.clone()).await;
    assert_eq!(
        r.json()["restarting"],
        json!(["aegis", "taniere", "vigie"]),
        "{}",
        r.texte()
    );
    assert_eq!(
        poster("/api/variables/appliquer", tout).await.statut,
        StatusCode::CONFLICT
    );
    attendre_la_fin_ou(&e, &coffre, 2).await;
    {
        let c = coffre.lock().unwrap();
        assert_eq!(c.envs["vigie"]["A_TOKEN"], "neuf");
        assert!(c.relances.iter().all(|r| r.ends_with("?latest=false")));
    }
    let v = e.get("root", "/api/deploiement/services").await.json();
    assert_eq!(v["order"], Value::Null);
    assert_eq!(attendent().await, json!(["taniere"]));
    let r = e
        .envoyer("root", "DELETE", "/api/variables/attente", &json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(attendent().await, json!([]));
    let r = poster("/api/variables/appliquer", json!({"changes": []})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn taniere_se_redemarre_et_montre_le_resultat_a_son_retour() {
    let coffre = Arc::<Mutex<Coffre>>::default();
    let c = coffre.clone();
    let Some(e) = env_avec(move |r| coolify_et_depot(&c, r)).await else {
        return;
    };
    crate::deploiement::reprendre(&e.state).await.unwrap();
    let lu = || async { e.get("root", "/api/deploiement").await.json()["current"].clone() };
    assert_eq!(lu().await, Value::Null);
    let steps = json!({"steps": [["taniere"]]});
    let r = e
        .envoyer("root", "POST", "/api/deploiement/lancer", &steps)
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    for _ in 0..400 {
        if !coffre.lock().unwrap().relances.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(coffre.lock().unwrap().relances, ["taniere?latest=true"]);
    *e.state.livraison().lock().unwrap() = None;
    let avant = json!([
        {"uuid": "vigie", "name": "vigie", "step": 1, "state": "ok", "message": null, "seconds": 40},
        {"uuid": "taniere", "name": "taniere", "step": 2, "state": "en-cours", "message": null, "seconds": null, "left_at": 45}
    ]);
    sqlx::query("UPDATE deploiements SET resultat = $1, lance_a = now() - interval '60 s'")
        .bind(avant)
        .execute(e.state.pool())
        .await
        .unwrap();
    crate::deploiement::reprendre(&e.state).await.unwrap();
    let fin = lu().await;
    assert_eq!(fin["finished"], true);
    assert_eq!(fin["tasks"][1]["state"], "ok");
    assert_eq!(fin["seconds"], 60);
    assert_eq!(fin["tasks"][0]["seconds"], 40);
    assert_eq!(fin["tasks"][1]["seconds"], 15);
    let h = e.get("root", "/api/deploiement/historique").await.json();
    assert!(h[0]["finished_at"].is_string());
}

#[tokio::test]
async fn les_variables_ne_se_relisent_que_si_besoin() {
    let coffre = Arc::<Mutex<Coffre>>::default();
    let poser = |s: &str, v: &str| {
        let mut c = coffre.lock().unwrap();
        c.envs
            .entry(s.into())
            .or_default()
            .insert("A_TOKEN".into(), v.into());
    };
    let lus = || std::mem::take(&mut coffre.lock().unwrap().lus);
    poser("aegis", "un");
    let c = coffre.clone();
    let Some(e) = env_avec(move |r| coolify_et_depot(&c, r)).await else {
        return;
    };
    let v = e.get("root", "/api/variables").await.json();
    assert_eq!(lus().len(), 7);
    assert_eq!(
        e.get("root", "/api/variables").await.json()["stored"],
        v["stored"]
    );
    assert!(lus().is_empty());

    poser("aegis", "deux");
    let demande = json!({"name": "A_TOKEN", "service": "aegis"});
    let r = e
        .envoyer("root", "POST", "/api/variables/reveler", &demande)
        .await;
    assert_eq!(r.json()["value"], "deux");
    assert_eq!(lus(), ["/api/v1/services/aegis/envs"]);

    poser("aegis", "trois");
    let copie = json!({"changes": [{"name": "A_TOKEN", "to": ["vigie"]}]});
    let r = e
        .envoyer("root", "POST", "/api/variables/appliquer", &copie)
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(coffre.lock().unwrap().envs["vigie"]["A_TOKEN"], "trois");
    assert!(
        !lus()
            .iter()
            .any(|c| c.contains("taniere") || c.contains("contents"))
    );
    let v = e.get("root", "/api/variables").await.json();
    assert_eq!(v["variables"][1]["places"][1]["in_coolify"], true);

    lus();
    e.get("root", "/api/variables?fresh=true").await;
    assert!(lus().iter().any(|c| c == "/contents/variables.toml"));
    attendre_la_fin_ou(&e, &coffre, 1).await;
}

async fn attendre_la_fin_ou(e: &Env, c: &Arc<Mutex<Coffre>>, relances: usize) {
    for _ in 0..400 {
        if c.lock().unwrap().relances.len() == relances {
            e.envoyer("root", "POST", "/api/deploiement/arreter", &json!({}))
                .await;
            attendre_la_fin(e).await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("services non relancés");
}

#[tokio::test]
async fn les_reglages_des_variables_sont_gardes() {
    let Some(e) = env_avec(|r| coolify_et_depot(&Arc::default(), r)).await else {
        return;
    };
    let regler = |cle: &'static str, v: Value| {
        let e = &e;
        async move {
            e.envoyer("root", "PUT", &format!("/api/variables/reglages/{cle}"), &v)
                .await
                .statut
        }
    };
    let sites = json!([{"name": "Giphy", "url": "https://exemple.fr/cles", "keys": ["A_TOKEN"]}]);
    let groupes = json!([{"names": ["A", "B"], "shared": true, "name": "A"}]);
    for (cle, v) in [
        ("rotations", json!({"A_TOKEN": 30})),
        ("sites", sites.clone()),
        ("groups", groupes.clone()),
    ] {
        assert_eq!(regler(cle, v).await, StatusCode::NO_CONTENT);
    }
    for (cle, v) in [
        ("rotations", json!({"A_TOKEN": -1})),
        (
            "sites",
            json!([{"name": "X", "url": "javascript:alert(1)", "keys": []}]),
        ),
        ("groups", json!([{"names": ["A"], "shared": true}])),
    ] {
        assert_eq!(regler(cle, v).await, StatusCode::BAD_REQUEST, "{cle}");
    }
    assert_eq!(regler("autre", json!({})).await, StatusCode::NOT_FOUND);
    let v = e.get("root", "/api/variables").await.json();
    assert_eq!(v["rotations"], json!({"A_TOKEN": 30}));
    assert_eq!((&v["sites"], &v["groups"]), (&sites, &groupes));
}

#[tokio::test]
async fn un_compose_se_compare_puis_s_ecrit_dans_coolify() {
    const VIEUX: &str = "services:\n  aegis:\n    image: x:1\n    networks: [n, local]\nnetworks:\n  n:\n  local:\n";
    const NEUF: &str = "services:\n  aegis:\n    image: x:2\n    environment:\n      A: ${A_CLE:?absente}\n    networks: [n]\nnetworks:\n  n:\n";
    struct Faux {
        composes: std::collections::BTreeMap<String, String>,
        cle: &'static str,
        neuf: String,
        refus: bool,
    }
    let faux = Arc::new(Mutex::new(Faux {
        composes: [("aegis", VIEUX), ("vigie", NEUF)]
            .map(|(s, c)| (s.to_string(), c.to_string()))
            .into(),
        cle: "",
        neuf: NEUF.into(),
        refus: false,
    }));
    let f = faux.clone();
    let Some(e) = env_avec(move |r| {
        let mut f = f.lock().unwrap();
        match (r.methode.as_str(), r.chemin.as_str()) {
            (_, "/contents/variables.toml" | "/contents/plbls.env") => (200, vec![], vec![]),
            (_, "/git/trees/main") => rend(&json!({"tree": [
                {"path": "deploy"}, {"path": "deploy/dev/compose.yml"},
                {"path": "deploy/applis/aegis.yml"}, {"path": "deploy/applis/vigie.yml"},
                {"path": "deploy/medias/radarr.yml"}
            ]})),
            (_, "/contents/deploy/applis/aegis.yml" | "/contents/deploy/applis/vigie.yml") => {
                assert_eq!(r.query, "ref=main");
                (200, vec![], f.neuf.clone().into_bytes())
            }
            (_, "/api/v1/applications") => rend(&json!([])),
            (_, "/api/v1/services") => {
                let l: Vec<Value> = f
                    .composes
                    .iter()
                    .map(|(s, c)| json!({"uuid": s, "name": s, "docker_compose_raw": c}))
                    .collect();
                rend(&json!(l))
            }
            ("GET", c) if c.ends_with("/envs") => {
                rend(&json!([{"uuid": "a", "key": "A_CLE", "value": f.cle}]))
            }
            ("PATCH", "/api/v1/services/aegis") if f.refus => (
                422,
                vec![],
                br#"{"errors":{"docker_compose_raw":["chemin variable"]}}"#.to_vec(),
            ),
            ("PATCH", "/api/v1/services/aegis") => {
                use base64::Engine;
                let corps = r.json();
                assert_eq!(corps.as_object().unwrap().len(), 1);
                let c = base64::engine::general_purpose::STANDARD
                    .decode(corps["docker_compose_raw"].as_str().unwrap())
                    .unwrap();
                f.composes
                    .insert("aegis".into(), String::from_utf8(c).unwrap());
                rend(&json!({"uuid": "aegis"}))
            }
            _ => (404, vec![], vec![]),
        }
    })
    .await
    else {
        return;
    };
    let lire = || async {
        let r = e.get("root", "/api/composes").await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
        r.json()
    };
    let ecrire = |seen: Value| {
        let e = &e;
        async move {
            let corps = json!({ "seen": seen });
            e.envoyer("root", "POST", "/api/composes", &corps).await
        }
    };
    let v = lire().await;
    assert_eq!(v["absent"], json!(["radarr"]));
    assert_eq!(v["composes"].as_array().unwrap().len(), 1);
    let c = &v["composes"][0];
    assert_eq!(
        (&c["service"], &c["lost"], &c["missing"]),
        (&json!("aegis"), &json!(["réseau local"]), &json!(["A_CLE"]))
    );
    let vu = json!({ "aegis": c["seen"] });
    let r = ecrire(vu.clone()).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("A_CLE"));

    faux.lock().unwrap().cle = "x";
    faux.lock().unwrap().refus = true;
    let r = ecrire(vu.clone()).await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert!(r.texte().contains("chemin variable"), "{}", r.texte());
    faux.lock().unwrap().refus = false;

    faux.lock().unwrap().neuf = NEUF.replace("x:2", "x:3");
    assert_eq!(ecrire(vu.clone()).await.statut, StatusCode::CONFLICT);
    faux.lock().unwrap().neuf = NEUF.into();
    for refuse in [json!({}), json!({"radarr": ""}), json!({"inconnu": ""})] {
        assert_eq!(ecrire(refuse).await.statut, StatusCode::BAD_REQUEST);
    }
    assert_eq!(faux.lock().unwrap().composes["aegis"], VIEUX);

    assert_eq!(ecrire(vu).await.statut, StatusCode::NO_CONTENT);
    assert_eq!(faux.lock().unwrap().composes["aegis"], NEUF);
    let v = lire().await;
    assert_eq!(
        (&v["composes"], &v["pending"]),
        (&json!([]), &json!(["aegis"]))
    );
}

#[tokio::test]
async fn postgres_se_lit_librement_et_se_modifie_avec_une_preuve() {
    let Some(mut e) = env().await else { return };
    let s = &e.state.config().postgres[0];
    let base = s.options.get_database().unwrap().to_string();
    let racine = format!("/api/postgres/{}/{base}", s.nom);
    let sql = async |e: &Env, sql: &str, write: bool| {
        let corps = json!({"sql": sql, "write": write});
        e.envoyer("root", "POST", &racine, &corps).await
    };
    let r = sql(
        &e,
        r#"CREATE SCHEMA "Mon ""coin"; CREATE TYPE humeur AS ENUM ('bien', 'mal');
        CREATE TABLE "Mon ""coin"."Té/st" (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, "a""b" text, h humeur, prix numeric(6,2) DEFAULT 1.5);
        INSERT INTO "Mon ""coin"."Té/st" ("a""b", h) VALUES ('50% d''eau', 'bien'), (NULL, 'mal'), (repeat('é', 500), NULL);
        SELECT id, h, prix FROM "Mon ""coin"."Té/st" ORDER BY id LIMIT 1"#,
        true,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = r.json();
    assert_eq!(r[3]["affected"], 3);
    assert_eq!(
        (&r[4]["columns"], &r[4]["rows"]),
        (&json!(["id", "h", "prix"]), &json!([["1", "bien", "1.50"]]))
    );

    let l = e.get("root", "/api/postgres").await.json();
    let bases = l[0]["databases"].as_array().unwrap();
    assert!(bases.iter().any(|b| b["name"] == base.as_str()));
    let l = e.get("root", &racine).await.json();
    let coin = l
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Mon \"coin");
    assert_eq!(coin.unwrap()["tables"][0]["name"], "Té/st");
    assert_eq!(coin.unwrap()["tables"][0]["kind"], "r");

    let table = format!("{racine}/Mon%20%22coin/T%C3%A9%2Fst");
    let t = e.get("root", &table).await.json();
    assert_eq!(t["key"], json!(["id"]));
    assert_eq!(
        t["columns"][3],
        json!({"name": "prix", "type": "numeric(6,2)", "required": false, "default": "1.5", "computed": false, "automatic": false})
    );
    assert_eq!(t["columns"][0]["computed"], true);

    let lire = async |q: &str| {
        let r = e.get("root", &format!("{table}/lignes?{q}")).await;
        assert_eq!(r.statut, StatusCode::OK, "{q} {}", r.texte());
        r.json()
    };
    let ids = |v: &Value| {
        let lignes = v["rows"].as_array().unwrap().iter();
        lignes
            .map(|l| l[0].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let l = lire("").await;
    assert_eq!(ids(&l), ["1", "2", "3"]);
    assert_eq!(
        (&l["rows"][1][1], &l["more"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(l["rows"][2][1].as_str().unwrap().chars().count(), 201);
    assert_eq!(ids(&lire("sort=id&desc=true").await), ["3", "2", "1"]);
    assert_eq!(ids(&lire("q=50%25").await), ["1"]);
    assert_eq!(ids(&lire("q=5%25u").await), Vec::<String>::new());
    let entiere = lire("key=%7B%22id%22%3A%223%22%7D").await;
    assert_eq!(entiere["rows"][0][1], "é".repeat(500));
    for (chemin, statut) in [
        (format!("{table}/lignes?sort=x%22"), StatusCode::BAD_REQUEST),
        (
            format!("{table}/lignes?key=%7B%22x%22%3A%221%22%7D"),
            StatusCode::BAD_REQUEST,
        ),
        (format!("{racine}/public/absente"), StatusCode::NOT_FOUND),
        ("/api/postgres/ailleurs/x".into(), StatusCode::NOT_FOUND),
    ] {
        assert_eq!(e.get("root", &chemin).await.statut, statut, "{chemin}");
    }

    sql(
        &e,
        "CREATE TABLE longue (cle text PRIMARY KEY); INSERT INTO longue VALUES (repeat('a', 500))",
        true,
    )
    .await;
    let r = e
        .get("root", &format!("{racine}/public/longue/lignes"))
        .await;
    assert_eq!(r.json()["rows"][0][0], "a".repeat(500));

    let r = sql(&e, "DROP TABLE appareils", false).await;
    assert_eq!(
        (r.statut, r.json()["message"].as_str()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("En lecture seule, rien ne peut être modifié.")
        )
    );
    let r = sql(&e, "CREATE TABLE perdue (a int); SELECT 1/0", true).await;
    assert_eq!(r.json()["message"], "division by zero");
    let r = e.get("root", &format!("{racine}/public/perdue")).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = sql(&e, "SELECT generate_series(1, 1000)", false)
        .await
        .json();
    assert_eq!(
        (r[0]["rows"].as_array().unwrap().len(), &r[0]["more"]),
        (100, &json!(true))
    );

    let mut cfg = e.state.config().clone();
    cfg.preuve_minutes = 0;
    e.app = crate::routes::routeur(crate::AppState::new(cfg, e.state.pool().clone()));
    assert_eq!(
        e.ouvrir("root", "123456").await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(e.get("root", &racine).await.statut, StatusCode::OK);
    for write in [false, true] {
        let r = sql(&e, "SELECT 1", write).await;
        assert_eq!(
            (r.statut, r.json()["error"].as_str()),
            (StatusCode::FORBIDDEN, Some("proof_required"))
        );
    }
}

#[derive(Clone, Default)]
struct SshFaux(Arc<Mutex<Vec<(u32, u32)>>>);

impl russh::server::Handler for SshFaux {
    type Error = russh::Error;

    async fn auth_publickey(
        &mut self,
        compte: &str,
        _: russh::server::VerifiedPublicKey<'_>,
    ) -> Result<russh::server::Auth, Self::Error> {
        Ok(if compte == "plbls" {
            russh::server::Auth::Accept
        } else {
            russh::server::Auth::reject()
        })
    }

    async fn channel_open_session(
        &mut self,
        _: russh::Channel<russh::server::Msg>,
        reponse: russh::server::ChannelOpenHandle,
        _: &mut russh::server::Session,
    ) -> Result<(), Self::Error> {
        reponse.accept().await;
        Ok(())
    }

    async fn window_change_request(
        &mut self,
        _: russh::ChannelId,
        colonnes: u32,
        lignes: u32,
        _: u32,
        _: u32,
        _: &mut russh::server::Session,
    ) -> Result<(), Self::Error> {
        self.0.lock().unwrap().push((colonnes, lignes));
        Ok(())
    }

    async fn data(
        &mut self,
        canal: russh::ChannelId,
        recu: &[u8],
        session: &mut russh::server::Session,
    ) -> Result<(), Self::Error> {
        session.data(canal, [b"recu ", recu].concat())
    }
}

type Prise =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Terminal {
    hote: String,
    tailles: SshFaux,
}

impl Terminal {
    async fn regler(e: &mut Env, changer: impl FnOnce(&mut crate::Config)) -> Self {
        let cle = |graine: u8| -> russh::keys::PrivateKey {
            russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&[graine; 32]).into()
        };
        let mut reglages = russh::server::Config::default();
        reglages.keys = vec![cle(1)];
        reglages.auth_rejection_time = std::time::Duration::ZERO;
        let reglages = Arc::new(reglages);
        let tailles = SshFaux::default();
        let ssh = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut cfg = e.state.config().clone();
        cfg.ssh = Ok(crate::config::Ssh {
            hote: "127.0.0.1".into(),
            port: ssh.local_addr().unwrap().port(),
            compte: "plbls".into(),
            cle: cle(2)
                .to_openssh(russh::keys::ssh_key::LineEnding::LF)
                .unwrap()
                .to_string(),
            empreinte: cle(1)
                .public_key()
                .fingerprint(russh::keys::HashAlg::Sha256)
                .to_string(),
        });
        changer(&mut cfg);
        let faux = tailles.clone();
        tokio::spawn(async move {
            while let Ok((flux, _)) = ssh.accept().await {
                let (reglages, faux) = (reglages.clone(), faux.clone());
                tokio::spawn(async move {
                    if let Ok(s) = russh::server::run_stream(reglages, flux, faux).await {
                        s.await.ok();
                    }
                });
            }
        });
        e.app = crate::routes::routeur(crate::AppState::new(cfg, e.state.pool().clone()));
        e.ouvrir("root", "123456").await;
        let web = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let hote = web.local_addr().unwrap().to_string();
        let app = e.app.clone();
        tokio::spawn(async move { axum::serve(web, app).await });
        Self { hote, tailles }
    }

    async fn joindre(&self, qui: &str, origine: &str) -> Result<Prise, u16> {
        use tokio_tungstenite::tungstenite::{Error, client::IntoClientRequest};
        let mut r = format!("ws://{}/api/terminal/session", self.hote)
            .into_client_request()
            .unwrap();
        let cookie = format!("__Secure-plbls_sid={qui}");
        r.headers_mut().insert("cookie", cookie.parse().unwrap());
        r.headers_mut().insert("origin", origine.parse().unwrap());
        match tokio_tungstenite::connect_async(r).await {
            Ok((ws, _)) => Ok(ws),
            Err(Error::Http(r)) => Err(r.status().as_u16()),
            Err(e) => panic!("{e}"),
        }
    }
}

async fn recevoir(ws: &mut Prise) -> String {
    use futures_util::StreamExt;
    let recu = tokio::time::timeout(std::time::Duration::from_secs(20), ws.next()).await;
    String::from_utf8_lossy(&recu.unwrap().unwrap().unwrap().into_data()).into_owned()
}

#[tokio::test]
async fn le_terminal_relie_le_serveur_et_se_ferme_avec_le_verrou() {
    use futures_util::SinkExt;
    use tokio_tungstenite::tungstenite::Message;
    let Some(mut e) = env().await else { return };
    let absents = e.get("root", "/api/terminal").await.json();
    assert_eq!(absents["missing"].as_array().unwrap().len(), 4);
    let t = Terminal::regler(&mut e, |_| {}).await;
    assert_eq!(
        e.get("root", "/api/terminal").await.json()["missing"],
        Value::Null
    );
    assert_eq!(t.joindre("root", "https://x.fr").await.err(), Some(403));
    assert_eq!(t.joindre("camille", URL).await.err(), Some(401));
    assert_eq!(t.joindre("alice", URL).await.err(), Some(403));
    let mut ws = t.joindre("root", URL).await.unwrap();
    ws.send(Message::text(r#"{"cols":120,"rows":40}"#))
        .await
        .unwrap();
    ws.send(Message::binary(b"ls".to_vec())).await.unwrap();
    assert_eq!(recevoir(&mut ws).await, "recu ls");
    assert_eq!(*t.tailles.0.lock().unwrap(), [(120, 40)]);
    e.appel("root", "DELETE", "/api/verrou", Some(URL), None)
        .await;
    assert!(recevoir(&mut ws).await.contains("verrouillée"));
}

#[tokio::test]
async fn le_terminal_refuse_un_autre_serveur_et_une_vieille_preuve() {
    let Some(mut e) = env().await else { return };
    let t = Terminal::regler(&mut e, |c| {
        c.ssh.as_mut().unwrap().empreinte = "SHA256:autre".into();
    })
    .await;
    let mut ws = t.joindre("root", URL).await.unwrap();
    assert!(
        recevoir(&mut ws)
            .await
            .contains("n'a pas l'empreinte attendue")
    );
    let t = Terminal::regler(&mut e, |c| c.ssh.as_mut().unwrap().compte = "autre".into()).await;
    let mut ws = t.joindre("root", URL).await.unwrap();
    assert!(recevoir(&mut ws).await.contains("refuse la clé"));
    let t = Terminal::regler(&mut e, |c| c.preuve_minutes = 0).await;
    assert_eq!(t.joindre("root", URL).await.err(), Some(403));
    assert_eq!(
        e.get("root", "/api/terminal").await.json()["error"],
        "proof_required"
    );
}

fn coolify_services(vus: &Arc<Mutex<Vec<String>>>, r: &Requete) -> Reponse {
    let mut vus = vus.lock().unwrap();
    let chemin = r.chemin.strip_prefix("/api/v1").unwrap_or(&r.chemin);
    let mut appel = format!("{} {chemin}", r.methode);
    if !r.query.is_empty() {
        appel = format!("{appel}?{}", r.query);
    }
    if r.methode != "GET" {
        vus.push(appel.clone());
    }
    match appel.as_str() {
        "GET /services/u1" => rend(&json!({"name": "plbls-escale", "status": "running:healthy",
            "applications": [{"uuid": "c1", "name": "api", "status": "running:healthy", "secret": "x"}],
            "databases": [{"uuid": "c2", "name": "base", "status": "exited"}]})),
        "GET /services/u3" => rend(&json!({"name": "taniere", "status": "running"})),
        "GET /services/u1/logs?lines=500&show_timestamps=true&sub_service_name=api" => {
            rend(&json!({"logs": "bonjour"}))
        }
        "GET /services/u1/scheduled-tasks" => rend(
            &json!([{"uuid": "vieille", "name": "Commande de Tanière"}, {"uuid": "sienne", "name": "Sauvegarde"}]),
        ),
        "POST /services/u1/scheduled-tasks" => {
            let c = r.json();
            assert_eq!(c["enabled"], false);
            assert_eq!(c["container"], "api");
            assert_eq!(c["timeout"], 600);
            let id = if c["command"] == "rate" { "t2" } else { "t1" };
            (201, vec![], json!({"uuid": id}).to_string().into())
        }
        "POST /services/u1/scheduled-tasks/t2/execute" => (500, vec![], vec![]),
        "GET /services/u1/scheduled-tasks/t1/executions" => {
            rend(&json!([{"status": "success", "message": "total 0"}]))
        }
        "GET /services/u1/scheduled-tasks/t0/executions" => rend(&json!([])),
        "POST /services/u1/start" => (
            400,
            vec![],
            json!({"message": "Service is already running."})
                .to_string()
                .into(),
        ),
        a if a.starts_with("GET") => (404, vec![], vec![]),
        _ => rend(&json!({})),
    }
}

#[tokio::test]
async fn un_service_se_lit_se_pilote_et_recoit_une_commande() {
    let vus = Arc::<Mutex<Vec<String>>>::default();
    let v = vus.clone();
    let Some(e) = env_avec(move |r| coolify_services(&v, r)).await else {
        return;
    };
    let base = "/api/services/services/u1";
    assert_eq!(e.get("alice", base).await.statut, StatusCode::FORBIDDEN);
    assert_eq!(
        e.get("root", base).await.json(),
        json!({"name": "escale", "status": "running:healthy", "own": false, "containers": [
            {"name": "api", "status": "running:healthy"}, {"name": "base", "status": "exited"}]})
    );
    let j = e
        .get("root", &format!("{base}/journal?container=api"))
        .await;
    assert_eq!(j.json(), json!({"logs": "bonjour", "lines": 500}));
    for faux in [
        "/api/services/autre/u1",
        "/api/services/services/u1%2F..%2Fu3",
    ] {
        assert!(!e.get("root", faux).await.statut.is_success());
    }

    let agir = |uuid: &str, corps: Value| {
        let (e, chemin) = (&e, format!("/api/services/services/{uuid}/action"));
        async move { e.envoyer("root", "POST", &chemin, &corps).await }
    };
    for (corps, statut) in [
        (json!({"action": "stop"}), StatusCode::NO_CONTENT),
        (
            json!({"action": "restart", "container": "base"}),
            StatusCode::NO_CONTENT,
        ),
        (
            json!({"action": "stop", "container": "autre"}),
            StatusCode::BAD_REQUEST,
        ),
        (json!({"action": "delete"}), StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(agir("u1", corps).await.statut, statut);
    }
    let refus = agir("u1", json!({"action": "start"})).await;
    assert!(
        refus.texte().contains("already running"),
        "{}",
        refus.texte()
    );
    assert_eq!(
        agir("u3", json!({"action": "stop"})).await.statut,
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::mem::take(&mut *vus.lock().unwrap()),
        [
            "POST /services/u1/stop?docker_cleanup=false",
            "POST /services/u1/databases/c2/restart",
            "POST /services/u1/start"
        ]
    );

    let commander = |commande: &str| {
        let (e, chemin) = (&e, format!("{base}/commande"));
        let corps = json!({"container": "api", "command": commande});
        async move { e.envoyer("root", "POST", &chemin, &corps).await }
    };
    assert_eq!(commander("  ").await.statut, StatusCode::BAD_REQUEST);
    assert_eq!(commander("ls -la").await.json(), json!({"id": "t1"}));
    assert!(!commander("rate").await.statut.is_success());
    let lire = |t: &str| {
        let (e, chemin) = (&e, format!("{base}/commande/{t}"));
        async move { e.get("root", &chemin).await.json() }
    };
    assert_eq!(lire("t0").await, json!({"state": "running", "output": ""}));
    assert_eq!(
        lire("t1").await,
        json!({"state": "success", "output": "total 0"})
    );
    let taches = "/services/u1/scheduled-tasks";
    assert_eq!(
        *vus.lock().unwrap(),
        [
            format!("DELETE {taches}/vieille"),
            format!("POST {taches}"),
            format!("POST {taches}/t1/execute"),
            format!("DELETE {taches}/vieille"),
            format!("POST {taches}"),
            format!("POST {taches}/t2/execute"),
            format!("DELETE {taches}/t2"),
            format!("DELETE {taches}/t1"),
        ]
    );
}

#[derive(Default)]
struct Hote {
    proxy: String,
    vus: Vec<(String, Value)>,
}

fn coolify_serveur(h: &Arc<Mutex<Hote>>, r: &Requete) -> Reponse {
    let mut h = h.lock().unwrap();
    let appel = format!("{} {}", r.methode, r.chemin.replace("/api/v1/servers", ""));
    if r.methode != "GET" {
        let corps = serde_json::from_slice(&r.corps).unwrap_or_default();
        h.vus.push((appel.clone(), corps));
    }
    match appel.as_str() {
        "GET " => rend(
            &json!([{"uuid": "s1", "name": "localhost", "ip": "192.0.2.1", "is_reachable": true}]),
        ),
        "GET /s1/docker-cleanup" => rend(
            &json!({"docker_cleanup_frequency": "daily", "docker_cleanup_threshold": 80,
            "force_docker_cleanup": false, "delete_unused_volumes": true, "delete_unused_networks": false}),
        ),
        "GET /s1/docker-cleanup/executions" => rend(
            &json!([{"uuid": "e1", "status": "success", "message": "ok", "created_at": "2026-01-02T03:04:05Z"}]),
        ),
        "GET /s1/proxy" => {
            rend(&json!({"proxy_type": "TRAEFIK", "status": "running", "configuration": h.proxy}))
        }
        a if a.starts_with("GET") => (404, vec![], vec![]),
        _ => rend(&json!({})),
    }
}

#[tokio::test]
async fn un_jeton_limite_a_des_projets_se_dit() {
    let Some(e) = env_avec(|_| {
        let m = "This API token is limited to selected projects, environments, or resources, so it cannot use this endpoint.";
        (403, vec![], json!({"message": m}).to_string().into())
    })
    .await
    else {
        return;
    };
    let r = e.get("root", "/api/serveurs").await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert!(r.texte().contains("All resources"), "{}", r.texte());
}

#[tokio::test]
async fn le_serveur_se_nettoie_et_son_proxy_ne_s_ecrase_pas() {
    let hote = Arc::new(Mutex::new(Hote {
        proxy: "services: {traefik: {command: [secret]}}".into(),
        ..Hote::default()
    }));
    let h = hote.clone();
    let Some(e) = env_avec(move |r| coolify_serveur(&h, r)).await else {
        return;
    };
    let base = "/api/serveurs/s1";
    assert_eq!(
        e.get("alice", "/api/serveurs").await.statut,
        StatusCode::FORBIDDEN
    );
    let r = e.get("root", "/api/serveurs").await;
    assert!(!r.texte().contains("192.0.2.1") && !r.texte().contains("secret"));
    let v = &r.json()["servers"][0];
    assert_eq!(
        v["cleanup"],
        json!({"frequency": "daily", "threshold": 80, "always": false, "volumes": true, "networks": false})
    );
    assert_eq!(v["proxy"], json!({"type": "TRAEFIK", "status": "running"}));
    assert_eq!(v["runs"][0]["status"], "success");

    let envoyer = |methode: &'static str, suite: &'static str, corps: Value| {
        let (e, chemin) = (&e, format!("{base}{suite}"));
        async move { e.envoyer("root", methode, &chemin, &corps).await.statut }
    };
    let menage = json!({"frequency": "weekly", "threshold": 70, "always": true, "volumes": false, "networks": false});
    assert_eq!(
        envoyer("PUT", "/menage", menage).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        envoyer("PUT", "/menage", json!({"volumes": true})).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        envoyer("POST", "/menage", json!({})).await,
        StatusCode::NO_CONTENT
    );

    let lu = e.get("root", &format!("{base}/proxy")).await.json();
    let ecrire = |texte: &str, vu: &Value| {
        envoyer("PUT", "/proxy", json!({"configuration": texte, "seen": vu}))
    };
    assert_eq!(
        ecrire("services: [", &lu["seen"]).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ecrire("services: {}", &lu["seen"]).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ecrire("services: {traefik: {}}", &json!("autre")).await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        ecrire("services: {traefik: {}}", &lu["seen"]).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        envoyer("POST", "/proxy/redemarrer", json!({})).await,
        StatusCode::NO_CONTENT
    );
    let vus = std::mem::take(&mut hote.lock().unwrap().vus);
    assert_eq!(
        vus,
        [
            (
                "PATCH /s1/docker-cleanup".into(),
                json!({"docker_cleanup_frequency": "weekly", "docker_cleanup_threshold": 70,
                "force_docker_cleanup": true, "delete_unused_volumes": false, "delete_unused_networks": false})
            ),
            (
                "POST /s1/docker-cleanup/run".into(),
                json!({"delete_unused_volumes": false, "delete_unused_networks": false})
            ),
            (
                "PUT /s1/proxy/configuration".into(),
                json!({"configuration": "c2VydmljZXM6IHt0cmFlZmlrOiB7fX0="})
            ),
            ("POST /s1/proxy/restart".into(), Value::Null),
        ]
    );
}

fn coolify_volumes(vus: &Arc<Mutex<Vec<(String, Value)>>>, r: &Requete) -> Reponse {
    let appel = format!("{} {}", r.methode, r.chemin.replace("/api/v1", ""));
    if r.methode != "GET" {
        let corps = serde_json::from_slice(&r.corps).unwrap_or_default();
        vus.lock().unwrap().push((appel.clone(), corps));
    }
    let introuvable = |m: &str| (404, vec![], json!({"message": m}).to_string().into());
    match appel.as_str() {
        "GET /s3-storages" => rend(
            &json!([{"uuid": "s3", "name": "Ailleurs", "secret": "cle", "is_usable": true},
            {"uuid": "casse", "name": "Cassé", "is_usable": false}]),
        ),
        "GET /services/u1/storages" => {
            let v = |id: &str, sorte: &str, hote: Value| json!({"uuid": id, "name": format!("u1_{id}"), "mount_path": "/data", "resource_type": sorte, "host_path": hote});
            rend(
                &json!({"persistent_storages": [v("neuf", "application", Value::Null), v("fait", "application", Value::Null),
                v("vieux", "application", Value::Null), v("pg", "database", Value::Null), v("hote", "application", json!("/srv"))], "file_storages": []}),
            )
        }
        "GET /services/u1/storages/neuf/backups/executions" => {
            introuvable("Storage backup schedule not found.")
        }
        "GET /services/u1/storages/fait/backups/executions" => rend(&json!({"executions": [
            {"uuid": "e1", "status": "success", "size": 12, "s3_uploaded": true, "created_at": "2026-01-02T03:04:05Z", "filename": "/secret"}]})),
        a if a.starts_with("GET") => introuvable("Not found."),
        _ => rend(&json!({})),
    }
}

#[tokio::test]
async fn un_volume_part_vers_le_s3_sans_toucher_a_l_existant() {
    let vus = Arc::<Mutex<Vec<(String, Value)>>>::default();
    let v = vus.clone();
    let Some(e) = env_avec(move |r| coolify_volumes(&v, r)).await else {
        return;
    };
    let base = "/api/services/services/u1/volumes";
    assert_eq!(e.get("alice", base).await.statut, StatusCode::FORBIDDEN);
    let r = e.get("root", base).await;
    assert!(!r.texte().contains("cle") && !r.texte().contains("/secret"));
    let v = r.json();
    assert_eq!(v["storages"], json!([{"id": "s3", "name": "Ailleurs"}]));
    let etats: Vec<(&str, &str)> = v["volumes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["name"].as_str().unwrap(), v["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        etats,
        [
            ("neuf", "none"),
            ("fait", "scheduled"),
            ("vieux", "unknown"),
            ("pg", "database")
        ]
    );
    assert_eq!(v["volumes"][1]["runs"][0]["s3"], true);

    let programmer = |id: &str| {
        let (e, chemin) = (&e, format!("{base}/{id}"));
        async move {
            e.envoyer("root", "PUT", &chemin, &json!({"storage": "s3"}))
                .await
                .statut
        }
    };
    for (id, statut) in [
        ("neuf", StatusCode::NO_CONTENT),
        ("fait", StatusCode::CONFLICT),
        ("vieux", StatusCode::CONFLICT),
        ("pg", StatusCode::BAD_REQUEST),
        ("hote", StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(programmer(id).await, statut, "{id}");
    }
    let copie = e
        .envoyer("root", "POST", &format!("{base}/fait/copie"), &json!({}))
        .await;
    assert_eq!(copie.statut, StatusCode::NO_CONTENT);
    let attendu = json!({"frequency": "daily", "save_s3": true, "s3_storage_uuid": "s3", "disable_local_backup": true, "retention_amount_s3": 7});
    assert_eq!(
        *vus.lock().unwrap(),
        [
            ("PUT /services/u1/storages/neuf/backups".into(), attendu),
            (
                "POST /services/u1/storages/fait/backups/run".into(),
                Value::Null
            ),
        ]
    );
}

fn base_d_essai(admin: String, mot_de_passe: Option<String>) {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                use sqlx::Connection;
                let mut c = sqlx::PgConnection::connect(&admin).await.unwrap();
                let mut ordres = vec![
                    "DROP DATABASE IF EXISTS taniere_essai WITH (FORCE)".to_string(),
                    "DROP ROLE IF EXISTS taniere_essai".to_string(),
                ];
                if let Some(m) = mot_de_passe {
                    ordres.push(format!(
                        "CREATE ROLE taniere_essai SUPERUSER LOGIN PASSWORD '{m}'"
                    ));
                    ordres.push("CREATE DATABASE taniere_essai".to_string());
                }
                for sql in ordres {
                    sqlx::query(sqlx::AssertSqlSafe(sql))
                        .execute(&mut c)
                        .await
                        .unwrap();
                }
            });
    })
    .join()
    .unwrap();
}

fn coolify_essai(s3: &str, admin: &Mutex<String>, creee: &Mutex<Value>, r: &Requete) -> Reponse {
    let appel = format!("{} {}", r.methode, r.chemin.replace("/api/v1", ""));
    match appel.as_str() {
        "GET /s3-storages" => rend(
            &json!([{"uuid": "s3", "name": "Ailleurs", "endpoint": s3, "bucket": "seau", "region": "ici",
            "key": "cle", "secret": "tressecret", "is_usable": true}]),
        ),
        "GET /servers" => rend(
            &json!([{"uuid": "autre", "is_coolify_host": false}, {"uuid": "ici", "is_coolify_host": true}]),
        ),
        "GET /servers/ici/destinations" => {
            rend(&json!([{"uuid": "d0", "network": "autre"}, {"uuid": "d1", "network": "coolify"}]))
        }
        "GET /projects" => rend(&json!([{"uuid": "p0", "name": "Vrai"}])),
        "POST /projects" => rend(&json!({"uuid": "p1"})),
        "GET /projects/p1" => rend(&json!({"environments": [{"uuid": "env"}]})),
        "POST /databases/postgresql" => {
            let v = r.json();
            let mot_de_passe = v["postgres_password"].as_str().unwrap().to_string();
            base_d_essai(admin.lock().unwrap().clone(), Some(mot_de_passe));
            *creee.lock().unwrap() = v;
            rend(&json!({"uuid": "localhost"}))
        }
        "GET /databases/localhost" => rend(&json!({"status": "running:healthy"})),
        "GET /databases" => rend(&json!([{"uuid": "vraie", "name": "postgres"},
            {"uuid": "localhost", "name": creee.lock().unwrap()["name"]}])),
        "POST /databases/localhost/imports" => {
            let rate = r.json()["path"].as_str().unwrap().contains("rate");
            rend(&json!({"id": if rate { 2 } else { 1 }}))
        }
        "GET /databases/localhost/imports/1" => rend(
            &json!({"status": "finished", "finished_at": "2026-01-01T00:00:00Z", "output": "COPY 1"}),
        ),
        "GET /databases/localhost/imports/2" => rend(
            &json!({"status": "error", "finished_at": "2026-01-01T00:00:00Z", "output": "début\nERROR:  copie abîmée"}),
        ),
        "DELETE /databases/localhost" => {
            base_d_essai(admin.lock().unwrap().clone(), None);
            rend(&json!({}))
        }
        _ => (404, vec![], b"{}".to_vec()),
    }
}

#[tokio::test]
async fn une_sauvegarde_s_essaie_dans_une_base_temporaire_toujours_supprimee() {
    let s3 = faux(|r| {
        assert_eq!(
            r.query,
            "list-type=2&prefix=data%2Fcoolify%2Fbackups%2Fdatabases%2F"
        );
        assert!(
            r.entete("authorization")
                .starts_with("AWS4-HMAC-SHA256 Credential=cle/")
        );
        let o = |source: &str, le: u32, taille: u64| {
            format!("<Contents><Key>data/coolify/backups/databases/{source}/pg-dump-all-{le}-x.gz</Key><Size>{taille}</Size></Contents>")
        };
        let xml = o("bonne", 1_700_000_000, 7)
            + &o("bonne", 1_800_000_000, 9)
            + &o("rate", 1_700_000_000, 7)
            + &o("enorme", 1_700_000_000, 1 << 50);
        (200, xml.into_bytes())
    })
    .await;
    let (admin, creee) = (
        Arc::<Mutex<String>>::default(),
        Arc::<Mutex<Value>>::default(),
    );
    let (a, cr, url) = (admin.clone(), creee.clone(), s3.url.clone());
    let Some(e) = env_avec(move |r| coolify_essai(&url, &a, &cr, r)).await else {
        return;
    };
    let cfg = e.state.config();
    admin.lock().unwrap().clone_from(&cfg.database_url);
    let ici = cfg.postgres[0].base().to_string();
    let chemin = format!("/api/essais/{}", cfg.postgres[0].nom);
    assert_eq!(
        e.envoyer("alice", "POST", &chemin, &json!({"source": "bonne"}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    let r = e.get("root", &chemin).await;
    assert!(!r.texte().contains("tressecret") && !r.texte().contains("pg-dump-all"));
    let v = r.json();
    assert_eq!(v["last"], Value::Null);
    assert_eq!(v["copies"].as_array().unwrap().len(), 3);
    assert_eq!(v["copies"][0]["size"], 9);

    let essayer = async |source: &str| {
        let avant = e.service.appels();
        let r = e
            .envoyer("root", "POST", &chemin, &json!({"source": source}))
            .await;
        assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
        let dernier = loop {
            let v = e.get("root", &chemin).await.json()["last"].clone();
            if !v["finished_at"].is_null() {
                break v;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        };
        let faits: Vec<Requete> = e.service.requetes()[avant..]
            .iter()
            .filter(|r| r.methode != "GET")
            .cloned()
            .collect();
        assert_eq!(dernier["cleaned"], true, "{source}");
        let supprimee = faits.last().unwrap();
        assert_eq!(
            (supprimee.methode.as_str(), supprimee.chemin.as_str()),
            ("DELETE", "/api/v1/databases/localhost")
        );
        assert!(supprimee.query.contains("delete_volumes=true"));
        assert!(supprimee.query.contains("docker_cleanup=false"));
        (dernier, faits)
    };

    let (dernier, faits) = essayer("bonne").await;
    assert_eq!(dernier["error"], Value::Null);
    let bases = dernier["databases"].as_array().unwrap();
    let base = bases.iter().find(|b| b["name"] == ici.as_str()).unwrap();
    assert_eq!(base["state"], "ok");
    assert_eq!(base["tables"], base["live_tables"]);
    assert!(base["rows"].as_i64().unwrap() > 0);
    assert!(bases.iter().all(|b| b["name"] != "taniere_essai"));
    let import = faits
        .iter()
        .find(|r| r.chemin.ends_with("/imports"))
        .unwrap();
    assert_eq!(
        import.json(),
        json!({"source": "s3", "s3_storage_uuid": "s3", "dump_all": true,
            "path": "data/coolify/backups/databases/bonne/pg-dump-all-1800000000-x.gz"})
    );
    let demande = creee.lock().unwrap().clone();
    assert_eq!(
        [
            &demande["server_uuid"],
            &demande["destination_uuid"],
            &demande["project_uuid"]
        ],
        ["ici", "d1", "p1"]
    );
    assert_eq!(demande["is_public"], false);

    let (dernier, _) = essayer("rate").await;
    assert!(
        dernier["error"]
            .as_str()
            .unwrap()
            .ends_with("ERROR:  copie abîmée")
    );
    let (dernier, faits) = essayer("enorme").await;
    assert!(
        dernier["error"]
            .as_str()
            .unwrap()
            .starts_with("Pas assez de place")
    );
    assert!(!faits.iter().any(|r| r.chemin.ends_with("/imports")));
}
