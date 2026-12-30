use axum::http::StatusCode;
use chrono::{SecondsFormat, TimeDelta, Utc};
use serde_json::{Value, json};

use crate::{
    alertes, anomalies,
    garde::Garde,
    journaux, routes,
    testutil::{Env, appel_sur, env, env_avec},
};

const JETON: &str = "jeton-journaux";
const LOGS: &str = commun::journal::RECEPTION;

fn requete(source: &str, statut: u16, chemin: &str, ip: &str) -> Value {
    let niveau = match statut {
        500.. => "ERROR",
        401 | 403 | 429 => "WARN",
        _ => "INFO",
    };
    json!({
        "timestamp": Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true), "level": niveau, "source": source, "target": "requete",
        "message": "requête", "method": "GET", "path": chemin, "status": statut, "duration_ms": 12.5, "ip": ip, "request_id": "r1",
        "user": "sub-1",
    })
}

async fn verser(e: &Env, lignes: Vec<Value>) {
    let r = e.envoyer(JETON, "POST", LOGS, &Value::Array(lignes)).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
}

#[tokio::test]
async fn chaque_route_protegee_exige_taniere() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table() {
        if !matches!(route.garde, Garde::Taniere) {
            continue;
        }
        protegees += 1;
        for (qui, attendu) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some("invalide"), StatusCode::UNAUTHORIZED),
            (Some(JETON), StatusCode::UNAUTHORIZED),
        ] {
            let r = appel_sur(&e.app, qui, route.methode.as_str(), route.chemin).await;
            assert_eq!(r.statut, attendu, "{} {qui:?}", route.chemin);
        }
    }
    assert_eq!(protegees, 6);
}

#[tokio::test]
async fn reception_fermee_sans_le_bon_jeton() {
    let Some(e) = env().await else { return };
    for qui in ["alice", "jeton-journau", ""] {
        let r = e.envoyer(qui, "POST", LOGS, &json!([])).await;
        assert_eq!(r.statut, StatusCode::UNAUTHORIZED, "{qui}");
    }
    let r = e.envoyer(JETON, "POST", LOGS, &json!({"a": 1})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let trop = vec![json!({"source": "x"}); 2001];
    let r = e.envoyer(JETON, "POST", LOGS, &Value::Array(trop)).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let Some(e) = env_avec(|c| c.jeton_journaux.clear()).await else {
        return;
    };
    let r = e.envoyer("", "POST", LOGS, &json!([])).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lignes_recherchees_et_paginees() {
    let Some(e) = env().await else { return };
    let mut lot = vec![
        requete("sablier", 200, "/notes/1", "1.1.1.1"),
        requete("sablier", 500, "/notes/100%", "2.2.2.2"),
        json!({"source": "aegis", "level": "WARN", "target": "aegis", "message": "nul\u{0} caché", "timestamp": "1999-01-01T00:00:00Z", "regle": 3}),
        json!({"message": "sans source"}),
        json!("pas un objet"),
        json!({"source": "aegis", "status": -4, "duration_ms": "x", "level": "GRAVE", "x": "\u{0}"}),
    ];
    verser(&e, lot.clone()).await;
    let tout = e.get("alice", "/logs").await.json();
    assert_eq!(tout["logs"].as_array().unwrap().len(), 4);
    assert_eq!(tout["more"], false);
    for (filtre, attendu) in [
        ("source=sablier", 2),
        ("level=ERROR", 1),
        ("level=WARN", 2),
        ("ip=1.1.1.1", 1),
        ("user=sub-1", 2),
        ("request=r1&source=sablier", 2),
        ("q=100%25", 1),
        ("q=NUL%20cach", 1),
    ] {
        let v = e.get("alice", &format!("/logs?{filtre}")).await.json();
        assert_eq!(v["logs"].as_array().unwrap().len(), attendu, "{filtre}");
    }
    let v = e.get("alice", "/logs?q=nul").await.json();
    assert_eq!(v["logs"][0]["details"], json!({"regle": 3}));
    for faux in ["level=x", "before=x"] {
        let r = e.get("alice", &format!("/logs?{faux}")).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    }
    lot = (0..120)
        .map(|i| requete("escale", 200, &format!("/p/{i}"), "3.3.3.3"))
        .collect();
    verser(&e, lot).await;
    let p1 = e.get("alice", "/logs?source=escale").await.json();
    assert_eq!(p1["more"], true);
    let dernier = p1["logs"][99]["id"].as_i64().unwrap();
    let p2 = e
        .get("alice", &format!("/logs?source=escale&before={dernier}"))
        .await
        .json();
    assert_eq!(p2["logs"].as_array().unwrap().len(), 20);
}

#[tokio::test]
async fn anomalies_reperees_une_seule_fois() {
    let Some(e) = env().await else { return };
    let mut lot: Vec<Value> = Vec::new();
    lot.extend((0..9).map(|_| requete("sablier", 502, "/notes", "9.9.9.9")));
    lot.extend((0..10).map(|_| requete("escale", 500, "/calcul", "9.9.9.9")));
    lot.extend((0..30).map(|_| requete("security", 401, "/auth/me", "6.6.6.6")));
    lot.extend((0..29).map(|_| requete("security", 401, "/auth/me", "5.5.5.5")));
    lot.extend((0..20).map(|i| requete("regie", 404, &format!("/wp-{i}"), "7.7.7.7")));
    lot.extend((0..40).map(|_| requete("regie", 404, "/favicon.ico", "8.8.8.8")));
    lot.push(json!({"source": "tirelire", "level": "ERROR", "target": "panique", "message": "panicked at x.rs"}));
    verser(&e, lot).await;
    anomalies::detecter(e.state.pool()).await.unwrap();
    anomalies::detecter(e.state.pool()).await.unwrap();
    let v = e.get("alice", "/overview").await.json();
    assert_eq!(
        v["anomalies"][0]["once"],
        v["anomalies"][0]["rule"] == "crash"
    );
    let mut vues: Vec<(String, String, i64)> = v["anomalies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            assert_eq!(a["active"], true);
            (
                a["rule"].as_str().unwrap().into(),
                a["subject"].as_str().unwrap().into(),
                a["count"].as_i64().unwrap(),
            )
        })
        .collect();
    vues.sort();
    let attendues = [
        ("crash", "tirelire", 1),
        ("errors", "escale", 10),
        ("refused", "6.6.6.6", 30),
        ("scan", "7.7.7.7", 20),
    ];
    assert_eq!(
        vues,
        attendues.map(|(r, s, n)| (r.to_string(), s.to_string(), n))
    );
    let services = v["services"].as_array().unwrap();
    let sablier = services.iter().find(|s| s["source"] == "sablier").unwrap();
    assert_eq!(
        (&sablier["requests"], &sablier["errors"]),
        (&json!(9), &json!(9))
    );
    assert_eq!(sablier["p95_ms"], 12.5);
    assert_eq!(v["errors"][0]["text"], "GET /calcul 500");
    let total: i64 = v["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["errors"].as_i64().unwrap())
        .sum();
    assert_eq!(total, 20);
    let semaine = e.get("alice", "/overview?period=7d").await.json();
    assert_eq!(semaine["step"], 7200);
    let r = e.get("alice", "/overview?period=1y").await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn les_lignes_courantes_partent_avant_les_graves() {
    let Some(e) = env().await else { return };
    let lot = [200, 500].map(|s| requete("sablier", s, "/notes", "1.1.1.1"));
    verser(&e, lot.to_vec()).await;
    assert_eq!(journaux::purger(e.state.pool(), 30, 7).await.unwrap(), 0);
    for (jours, attendu) in [(8, 1), (31, 1)] {
        sqlx::query("UPDATE lignes SET le = $1")
            .bind(Utc::now() - TimeDelta::days(jours))
            .execute(e.state.pool())
            .await
            .unwrap();
        assert_eq!(
            journaux::purger(e.state.pool(), 30, 7).await.unwrap(),
            attendu
        );
    }
}

fn suivie(cible: &str, champs: Value) -> Value {
    let mut l = json!({"timestamp": Utc::now(), "level": "INFO", "source": "security", "target": cible, "message": "m"});
    for (k, v) in champs.as_object().unwrap() {
        l[k] = v.clone();
    }
    l
}

async fn regles_vues(e: &Env) -> Vec<(String, String, String)> {
    anomalies::detecter(e.state.pool()).await.unwrap();
    sqlx::query_as("SELECT regle, sujet, precision FROM anomalies ORDER BY 1, 2, 3")
        .fetch_all(e.state.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn reception_interne_refusee_a_travers_un_proxy() {
    let Some(e) = env().await else { return };
    for (entete, chemin, jeton, attendu) in [
        (true, LOGS, JETON, StatusCode::NOT_FOUND),
        (false, LOGS, JETON, StatusCode::NO_CONTENT),
        (true, "/analyses", JETON, StatusCode::UNAUTHORIZED),
        (true, "/analyses", "jeton-analyse", StatusCode::BAD_REQUEST),
        (false, LOGS, "jeton-analyse", StatusCode::UNAUTHORIZED),
    ] {
        let mut r = axum::http::Request::post(chemin)
            .header("authorization", format!("Bearer {jeton}"))
            .header("content-type", "application/json");
        if entete {
            r = r.header("x-forwarded-for", "1.2.3.4");
        }
        let corps = if chemin == LOGS {
            "[]"
        } else {
            r#"{"element":"","flaws":[]}"#
        };
        let rep = tower::ServiceExt::oneshot(
            e.app.clone(),
            r.body(axum::body::Body::from(corps)).unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(rep.status(), attendu, "{chemin} {jeton} {entete}");
    }
}

#[tokio::test]
async fn connexions_suspectes() {
    let Some(e) = env().await else { return };
    let connexion = |genre: &str, qui: Option<&str>, ip: &str, minutes: i64| {
        suivie(
            "connexion",
            json!({"genre": genre, "user": qui, "ip": ip, "timestamp": Utc::now() - TimeDelta::minutes(minutes)}),
        )
    };
    let mut lot = vec![
        suivie("action", json!({"user": "admin"})),
        suivie("action", json!({"user": "service:estompe"})),
        connexion("LOGIN", Some("admin"), "1.1.1.1", 600),
        connexion("LOGIN", Some("admin"), "1.1.1.1", 5),
        connexion("LOGIN", Some("admin"), "2.2.2.2", 5),
        connexion("LOGIN", Some("admin"), "2.2.2.2", 4),
        connexion("LOGIN", Some("bob"), "1.1.1.1", 600),
        connexion("LOGIN", Some("bob"), "3.3.3.3", 5),
        connexion("UPDATE_TOTP", Some("bob"), "3.3.3.3", 5),
        connexion("REMOVE_TOTP", Some("admin"), "2.2.2.2", 3),
        suivie("action", json!({"user": "chef"})),
        suivie("action", json!({"user": "prudent"})),
        suivie(
            "requete",
            json!({"user": "chef", "route": "/auth/account/otp/confirm", "status": 204}),
        ),
        suivie(
            "requete",
            json!({"user": "prudent", "route": "/auth/account/otp", "status": 200}),
        ),
    ];
    lot.extend((0..10).map(|_| connexion("LOGIN_ERROR", Some("bob"), "4.4.4.4", 1)));
    lot.extend((0..15).map(|_| connexion("LOGIN_ERROR", None, "5.5.5.5", 1)));
    verser(&e, lot).await;
    let vues = regles_vues(&e).await;
    let attendues = [
        ("credential", "admin", ""),
        ("credential", "chef", ""),
        ("new_ip", "admin", "2.2.2.2"),
        ("password", "bob", ""),
        ("password_ip", "5.5.5.5", ""),
    ]
    .map(|(r, s, p)| (r.to_string(), s.to_string(), p.to_string()));
    assert_eq!(vues, attendues);
    let v = e
        .get("alice", "/logs?kind=connexion&user=admin")
        .await
        .json();
    assert_eq!(v["logs"].as_array().unwrap().len(), 5);
    let r = e.get("alice", "/logs?kind=x").await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn vps_silence_et_volume() {
    let Some(e) = env().await else { return };
    let ssh = |ip: &str, minutes: i64| {
        suivie(
            "vps",
            json!({"source": "vps", "genre": "ssh", "ip": ip, "objet": "root", "timestamp": Utc::now() - TimeDelta::minutes(minutes)}),
        )
    };
    let mut lot = vec![
        ssh("1.1.1.1", 600),
        ssh("1.1.1.1", 5),
        ssh("2.2.2.2", 5),
        suivie(
            "vps",
            json!({"source": "vps", "level": "WARN", "message": "nouveau port ouvert", "objet": "0.0.0.0:4444"}),
        ),
        json!({"source": "sablier", "target": "battement"}),
    ];
    lot.extend((0..1900).map(|_| requete("estompe", 200, "/x", "9.9.9.9")));
    verser(&e, lot).await;
    for _ in 0..2 {
        verser(
            &e,
            (0..1900)
                .map(|_| requete("estompe", 200, "/x", "9.9.9.9"))
                .collect(),
        )
        .await;
    }
    sqlx::query("UPDATE services SET vu = now() - interval '12 minutes' WHERE source = 'sablier'")
        .execute(e.state.pool())
        .await
        .unwrap();
    let vues = regles_vues(&e).await;
    let attendues = [
        ("silence", "sablier", ""),
        ("ssh", "2.2.2.2", "root"),
        ("volume", "sub-1", ""),
        ("vps", "nouveau port ouvert", "0.0.0.0:4444"),
    ]
    .map(|(r, s, p)| (r.to_string(), s.to_string(), p.to_string()));
    assert_eq!(vues, attendues);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM lignes WHERE source = 'sablier'")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(n, 0, "un battement n'est pas une ligne");
}

#[tokio::test]
async fn adresse_habituelle_et_duree_d_une_connexion() {
    let Some(e) = env().await else { return };
    let ssh = |genre: &str, ip: Option<&str>, session: &str, minutes: i64| {
        suivie(
            "vps",
            json!({"source": "vps", "genre": genre, "ip": ip, "objet": "root", "session": session, "timestamp": Utc::now() - TimeDelta::minutes(minutes)}),
        )
    };
    let entree = |qui: &str, minutes: i64| {
        suivie(
            "connexion",
            json!({"genre": "LOGIN", "user": qui, "ip": "1.1.1.1", "timestamp": Utc::now() - TimeDelta::minutes(minutes)}),
        )
    };
    let lot = vec![
        ssh("ssh", Some("1.1.1.1"), "7", 90),
        ssh("ssh_fin", None, "7", 80),
        ssh("ssh", Some("1.1.1.1"), "8", 60),
        ssh("ssh_fin", None, "9", 55),
        ssh("ssh", Some("1.1.1.1"), "7", 50),
        ssh("ssh_fin", None, "7", 20),
        entree("alice", 10),
        entree("bob", 9),
        entree("alice", 8),
        requete("sablier", 200, "/notes", "1.1.1.1"),
    ];
    verser(&e, lot).await;
    let v = e.get("alice", "/logs?ip=1.1.1.1").await.json();
    let vues: Vec<(Option<i64>, Option<i64>)> = v["logs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let date = |v: &Value| v.as_str()?.parse::<chrono::DateTime<Utc>>().ok();
            let duree = date(&l["ended_at"]).zip(date(&l["at"]));
            (
                l["seen"]["before"].as_i64(),
                duree.map(|(fin, debut)| (fin - debut).num_seconds().div_euclid(60)),
            )
        })
        .collect();
    assert_eq!(
        vues,
        [
            (None, None),
            (Some(1), None),
            (Some(0), None),
            (Some(0), None),
            (Some(2), Some(30)),
            (Some(1), None),
            (Some(0), Some(10)),
        ]
    );
    let sudo = |minutes: i64| {
        suivie(
            "vps",
            json!({"source": "vps", "genre": "sudo", "objet": "root", "programme": minutes.to_string(), "timestamp": Utc::now() - TimeDelta::minutes(minutes)}),
        )
    };
    verser(&e, [95, 85, 79, 70, 30].map(sudo).to_vec()).await;
    for (rang, attendus) in [(6, vec!["79", "85"]), (5, vec!["30"])] {
        let id = &v["logs"][rang]["id"];
        let v = e.get("alice", &format!("/logs?during={id}")).await.json();
        let programmes: Vec<&str> = v["logs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| l["details"]["programme"].as_str())
            .collect();
        assert_eq!(programmes, attendus, "{rang}");
    }
    let r = e.get("alice", "/logs?during=x").await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn adresse_bannie_puis_debannie_chez_cloudflare() {
    let panne = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let p = panne.clone();
    let faux = crate::testutil::faux(move |r| {
        if p.load(std::sync::atomic::Ordering::SeqCst) {
            let refus = json!({"success": false, "errors": [{"message": "Authentication error"}]});
            return (403, refus.to_string().into_bytes());
        }
        let resultat = match r.methode.as_str() {
            "GET" if r.query.contains("9.9.9.9") => {
                json!([{"id": "deja", "mode": "block", "configuration": {"value": "9.9.9.9"}}])
            }
            "GET" => json!([]),
            _ => json!({"id": "r1"}),
        };
        (
            200,
            json!({"success": true, "result": resultat})
                .to_string()
                .into_bytes(),
        )
    })
    .await;
    let url = faux.url.clone();
    let Some(e) = env_avec(|c| {
        c.cloudflare_url = url;
        c.cloudflare_zone = "z".into();
        c.cloudflare_jeton = "jeton-cf".into();
    })
    .await
    else {
        return;
    };
    let bannir = async |corps: Value| e.envoyer("alice", "POST", "/bans", &corps).await;
    verser(
        &e,
        vec![
            suivie("action", json!({"user": "admin"})),
            suivie(
                "connexion",
                json!({"genre": "LOGIN", "user": "admin", "ip": "1.1.1.1"}),
            ),
        ],
    )
    .await;
    let r = bannir(json!({"ip": "100.93.45.87"})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = bannir(json!({"ip": "1.1.1.1"})).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(faux.appels(), 0);

    let v = bannir(json!({"ip": "8.8.8.8", "reason": "robot"}))
        .await
        .json();
    assert_eq!(v["bans"][0]["applied"], false);
    assert_eq!(
        v["bans"][0]["error"],
        "Cloudflare refuse (403) : Authentication error"
    );
    panne.store(false, std::sync::atomic::Ordering::SeqCst);
    crate::bannis::synchroniser(&e.state).await.unwrap();
    let v = e.get("alice", "/bans").await.json();
    assert_eq!(
        (
            &v["bans"][0]["applied"],
            &v["bans"][0]["error"],
            &v["bans"][0]["by"]
        ),
        (&json!(true), &json!(""), &json!("sub-admin"))
    );
    let pose = faux
        .requetes()
        .into_iter()
        .find(|r| r.methode == "POST")
        .unwrap();
    assert_eq!(pose.chemin, "/zones/z/firewall/access_rules/rules");
    assert_eq!(pose.entete("authorization"), "Bearer jeton-cf");
    assert_eq!(
        pose.json()["configuration"],
        json!({"target": "ip", "value": "8.8.8.8"})
    );

    let v = bannir(json!({"ip": "1.1.1.1", "force": true})).await.json();
    assert_eq!(v["bans"].as_array().unwrap().len(), 2);
    bannir(json!({"ip": "9.9.9.9"})).await;
    let poses = faux
        .requetes()
        .iter()
        .filter(|r| r.methode == "POST")
        .count();
    assert_eq!(poses, 2, "une règle déjà là est reprise, pas doublée");

    let accorder = async |posees: Value| {
        let corps = json!({ "applied": posees });
        e.envoyer(JETON, "POST", "/internal/bans", &corps)
            .await
            .json()["bans"]
            .clone()
    };
    let voulues = json!(["8.8.8.8", "1.1.1.1", "9.9.9.9"]);
    assert_eq!(accorder(json!(["8.8.8.8", "5.5.5.5"])).await, voulues);
    let sur_le_vps = async || -> Vec<bool> {
        let v = e.get("alice", "/bans").await.json();
        let l = v["bans"].as_array().unwrap();
        l.iter().map(|b| b["vps"].as_bool().unwrap()).collect()
    };
    assert_eq!(sur_le_vps().await, [false, false, true]);
    accorder(json!([])).await;
    assert_eq!(sur_le_vps().await, [false; 3]);

    let r = e.appel(Some("alice"), "DELETE", "/bans?ip=9.9.9.9").await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let retiree = faux.requetes().pop().unwrap();
    assert_eq!(
        (retiree.methode.as_str(), retiree.chemin.as_str()),
        ("DELETE", "/zones/z/firewall/access_rules/rules/deja")
    );
    let r = e.appel(Some("alice"), "DELETE", "/bans?ip=9.9.9.9").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(
        e.get("alice", "/bans").await.json()["bans"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn failles_remplacees_a_chaque_analyse() {
    let Some(e) = env().await else { return };
    let faille = |id: &str, severity: &str| json!({"id": id, "package": "openssl", "version": "3.0", "fixed": "3.1", "severity": severity, "title": "t"});
    let analyse = |l: Vec<Value>| json!({"element": "image sablier", "flaws": l});
    let r = e
        .envoyer(
            "jeton-analyse",
            "POST",
            "/analyses",
            &analyse(vec![faille("CVE-1", "LOW")]),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    for l in [
        vec![
            faille("CVE-1", "HIGH"),
            faille("CVE-1", "HIGH"),
            faille("CVE-2", "CRITICAL"),
        ],
        vec![faille("CVE-2", "CRITICAL"), faille("CVE-3", "HIGH")],
    ] {
        let r = e
            .envoyer("jeton-analyse", "POST", "/analyses", &analyse(l))
            .await;
        assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    }
    let v = e.get("alice", "/flaws").await.json();
    let ids: Vec<&str> = v["flaws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["CVE-2", "CVE-3"]);
    assert_eq!(v["flaws"][0]["elements"], json!(["image sablier"]));
    assert_eq!(v["elements"][0]["stale"], false);
    assert_eq!(
        regles_vues(&e).await,
        [(
            "flaw".to_string(),
            "image sablier".to_string(),
            String::new()
        )]
    );
    let r = e
        .envoyer("jeton-analyse", "POST", "/analyses", &analyse(vec![]))
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(e.get("alice", "/flaws").await.json()["flaws"], json!([]));
}

#[tokio::test]
async fn une_alerte_part_une_fois_et_attend_estompe() {
    let ouvert = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let o = ouvert.clone();
    let estompe = crate::testutil::faux(move |_| {
        (
            if o.load(std::sync::atomic::Ordering::SeqCst) {
                200
            } else {
                503
            },
            b"{}".to_vec(),
        )
    })
    .await;
    let url = estompe.url.clone();
    let Some(e) = env_avec(|c| c.estompe_url = url).await else {
        return;
    };
    let mut lot: Vec<Value> = (0..20)
        .map(|i| requete("regie", 404, &format!("/wp-{i}"), "7.7.7.7"))
        .collect();
    lot.push(suivie("action", json!({"user": "admin-1"})));
    lot.push(suivie(
        "connexion",
        json!({"genre": "REMOVE_TOTP", "user": "admin-1"}),
    ));
    verser(&e, lot).await;
    assert_eq!(regles_vues(&e).await.len(), 2);
    assert!(alertes::envoyer(&e.state).await.is_err());
    ouvert.store(true, std::sync::atomic::Ordering::SeqCst);
    alertes::envoyer(&e.state).await.unwrap();
    alertes::envoyer(&e.state).await.unwrap();
    let r = estompe.requetes();
    assert_eq!(r.len(), 2);
    assert_eq!(r[1].entete("authorization"), "Bearer jeton-journaux");
    let corps = r[1].json();
    assert_eq!(corps["accounts"], json!(["admin-1"]));
    let texte = corps["text"].as_str().unwrap();
    assert!(
        texte.contains("Moyen de connexion changé pour admin-1"),
        "{texte}"
    );
    assert!(
        !texte.contains("7.7.7.7"),
        "une recherche de pages n'alerte pas : {texte}"
    );
}
