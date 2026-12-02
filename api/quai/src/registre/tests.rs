use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{image_du_paquet, organisation_valide, paquet_de};
use crate::{
    config::Config,
    deploiement::{Resultat, depot},
    etat::AppState,
    moteur::{
        Conteneur, Etat, Identifiants, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Labels, Sante,
        memoire::Regle,
    },
    routes,
    testutil::{Env, Faux, Rep, appel_sur, env_avec, faux, journaux},
};

const JETON: &str = "ghp_S3CRET-registre-0123456789";
const IMAGE: &str = "ghcr.io/plblsfr/web";

fn paquets(debut: usize, n: usize) -> Value {
    json!(
        (debut..debut + n)
            .map(|i| json!({"id": i, "name": format!("paquet-{i:03}"), "package_type": "container", "updated_at": "2026-12-01T10:00:00Z"}))
            .collect::<Vec<_>>()
    )
}

async fn faux_github(digest: Arc<Mutex<String>>) -> Faux {
    faux(move |r| {
        let jeton = r.entete("authorization");
        let jeton = jeton.strip_prefix("Bearer ").unwrap_or_default();
        if !jeton.starts_with("ghp_S3CRET") {
            return (401, json!({"message": "Bad credentials"}));
        }
        let page = r
            .requete
            .split('&')
            .find_map(|p| p.strip_prefix("page="))
            .unwrap_or("1");
        match r.chemin.as_str() {
            "/user" => (200, json!({"login": "octo", "id": 1})),
            "/orgs/Plblsfr/packages" if jeton.ends_with("sans-portee") => {
                (403, json!({"message": "need read:packages"}))
            }
            "/orgs/Plblsfr/packages" if r.requete.ends_with("per_page=1") => (200, paquets(0, 1)),
            "/orgs/Plblsfr/packages" if page == "1" => {
                let mut v = paquets(0, 98);
                let l = v.as_array_mut().unwrap();
                l.push(json!({"name": "web", "updated_at": "2026-12-02T09:00:00Z"}));
                l.push(json!({"name": "outils/cli", "updated_at": null}));
                (200, v)
            }
            "/orgs/Plblsfr/packages" if page == "2" => (200, paquets(98, 3)),
            "/orgs/Plblsfr/packages/container/web/versions" => (
                200,
                json!([
                    {"id": 3, "name": "sha256:aaaa", "created_at": "2026-12-01T10:00:00Z", "metadata": {"package_type": "container", "container": {"tags": ["1.3.0"]}}},
                    {"id": 4, "name": "sha256:bbbb", "created_at": "2026-11-30T10:00:00Z", "metadata": {"package_type": "container", "container": {"tags": []}}},
                    {"id": 5, "name": digest.lock().unwrap().clone(), "created_at": "2026-12-02T10:00:00Z", "metadata": {"package_type": "container", "container": {"tags": ["1.4.0", "latest"]}}},
                ]),
            ),
            "/orgs/Plblsfr/packages/container/outils%2Fcli/versions" => (200, json!([])),
            "/orgs/Panne/packages" => (500, json!({})),
            "/users/Solo/packages" => (200, json!([{"name": "outil", "updated_at": null}])),
            "/user/packages" => (200, json!([{"name": "perso", "updated_at": null}])),
            "/user/packages/container/perso/versions" => (
                200,
                json!([{"id": 9, "name": "sha256:dddd", "created_at": "2026-12-02T10:00:00Z", "metadata": {"package_type": "container", "container": {"tags": ["2.0.0"]}}}]),
            ),
            _ => (404, json!({"message": "Not Found"})),
        }
    })
    .await
}

struct Banc {
    e: Env,
    github: Faux,
    digest: Arc<Mutex<String>>,
}

async fn banc_avec(regler: impl FnOnce(&mut Config)) -> Banc {
    let digest = Arc::new(Mutex::new("sha256:cccc".to_string()));
    let github = faux_github(digest.clone()).await;
    let url = github.url.clone();
    let e = env_avec(move |c| {
        c.github_api_url = url;
        regler(c);
    })
    .await;
    Banc { e, github, digest }
}

async fn banc() -> Banc {
    banc_avec(|_| {}).await
}

async fn appel(e: &Env, qui: &str, methode: &str, chemin: &str, corps: Option<Value>) -> Rep {
    appel_sur(&e.app, Some(qui), methode, chemin, &[], corps).await
}

async fn connecter(e: &Env) -> Value {
    let r = appel(
        e,
        "admin",
        "PUT",
        "/registry",
        Some(json!({"token": JETON})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    r.json()
}

fn service(nom: &str, image: &str, tag: &str) -> Value {
    json!({
        "name": nom,
        "image": image,
        "tag": tag,
        "networks": ["plbls"],
        "healthcheck": {"test": ["CMD", "true"]},
        "stop_timeout_s": 1,
    })
}

async fn declarer(e: &Env, nom: &str, image: &str, tag: &str) {
    let r = e.post("admin", "/services", service(nom, image, tag)).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
}

async fn deployer(e: &Env, corps: Value) -> Value {
    let r = e
        .post("operateur", "/services/web/deployments", corps)
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let id = r.json()["deployment"]["id"].as_i64().unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let d = depot::lire(e.state.base(), id).await.unwrap().unwrap();
            if d.resultat != Resultat::EnCours && e.state.deploiements().get(id).is_none() {
                return e
                    .get("lecteur", &format!("/services/web/deployments/{id}"))
                    .await
                    .json();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("déploiement terminé")
}

fn sans_jeton(quoi: &str, texte: &str) {
    assert!(!texte.contains(JETON), "jeton dans {quoi} : {texte}");
    assert!(!texte.contains("S3CRET"), "jeton dans {quoi} : {texte}");
}

#[test]
fn identifiants_et_images_du_registre() {
    assert!(organisation_valide("Plblsfr"));
    assert!(organisation_valide("a-1"));
    for faux in ["", "plbls fr", "org/x", &"a".repeat(40)] {
        assert!(!organisation_valide(faux), "{faux}");
    }
    assert_eq!(
        image_du_paquet("Plblsfr", "Estompe-Web"),
        "ghcr.io/plblsfr/estompe-web"
    );
    assert_eq!(paquet_de("ghcr.io/plblsfr/web", "Plblsfr"), Some("web"));
    assert_eq!(
        paquet_de("ghcr.io/plblsfr/outils/cli", "PLBLSFR"),
        Some("outils/cli")
    );
    assert_eq!(paquet_de("ghcr.io/autre/web", "Plblsfr"), None);
    assert_eq!(paquet_de("ghcr.io.evil/plblsfr/web", "Plblsfr"), None);
    assert_eq!(paquet_de("redis", "Plblsfr"), None);
    let i = Identifiants {
        serveur: "ghcr.io".into(),
        utilisateur: "octo".into(),
        jeton: JETON.to_string().into(),
    };
    sans_jeton("Debug", &format!("{i:?}"));
    assert!(format!("{i:?}").contains("octo"));
}

#[tokio::test]
async fn connexion_jeton_chiffre_jamais_rendu_ni_journalise() {
    let logs = journaux();
    let b = banc().await;
    let e = &b.e;
    let r = e.get("lecteur", "/registry").await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json(), json!({"registry": null}));
    let r = connecter(e).await;
    let c = &r["registry"];
    assert_eq!(c["host"], "ghcr.io");
    assert_eq!(c["organization"], "Plblsfr");
    assert_eq!(c["username"], "octo");
    assert_eq!(c["updated_by"], "admin");
    assert!(c["updated_at"].as_str().unwrap().starts_with("20"));
    assert!(c["checked_at"].as_str().is_some());
    let requetes = b.github.requetes();
    assert_eq!(requetes.len(), 2);
    assert_eq!(requetes[0].chemin, "/user");
    assert_eq!(requetes[1].chemin, "/orgs/Plblsfr/packages");
    assert_eq!(requetes[1].requete, "package_type=container&per_page=1");
    for q in &requetes {
        assert_eq!(q.entete("authorization"), format!("Bearer {JETON}"));
        assert_eq!(q.entete("accept"), "application/vnd.github+json");
        assert_eq!(q.entete("x-github-api-version"), "2022-11-28");
        assert_eq!(q.entete("user-agent"), "quai");
    }
    let lu = e.get("lecteur", "/registry").await;
    assert_eq!(lu.json(), r);
    let r = appel(
        e,
        "admin",
        "PUT",
        "/registry",
        Some(json!({"token": JETON, "organization": "Plblsfr"})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    let chiffres: Vec<Vec<u8>> = sqlx::query_scalar("SELECT jeton FROM registre")
        .fetch_all(e.state.base())
        .await
        .unwrap();
    assert_eq!(chiffres.len(), 1);
    sans_jeton("base", &String::from_utf8_lossy(&chiffres[0]));
    declarer(e, "web", IMAGE, "1.2.0").await;
    for (route, _) in routes::table() {
        if route.methode == "DELETE" || route.chemin.ends_with("/logs/stream") {
            continue;
        }
        let chemin = route.chemin.replace("{name}", "web").replace("{id}", "1");
        let r = appel(e, "admin", route.methode.as_str(), &chemin, None).await;
        sans_jeton(&format!("{} {chemin}", route.methode), &r.texte());
    }
    let r = e.delete("admin", "/registry").await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let r = e.delete("admin", "/registry").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"], "not_found");
    assert_eq!(
        e.get("lecteur", "/registry").await.json()["registry"],
        Value::Null
    );
    let audit = e
        .get("lecteur", "/audit?target=registry:ghcr.io")
        .await
        .json();
    let entrees = audit["entries"].as_array().unwrap();
    let actions: Vec<(&str, &str)> = entrees
        .iter()
        .rev()
        .map(|x| (x["action"].as_str().unwrap(), x["result"].as_str().unwrap()))
        .collect();
    assert_eq!(
        actions,
        [
            ("registry.update", "ok"),
            ("registry.update", "ok"),
            ("registry.update", "failed"),
            ("registry.delete", "ok"),
            ("registry.delete", "failed"),
        ]
    );
    assert_eq!(
        entrees.last().unwrap()["details"],
        json!({"organization": "Plblsfr", "username": "octo"})
    );
    let journal: Vec<(String, String)> =
        sqlx::query_as("SELECT details, coalesce(message, '') FROM journal")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    sans_jeton("journal", &format!("{journal:?}"));
    let logs = logs.texte();
    assert!(logs.contains("registry.update"), "logs non capturés");
    sans_jeton("logs", &logs);
}

#[tokio::test]
async fn jeton_refuse_organisation_inconnue_et_github_injoignable() {
    let b = banc().await;
    let e = &b.e;
    let essai = |corps: Value| appel(e, "admin", "PUT", "/registry", Some(corps));
    let r = essai(json!({"token": "ghp_faux"})).await;
    assert_eq!(r.statut, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["error"], "registry_refused");
    assert!(r.json()["message"].as_str().unwrap().contains("refusé"));
    let r = essai(json!({"token": "ghp_S3CRET-sans-portee"})).await;
    assert_eq!(r.statut, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        r.json()["message"]
            .as_str()
            .unwrap()
            .contains("read:packages")
    );
    let r = essai(json!({"token": JETON, "organization": "Inconnue"})).await;
    assert_eq!(r.statut, StatusCode::UNPROCESSABLE_ENTITY);
    let r = essai(json!({"token": JETON, "organization": "Panne"})).await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "github_unavailable");
    for corps in [
        json!({}),
        json!({"token": JETON, "org": "x"}),
        json!({"token": JETON, "organization": "a/b"}),
        json!({"token": "ghp avec espace"}),
        json!({"token": ""}),
    ] {
        let r = essai(corps.clone()).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    assert_eq!(
        e.get("lecteur", "/registry").await.json()["registry"],
        Value::Null
    );
    let r = e.get("lecteur", "/registry/images").await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "registry_not_configured");
    let ferme = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = ferme.local_addr().unwrap();
    drop(ferme);
    let mut cfg = e.state.config().clone();
    cfg.github_api_url = format!("http://{adresse}");
    let sans_coffre = AppState::new(cfg.clone(), crate::base::memoire().await, e.moteur.clone());
    let app = routes::routeur(sans_coffre);
    let r = appel_sur(
        &app,
        Some("admin"),
        "PUT",
        "/registry",
        &[],
        Some(json!({"token": JETON})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json()["error"], "vault_unavailable");
    let injoignable = AppState::new(cfg, crate::base::memoire().await, e.moteur.clone())
        .avec_coffre(crate::coffre::chiffrement::Coffre::pour_tests());
    let app = routes::routeur(injoignable);
    let r = appel_sur(
        &app,
        Some("admin"),
        "PUT",
        "/registry",
        &[],
        Some(json!({"token": JETON})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "github_unavailable");
}

#[tokio::test]
async fn compte_utilisateur_connecte_ou_autre_au_lieu_d_une_organisation() {
    let b = banc().await;
    let e = &b.e;
    let essai = |corps: Value| appel(e, "admin", "PUT", "/registry", Some(corps));
    let r = essai(json!({"token": JETON, "organization": "Solo"})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let chemins: Vec<String> = b
        .github
        .requetes()
        .iter()
        .map(|q| q.chemin.clone())
        .collect();
    assert_eq!(
        chemins,
        ["/user", "/orgs/Solo/packages", "/users/Solo/packages"]
    );
    let r = e.get("lecteur", "/registry/images").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["images"][0]["image"], "ghcr.io/solo/outil");
    let r = essai(json!({"token": JETON, "organization": "octo"})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(b.github.requetes().last().unwrap().chemin, "/user");
    let r = e.get("lecteur", "/registry/images").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["images"][0]["image"], "ghcr.io/octo/perso");
    assert_eq!(b.github.requetes().last().unwrap().chemin, "/user/packages");
    declarer(e, "perso", "ghcr.io/octo/perso", "1.0.0").await;
    let r = e.get("lecteur", "/services/perso/tags").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert!(r.texte().contains("2.0.0"), "{}", r.texte());
    assert_eq!(
        b.github.requetes().last().unwrap().chemin,
        "/user/packages/container/perso/versions"
    );
}

#[tokio::test]
async fn images_paginees_avec_services_associes() {
    let b = banc().await;
    let e = &b.e;
    connecter(e).await;
    declarer(e, "web", IMAGE, "1.2.0").await;
    declarer(e, "web-bis", IMAGE, "1.2.0").await;
    declarer(e, "cache", "redis", "7").await;
    let r = e.get("lecteur", "/registry/images").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let images = r.json()["images"].as_array().unwrap().clone();
    assert_eq!(images.len(), 103);
    let noms: Vec<&str> = images.iter().map(|i| i["name"].as_str().unwrap()).collect();
    let mut tries = noms.clone();
    tries.sort();
    assert_eq!(noms, tries);
    let web = images.iter().find(|i| i["name"] == "web").unwrap();
    assert_eq!(
        web,
        &json!({"name": "web", "image": IMAGE, "updated_at": "2026-12-02T09:00:00Z", "services": ["web", "web-bis"]})
    );
    let cli = images.iter().find(|i| i["name"] == "outils/cli").unwrap();
    assert_eq!(cli["image"], "ghcr.io/plblsfr/outils/cli");
    assert_eq!(cli["services"], json!([]));
    let pages: Vec<String> = b
        .github
        .requetes()
        .iter()
        .skip(2)
        .map(|q| q.requete.clone())
        .collect();
    assert_eq!(
        pages,
        [
            "package_type=container&per_page=1",
            "package_type=container&per_page=100&page=1",
            "package_type=container&per_page=100&page=2"
        ]
    );
}

#[tokio::test]
async fn tags_tirage_authentifie_et_deploiement_par_digest() {
    let b = banc().await;
    let e = &b.e;
    declarer(e, "web", IMAGE, "1.2.0").await;
    declarer(e, "cache", "redis", "7").await;
    declarer(e, "outil", "ghcr.io/autre/outil", "1").await;
    let r = e.get("lecteur", "/services/web/tags").await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "registry_not_configured");
    connecter(e).await;
    let r = e.get("lecteur", "/services/absent/tags").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    for nom in ["cache", "outil"] {
        let r = e.get("lecteur", &format!("/services/{nom}/tags")).await;
        assert_eq!(r.statut, StatusCode::CONFLICT, "{nom}");
        assert_eq!(r.json()["error"], "not_registry_image");
    }
    for nom in ["web", "cache", "outil"] {
        let r = e
            .post("operateur", &format!("/services/{nom}/start"), json!({}))
            .await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    }
    assert_eq!(
        e.moteur.tirages(),
        [
            (format!("{IMAGE}:1.2.0"), Some("octo@ghcr.io".to_string())),
            ("redis:7".to_string(), None),
            (
                "ghcr.io/autre/outil:1".to_string(),
                Some("octo@ghcr.io".to_string())
            ),
        ]
    );
    e.moteur.ajouter_image(IMAGE, "1.4.0");
    let digest = e
        .moteur
        .references()
        .into_iter()
        .filter_map(|r| r.strip_prefix(&format!("{IMAGE}@")).map(str::to_string))
        .next_back()
        .unwrap();
    *b.digest.lock().unwrap() = digest.clone();
    let r = e.get("lecteur", "/services/web/tags").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let tags = |r: &Rep| -> Vec<(String, bool)> {
        r.json()["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["tag"].as_str().unwrap().to_string(),
                    t["deployed"].as_bool().unwrap(),
                )
            })
            .collect()
    };
    assert_eq!(r.json()["image"], IMAGE);
    assert_eq!(
        tags(&r),
        [
            ("1.4.0".into(), false),
            ("latest".into(), false),
            ("1.3.0".into(), false)
        ]
    );
    assert_eq!(
        r.json()["tags"][0],
        json!({"tag": "1.4.0", "digest": digest, "created_at": "2026-12-02T10:00:00Z", "deployed": false})
    );
    for faux in [
        json!({"tag": "1.4.0", "digest": "sha256:abc"}),
        json!({"tag": "1.4.0", "digest": format!("sha256:{}", "A".repeat(64))}),
        json!({"tag": "1.4.0", "digest": format!("md5:{}", "a".repeat(64))}),
    ] {
        let r = e
            .post("operateur", "/services/web/deployments", faux.clone())
            .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{faux}");
    }
    let d = deployer(e, json!({"tag": "1.4.0", "digest": digest})).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert_eq!(d["digest"], digest);
    assert_eq!(d["tag"], "1.4.0");
    assert!(
        d["events"][0]["data"]["message"]
            .as_str()
            .unwrap()
            .contains("épinglée")
    );
    let s = e.get("lecteur", "/services/web").await.json();
    assert_eq!(s["tag"], "1.4.0");
    let r = e.get("lecteur", "/services/web/tags").await;
    assert_eq!(
        tags(&r),
        [
            ("1.4.0".into(), true),
            ("latest".into(), true),
            ("1.3.0".into(), false)
        ]
    );
    let audit = e.get("lecteur", "/audit?target=service:web").await.json();
    assert_eq!(audit["entries"][0]["details"]["digest"], digest);
    let d = deployer(e, json!({"tag": "1.5.0"})).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert_eq!(
        e.moteur.tirages().last().unwrap(),
        &(format!("{IMAGE}:1.5.0"), Some("octo@ghcr.io".to_string()))
    );
    assert_eq!(
        b.github.requetes().last().unwrap().chemin,
        "/orgs/Plblsfr/packages/container/web/versions"
    );
}

#[tokio::test]
async fn associer_une_image_a_un_service() {
    let b = banc().await;
    let e = &b.e;
    declarer(e, "web", "nginx", "1.27").await;
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = appel(
        e,
        "admin",
        "PUT",
        "/services/web/image",
        Some(json!({"image": IMAGE})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let s = r.json();
    assert_eq!(s["image"], IMAGE);
    assert_eq!(s["tag"], "1.27");
    assert_eq!(s["containers"][0]["up_to_date"], false);
    assert_eq!(
        e.get("lecteur", "/services/web").await.json()["image"],
        IMAGE
    );
    for corps in [
        json!({"image": "Majuscules"}),
        json!({"image": "nginx:1"}),
        json!({"image": IMAGE, "tag": "x"}),
        json!({}),
    ] {
        let r = appel(
            e,
            "admin",
            "PUT",
            "/services/web/image",
            Some(corps.clone()),
        )
        .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    let r = appel(
        e,
        "admin",
        "PUT",
        "/services/absent/image",
        Some(json!({"image": IMAGE})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let audit = e.get("lecteur", "/audit?target=service:web").await.json();
    let ok = audit["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["action"] == "service.image" && x["result"] == "ok")
        .unwrap();
    assert_eq!(ok["details"], json!({"image": IMAGE}));
}

fn references_web(e: &Env) -> Vec<String> {
    let mut r: Vec<String> = e
        .moteur
        .references()
        .into_iter()
        .filter(|r| r.starts_with(&format!("{IMAGE}:")))
        .collect();
    r.sort();
    r
}

#[tokio::test]
async fn nettoyage_apres_deploiement_et_a_la_demande() {
    let b = banc_avec(|c| c.images_gardees = 2).await;
    let e = &b.e;
    declarer(e, "web", IMAGE, "1.2.0").await;
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    e.moteur.ajouter_image("postgres", "17");
    let d = deployer(e, json!({"tag": "1.3.0"})).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    let prune = d["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["data"]["step"] == "prune")
        .unwrap();
    assert_eq!(prune["data"]["status"], "done");
    assert!(
        prune["data"]["message"]
            .as_str()
            .unwrap()
            .starts_with("1 image(s) supprimée(s)")
    );
    assert_eq!(references_web(e), [format!("{IMAGE}:1.3.0")]);
    let d = deployer(e, json!({"tag": "1.4.0"})).await;
    assert!(
        !d["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["data"]["step"] == "prune")
    );
    deployer(e, json!({"tag": "1.5.0"})).await;
    assert_eq!(
        references_web(e),
        [format!("{IMAGE}:1.4.0"), format!("{IMAGE}:1.5.0")]
    );
    assert!(e.moteur.references().contains(&"postgres:17".to_string()));
    e.moteur.ajouter_image(IMAGE, "1.1.0");
    e.moteur.ajouter_image(IMAGE, "1.0.0");
    e.moteur.ajouter_conteneur(Conteneur {
        id: "id-ancien".into(),
        nom: "ancien".into(),
        image: format!("{IMAGE}:1.0.0"),
        etat: Etat::Arrete,
        statut: String::new(),
        sante: None,
        cree: 0,
        labels: Labels::new(),
        reseaux: vec![],
        montages: vec![],
        ports: vec![],
    });
    let r = e
        .post("admin", "/images/prune", json!({"dry_run": true}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["keep"], 2);
    assert_eq!(v["dry_run"], true);
    assert_eq!(v["kept"], 3);
    assert_eq!(v["errors"], json!([]));
    let retirees = v["removed"].as_array().unwrap();
    assert_eq!(retirees.len(), 1);
    assert_eq!(retirees[0]["service"], "web");
    assert_eq!(retirees[0]["references"][0], format!("{IMAGE}:1.1.0"));
    assert!(
        retirees[0]["references"][1]
            .as_str()
            .unwrap()
            .starts_with(&format!("{IMAGE}@sha256:"))
    );
    assert!(retirees[0]["id"].as_str().unwrap().starts_with("sha256:"));
    assert_eq!(references_web(e).len(), 4);
    let r = e.post("admin", "/images/prune", json!({"keep": 1})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["dry_run"], false);
    assert_eq!(v["removed"].as_array().unwrap().len(), 2);
    assert_eq!(v["kept"], 2);
    assert_eq!(
        references_web(e),
        [format!("{IMAGE}:1.0.0"), format!("{IMAGE}:1.5.0")]
    );
    for faux in [
        json!({"keep": 0}),
        json!({"keep": 51}),
        json!({"keep": -1}),
        json!({"force": true}),
    ] {
        let r = e.post("admin", "/images/prune", faux.clone()).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{faux}");
    }
    let r = appel(e, "admin", "POST", "/images/prune", None).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["keep"], 2);
    let audit = e.get("lecteur", "/audit?target=images").await.json();
    let entrees = audit["entries"].as_array().unwrap();
    assert_eq!(entrees.len(), 7);
    assert!(entrees.iter().all(|x| x["action"] == "images.prune"));
    assert_eq!(
        entrees[5]["details"],
        json!({"keep": 1, "dry_run": false, "removed": 2})
    );
}

#[tokio::test]
async fn reprise_tire_avec_le_jeton_du_registre() {
    let b = banc().await;
    let e = &b.e;
    connecter(e).await;
    let mut def = service("web", IMAGE, "1.2.0");
    def["origin"] = json!({"project": "plbls", "service": "web"});
    let r = e.post("admin", "/services", def).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    e.moteur.ajouter_conteneur(Conteneur {
        id: "id-dokploy-web".into(),
        nom: "plbls-web-1".into(),
        image: format!("{IMAGE}:1.2.0"),
        etat: Etat::EnCours,
        statut: "Up 3 days".into(),
        sante: Some(Sante::Saine),
        cree: 0,
        labels: Labels::from([
            (LABEL_PROJET_COMPOSE.to_string(), "plbls".to_string()),
            (LABEL_SERVICE_COMPOSE.to_string(), "web".to_string()),
        ]),
        reseaux: vec!["plbls".into()],
        montages: vec![],
        ports: vec![],
    });
    e.moteur.regler_image(
        &format!("{IMAGE}:1.2.0"),
        Regle {
            sante: Some(Sante::Saine),
            ..Default::default()
        },
    );
    let r = e
        .post("operateur", "/services/web/takeover", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let id = r.json()["deployment"]["id"].as_i64().unwrap();
    let d = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let d = depot::lire(e.state.base(), id).await.unwrap().unwrap();
            if d.resultat != Resultat::EnCours && e.state.deploiements().get(id).is_none() {
                return d;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("reprise terminée");
    assert_eq!(d.resultat, Resultat::Reussi, "{:?}", d.message);
    assert_eq!(
        e.moteur.tirages(),
        [(format!("{IMAGE}:1.2.0"), Some("octo@ghcr.io".to_string()))]
    );
}
