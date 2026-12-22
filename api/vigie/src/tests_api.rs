use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    garde::Garde,
    routes,
    sondes::{Sonde, a_verifier, enregistrer, sonder, verifier},
    testutil::{Env, appel_sur, env, faux, requete},
};

fn saisie(cible: &str) -> Value {
    json!({
        "name": "Site", "group": "Web", "kind": "http", "target": cible,
        "interval_s": 60, "timeout_s": 5, "public": true, "active": true,
    })
}

async fn creer(e: &Env, v: &Value) -> Value {
    let r = e.envoyer("alice", "POST", "/api/monitors", v).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    r.json()
}

async fn statut(e: &Env) -> Value {
    *e.state.statut().lock().await = None;
    e.appel(None, "GET", "/api/status").await.json()
}

fn sonde(genre: &str, cible: &str) -> Sonde {
    Sonde {
        id: 1,
        genre: genre.into(),
        cible: cible.into(),
        statut_attendu: None,
        texte_attendu: None,
        delai: 2,
    }
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table() {
        let chemin = route.chemin.replace("{id}", "1");
        let m = route.methode.as_str();
        if !matches!(route.garde, Garde::Droit(_)) {
            continue;
        }
        protegees += 1;
        for (qui, attendu) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some("invalide"), StatusCode::UNAUTHORIZED),
            (Some("personne"), StatusCode::FORBIDDEN),
        ] {
            let r = appel_sur(&e.app, qui, m, &chemin).await;
            assert_eq!(r.statut, attendu, "{m} {chemin} {qui:?}");
        }
    }
    assert_eq!(protegees, 4);
    let moi = e.get("personne", "/api/me").await;
    assert_eq!(moi.json()["permissions"]["admin"], false);
    assert_eq!(
        e.get("alice", "/api/me").await.json()["permissions"]["admin"],
        true
    );
}

#[tokio::test]
async fn ecriture_par_cookie_seulement_depuis_le_site() {
    let Some(e) = env().await else { return };
    for (origine, attendu) in [
        ("https://ailleurs.fr", StatusCode::FORBIDDEN),
        ("https://status.plbls.fr", StatusCode::CREATED),
    ] {
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/monitors")
            .header("cookie", "__Secure-plbls_sid=alice")
            .header("origin", origine)
            .body(saisie("https://plbls.fr").to_string().into())
            .unwrap();
        assert_eq!(requete(&e.app, req).await.statut, attendu, "{origine}");
    }
}

#[tokio::test]
async fn cycle_de_vie_d_une_surveillance() {
    let Some(e) = env().await else { return };
    let m = creer(&e, &saisie("https://plbls.fr")).await;
    assert_eq!(m["state"], "pending");
    let chemin = format!("/api/monitors/{}", m["id"]);
    let mut v = saisie("https://plbls.fr");
    v["name"] = json!("Accueil");
    v["active"] = json!(false);
    let r = e.envoyer("alice", "PUT", &chemin, &v).await;
    assert_eq!(r.json()["name"], "Accueil");
    assert_eq!(r.json()["state"], "paused");
    assert!(a_verifier(e.state.pool()).await.unwrap().is_empty());
    v["interval_s"] = json!(1);
    let r = e.envoyer("alice", "PUT", &chemin, &v).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert_eq!(
        e.appel(Some("alice"), "DELETE", &chemin).await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.appel(Some("alice"), "DELETE", &chemin).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(e.get("alice", "/api/monitors").await.json(), json!([]));
}

#[tokio::test]
async fn page_publique_sans_cible_ni_erreur_ni_surveillance_privee() {
    let Some(e) = env().await else { return };
    let mut privee = saisie("http://interne:8080/secret");
    privee["name"] = json!("Interne");
    privee["public"] = json!(false);
    creer(&e, &privee).await;
    creer(&e, &saisie("http://cible-cachee:1/")).await;
    for s in a_verifier(e.state.pool()).await.unwrap() {
        let r = Err("cause-cachee".to_string());
        enregistrer(e.state.pool(), &s, &r).await.unwrap();
        enregistrer(e.state.pool(), &s, &r).await.unwrap();
    }
    let r = e.appel(None, "GET", "/api/status").await;
    let v = r.json();
    assert_eq!(v["monitors"].as_array().unwrap().len(), 1);
    assert_eq!(v["incidents"].as_array().unwrap().len(), 1);
    assert_eq!(v["monitors"][0]["name"], "Site");
    for interdit in ["Interne", "secret", "cible-cachee", "cause-cachee"] {
        assert!(!r.texte().contains(interdit), "{interdit}");
    }
}

#[tokio::test]
async fn panne_apres_deux_echecs_puis_retour() {
    let Some(e) = env().await else { return };
    creer(&e, &saisie("https://plbls.fr")).await;
    let pool = e.state.pool();
    let s = a_verifier(pool).await.unwrap().remove(0);
    assert!(a_verifier(pool).await.unwrap().is_empty(), "déjà réservée");
    let echec = || Err::<i32, _>("réponse HTTP 500".to_string());

    enregistrer(pool, &s, &Ok(40)).await.unwrap();
    enregistrer(pool, &s, &echec()).await.unwrap();
    let v = statut(&e).await;
    assert_eq!(v["monitors"][0]["state"], "up");
    assert_eq!(v["incidents"], json!([]));

    enregistrer(pool, &s, &echec()).await.unwrap();
    enregistrer(pool, &s, &echec()).await.unwrap();
    let v = statut(&e).await;
    assert_eq!(v["monitors"][0]["state"], "down");
    assert_eq!(v["incidents"].as_array().unwrap().len(), 1);
    assert_eq!(v["incidents"][0]["ended_at"], Value::Null);
    assert_eq!(v["incidents"][0]["started_at"], v["monitors"][0]["since"]);

    enregistrer(pool, &s, &Ok(60)).await.unwrap();
    let v = statut(&e).await;
    assert_eq!(v["monitors"][0]["state"], "up");
    assert!(v["incidents"][0]["ended_at"].is_string());
    let jour = &v["monitors"][0]["days"][0];
    assert_eq!((&jour["total"], &jour["ok"]), (&json!(5), &json!(2)));
    assert_eq!(jour["latency_ms"], 50);
    assert_eq!(jour["date"], v["today"]);
}

#[tokio::test]
async fn changer_la_cible_ferme_l_incident_et_ignore_la_sonde_en_cours() {
    let Some(e) = env().await else { return };
    let m = creer(&e, &saisie("https://ancienne.fr")).await;
    let pool = e.state.pool();
    let s = a_verifier(pool).await.unwrap().remove(0);
    let echec = Err("x".to_string());
    enregistrer(pool, &s, &echec).await.unwrap();
    enregistrer(pool, &s, &echec).await.unwrap();
    let chemin = format!("/api/monitors/{}", m["id"]);
    let r = e
        .envoyer("alice", "PUT", &chemin, &saisie("https://nouvelle.fr"))
        .await;
    assert_eq!(r.json()["state"], "pending");
    enregistrer(pool, &s, &echec).await.unwrap();
    let v = statut(&e).await;
    assert_eq!(v["monitors"][0]["state"], "pending");
    assert!(v["incidents"][0]["ended_at"].is_string());
    assert_eq!(
        a_verifier(pool).await.unwrap().len(),
        1,
        "revérifiée tout de suite"
    );
}

#[tokio::test]
async fn changer_le_code_attendu_ignore_la_sonde_en_cours() {
    let Some(e) = env().await else { return };
    let m = creer(&e, &saisie("https://plbls.fr")).await;
    let pool = e.state.pool();
    let ancienne = a_verifier(pool).await.unwrap().remove(0);
    let mut v = saisie("https://plbls.fr");
    v["expected_status"] = json!(401);
    let chemin = format!("/api/monitors/{}", m["id"]);
    e.envoyer("alice", "PUT", &chemin, &v).await;
    let echec = Err("réponse HTTP 401".to_string());
    enregistrer(pool, &ancienne, &echec).await.unwrap();
    let l = e.get("alice", "/api/monitors").await.json();
    assert_eq!(l[0]["checked_at"], Value::Null, "{l}");
}

#[tokio::test]
async fn redirection_attendue_non_suivie() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut s = sonde("http", &format!("http://{}/", l.local_addr().unwrap()));
    s.statut_attendu = Some(301);
    tokio::spawn(async move {
        let (mut c, _) = l.accept().await.unwrap();
        assert!(c.read(&mut [0u8; 1024]).await.unwrap() > 0);
        c.write_all(
            b"HTTP/1.1 301 Moved\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\n\r\n",
        )
        .await
        .unwrap();
    });
    assert!(sonder(&s).await.is_ok());
}

#[tokio::test]
async fn verifier_enregistre_la_mesure() {
    let Some(e) = env().await else { return };
    let f = faux(|_| (200, b"bonjour".to_vec())).await;
    let mut v = saisie(&f.url);
    v["expected_text"] = json!("bonjour");
    creer(&e, &v).await;
    for s in a_verifier(e.state.pool()).await.unwrap() {
        verifier(&e.state, &s).await;
    }
    let l = e.get("alice", "/api/monitors").await.json();
    assert_eq!(l[0]["state"], "up", "{l}");
    assert!(l[0]["latency_ms"].is_i64());
    assert_eq!(l[0]["error"], Value::Null);
}

#[tokio::test]
async fn sonde_http() {
    let f = faux(|r| match r.chemin.as_str() {
        "/ok" => (200, b"tout va bien".to_vec()),
        "/refus" => (401, vec![]),
        _ => (500, vec![]),
    })
    .await;
    let s = |chemin: &str| sonde("http", &format!("{}{chemin}", f.url));
    assert!(sonder(&s("/ok")).await.is_ok());
    assert_eq!(sonder(&s("/panne")).await.unwrap_err(), "réponse HTTP 500");
    let mut refus = s("/refus");
    refus.statut_attendu = Some(401);
    assert!(sonder(&refus).await.is_ok());
    let mut texte = s("/ok");
    texte.texte_attendu = Some("va bien".into());
    assert!(sonder(&texte).await.is_ok());
    texte.texte_attendu = Some("absent".into());
    assert!(sonder(&texte).await.unwrap_err().contains("texte attendu"));
    let e = sonder(&sonde("http", "http://127.0.0.1:1/")).await;
    assert!(e.unwrap_err().starts_with("requête impossible"));
}

#[tokio::test]
async fn sonde_tcp_et_delai() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = l.local_addr().unwrap().to_string();
    assert!(sonder(&sonde("tcp", &adresse)).await.is_ok());
    let mut muet = sonde("http", &format!("http://{adresse}/"));
    muet.delai = 1;
    assert_eq!(sonder(&muet).await.unwrap_err(), "pas de réponse en 1 s");
    drop(l);
    let e = sonder(&sonde("tcp", &adresse)).await.unwrap_err();
    assert!(e.starts_with("connexion impossible"), "{e}");
}

#[tokio::test]
async fn front_servi_a_cote_de_l_api() {
    let Some(e) = env().await else { return };
    std::fs::write(e.dossier.path().join("index.html"), "<title>État</title>").unwrap();
    let r = e.appel(None, "GET", "/").await;
    assert!(r.texte().contains("État"));
    assert!(r.entetes.contains_key("content-security-policy"));
    let r = e.appel(None, "GET", "/api/inconnu").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"], "not_found");
    assert_eq!(
        e.appel(None, "GET", "/absent.js").await.statut,
        StatusCode::NOT_FOUND
    );
}
