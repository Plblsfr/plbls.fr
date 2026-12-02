use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU16, Ordering},
    },
    time::Duration as Attente,
};

use axum::{
    Router,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use chrono::{Datelike, Duration, Utc};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::{
    Attendu, Definition, EtatSonde, Methode, client, depot, jours_restants, sonder, tour,
    transition,
};
use crate::{
    alertes::Genre,
    metriques::GenreEvenement,
    proxy::tls::{Certificats, config_serveur, lire_paire},
    testutil::{Env, env},
};

struct Serveur {
    url: String,
    code: Arc<AtomicU16>,
    tache: tokio::task::JoinHandle<()>,
}

impl Drop for Serveur {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

async fn serveur() -> Serveur {
    let code = Arc::new(AtomicU16::new(200));
    let partage = code.clone();
    let app = Router::new()
        .route("/ok", get(|| async { "bonjour plbls" }))
        .route("/panne", get(|| async { StatusCode::SERVICE_UNAVAILABLE }))
        .route(
            "/lent",
            get(|| async {
                tokio::time::sleep(Attente::from_secs(5)).await;
                "trop tard"
            }),
        )
        .route(
            "/redirection",
            get(|| async { (StatusCode::FOUND, [(header::LOCATION, "/ok")]).into_response() }),
        )
        .route(
            "/bascule",
            get(move || {
                let c = partage.clone();
                async move { StatusCode::from_u16(c.load(Ordering::SeqCst)).unwrap() }
            }),
        );
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let tache = tokio::spawn(async move {
        axum::serve(l, app).await.ok();
    });
    Serveur { url, code, tache }
}

fn definition(url: String) -> Definition {
    let mut d = Definition::pour(url, None);
    d.timeout_ms = 1000;
    d
}

#[tokio::test]
async fn controles_http_sans_redirection() {
    let s = serveur().await;
    let c = client(&[], &[]);
    let r = sonder(&c, &definition(format!("{}/ok", s.url))).await;
    assert!(r.ok && r.code == Some(200) && r.erreur.is_none(), "{r:?}");
    assert!(r.cert_expire.is_none());

    let r = sonder(&c, &definition(format!("{}/panne", s.url))).await;
    assert_eq!((r.ok, r.code), (false, Some(503)));
    assert!(r.erreur.unwrap().contains("503"));

    let debut = std::time::Instant::now();
    let r = sonder(&c, &definition(format!("{}/lent", s.url))).await;
    assert!(!r.ok && r.code.is_none());
    assert_eq!(r.erreur.as_deref(), Some("délai dépassé (1000 ms)"));
    assert!(debut.elapsed() < Attente::from_secs(3));

    let mut d = definition(format!("{}/ok", s.url));
    d.keyword = Some("plbls".into());
    assert!(sonder(&c, &d).await.ok);
    d.keyword = Some("absent".into());
    let r = sonder(&c, &d).await;
    assert_eq!(r.erreur.as_deref(), Some("mot-clé absent de la réponse"));
    d.keyword = None;
    d.method = Methode::Head;
    assert!(sonder(&c, &d).await.ok);

    let mut d = definition(format!("{}/redirection", s.url));
    d.expected_status = "2xx".into();
    let r = sonder(&c, &d).await;
    assert_eq!((r.ok, r.code), (false, Some(302)), "redirection non suivie");
    d.expected_status = "302".into();
    assert!(sonder(&c, &d).await.ok);

    let r = sonder(&c, &definition("http://127.0.0.1:9/".into())).await;
    assert!(!r.ok && r.erreur.is_some());
}

#[test]
fn codes_attendus_transitions_et_jours() {
    let a = Attendu::lire(" 2xx, 301 ").unwrap();
    assert_eq!(a.texte(), "2xx,301");
    assert!(a.accepte(204) && a.accepte(301) && !a.accepte(302) && !a.accepte(500));
    for v in ["", "6xx", "99", "2xx,abc", "1000"] {
        assert!(Attendu::lire(v).is_err(), "{v}");
    }
    use EtatSonde::*;
    assert_eq!(transition(Inconnu, 0, true, 3), (Disponible, 0, None));
    assert_eq!(transition(Disponible, 0, false, 3), (Disponible, 1, None));
    assert_eq!(transition(Disponible, 1, false, 3), (Disponible, 2, None));
    assert_eq!(
        transition(Disponible, 2, false, 3),
        (EnEchec, 3, Some(GenreEvenement::SondeEnEchec))
    );
    assert_eq!(transition(EnEchec, 3, false, 3), (EnEchec, 4, None));
    assert_eq!(
        transition(EnEchec, 4, true, 3),
        (Disponible, 0, Some(GenreEvenement::SondeRetablie))
    );
    assert_eq!(
        transition(Inconnu, 0, false, 1),
        (EnEchec, 1, Some(GenreEvenement::SondeEnEchec))
    );
    assert_eq!(jours_restants(86_400 * 10 + 5, 0), 10);
    assert_eq!(jours_restants(86_400 - 1, 0), 0);
    assert_eq!(jours_restants(0, 1), -1);
}

async fn sonde_locale(e: &Env, url: String) -> i64 {
    let mut d = definition(url);
    d.interval_s = 30;
    depot::creer(e.state.base(), &d).await.unwrap().id
}

#[tokio::test]
async fn en_echec_apres_n_controles_puis_retablie() {
    let e = env().await;
    let s = serveur().await;
    let id = sonde_locale(&e, format!("{}/bascule", s.url)).await;
    let mut rx = e.state.surveillance().abonner();
    let t = Utc::now() - Duration::minutes(10);
    s.code.store(200, Ordering::SeqCst);
    assert!(tour(&e.state, t).await.is_empty());
    assert!(
        tour(&e.state, t + Duration::seconds(10)).await.is_empty(),
        "pas encore due"
    );
    s.code.store(500, Ordering::SeqCst);
    for i in 1..=2 {
        assert!(
            tour(&e.state, t + Duration::seconds(30 * i))
                .await
                .is_empty()
        );
    }
    let ev = tour(&e.state, t + Duration::seconds(90)).await;
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].genre, GenreEvenement::SondeEnEchec);
    assert_eq!(ev[0].cible, format!("probe:{id}"));
    assert!(ev[0].message.contains("500"), "{}", ev[0].message);
    assert_eq!(rx.try_recv().unwrap().genre, GenreEvenement::SondeEnEchec);
    assert!(tour(&e.state, t + Duration::seconds(120)).await.is_empty());
    s.code.store(204, Ordering::SeqCst);
    let ev = tour(&e.state, t + Duration::seconds(150)).await;
    assert_eq!(ev[0].genre, GenreEvenement::SondeRetablie);
    assert_eq!(rx.try_recv().unwrap().genre, GenreEvenement::SondeRetablie);
    let genres: Vec<Genre> = e.alertes.alertes().iter().map(|a| a.genre).collect();
    assert_eq!(genres, [Genre::SondeEnEchec, Genre::SondeRetablie]);

    let r = e.get("lecteur", &format!("/probes/{id}")).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["status"], "up");
    assert_eq!(v["consecutive_failures"], 0);
    let historique = v["history"].as_array().unwrap();
    assert_eq!(historique.len(), 6);
    assert_eq!(historique[0]["status_code"], 204);
    assert_eq!(v["last_duration_ms"], historique[0]["duration_ms"]);
    assert_eq!(historique[1]["ok"], false);
    let total: i64 = v["hourly"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["checks"].as_i64().unwrap())
        .sum();
    assert_eq!(total, 6);
    assert_eq!(v["uptime"]["24h"], 33.33);
    assert_eq!(v["uptime"]["30d"], 33.33);
    assert_eq!(
        e.get("lecteur", &format!("/probes/{id}?limit=2"))
            .await
            .json()["history"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let evenements = e.get("lecteur", "/metrics/host").await;
    assert_eq!(evenements.statut, StatusCode::OK);
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM surveillance_evenements WHERE genre IN ('probe_down', 'probe_up')",
    )
    .fetch_one(e.state.base())
    .await
    .unwrap();
    assert_eq!(n, 2);
    depot::purger(e.state.base(), Utc::now().timestamp() + 49 * 3600)
        .await
        .unwrap();
    let v = e.get("lecteur", &format!("/probes/{id}")).await.json();
    assert!(
        v["history"].as_array().unwrap().is_empty(),
        "brut gardé 48 h"
    );
    assert_eq!(
        v["uptime"]["30d"], 33.33,
        "agrégats horaires gardés 30 jours"
    );
}

fn certificat(domaine: &str, jours: i64) -> (String, String, Vec<u8>) {
    let fin = Utc::now() + Duration::days(jours);
    let mut p = rcgen::CertificateParams::new(vec![domaine.to_string()]).unwrap();
    p.not_after = rcgen::date_time_ymd(fin.year(), fin.month() as u8, fin.day() as u8);
    let k = rcgen::KeyPair::generate().unwrap();
    let c = p.self_signed(&k).unwrap();
    (c.pem(), k.serialize_pem(), c.der().to_vec())
}

async fn serveur_tls(
    domaine: &str,
    chaine: &str,
    cle: &str,
) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let certificats = Arc::new(Certificats::default());
    certificats.installer(domaine, lire_paire(chaine, cle).unwrap().cle);
    let accepteur = tokio_rustls::TlsAcceptor::from(config_serveur(certificats));
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = l.local_addr().unwrap();
    let tache = tokio::spawn(async move {
        loop {
            let Ok((c, _)) = l.accept().await else { return };
            let accepteur = accepteur.clone();
            tokio::spawn(async move {
                let Ok(mut c) = accepteur.accept(c).await else {
                    return;
                };
                let mut lu = vec![0u8; 4096];
                let _ = c.read(&mut lu).await;
                let _ = c
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    )
                    .await;
                let _ = c.shutdown().await;
            });
        }
    });
    (adresse, tache)
}

#[tokio::test]
async fn echeance_du_certificat_lue_a_la_poignee_de_main() {
    let e = env().await;
    let (chaine, cle, der) = certificat("sonde.test", 10);
    let (adresse, tache) = serveur_tls("sonde.test", &chaine, &cle).await;
    let c = client(&[der], &[("sonde.test", adresse)]);
    let url = format!("https://sonde.test:{}/", adresse.port());
    let r = sonder(&c, &definition(url.clone())).await;
    assert!(r.ok, "{r:?}");
    let jours = jours_restants(r.cert_expire.unwrap(), Utc::now().timestamp());
    assert!((9..=10).contains(&jours), "{jours}");

    e.state.sondes().remplacer_client(c);
    let id = sonde_locale(&e, url).await;
    let t = Utc::now();
    let ev = tour(&e.state, t).await;
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert_eq!(ev[0].genre, GenreEvenement::Certificat);
    assert_eq!(ev[0].valeur, Some(jours as f64));
    assert_eq!(ev[0].seuil, Some(14.0));
    assert!(ev[0].message.contains("sonde.test"), "{}", ev[0].message);
    assert!(
        tour(&e.state, t + Duration::seconds(30)).await.is_empty(),
        "signalé une seule fois"
    );
    assert_eq!(
        e.alertes.alertes().last().map(|a| a.genre),
        Some(Genre::Certificat)
    );
    let v = e.get("lecteur", &format!("/probes/{id}")).await.json();
    assert_eq!(v["certificate_days_left"], jours);
    assert!(v["certificate_expires_at"].is_string());
    assert_eq!(v["certificate_alert_days"], 14);
    tache.abort();
}

#[tokio::test]
async fn api_des_sondes() {
    let e = env().await;
    for (corps, motif) in [
        (json!({"url": "http://web.plbls.fr/"}), "https"),
        (json!({"url": "https://51.15.20.30/"}), "domaine"),
        (json!({"url": "https://localhost/"}), "domaine"),
        (json!({"url": "https://web.plbls.fr:8443/"}), "443"),
        (json!({"url": "https://a:b@web.plbls.fr/"}), "identifiants"),
        (
            json!({"url": "https://web.plbls.fr/", "interval_s": 10}),
            "interval_s",
        ),
        (
            json!({"url": "https://web.plbls.fr/", "timeout_ms": 30000, "interval_s": 30}),
            "sous",
        ),
        (
            json!({"url": "https://web.plbls.fr/", "method": "HEAD", "keyword": "x"}),
            "keyword",
        ),
        (
            json!({"url": "https://web.plbls.fr/", "expected_status": "6xx"}),
            "expected_status",
        ),
        (
            json!({"url": "https://web.plbls.fr/", "inconnu": 1}),
            "inconnu",
        ),
    ] {
        let r = e.post("admin", "/probes", corps.clone()).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
        assert!(r.texte().contains(motif), "{corps} : {}", r.texte());
    }
    let r = e
        .post(
            "admin",
            "/probes",
            json!({"url": "https://web.plbls.fr", "service": "absent"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = e
        .post(
            "admin",
            "/probes",
            json!({"url": "https://web.plbls.fr", "keyword": "plbls"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let v = r.json();
    let id = v["id"].as_i64().unwrap();
    assert_eq!(v["url"], "https://web.plbls.fr/");
    assert_eq!(v["method"], "GET");
    assert_eq!(v["expected_status"], "2xx,3xx");
    assert_eq!(
        (
            v["timeout_ms"].as_i64(),
            v["interval_s"].as_i64(),
            v["failures_before_down"].as_i64()
        ),
        (Some(10_000), Some(60), Some(3))
    );
    assert_eq!(v["status"], "unknown");
    let r = e
        .post("admin", "/probes", json!({"url": "https://web.plbls.fr/"}))
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert!(r.texte().contains("probe_exists"));

    let r = e
        .post(
            "admin",
            "/services",
            json!({"name": "api", "image": "ghcr.io/plblsfr/api", "tag": "1.0.0"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    for (domaine, prefixe) in [
        ("api.plbls.fr", ""),
        ("api.plbls.fr", "/v2"),
        ("web.plbls.fr", ""),
    ] {
        let r = e
            .post(
                "admin",
                "/routes",
                json!({"domain": domaine, "path_prefix": prefixe, "service": "api", "port": 8080}),
            )
            .await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
    let r = e.post("admin", "/probes/from-routes", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let creees = r.json()["created"].as_array().unwrap().clone();
    assert_eq!(creees.len(), 1, "{creees:?}");
    assert_eq!(creees[0]["url"], "https://api.plbls.fr/");
    assert_eq!(creees[0]["service"], "api");
    let r = e.post("admin", "/probes/from-routes", json!({})).await;
    assert!(r.json()["created"].as_array().unwrap().is_empty());

    let v = e.get("lecteur", "/probes").await.json();
    let liste = v["probes"].as_array().unwrap();
    assert_eq!(liste.len(), 2);
    assert_eq!(
        liste[0]["uptime"],
        json!({"24h": null, "7d": null, "30d": null})
    );
    assert!(liste[0]["last_duration_ms"].is_null());

    let r = e
        .put("admin", &format!("/probes/{id}"), json!({"url": "https://web.plbls.fr/sante", "method": "HEAD", "interval_s": 300, "enabled": false}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(
        (v["method"].as_str(), v["enabled"].as_bool()),
        (Some("HEAD"), Some(false))
    );
    assert!(v["keyword"].is_null());
    assert_eq!(
        e.put(
            "admin",
            "/probes/999",
            json!({"url": "https://x.plbls.fr/"})
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
    assert!(
        depot::dues(e.state.base(), Utc::now().timestamp())
            .await
            .unwrap()
            .len()
            == 1,
        "sonde désactivée : pas contrôlée"
    );
    assert_eq!(
        e.delete("admin", &format!("/probes/{id}")).await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.get("lecteur", &format!("/probes/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let journal = e
        .get("lecteur", &format!("/audit?target=probe:{id}"))
        .await
        .json();
    let actions: Vec<&str> = journal["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|j| j["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["probe.delete", "probe.update", "probe.create"]);
    let journal = e.get("lecteur", "/audit?target=probe:routes").await.json();
    assert_eq!(journal["entries"].as_array().unwrap().len(), 2);
}
