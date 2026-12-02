use std::time::Duration as Attente;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use chrono::{DateTime, Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{
    Cible, Ligne, collecter,
    depot::{self, NS},
    http::{filtres, instant},
    tour,
};
use crate::{
    moteur::{Conteneur, Etat, Flux, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Labels},
    testutil::{Env, env, env_avec},
};

const SECRET: &str = "s3cr3t-redis-tres-long";

async fn avec_web(e: &Env) {
    let r = e
        .post("admin", "/services", json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.0.0", "origin": {"project": "plbls", "service": "web"}}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
}

fn t0() -> DateTime<Utc> {
    Utc::now() - Duration::hours(1)
}

async fn collecte(e: &Env, nom: &str) {
    let c = e.moteur.conteneur(nom).unwrap();
    e.moteur.regler_etat(nom, Etat::Arrete);
    collecter(
        &e.state,
        &Cible {
            id: c.id,
            nom: nom.into(),
            service: "web".into(),
        },
    )
    .await;
}

async fn compter(e: &Env) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM journaux_lignes")
        .fetch_one(e.state.base())
        .await
        .unwrap()
}

fn messages(v: &Value) -> Vec<String> {
    v["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["message"].as_str().unwrap().to_string())
        .collect()
}

async fn ecrire_jeu(e: &Env) -> DateTime<Utc> {
    let t = t0();
    let m = &e.moteur;
    m.ecrire_journal_le("quai-web", t, Flux::Sortie, r#"{"timestamp":"x","level":"INFO","fields":{"message":"démarrage","port":8080},"target":"web"}"#);
    m.ecrire_journal_le("quai-web", t + Duration::seconds(1), Flux::Sortie, "\u{1b}[2m2026-12-02T06:29:06.123456Z\u{1b}[0m \u{1b}[33m WARN\u{1b}[0m web: Lenteur Détectée");
    m.ecrire_journal_le(
        "quai-web",
        t + Duration::seconds(2),
        Flux::Erreur,
        "ERROR connexion refusée",
    );
    m.ecrire_journal_le(
        "quai-web",
        t + Duration::seconds(3),
        Flux::Sortie,
        "GET /healthz 200",
    );
    m.ecrire_journal_le(
        "quai-web",
        t + Duration::seconds(4),
        Flux::Sortie,
        r#"{"level":"DEBUG","fields":{"message":"ok"}}"#,
    );
    t
}

#[tokio::test]
async fn lignes_filtrees_cherchees_et_paginees() {
    let e = env().await;
    avec_web(&e).await;
    let t = ecrire_jeu(&e).await;
    collecte(&e, "quai-web").await;
    let r = e.get("lecteur", "/services/web/logs").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(
        messages(&v),
        [
            "ok",
            "GET /healthz 200",
            "ERROR connexion refusée",
            "2026-12-02T06:29:06.123456Z  WARN web: Lenteur Détectée",
            "démarrage"
        ]
    );
    let premiere = &v["lines"][4];
    assert_eq!(premiere["level"], "info");
    assert_eq!(premiere["container"], "quai-web");
    assert_eq!(premiere["stream"], "stdout");
    assert_eq!(premiere["fields"], json!({"port": 8080, "target": "web"}));
    assert_eq!(
        premiere["t"],
        t.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
    );
    assert!(premiere["raw"].as_str().unwrap().starts_with('{'));
    assert_eq!(v["lines"][2]["stream"], "stderr");
    assert_eq!(v["lines"][2]["level"], "error");
    assert!(v["lines"][1].get("level").is_none());
    assert_eq!(
        v["retention"],
        json!({"max_lines": 50_000, "days": 7, "custom": false})
    );
    assert!(v["next"].is_null());

    let v = e
        .get("lecteur", "/services/web/logs?level=warn")
        .await
        .json();
    assert_eq!(v["lines"].as_array().unwrap().len(), 2, "{v}");
    let v = e
        .get("lecteur", "/services/web/logs?q=lenteur%20d%C3%A9tect")
        .await
        .json();
    assert_eq!(v["lines"].as_array().unwrap().len(), 1, "{v}");
    let v = e.get("lecteur", "/services/web/logs?q=OK").await.json();
    assert_eq!(messages(&v), ["ok"]);
    let v = e
        .get("lecteur", "/services/web/logs?q=%22port%22")
        .await
        .json();
    assert_eq!(messages(&v), ["démarrage"]);
    let v = e.get("lecteur", "/services/web/logs?q=50%25").await.json();
    assert!(messages(&v).is_empty());
    let v = e
        .get("lecteur", "/services/web/logs?container=autre")
        .await
        .json();
    assert!(messages(&v).is_empty());
    let v = e
        .get(
            "lecteur",
            "/services/web/logs?container=quai-web&level=error",
        )
        .await
        .json();
    assert_eq!(messages(&v), ["ERROR connexion refusée"]);
    let depuis = (t + Duration::seconds(3)).timestamp();
    let v = e
        .get("lecteur", &format!("/services/web/logs?since={depuis}"))
        .await
        .json();
    assert_eq!(messages(&v), ["ok", "GET /healthz 200"]);

    let v = e.get("lecteur", "/services/web/logs?limit=2").await.json();
    assert_eq!(messages(&v), ["ok", "GET /healthz 200"]);
    let suivant = v["next"].as_str().unwrap().to_string();
    let v = e
        .get(
            "lecteur",
            &format!("/services/web/logs?limit=2&before={suivant}"),
        )
        .await
        .json();
    assert_eq!(v["lines"].as_array().unwrap().len(), 2);
    assert_eq!(v["lines"][0]["stream"], "stderr");
    let suivant = v["next"].as_str().unwrap().to_string();
    let v = e
        .get(
            "lecteur",
            &format!("/services/web/logs?limit=2&before={suivant}"),
        )
        .await
        .json();
    assert_eq!(messages(&v), ["démarrage"]);
    assert!(v["next"].is_null());

    for q in ["level=bavard", "since=hier", "before=x", "limit=-1"] {
        let r = e.get("lecteur", &format!("/services/web/logs?{q}")).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{q}");
    }
    assert_eq!(
        e.get("lecteur", "/services/absent/logs").await.statut,
        StatusCode::NOT_FOUND
    );
}

#[test]
fn dates_et_filtres_lus() {
    let maintenant = 1_000_000;
    assert_eq!(instant("90", "since", maintenant).unwrap(), 90 * NS);
    assert_eq!(
        instant("15m", "since", maintenant).unwrap(),
        (maintenant - 900) * NS
    );
    assert_eq!(
        instant("1970-01-01T00:00:01.5Z", "since", maintenant).unwrap(),
        NS + NS / 2
    );
    assert!(instant("15x", "since", maintenant).is_err());
    let f = filtres(&[("q".to_string(), "  ".to_string())].into()).unwrap();
    assert!(f.texte.is_none());
    let l = Ligne {
        id: 1,
        service: "web".into(),
        conteneur: "a".repeat(64),
        nom: "quai-web".into(),
        t: 10,
        flux: Flux::Sortie,
        niveau: None,
        texte: "Bonjour".into(),
    };
    let mut f = depot::Filtres {
        texte: Some("BONJ".into()),
        conteneur: Some("a".repeat(12)),
        ..Default::default()
    };
    assert!(f.retient(&l));
    f.niveau = Some(super::analyse::Niveau::Info);
    assert!(!f.retient(&l));
}

#[tokio::test]
async fn reprise_depuis_le_curseur_sans_doublon() {
    let e = env().await;
    avec_web(&e).await;
    let t = t0();
    for i in 0..3 {
        e.moteur
            .ecrire_journal_le("quai-web", t, Flux::Sortie, &format!("même instant {i}"));
    }
    collecte(&e, "quai-web").await;
    assert_eq!(compter(&e).await, 3);
    collecte(&e, "quai-web").await;
    assert_eq!(compter(&e).await, 3, "rien de nouveau, rien de plus");
    e.moteur
        .ecrire_journal_le("quai-web", t, Flux::Sortie, "même instant 3");
    e.moteur.ecrire_journal_le(
        "quai-web",
        t + Duration::milliseconds(1),
        Flux::Sortie,
        "après",
    );
    collecte(&e, "quai-web").await;
    let v = e.get("lecteur", "/services/web/logs").await.json();
    assert_eq!(
        messages(&v),
        [
            "après",
            "même instant 3",
            "même instant 2",
            "même instant 1",
            "même instant 0"
        ]
    );
    let c = e.moteur.conteneur("quai-web").unwrap();
    assert_eq!(
        depot::curseur(e.state.base(), &c.id).await.unwrap(),
        Some((
            (t + Duration::milliseconds(1))
                .timestamp_nanos_opt()
                .unwrap(),
            1
        ))
    );
}

#[tokio::test]
async fn retention_plafonnee_par_service_et_purge_par_age() {
    let e = env_avec(|c| c.logs_lignes_max = 5).await;
    avec_web(&e).await;
    let t = Utc::now() - Duration::days(3);
    for i in 0..8 {
        e.moteur.ecrire_journal_le(
            "quai-web",
            t + Duration::seconds(i),
            Flux::Sortie,
            &format!("ligne {i}"),
        );
    }
    e.moteur.ecrire_journal_le(
        "quai-web",
        Utc::now() - Duration::days(9),
        Flux::Sortie,
        "trop vieille",
    );
    collecte(&e, "quai-web").await;
    assert_eq!(
        compter(&e).await,
        8,
        "plus vieille que la rétention : ignorée"
    );
    super::purger(&e.state).await;
    let v = e.get("lecteur", "/services/web/logs").await.json();
    assert_eq!(
        messages(&v),
        ["ligne 7", "ligne 6", "ligne 5", "ligne 4", "ligne 3"]
    );
    assert_eq!(v["retention"]["max_lines"], 5);

    for corps in [
        json!({"days": 0}),
        json!({"max_lines": 10}),
        json!({"jours": 3}),
    ] {
        let r = e
            .put("admin", "/services/web/logs/retention", corps.clone())
            .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    let r = e
        .put("admin", "/services/web/logs/retention", json!({"days": 2}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        r.json()["retention"],
        json!({"max_lines": 5, "days": 2, "custom": true})
    );
    assert_eq!(compter(&e).await, 0, "lignes de 3 jours purgées aussitôt");
    let journal = e.get("lecteur", "/audit?target=service:web").await.json();
    assert_eq!(journal["entries"][0]["action"], "logs.retention");
    assert_eq!(
        e.put("admin", "/services/absent/logs/retention", json!({}))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .put(
            "admin",
            "/services/web/logs/retention",
            json!({"days": null}),
        )
        .await;
    assert_eq!(r.json()["retention"]["custom"], false);
    e.moteur
        .ecrire_journal_le("quai-web", Utc::now(), Flux::Sortie, "orpheline");
    collecte(&e, "quai-web").await;
    assert_eq!(compter(&e).await, 1);
    assert_eq!(
        e.delete("admin", "/services/web").await.statut,
        StatusCode::NO_CONTENT
    );
    super::purger(&e.state).await;
    assert_eq!(compter(&e).await, 0, "service supprimé : ses lignes aussi");
}

#[tokio::test]
async fn secret_du_coffre_ni_stocke_ni_rendu() {
    let e = env().await;
    avec_web(&e).await;
    let collage = format!("REDIS_PASSWORD=\"{SECRET}\"\n");
    for (chemin, corps) in [
        ("/vault/import", json!({"scope": "commun", "text": collage})),
        ("/vault/draft/apply", json!({})),
    ] {
        let r = e.post("admin", chemin, corps).await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    }
    e.moteur.ecrire_journal_le(
        "quai-web",
        t0(),
        Flux::Sortie,
        &format!("connexion redis://:{SECRET}@redis:6379"),
    );
    e.moteur.ecrire_journal_le(
        "quai-web",
        t0() + Duration::seconds(1),
        Flux::Sortie,
        &format!(r#"{{"level":"INFO","fields":{{"message":"mdp {SECRET}"}}}}"#),
    );
    collecte(&e, "quai-web").await;
    let stockes: Vec<String> = sqlx::query_scalar("SELECT texte FROM journaux_lignes")
        .fetch_all(e.state.base())
        .await
        .unwrap();
    assert_eq!(stockes.len(), 2);
    assert!(stockes.iter().all(|t| !t.contains(SECRET)), "{stockes:?}");
    assert!(stockes[0].contains("${REDIS_PASSWORD}"), "{stockes:?}");
    let c = e.moteur.conteneur("quai-web").unwrap();
    let mut avant = vec![Ligne {
        id: 0,
        service: "web".into(),
        conteneur: c.id.clone(),
        nom: "quai-web".into(),
        t: Utc::now().timestamp_nanos_opt().unwrap(),
        flux: Flux::Sortie,
        niveau: None,
        texte: format!("écrite avant le secret : {SECRET}"),
    }];
    depot::ajouter(e.state.base(), &mut avant, (&c.id, "web", 0, 0))
        .await
        .unwrap();
    let r = e.get("lecteur", "/services/web/logs").await;
    assert!(!r.texte().contains(SECRET), "{}", r.texte());
    let v = r.json();
    assert_eq!(
        messages(&v),
        [
            "écrite avant le secret : ${REDIS_PASSWORD}",
            "mdp ${REDIS_PASSWORD}",
            "connexion redis://:${REDIS_PASSWORD}@redis:6379"
        ]
    );
    let v = e
        .get("lecteur", &format!("/services/web/logs?q={SECRET}"))
        .await
        .json();
    assert_eq!(
        v["lines"].as_array().unwrap().len(),
        1,
        "seule la ligne écrite en base sans masque est trouvée, et rendue masquée"
    );
    assert!(!v.to_string().contains(SECRET));
}

async fn lire_jusqua(corps: &mut Body, texte: &mut String, fini: impl Fn(&str) -> bool) {
    tokio::time::timeout(Attente::from_secs(10), async {
        while !fini(texte) {
            let f = corps.frame().await.expect("flux ouvert").expect("trame");
            if let Ok(d) = f.into_data() {
                texte.push_str(&String::from_utf8_lossy(&d));
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("attendu dans le flux SSE, reçu : {texte}"));
}

async fn ouvrir(e: &Env, chemin: &str) -> Body {
    let r = e
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(chemin)
                .header("authorization", "Bearer lecteur")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["content-type"], "text/event-stream");
    r.into_body()
}

#[tokio::test]
async fn collecte_en_fond_et_suivi_en_direct() {
    let e = env().await;
    avec_web(&e).await;
    let origine = Conteneur {
        id: "d".repeat(64),
        nom: "plbls-web-1".into(),
        image: "ghcr.io/plblsfr/web:0.9".into(),
        etat: Etat::EnCours,
        statut: "Up".into(),
        sante: None,
        cree: 0,
        labels: Labels::from([
            (LABEL_PROJET_COMPOSE.to_string(), "plbls".to_string()),
            (LABEL_SERVICE_COMPOSE.to_string(), "web".to_string()),
        ]),
        reseaux: vec![],
        montages: vec![],
        ports: vec![],
    };
    e.moteur.ajouter_conteneur(origine);
    e.moteur
        .ecrire_journal_le("quai-web", t0(), Flux::Sortie, "INFO historique");
    tour(&e.state).await;
    assert_eq!(e.state.journaux().suivis().len(), 2);
    let mut corps = ouvrir(&e, "/services/web/logs/stream?level=info").await;
    let mut texte = String::new();
    lire_jusqua(&mut corps, &mut texte, |t| t.contains("historique")).await;
    e.moteur.ecrire_journal_le(
        "plbls-web-1",
        Utc::now(),
        Flux::Erreur,
        "WARN depuis Dokploy",
    );
    e.moteur
        .ecrire_journal_le("quai-web", Utc::now(), Flux::Sortie, "DEBUG filtrée");
    e.moteur
        .ecrire_journal_le("quai-web", Utc::now(), Flux::Sortie, "ERROR en direct");
    lire_jusqua(&mut corps, &mut texte, |t| {
        t.contains("en direct") && t.contains("Dokploy")
    })
    .await;
    assert!(texte.contains("event: line"), "{texte}");
    assert!(texte.contains(r#""container":"plbls-web-1""#), "{texte}");
    assert!(!texte.contains("filtrée"), "{texte}");
    let v = e.get("lecteur", "/services/web/logs").await.json();
    assert_eq!(v["lines"].as_array().unwrap().len(), 4, "{v}");

    e.moteur.regler_etat("plbls-web-1", Etat::Arrete);
    tokio::time::sleep(Attente::from_millis(50)).await;
    tour(&e.state).await;
    assert_eq!(
        e.state.journaux().suivis().len(),
        1,
        "conteneur arrêté : plus suivi"
    );

    let dernier = v["lines"][0]["id"].as_i64().unwrap();
    let r = e
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/services/web/logs/stream")
                .header("authorization", "Bearer lecteur")
                .header("last-event-id", (dernier - 1).to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mut corps = r.into_body();
    let mut texte = String::new();
    lire_jusqua(&mut corps, &mut texte, |t| t.contains("en direct")).await;
    assert!(
        !texte.contains("historique"),
        "reprise après Last-Event-ID : {texte}"
    );
}

#[tokio::test]
async fn debit_du_direct_limite() {
    let e = env().await;
    avec_web(&e).await;
    tour(&e.state).await;
    let mut corps = ouvrir(&e, "/services/web/logs/stream?tail=0").await;
    let maintenant = Utc::now();
    for i in 0..250 {
        e.moteur.ecrire_journal_le(
            "quai-web",
            maintenant + Duration::microseconds(i),
            Flux::Sortie,
            &format!("rafale {i}"),
        );
    }
    let mut texte = String::new();
    lire_jusqua(&mut corps, &mut texte, |t| {
        t.matches("event: line").count() >= 200
    })
    .await;
    let _ = tokio::time::timeout(Attente::from_millis(1100), async {
        while let Some(Ok(f)) = corps.frame().await {
            if let Ok(d) = f.into_data() {
                texte.push_str(&String::from_utf8_lossy(&d));
            }
        }
    })
    .await;
    assert_eq!(texte.matches("event: line").count(), 200, "{texte}");
    e.moteur
        .ecrire_journal_le("quai-web", Utc::now(), Flux::Sortie, "après la rafale");
    lire_jusqua(&mut corps, &mut texte, |t| t.contains("après la rafale")).await;
    assert_eq!(texte.matches("event: line").count(), 201, "{texte}");
    assert!(
        texte.contains("event: dropped\ndata: {\"count\":50}"),
        "{texte}"
    );
    assert_eq!(compter(&e).await, 251, "toutes gardées en base");
}
