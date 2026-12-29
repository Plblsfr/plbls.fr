use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::testutil::{EntetesFaux, Env, Requete, URL, env_avec};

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
    for chemin in ["/api/moi", "/api/attente", "/api/estompe/admin/users"] {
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
        "/api/estompe/admin/../me",
        "/api/aegis/v1/admin/roles",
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
        "/admin/acces/requests" => rend(&json!([{"id": "1"}])),
        "/admin/reports" => rend(&json!([{"id": "a"}, {"id": "b"}])),
        "/api/monitors" => rend(&json!([{"state": "up"}, {"state": "down"}])),
        _ => (500, vec![], vec![]),
    })
    .await
    else {
        return;
    };
    let v = e.get("root", "/api/attente").await.json();
    assert_eq!(
        (v["total"].as_u64(), &v["missing"]),
        (Some(4), &json!(["alerts"]))
    );
    assert_eq!(v["monitors"].as_array().unwrap().len(), 1);
    let r = e.get("root", "/api/attente/nombre").await;
    assert_eq!(r.json(), json!({"total": 4}));
    assert_eq!(r.entetes["access-control-allow-credentials"], "true");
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
    assert_eq!(
        noms,
        ["aegis", "security"],
        "Tanière ne se redéploie pas elle-même"
    );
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
    for faux in [json!([]), json!([["u3"]]), json!([["u1", "u1"]])] {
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
