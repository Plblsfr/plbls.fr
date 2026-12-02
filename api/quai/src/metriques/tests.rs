use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};

use super::{
    GenreEvenement,
    hote::{Charge, CompteursHote, Cpu, Disque, Memoire, Reseau},
    tour,
};
use crate::{
    alertes::Genre,
    moteur::{Conteneur, Etat, Labels, StatsConteneur},
    testutil::{Env, appel_sur, env, env_avec},
};

const GIO: u64 = 1 << 30;

fn t0() -> DateTime<Utc> {
    let maintenant = Utc::now().timestamp();
    DateTime::from_timestamp(maintenant - maintenant % 60, 0).unwrap()
}

fn compteurs(cpu_total: u64, cpu_inactif: u64, disponible: u64, rx: u64) -> CompteursHote {
    CompteursHote {
        cpu: Cpu {
            total: cpu_total,
            inactif: cpu_inactif,
            coeurs: 4,
        },
        charge: Charge {
            une: 0.5,
            cinq: 0.4,
            quinze: 0.3,
        },
        memoire: Memoire {
            totale: 8 * GIO,
            disponible,
            swap_total: 2 * GIO,
            swap_libre: GIO,
        },
        disques: vec![
            Disque {
                point: "/".into(),
                systeme: 1,
                total: 100 * GIO,
                libre: 40 * GIO,
                disponible: 35 * GIO,
            },
            Disque {
                point: "/ailleurs".into(),
                systeme: 2,
                total: GIO,
                libre: GIO,
                disponible: GIO,
            },
        ],
        reseau: Reseau { rx, tx: rx / 2 },
    }
}

fn stats(cpu_total: u64, cpu_systeme: u64, rx: u64) -> StatsConteneur {
    StatsConteneur {
        cpu_total,
        cpu_systeme,
        cpus: 4,
        memoire: 300 << 20,
        memoire_cache: 100 << 20,
        memoire_limite: 8 * GIO,
        reseau_rx: rx,
        reseau_tx: rx / 4,
        bloc_lecture: rx * 2,
        bloc_ecriture: rx,
    }
}

async fn avec_web(e: &Env) {
    let r = e
        .post("admin", "/services", json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.0.0", "origin": {"project": "plbls", "service": "web"}}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
}

#[tokio::test]
async fn hote_et_service_echantillonnes_puis_agreges() {
    let e = env().await;
    avec_web(&e).await;
    let t = t0();
    e.hote.regler(compteurs(10_000, 8_000, 6 * GIO, 1_000));
    e.moteur
        .regler_stats("quai-web", stats(1_000_000_000, 100_000_000_000, 1_000));
    tour(&e.state, t).await;
    let r = e.get("lecteur", "/metrics/host").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["current"]["cpu_percent"], Value::Null);
    assert_eq!(
        v["current"]["memory"],
        json!({"total": 8 * GIO, "used": 2 * GIO, "percent": 25.0})
    );
    assert_eq!(
        v["current"]["disks"][0],
        json!({"mount": "/", "total": 100 * GIO, "used": 60 * GIO, "available": 35 * GIO, "percent": 60.0 / 95.0 * 100.0})
    );
    assert_eq!(
        v["current"]["disks"].as_array().unwrap().len(),
        1,
        "seuls les disques configurés"
    );
    e.hote.regler(compteurs(10_400, 8_100, 6 * GIO, 21_000));
    e.moteur
        .regler_stats("quai-web", stats(3_000_000_000, 140_000_000_000, 11_000));
    tour(&e.state, t + Duration::seconds(10)).await;
    let v = e.get("lecteur", "/metrics/host?range=1h").await.json();
    assert_eq!(
        (v["range"].as_str(), v["step"].as_i64()),
        (Some("1h"), Some(60))
    );
    assert_eq!(v["current"]["cpu_percent"], 75.0);
    assert_eq!(
        v["current"]["network"],
        json!({"rx_bytes": 21_000, "tx_bytes": 10_500, "rx_bytes_per_s": 2000.0, "tx_bytes_per_s": 1000.0})
    );
    assert_eq!(v["current"]["load"], json!([0.5, 0.4, 0.3]));
    assert_eq!(
        v["series"]["cpu_percent"],
        json!([{"t": t.timestamp(), "avg": 75.0, "max": 75.0}])
    );
    assert_eq!(
        v["series"]["memory_used"][0]["avg"],
        json!((2 * GIO) as f64)
    );
    assert!(v["series"]["disk_percent:/"].is_array(), "{v}");
    assert_eq!(
        v["thresholds"],
        json!({"cpu_percent": 90.0, "memory_percent": 90.0, "disk_percent": 90.0})
    );
    let v = e
        .get("lecteur", "/services/web/metrics?range=7d")
        .await
        .json();
    assert_eq!(
        (v["service"].as_str(), v["step"].as_i64()),
        (Some("web"), Some(3600))
    );
    let c = &v["current"];
    assert_eq!(c["running"], 1);
    assert_eq!(c["cpu_percent"], 20.0);
    assert_eq!(c["memory_used"], 200 << 20);
    assert_eq!(c["memory_limit"], 8 * GIO);
    assert_eq!(c["network"]["rx_bytes_per_s"], 1000.0);
    assert_eq!(c["block_io"]["read_bytes_per_s"], 2000.0);
    assert_eq!(c["containers"][0]["name"], "quai-web");
    assert_eq!(c["containers"][0]["origin"], "quai");
    let h = t.timestamp() - t.timestamp() % 3600;
    assert_eq!(
        v["series"]["cpu_percent"],
        json!([{"t": h, "avg": 20.0, "max": 20.0}])
    );
    assert_eq!(
        v["series"]["memory_used"][0]["avg"],
        json!((200u64 << 20) as f64)
    );
    assert_eq!(
        e.get("lecteur", "/metrics/host?range=2h").await.statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        e.get("lecteur", "/services/absent/metrics").await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.get("lecteur", "/services/absent/health").await.statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn conteneur_d_origine_compte_tant_qu_il_tourne() {
    let e = env().await;
    let r = e
        .post("admin", "/services", json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.0.0", "origin": {"project": "plbls", "service": "web"}}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let labels = Labels::from([
        (
            "com.docker.compose.project".to_string(),
            "plbls".to_string(),
        ),
        ("com.docker.compose.service".to_string(), "web".to_string()),
    ]);
    e.moteur.ajouter_conteneur(Conteneur {
        id: "id-dokploy".into(),
        nom: "plbls-web-1".into(),
        image: "web:0".into(),
        etat: Etat::EnCours,
        statut: String::new(),
        sante: None,
        cree: 0,
        labels,
        reseaux: vec![],
        montages: vec![],
        ports: vec![],
    });
    e.moteur.regler_stats("plbls-web-1", stats(0, 0, 0));
    tour(&e.state, t0()).await;
    let v = e.get("lecteur", "/services/web/metrics").await.json();
    assert_eq!(v["current"]["containers"][0]["origin"], "legacy");
    assert_eq!(v["current"]["memory_used"], 200 << 20);
    let v = e.get("lecteur", "/services/web/health").await.json();
    assert_eq!(v["status"], "running");
    assert_eq!(v["containers"][0]["origin"], "legacy");
}

#[tokio::test]
async fn redemarrage_et_oom_signales() {
    let e = env().await;
    avec_web(&e).await;
    let mut flux = e.state.surveillance().abonner();
    let t = t0();
    tour(&e.state, t).await;
    let v = e.get("lecteur", "/services/web/health").await.json();
    assert_eq!(v["status"], "running");
    assert_eq!(
        (v["restart_count"].as_i64(), v["last_restart_at"].is_null()),
        (Some(0), true)
    );
    e.moteur.simuler_redemarrage("quai-web");
    let evts = tour(&e.state, t + Duration::seconds(10)).await;
    assert_eq!(
        evts.iter().map(|e| e.genre).collect::<Vec<_>>(),
        [GenreEvenement::Redemarrage]
    );
    assert_eq!(flux.try_recv().unwrap().genre, GenreEvenement::Redemarrage);
    let v = e.get("lecteur", "/services/web/health").await.json();
    assert_eq!(v["restart_count"], 1);
    assert_eq!(
        v["last_restart_at"],
        json!((t + Duration::seconds(10)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    );
    assert!(tour(&e.state, t + Duration::seconds(20)).await.is_empty());
    e.moteur.simuler_oom("quai-web", "2026-12-02T10:00:00Z");
    let evts = tour(&e.state, t + Duration::seconds(30)).await;
    assert_eq!(
        evts.iter().map(|e| e.genre).collect::<Vec<_>>(),
        [GenreEvenement::Oom]
    );
    assert_eq!(evts[0].cible, "service:web");
    assert_eq!(flux.try_recv().unwrap().genre, GenreEvenement::Oom);
    let v = e.get("lecteur", "/services/web/health").await.json();
    assert_eq!(v["status"], "stopped");
    assert_eq!(v["oom_killed"], true);
    assert_eq!(v["last_exit_code"], 137);
    assert_eq!(v["containers"][0]["oom_killed"], true);
    assert!(!v["last_oom_at"].is_null());
    assert_eq!(
        v["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["oom", "restart"]
    );
    assert!(tour(&e.state, t + Duration::seconds(40)).await.is_empty());
    assert_eq!(
        e.alertes
            .alertes()
            .iter()
            .map(|a| a.genre)
            .collect::<Vec<_>>(),
        [Genre::Redemarrage, Genre::Oom]
    );
    let m = e.get("lecteur", "/services/web/metrics").await.json();
    assert_eq!(m["current"]["running"], 0);
    let h = e.get("lecteur", "/metrics/host").await.json();
    assert!(h["events"].as_array().unwrap().is_empty());
    assert_eq!(h["recent_events"][0]["kind"], "oom");
    assert_eq!(h["recent_events"][0]["target"], "service:web");
}

#[tokio::test]
async fn seuil_de_memoire_franchi_puis_retabli() {
    let e = env().await;
    let t = t0();
    let mut evts = vec![];
    for (i, disponible) in [GIO / 4, GIO / 4, GIO / 4, GIO / 4, 4 * GIO]
        .into_iter()
        .enumerate()
    {
        e.hote.regler(compteurs(
            1000 * (i as u64 + 1),
            900 * (i as u64 + 1),
            disponible,
            0,
        ));
        evts.extend(tour(&e.state, t + Duration::seconds(30 * i as i64)).await);
    }
    let genres: Vec<_> = evts
        .iter()
        .map(|e| (e.genre, e.mesure.clone().unwrap_or_default()))
        .collect();
    assert_eq!(
        genres,
        [
            (GenreEvenement::Seuil, "memory".to_string()),
            (GenreEvenement::Retabli, "memory".to_string())
        ]
    );
    assert!(
        evts[0].message.contains("mémoire de l'hôte"),
        "{}",
        evts[0].message
    );
    assert_eq!(
        e.alertes
            .alertes()
            .iter()
            .map(|a| a.genre)
            .collect::<Vec<_>>(),
        [Genre::Seuil]
    );
    let v = e.get("lecteur", "/metrics/host").await.json();
    assert_eq!(v["events"][0]["kind"], "recovered");
    assert_eq!(v["events"][1]["kind"], "threshold");
    assert_eq!(v["events"][1]["threshold"], 90.0);
}

#[tokio::test]
async fn docker_ou_hote_illisible_sans_interrompre_le_reste() {
    let e = env().await;
    avec_web(&e).await;
    e.moteur.en_panne(true);
    e.hote.regler(compteurs(1, 0, GIO, 0));
    tour(&e.state, t0()).await;
    let v = e.get("lecteur", "/metrics/host").await.json();
    assert_eq!(v["current"]["memory"]["used"], 7 * GIO);
    assert_eq!(
        e.get("lecteur", "/services/web/health").await.statut,
        StatusCode::BAD_GATEWAY
    );
    e.moteur.en_panne(false);
    e.hote.en_panne();
    tour(&e.state, t0() + Duration::seconds(10)).await;
    let v = e.get("lecteur", "/services/web/metrics").await.json();
    assert_eq!(v["current"]["running"], 1);
}

fn jeton() -> String {
    "p".repeat(40)
}

#[tokio::test]
async fn prometheus_desactive_jeton_faux_et_format() {
    let e = env().await;
    assert_eq!(
        appel_sur(&e.app, None, "GET", "/metrics", &[], None)
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let j = jeton();
    let e = env_avec(|c| c.prometheus = Some(jeton())).await;
    avec_web(&e).await;
    e.hote.regler(compteurs(10_000, 8_000, 6 * GIO, 1_000));
    tour(&e.state, t0()).await;
    e.hote.regler(compteurs(10_400, 8_100, 6 * GIO, 21_000));
    tour(&e.state, t0() + Duration::seconds(10)).await;
    for qui in [None, Some("admin"), Some("pppp")] {
        let r = appel_sur(&e.app, qui, "GET", "/metrics", &[], None).await;
        assert_eq!(r.statut, StatusCode::UNAUTHORIZED, "{qui:?}");
        assert_eq!(r.entetes["www-authenticate"], "Bearer");
    }
    let r = appel_sur(&e.app, Some(&j), "GET", "/metrics", &[], None).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        r.entetes["content-type"],
        "text/plain; version=0.0.4; charset=utf-8"
    );
    let texte = r.texte();
    for attendu in [
        "# TYPE quai_host_cpu_percent gauge\nquai_host_cpu_percent 75\n",
        "quai_host_disk_used_bytes{mount=\"/\"} 64424509440\n",
        "# TYPE quai_host_network_receive_bytes_total counter\nquai_host_network_receive_bytes_total 21000\n",
        "quai_service_up{service=\"web\"} 1\n",
        "quai_service_memory_used_bytes{service=\"web\"} 0\n",
    ] {
        assert!(texte.contains(attendu), "{attendu} absent de :\n{texte}");
    }
    let mut familles = std::collections::HashSet::new();
    let mut courante = String::new();
    for l in texte.lines() {
        if let Some(reste) = l.strip_prefix("# TYPE ") {
            let (nom, genre) = reste.split_once(' ').unwrap();
            assert!(["gauge", "counter"].contains(&genre), "{l}");
            assert!(familles.insert(nom.to_string()), "famille {nom} répétée");
            courante = nom.to_string();
        } else if l.starts_with("# HELP ") {
        } else {
            let (serie, valeur) = l.rsplit_once(' ').unwrap();
            assert!(valeur.parse::<f64>().is_ok(), "{l}");
            let nom = serie.split('{').next().unwrap();
            assert_eq!(nom, courante, "{l} hors de sa famille");
            assert!(
                nom.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{l}"
            );
        }
    }
}

#[test]
fn etiquettes_prometheus_echappees() {
    let mut services = std::collections::BTreeMap::new();
    let le = Utc::now();
    services.insert(
        "a\"b\\c\nd".to_string(),
        super::instant_service(le, 2, vec![]),
    );
    let t = super::prometheus::rendre(None, &services);
    assert!(
        t.contains("quai_service_up{service=\"a\\\"b\\\\c\\nd\"} 0\n"),
        "{t}"
    );
    assert!(
        t.contains("quai_service_restart_count{service=\"a\\\"b\\\\c\\nd\"} 2\n"),
        "{t}"
    );
    assert!(!t.contains("quai_service_cpu_percent"), "{t}");
    assert!(!t.contains("quai_host_"), "{t}");
}
