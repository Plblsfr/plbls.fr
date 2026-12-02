use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{Router, http::StatusCode, routing::get};
use serde_json::{Value, json};

use super::{
    Enregistrement, FournisseurDns, Genre, MARQUEUR, Nouveau, Zone,
    cloudflare::Cloudflare,
    couvre, defi,
    depot::{self, GenreGere},
    ip::{Detection, IpPublique, Source, lire_trace},
    memoire::MemoireDns,
    service::{Action, calculer},
    zone_de,
};
use crate::{
    config::Config,
    proxy::{acme::DefiDns, defi_dns::DefiDnsQuai},
    testutil::{Env, env, env_avec, faux_cloudflare},
};

const JETON: &str = "cf-J3TON-tres-S3CRET";
const VALEUR: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123-_6";

fn nouveau(genre: Genre, nom: &str, contenu: &str) -> Nouveau {
    Nouveau {
        genre,
        nom: nom.into(),
        contenu: contenu.into(),
        proxied: Some(false),
        ttl: 1,
        commentaire: None,
    }
}

fn enregistrement(id: &str, genre: Genre, contenu: &str, proxied: bool) -> Enregistrement {
    Enregistrement {
        id: id.into(),
        genre,
        nom: "app.plbls.fr".into(),
        contenu: contenu.into(),
        proxied: Some(proxied),
        ttl: 1,
        commentaire: None,
    }
}

fn ip(v4: Option<&str>, v6: Option<&str>) -> IpPublique {
    IpPublique {
        v4: v4.map(|i| i.parse().unwrap()),
        v6: v6.map(|i| i.parse().unwrap()),
        source: Source::Config,
    }
}

async fn env_dns(v4: Option<&str>, v6: Option<&str>) -> (Env, Arc<MemoireDns>) {
    let (a, b) = (v4.map(str::to_string), v6.map(str::to_string));
    let e = env_avec(move |c| {
        c.ipv4 = a.map(|i| i.parse().unwrap());
        c.ipv6 = b.map(|i| i.parse().unwrap());
    })
    .await;
    let m = Arc::new(MemoireDns::avec_zones(&[
        ("z1", "plbls.fr"),
        ("z2", "sous.plbls.fr"),
    ]));
    e.state.avec_dns(m.clone());
    (e, m)
}

fn actions(plan: &Value) -> Vec<(String, String, bool)> {
    plan["plan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["action"].as_str().unwrap().to_string(),
                a["type"].as_str().unwrap().to_string(),
                a["unmanaged"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn codes(v: &Value) -> Vec<String> {
    v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap().to_string())
        .collect()
}

fn t(a: &str, ty: &str, u: bool) -> (String, String, bool) {
    (a.to_string(), ty.to_string(), u)
}

async fn audit(e: &Env, action: &str) -> Vec<(String, String, String)> {
    sqlx::query_as("SELECT cible, details, resultat FROM journal WHERE action = ? ORDER BY id")
        .bind(action)
        .fetch_all(e.state.base())
        .await
        .unwrap()
}

#[test]
fn zone_par_le_plus_long_suffixe() {
    let zones = vec![
        Zone {
            id: "z1".into(),
            nom: "plbls.fr".into(),
        },
        Zone {
            id: "z2".into(),
            nom: "sous.plbls.fr".into(),
        },
    ];
    assert_eq!(zone_de(&zones, "plbls.fr").unwrap().id, "z1");
    assert_eq!(zone_de(&zones, "a.plbls.fr").unwrap().id, "z1");
    assert_eq!(zone_de(&zones, "a.sous.plbls.fr").unwrap().id, "z2");
    assert_eq!(zone_de(&zones, "sous.plbls.fr").unwrap().id, "z2");
    assert!(zone_de(&zones, "xplbls.fr").is_none());
    assert!(zone_de(&zones, "plbls.org").is_none());
    assert!(couvre("plbls.fr", "_acme-challenge.a.plbls.fr"));
    assert!(!couvre("plbls.fr", ".plbls.fr"));
}

#[test]
fn plan_calcule() {
    let aucun = HashSet::new();
    let c = calculer(
        &ip(Some("51.15.20.30"), Some("2a01:4f8::1")),
        &[],
        &aucun,
        false,
    );
    let etapes: Vec<(Action, Genre)> = c
        .etapes
        .iter()
        .map(|e| (e.action, e.genre.clone()))
        .collect();
    assert_eq!(
        etapes,
        [(Action::Create, Genre::A), (Action::Create, Genre::Aaaa)]
    );
    assert_eq!(c.certificat, "http-01");
    assert!(c.avertissements.is_empty() && !c.confirmation_requise());
    let c = calculer(&ip(Some("51.15.20.30"), None), &[], &aucun, true);
    assert_eq!(c.etapes.len(), 1);
    assert_eq!(c.certificat, "dns-01");
    assert_eq!(c.avertissements[0].code, "no_ipv6");
    let c = calculer(&ip(None, None), &[], &aucun, true);
    assert!(c.etapes.is_empty());
    let codes: Vec<&str> = c.avertissements.iter().map(|a| a.code).collect();
    assert_eq!(codes, ["no_ip", "proxied_http01"]);
    assert_eq!(c.certificat, "http-01");
    let existants = [
        enregistrement("r1", Genre::A, "1.2.3.4", false),
        enregistrement("r2", Genre::A, "51.15.20.30", false),
        enregistrement("r3", Genre::Cname, "ailleurs.example.com", false),
    ];
    let geres = HashSet::from(["r1".to_string(), "r2".to_string()]);
    let c = calculer(&ip(Some("51.15.20.30"), None), &existants, &geres, false);
    let etapes: Vec<(Action, String, bool)> = c
        .etapes
        .iter()
        .map(|e| {
            (
                e.action,
                e.record_id.clone().unwrap_or_default(),
                e.unmanaged,
            )
        })
        .collect();
    assert_eq!(
        etapes,
        [
            (Action::Delete, "r3".to_string(), true),
            (Action::Delete, "r1".to_string(), false),
            (Action::Unchanged, "r2".to_string(), false),
        ]
    );
    assert!(c.confirmation_requise());
    assert!(c.avertissements.iter().any(|a| a.code == "unmanaged"));
    let c = calculer(
        &ip(Some("51.15.20.30"), None),
        &existants[1..2],
        &geres,
        true,
    );
    assert_eq!(c.etapes[0].action, Action::Update);
    assert!(!c.confirmation_requise());
}

#[tokio::test]
async fn client_cloudflare_pagine_signe_et_tait_le_jeton() {
    let zones: Vec<(String, String)> = (0..60)
        .map(|i| (format!("zone{i:02}"), format!("d{i:02}.fr")))
        .collect();
    let refs: Vec<(&str, &str)> = zones
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let cf = faux_cloudflare(JETON, &refs).await;
    let c = Cloudflare::new(&format!("{}/", cf.faux.url), JETON);
    let z = c.zones().await.unwrap();
    assert_eq!(z.len(), 60);
    assert_eq!(z[59].nom, "d59.fr");
    for i in 0..130 {
        let mut n = nouveau(Genre::A, &format!("h{i:03}.d00.fr"), "51.15.20.30");
        n.commentaire = Some(MARQUEUR.into());
        let e = c.creer("zone00", &n).await.unwrap();
        assert_eq!(e.commentaire.as_deref(), Some(MARQUEUR));
    }
    let tous = c.enregistrements("zone00").await.unwrap();
    assert_eq!(tous.len(), 130);
    assert_eq!(tous[0].genre, Genre::A);
    assert_eq!(tous[0].proxied, Some(false));
    let requetes = cf.faux.requetes();
    assert!(
        requetes
            .iter()
            .all(|r| r.entete("authorization") == format!("Bearer {JETON}"))
    );
    let pages: Vec<&str> = requetes
        .iter()
        .filter(|r| r.methode == "GET")
        .map(|r| r.requete.as_str())
        .collect();
    assert_eq!(
        pages,
        [
            "per_page=50&page=1",
            "per_page=50&page=2",
            "per_page=100&page=1",
            "per_page=100&page=2"
        ]
    );
    let post = requetes.iter().find(|r| r.methode == "POST").unwrap();
    assert_eq!(post.chemin, "/zones/zone00/dns_records");
    assert_eq!(post.json()["comment"], MARQUEUR);
    assert_eq!(post.json()["type"], "A");
    assert_eq!(post.json()["ttl"], 1);
    let id = tous[0].id.clone();
    let mut n = nouveau(Genre::A, "h000.d00.fr", "51.15.20.31");
    n.proxied = Some(true);
    let m = c.modifier("zone00", &id, &n).await.unwrap();
    assert_eq!((m.contenu.as_str(), m.proxied), ("51.15.20.31", Some(true)));
    c.supprimer("zone00", &id).await.unwrap();
    assert_eq!(c.enregistrements("zone00").await.unwrap().len(), 129);
    let e = c.supprimer("zone00", &id).await.unwrap_err();
    assert!(e.0.contains("81044") && e.0.contains("HTTP 404"), "{e}");
    let e = c.enregistrements("inconnue").await.unwrap_err();
    assert!(e.0.contains("7003"), "{e}");
    assert!(c.enregistrements("../zones").await.is_err());
    let faux_jeton = Cloudflare::new(&cf.faux.url, "mauvais");
    let e = faux_jeton.zones().await.unwrap_err();
    assert!(
        e.0.contains("Authentication error") && e.0.contains("HTTP 403"),
        "{e}"
    );
    cf.etat.lock().unwrap().erreur = Some((
        400,
        json!({"success": false, "errors": [{"code": 6003, "message": format!("Invalid request headers: Bearer {JETON}")}]}),
    ));
    let e = c.zones().await.unwrap_err();
    assert!(!e.0.contains(JETON) && e.0.contains("***"), "{e}");
    cf.etat.lock().unwrap().erreur = Some((500, json!("pas du JSON")));
    let e = c.zones().await.unwrap_err();
    assert!(e.0.contains("HTTP 500"), "{e}");
    let absent = Cloudflare::new("http://127.0.0.1:9", JETON);
    let e = absent.zones().await.unwrap_err();
    assert!(e.0.contains("injoignable") && !e.0.contains(JETON), "{e}");
}

#[tokio::test]
async fn plan_puis_application_et_confirmation() {
    let (e, m) = env_dns(Some("51.15.20.30"), Some("2a01:4f8::1")).await;
    let r = e.get("lecteur", "/dns/domains/App.plbls.fr.").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let p = r.json();
    assert_eq!(p["domain"], "app.plbls.fr");
    assert_eq!(p["zone"], json!({"id": "z1", "name": "plbls.fr"}));
    assert_eq!(p["managed"], false);
    assert_eq!(p["proxied"], Value::Null);
    assert_eq!(p["needs_confirm"], false);
    assert_eq!(p["certificate"], "http-01");
    assert_eq!(p["records"], json!([]));
    assert_eq!(
        actions(&p),
        [t("create", "A", false), t("create", "AAAA", false)]
    );
    assert_eq!(p["plan"][0]["content"], "51.15.20.30");
    assert_eq!(p["plan"][0]["record_id"], Value::Null);
    let p = e
        .get("lecteur", "/dns/domains/app.plbls.fr?proxied=true")
        .await
        .json();
    assert_eq!(p["certificate"], "dns-01");
    assert_eq!(codes(&p), Vec::<String>::new());
    assert_eq!(m.ecritures(), 0);
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["domain"], "app.plbls.fr");
    assert_eq!(v["result"], "created");
    assert_eq!(v["records"].as_array().unwrap().len(), 2);
    assert_eq!(v["records"][0]["type"], "A");
    assert_eq!(v["records"][0]["managed"], true);
    assert_eq!(v["records"][0]["kind"], "domain");
    assert_eq!(v["records"][0]["comment"], MARQUEUR);
    assert_eq!(v["records"][1]["type"], "AAAA");
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.json()["result"], "unchanged");
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": true}),
        )
        .await;
    assert_eq!(r.json()["result"], "updated");
    assert!(m.tous("z1").iter().all(|x| x.proxied == Some(true)));
    let p = e.get("lecteur", "/dns/domains/app.plbls.fr").await.json();
    assert_eq!(
        (p["managed"].clone(), p["proxied"].clone()),
        (json!(true), json!(true))
    );
    assert_eq!(p["certificate"], "dns-01");
    assert_eq!(
        actions(&p),
        [t("unchanged", "A", false), t("unchanged", "AAAA", false)]
    );
    assert!(
        depot::proxied(e.state.base(), "app.plbls.fr")
            .await
            .unwrap()
    );
    let p = e
        .get("lecteur", "/dns/domains/x.sous.plbls.fr")
        .await
        .json();
    assert_eq!(p["zone"]["name"], "sous.plbls.fr");

    m.ajouter("z1", &nouveau(Genre::A, "web.plbls.fr", "1.2.3.4"));
    let p = e.get("lecteur", "/dns/domains/web.plbls.fr").await.json();
    assert_eq!(p["needs_confirm"], true);
    assert_eq!(p["records"][0]["managed"], false);
    assert_eq!(p["records"][0]["kind"], Value::Null);
    assert_eq!(
        actions(&p),
        [t("update", "A", true), t("create", "AAAA", false)]
    );
    assert!(codes(&p).contains(&"unmanaged".to_string()));
    let avant = m.ecritures();
    let r = e
        .put(
            "admin",
            "/dns/domains/web.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "dns_record_unmanaged");
    assert_eq!(m.ecritures(), avant);
    let r = e
        .put(
            "admin",
            "/dns/domains/web.plbls.fr",
            json!({"proxied": false, "confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["result"], "created");
    let p = e.get("lecteur", "/dns/domains/web.plbls.fr").await.json();
    assert_eq!(p["managed"], true);
    assert_eq!(p["needs_confirm"], false);
    assert!(
        p["records"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["managed"] == true)
    );

    m.ajouter(
        "z1",
        &nouveau(Genre::Cname, "blog.plbls.fr", "ghs.example.com"),
    );
    let p = e.get("lecteur", "/dns/domains/blog.plbls.fr").await.json();
    assert_eq!(
        actions(&p),
        [
            t("delete", "CNAME", true),
            t("create", "A", false),
            t("create", "AAAA", false)
        ]
    );
    let r = e
        .put(
            "admin",
            "/dns/domains/blog.plbls.fr",
            json!({"proxied": true, "confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert!(
        !m.tous("z1")
            .iter()
            .any(|x| x.nom == "blog.plbls.fr" && x.genre == Genre::Cname)
    );

    for (chemin, statut, code) in [
        ("/dns/domains/app.exemple.org", 404, "zone_not_found"),
        ("/dns/domains/a_b.plbls.fr", 400, "invalid"),
        ("/dns/domains/app.plbls.fr?proxied=oui", 400, "invalid"),
    ] {
        let r = e.get("lecteur", chemin).await;
        assert_eq!(r.statut.as_u16(), statut, "{chemin}");
        assert_eq!(r.json()["error"], code, "{chemin}");
    }
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": true, "ttl": 1}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let j = audit(&e, "dns.upsert").await;
    assert_eq!(j[0].0, "dns:app.plbls.fr");
    assert_eq!(j[0].2, "ok");
    let d: Value = serde_json::from_str(&j[0].1).unwrap();
    assert_eq!(d["proxied"], false);
    assert_eq!(
        d["actions"][0],
        json!({"action": "create", "type": "A", "unmanaged": false})
    );
    assert!(
        j.iter()
            .any(|(c, _, r)| c == "dns:web.plbls.fr" && r == "echec")
    );
    assert_eq!(j.last().unwrap().2, "echec");
}

#[tokio::test]
async fn sans_ip_rien_n_est_cree() {
    let (e, m) = env_dns(None, None).await;
    let p = e
        .get("lecteur", "/dns/domains/app.plbls.fr?proxied=true")
        .await
        .json();
    assert_eq!(p["plan"], json!([]));
    assert_eq!(codes(&p), ["no_ip", "proxied_http01"]);
    assert_eq!(p["certificate"], "http-01");
    let v = e.get("lecteur", "/dns").await.json();
    assert_eq!(v["ip"], json!({"v4": null, "v6": null, "source": "none"}));
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.json()["result"], "unchanged");
    assert_eq!(m.ecritures(), 0);
}

#[tokio::test]
async fn suppression_des_seuls_enregistrements_geres() {
    let (e, m) = env_dns(Some("51.15.20.30"), None).await;
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    m.ajouter("z1", &nouveau(Genre::Txt, "app.plbls.fr", "v=spf1 -all"));
    m.ajouter("z1", &nouveau(Genre::A, "autre.plbls.fr", "1.2.3.4"));
    defi::publier(&e.state, "_acme-challenge.app.plbls.fr", VALEUR)
        .await
        .unwrap();
    assert_eq!(m.tous("z1").len(), 4);
    let r = e.delete("admin", "/dns/domains/app.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    let reste: Vec<(String, String)> = m
        .tous("z1")
        .iter()
        .map(|x| (x.genre.texte().to_string(), x.nom.clone()))
        .collect();
    assert_eq!(
        reste,
        [
            ("TXT".to_string(), "app.plbls.fr".to_string()),
            ("A".to_string(), "autre.plbls.fr".to_string()),
            (
                "TXT".to_string(),
                "_acme-challenge.app.plbls.fr".to_string()
            ),
        ]
    );
    assert!(
        depot::par_nom(e.state.base(), "app.plbls.fr")
            .await
            .unwrap()
            .is_empty()
    );
    let r = e.delete("admin", "/dns/domains/app.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = e.delete("admin", "/dns/domains/autre.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let j = audit(&e, "dns.delete").await;
    assert_eq!(
        j[0],
        (
            "dns:app.plbls.fr".into(),
            json!({"records": 1}).to_string(),
            "ok".into()
        )
    );
    assert_eq!(j[1].2, "echec");
}

#[tokio::test]
async fn vue_de_la_zone() {
    let (e, m) = env_dns(Some("51.15.20.30"), None).await;
    e.moteur.ajouter_image("ghcr.io/plblsfr/web", "1.2.0");
    let r = e
        .post(
            "admin",
            "/services",
            json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.2.0"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let r = e
        .post(
            "admin",
            "/routes",
            json!({"domain": "app.plbls.fr", "service": "web", "port": 80}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    e.put(
        "admin",
        "/dns/domains/app.plbls.fr",
        json!({"proxied": true}),
    )
    .await;
    m.ajouter("z1", &nouveau(Genre::Txt, "plbls.fr", "v=spf1 -all"));
    m.ajouter("z1", &nouveau(Genre::Aaaa, "app.plbls.fr", "2a01:4f8::9"));
    m.ajouter("z2", &nouveau(Genre::A, "x.sous.plbls.fr", "1.2.3.4"));
    let r = e.get("lecteur", "/dns/zones/plbls.fr/records").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["zone"], json!({"id": "z1", "name": "plbls.fr"}));
    let lignes: Vec<(String, String, bool, Value)> = v["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_string(),
                r["type"].as_str().unwrap().to_string(),
                r["managed"].as_bool().unwrap(),
                r["services"].clone(),
            )
        })
        .collect();
    assert_eq!(
        lignes,
        [
            ("app.plbls.fr".into(), "A".into(), true, json!(["web"])),
            ("app.plbls.fr".into(), "AAAA".into(), false, json!(["web"])),
            ("plbls.fr".into(), "TXT".into(), false, json!([])),
        ]
    );
    assert_eq!(v["records"][0]["proxied"], true);
    assert_eq!(v["records"][0]["ttl"], 1);
    assert_eq!(v["records"][0]["kind"], "domain");
    assert_eq!(v["records"][1]["kind"], Value::Null);
    let r = e.get("lecteur", "/dns/zones/plbls.org/records").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"], "not_found");
    m.panne(Some("Cloudflare : 10000 Authentication error (HTTP 403)"));
    let r = e.get("lecteur", "/dns/zones/plbls.fr/records").await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "dns_provider_error");
}

#[tokio::test]
async fn etat_non_configure_jeton_non_secret_et_panne() {
    let e = env_avec(|c| c.ipv4 = Some("51.15.20.30".parse().unwrap())).await;
    let v = e.get("lecteur", "/dns").await.json();
    assert_eq!(
        v,
        json!({
            "provider": "cloudflare",
            "configured": false,
            "token_key": "commun/QUAI_CLOUDFLARE_API_TOKEN",
            "ip": {"v4": "51.15.20.30", "v6": null, "source": "config"},
            "zones": [],
            "error": null,
        })
    );
    for (methode, chemin) in [
        ("GET", "/dns/domains/app.plbls.fr"),
        ("GET", "/dns/zones/plbls.fr/records"),
    ] {
        let r = e.appel("lecteur", methode, chemin, None).await;
        assert_eq!(r.statut, StatusCode::CONFLICT, "{chemin}");
        assert_eq!(r.json()["error"], "dns_not_configured");
    }
    let r = e
        .put(
            "admin",
            "/dns/domains/app.plbls.fr",
            json!({"proxied": false}),
        )
        .await;
    assert_eq!(r.json()["error"], "dns_not_configured");
    let r = e
        .post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "commun", "key": "QUAI_CLOUDFLARE_API_TOKEN", "value": "jeton-en-clair"}]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = e.get("lecteur", "/dns").await.json();
    assert_eq!(v["configured"], false);
    assert!(v["error"].as_str().unwrap().contains("secret"), "{v}");
    let r = e.get("lecteur", "/dns/domains/app.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "dns_token_not_secret");
    assert!(!r.texte().contains("jeton-en-clair"));

    let m = Arc::new(MemoireDns::avec_zones(&[
        ("z1", "plbls.fr"),
        ("z0", "a.fr"),
    ]));
    e.state.avec_dns(m.clone());
    let v = e.get("lecteur", "/dns").await.json();
    assert_eq!(v["configured"], true);
    assert_eq!(
        v["zones"],
        json!([{"id": "z0", "name": "a.fr"}, {"id": "z1", "name": "plbls.fr"}])
    );
    m.panne(Some("Cloudflare : 10000 Authentication error (HTTP 403)"));
    let r = e.get("lecteur", "/dns").await;
    assert_eq!(r.statut, StatusCode::OK);
    let v = r.json();
    assert_eq!(v["configured"], true);
    assert_eq!(v["zones"], json!([]));
    assert!(v["error"].as_str().unwrap().contains("Authentication"));
    let r = e.get("lecteur", "/dns/domains/app.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "dns_provider_error");
}

fn route(domaine: &str, dns: Option<Value>) -> Value {
    let mut v = json!({"domain": domaine, "service": "web", "port": 80});
    if let Some(d) = dns {
        v["dns"] = d;
    }
    v
}

#[tokio::test]
async fn routes_avec_dns() {
    let e = env_avec(|c| c.ipv4 = Some("51.15.20.30".parse().unwrap())).await;
    let r = e
        .post(
            "admin",
            "/services",
            json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.2.0"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let r = e
        .post(
            "admin",
            "/routes",
            route("a.plbls.fr", Some(json!({"proxied": false}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["dns"]["result"], "not_configured");
    assert!(
        v["dns"]["message"]
            .as_str()
            .unwrap()
            .contains("QUAI_CLOUDFLARE_API_TOKEN")
    );
    assert_eq!(v["dns"]["managed"], false);
    let m = Arc::new(MemoireDns::avec_zones(&[("z1", "plbls.fr")]));
    e.state.avec_dns(m.clone());
    let r = e
        .post(
            "admin",
            "/routes",
            route("b.plbls.fr", Some(json!({"proxied": true}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["dns"]["result"], "created");
    assert_eq!(v["dns"]["message"], Value::Null);
    assert_eq!(codes(&v["dns"]), ["no_ipv6"]);
    assert_eq!(
        (v["dns"]["managed"].clone(), v["dns"]["proxied"].clone()),
        (json!(true), json!(true))
    );
    let id_b = v["id"].as_i64().unwrap();
    m.ajouter("z1", &nouveau(Genre::A, "c.plbls.fr", "1.2.3.4"));
    let avant = m.ecritures();
    let r = e
        .post(
            "admin",
            "/routes",
            route("c.plbls.fr", Some(json!({"proxied": false}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["dns"]["result"], "needs_confirm");
    assert!(codes(&v["dns"]).contains(&"unmanaged".to_string()));
    assert_eq!(m.ecritures(), avant);
    let id_c = v["id"].as_i64().unwrap();
    let r = e
        .put(
            "admin",
            &format!("/routes/{id_c}"),
            route(
                "c.plbls.fr",
                Some(json!({"proxied": false, "confirm": true})),
            ),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["dns"]["result"], "updated");
    m.panne(Some("Cloudflare injoignable"));
    let r = e
        .post(
            "admin",
            "/routes",
            route("d.plbls.fr", Some(json!({"proxied": false}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    assert_eq!(r.json()["dns"]["result"], "error");
    assert_eq!(r.json()["dns"]["message"], "Cloudflare injoignable");
    m.panne(None);
    let r = e
        .post(
            "admin",
            "/routes",
            route("e.plbls.fr", Some(json!({"proxied": 1}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .post(
            "admin",
            "/routes",
            route("e.plbls.fr", Some(json!({"proxied": true, "x": 1}))),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let routes = e.get("lecteur", "/routes").await.json();
    let dns: Vec<(String, Value)> = routes["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["domain"].as_str().unwrap().to_string(), r["dns"].clone()))
        .collect();
    assert_eq!(
        dns,
        [
            ("a.plbls.fr".to_string(), Value::Null),
            (
                "b.plbls.fr".to_string(),
                json!({"managed": true, "proxied": true})
            ),
            (
                "c.plbls.fr".to_string(),
                json!({"managed": true, "proxied": false})
            ),
            ("d.plbls.fr".to_string(), Value::Null),
        ]
    );
    let r = e.get("lecteur", &format!("/routes/{id_b}")).await.json();
    assert_eq!(r["dns"], json!({"managed": true, "proxied": true}));
    assert!(r.get("result").is_none());
    let r = e
        .put(
            "admin",
            &format!("/routes/{id_b}"),
            route("b.plbls.fr", None),
        )
        .await
        .json();
    assert_eq!(r["dns"], json!({"managed": true, "proxied": true}));
}

#[tokio::test]
async fn socket_dns01_publie_et_retire() {
    let (e, m) = env_dns(Some("51.15.20.30"), None).await;
    let d = tempfile::tempdir().unwrap();
    let socket = d.path().join("dns.sock");
    std::fs::write(&socket, b"ancien").unwrap();
    let _ecoute = defi::ecouter(&socket, e.state.clone()).unwrap();
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let meta = std::fs::metadata(&socket).unwrap();
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o777, 0o660);
    let client = DefiDnsQuai::new(&socket, Duration::ZERO);
    let nom = "_acme-challenge.app.plbls.fr";
    m.ajouter("z1", &nouveau(Genre::Txt, nom, "externe"));
    client.publier(nom, VALEUR).await.unwrap();
    let txt: Vec<Enregistrement> = m
        .tous("z1")
        .into_iter()
        .filter(|x| x.nom == nom && x.contenu == VALEUR)
        .collect();
    assert_eq!(txt.len(), 1);
    assert_eq!(txt[0].genre, Genre::Txt);
    assert_eq!(txt[0].ttl, 60);
    assert_eq!(txt[0].commentaire.as_deref(), Some(MARQUEUR));
    let g = depot::par_nom(e.state.base(), nom).await.unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].genre, GenreGere::Acme);
    assert!(
        !depot::proxied(e.state.base(), "app.plbls.fr")
            .await
            .unwrap()
    );
    for (n, v, attendu) in [
        ("app.plbls.fr", VALEUR, "_acme-challenge."),
        ("_acme-challenge.", VALEUR, "_acme-challenge."),
        ("_acme-challenge.*.plbls.fr", VALEUR, "_acme-challenge."),
        ("_acme-challenge.app.exemple.org", VALEUR, "aucune zone"),
        (nom, "court", "valeur refusée"),
        (
            nom,
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123+/=",
            "valeur refusée",
        ),
    ] {
        let err = client.publier(n, v).await.unwrap_err();
        assert!(err.contains(attendu), "{n} {v} : {err}");
    }
    let err = client.retirer("app.plbls.fr").await.unwrap_err();
    assert!(err.contains("_acme-challenge."), "{err}");
    client.retirer(nom).await.unwrap();
    let reste: Vec<String> = m.tous("z1").into_iter().map(|x| x.contenu).collect();
    assert_eq!(reste, ["externe"]);
    assert!(
        depot::par_nom(e.state.base(), nom)
            .await
            .unwrap()
            .is_empty()
    );
    client.retirer(nom).await.unwrap();
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let mut flux = tokio::net::UnixStream::connect(&socket).await.unwrap();
    flux.write_all(b"{\"command\":\"drop\"}\n").await.unwrap();
    let mut ligne = String::new();
    BufReader::new(flux).read_line(&mut ligne).await.unwrap();
    let v: Value = serde_json::from_str(&ligne).unwrap();
    assert_eq!(v["ok"], false);
    assert!(v["error"].as_str().unwrap().contains("illisible"));
}

#[tokio::test]
async fn socket_dns01_sans_fournisseur() {
    let e = env().await;
    let r = defi::traiter(
        &e.state,
        defi::CommandeDns::Publish {
            name: "_acme-challenge.app.plbls.fr".into(),
            value: VALEUR.into(),
        },
    )
    .await;
    assert_eq!(r["ok"], false);
    assert!(r["error"].as_str().unwrap().contains("non configuré"));
    let absent = DefiDnsQuai::new("/nulle/part/dns.sock", Duration::ZERO);
    assert!(
        absent
            .publier("_acme-challenge.a.fr", VALEUR)
            .await
            .unwrap_err()
            .contains("injoignable")
    );
}

async fn serveur_trace(
    texte: &'static str,
) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let n = Arc::new(AtomicUsize::new(0));
    let c = n.clone();
    let app = Router::new().route(
        "/cdn-cgi/trace",
        get(move || {
            c.fetch_add(1, Ordering::SeqCst);
            async move { texte }
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/cdn-cgi/trace", l.local_addr().unwrap());
    let t = tokio::spawn(async move {
        axum::serve(l, app).await.ok();
    });
    (url, n, t)
}

#[tokio::test]
async fn ip_par_config_puis_par_detection() {
    assert_eq!(
        lire_trace("fl=1\nh=1.1.1.1\nip=203.0.113.7\nts=1\n"),
        Some("203.0.113.7".parse().unwrap())
    );
    assert_eq!(lire_trace("fl=1\n"), None);
    assert_eq!(lire_trace("ip=pas-une-ip\n"), None);
    let mut cfg = Config::from_env(|_| None).unwrap();
    cfg.ipv4 = Some("51.15.20.30".parse().unwrap());
    cfg.trace_v4 = "http://127.0.0.1:9/cdn-cgi/trace".into();
    cfg.trace_v6 = cfg.trace_v4.clone();
    let d = Detection::default();
    assert_eq!(d.obtenir(&cfg).await, ip(Some("51.15.20.30"), None));
    cfg.ipv4 = None;
    let vide = d.obtenir(&cfg).await;
    assert_eq!((vide.v4, vide.v6, vide.source), (None, None, Source::None));
    let (u4, n4, _t4) = serveur_trace("fl=1\nip=203.0.113.7\nts=1\n").await;
    let (u6, n6, _t6) = serveur_trace("ip=2001:db8::7\n").await;
    cfg.trace_v4 = u4.clone();
    let r = d.obtenir(&cfg).await;
    assert_eq!(
        (r.v4, r.v6, r.source),
        (Some("203.0.113.7".parse().unwrap()), None, Source::Detected)
    );
    assert_eq!(
        r.vue(),
        json!({"v4": "203.0.113.7", "v6": null, "source": "detected"})
    );
    cfg.trace_v6 = u6;
    assert_eq!(d.obtenir(&cfg).await.v6, None);
    assert_eq!(n4.load(Ordering::SeqCst), 1);
    let d = Detection::default();
    let r = d.obtenir(&cfg).await;
    assert_eq!(r.v6, Some("2001:db8::7".parse().unwrap()));
    d.obtenir(&cfg).await;
    assert_eq!(
        (n4.load(Ordering::SeqCst), n6.load(Ordering::SeqCst)),
        (2, 1)
    );
    cfg.trace_v4 = u4.replace("/cdn-cgi/trace", "/autre");
    cfg.trace_v6 = cfg.trace_v4.clone();
    let r = Detection::default().obtenir(&cfg).await;
    assert_eq!(r.source, Source::None);
}
