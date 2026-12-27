use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    garde::Garde,
    mesures, routes,
    testutil::{appel_sur, env, env_avec},
};

fn mesure(pi: Value, sdb: Value, libre: i64) -> Value {
    json!({
        "horodatage": "2026-12-27T06:43:00+01:00",
        "pi": {"temperatureC": pi, "bridage": "0x0", "chargeCpu": 0.35, "ramUtiliseePct": 21, "uptimeS": 86400},
        "disques": [{"nom": "sdb", "temperatureC": sdb, "smartOk": true, "secteursReallouees": 0, "secteursEnAttente": 0}],
        "volume": {"totalOctets": 4_000_000_000_000_i64, "libreOctets": libre, "erreursBtrfs": 0},
        "onduleur": {"etat": "OL", "batteriePct": 99, "autonomieS": 3880}
    })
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
            (Some("jeton-nas"), StatusCode::FORBIDDEN),
            (Some("personne"), StatusCode::FORBIDDEN),
        ] {
            let r = appel_sur(&e.app, qui, route.methode.as_str(), route.chemin).await;
            assert_eq!(r.statut, attendu, "{} {qui:?}", route.chemin);
        }
    }
    assert_eq!(protegees, 2);
    let moi = e.get("personne", "/me").await;
    assert_eq!(moi.json()["permissions"]["admin"], false);
    let moi = e.get("alice", "/me").await;
    assert_eq!(moi.json()["permissions"]["admin"], true);
}

#[tokio::test]
async fn jeton_du_nas_exige_et_corps_valide() {
    let Some(e) = env().await else { return };
    let corps = mesure(json!(44.8), json!(36), 10);
    for qui in ["alice", "jeton-na", "jeton-nas2"] {
        let r = e.envoyer(qui, "POST", "/measurements", &corps).await;
        assert_eq!(r.statut, StatusCode::UNAUTHORIZED, "{qui}");
    }
    let r = e.appel(None, "POST", "/measurements").await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
    let r = e
        .envoyer("jeton-nas", "POST", "/measurements", &json!({"pi": {}}))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"], "invalid");
    let gros = json!({"x": "a".repeat(70_000)});
    let r = e.envoyer("jeton-nas", "POST", "/measurements", &gros).await;
    assert_eq!(r.statut, StatusCode::PAYLOAD_TOO_LARGE);
    let r = e.get("alice", "/latest").await;
    assert_eq!(r.json()["measurement"], Value::Null);
}

#[tokio::test]
async fn sans_jeton_configure_la_route_est_coupee() {
    let Some(e) = env_avec(|c| c.jeton_nas.clear()).await else {
        return;
    };
    let corps = mesure(json!(44.8), json!(36), 10);
    let r = e.envoyer("", "POST", "/measurements", &corps).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn derniere_mesure_historique_et_purge() {
    let Some(e) = env().await else { return };
    for corps in [
        mesure(json!(44.8), json!(36), 3_870_000_000_000),
        mesure(json!(61), Value::Null, 3_860_000_000_000),
    ] {
        let r = e
            .envoyer("jeton-nas", "POST", "/measurements", &corps)
            .await;
        assert_eq!(r.statut, StatusCode::NO_CONTENT);
    }
    let v = e.get("alice", "/latest").await.json();
    assert_eq!(v["measurement"]["pi"]["temperatureC"], json!(61.0));
    assert_eq!(v["measurement"]["disques"][0]["temperatureC"], Value::Null);
    assert!(v["age"].as_i64().unwrap() < 60);

    let vieillir = |quand: &'static str| {
        let pool = e.state.pool().clone();
        async move {
            sqlx::query(quand).execute(&pool).await.unwrap();
        }
    };
    vieillir("UPDATE mesures SET recue_le = date_trunc('hour', now()) - interval '2 days'").await;
    let jour = e.get("alice", "/history?period=24h").await.json();
    assert_eq!(jour["points"], json!([]));
    let mois = e.get("alice", "/history?period=30d").await.json();
    assert_eq!(mois["points"].as_array().unwrap().len(), 1);
    let point = &mois["points"][0];
    assert_eq!(point["pi"], json!(61.0));
    assert_eq!(point["disks"]["sdb"].as_f64(), Some(36.0));
    assert_eq!(point["free"], json!(3_860_000_000_000_i64));
    let r = e.get("alice", "/history?period=1y").await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);

    assert_eq!(mesures::purger(e.state.pool()).await.unwrap(), 0);
    vieillir("UPDATE mesures SET recue_le = now() - interval '31 days'").await;
    assert_eq!(mesures::purger(e.state.pool()).await.unwrap(), 2);
}
