use axum::http::StatusCode;
use chrono::{SecondsFormat, TimeDelta, Utc};
use serde_json::{Value, json};

use crate::{
    anomalies,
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
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table() {
        if !matches!(route.garde, Garde::Droit(_)) {
            continue;
        }
        protegees += 1;
        for (qui, attendu) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some("invalide"), StatusCode::UNAUTHORIZED),
            (Some(JETON), StatusCode::FORBIDDEN),
            (Some("personne"), StatusCode::FORBIDDEN),
        ] {
            let r = appel_sur(&e.app, qui, route.methode.as_str(), route.chemin).await;
            assert_eq!(r.statut, attendu, "{} {qui:?}", route.chemin);
        }
    }
    assert_eq!(protegees, 2);
    let moi = e.get("alice", "/me").await;
    assert_eq!(moi.json()["permissions"]["admin"], true);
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
        requete("griffon", 200, "/notes/1", "1.1.1.1"),
        requete("griffon", 500, "/notes/100%", "2.2.2.2"),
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
        ("source=griffon", 2),
        ("level=ERROR", 1),
        ("level=WARN", 2),
        ("ip=1.1.1.1", 1),
        ("user=sub-1", 2),
        ("request=r1&source=griffon", 2),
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
    lot.extend((0..9).map(|_| requete("griffon", 502, "/notes", "9.9.9.9")));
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
    let griffon = services.iter().find(|s| s["source"] == "griffon").unwrap();
    assert_eq!(
        (&griffon["requests"], &griffon["errors"]),
        (&json!(9), &json!(9))
    );
    assert_eq!(griffon["p95_ms"], 12.5);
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
    let lot = [200, 500].map(|s| requete("griffon", s, "/notes", "1.1.1.1"));
    verser(&e, lot.to_vec()).await;
    assert_eq!(journaux::purger(e.state.pool()).await.unwrap(), 0);
    for (jours, attendu) in [(8, 1), (31, 1)] {
        sqlx::query("UPDATE lignes SET le = $1")
            .bind(Utc::now() - TimeDelta::days(jours))
            .execute(e.state.pool())
            .await
            .unwrap();
        assert_eq!(journaux::purger(e.state.pool()).await.unwrap(), attendu);
    }
}
