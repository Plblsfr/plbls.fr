use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use axum::http::StatusCode;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{Local, TimeZone};
use serde_json::{Value, json};

use super::{execution, sources::TRANSIT};
use crate::{
    alertes::Genre as GenreAlerte,
    moteur::{
        Conteneur, Etat, LABEL_EPHEMERE, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Labels,
        Montage, Moteur, Sortie, SpecEphemere, TypeMontage,
    },
    testutil::{Env, Rep, env_fichier as env},
};

pub const SECRET_S3: &str = "s3-S3CRET-tres-long-0042";
pub const MOT_DE_PASSE_PG: &str = "pg-S3CRET-mot-de-passe";

fn reussi(r: &Rep) -> Value {
    assert!(r.statut.is_success(), "{} : {}", r.statut, r.texte());
    r.json()
}

pub fn destination() -> Value {
    json!({
        "endpoint": "https://s3.gra.io.cloud.ovh.net/",
        "region": "gra",
        "bucket": "plbls-sauvegardes",
        "prefix": "/quai/",
        "access_key_id": "AKIA-QUAI",
        "secret_access_key": SECRET_S3,
    })
}

fn chemin_hote(spec: &SpecEphemere, chemin: &str) -> PathBuf {
    let m = spec
        .montages
        .iter()
        .find(|m| m.cible == TRANSIT)
        .expect("dossier de transit monté");
    PathBuf::from(&m.source).join(chemin.trim_start_matches(&format!("{TRANSIT}/")))
}

fn apres<'a>(spec: &'a SpecEphemere, option: &str) -> Option<&'a str> {
    let i = spec.commande.iter().position(|a| a == option)?;
    spec.commande.get(i + 1).map(String::as_str)
}

pub type Mots = Arc<Mutex<Vec<String>>>;

pub fn simuler(e: &Env) -> Mots {
    let mots: Mots = Arc::default();
    let vus = mots.clone();
    e.moteur.regler_ephemere(move |spec| {
        if let Some((_, v)) = spec.env.iter().find(|(k, _)| k == "PGPASSWORD") {
            vus.lock().unwrap().push(v.clone());
        }
        if spec.montages.iter().any(|m| m.source == "casse") {
            return Sortie {
                code: 2,
                journal: vec!["tar: /volume: lecture impossible".into()],
            };
        }
        let ecrire = |chemin: &str, contenu: Vec<u8>| {
            std::fs::write(chemin_hote(spec, chemin), contenu).unwrap();
        };
        match (
            spec.commande[0].as_str(),
            spec.commande.get(1).map(String::as_str),
        ) {
            ("psql", _) => ecrire(apres(spec, "-o").unwrap(), b"plbls\nsecurity\n".to_vec()),
            ("pg_dump", _) => {
                let base = spec.commande.last().unwrap();
                ecrire(
                    apres(spec, "-f").unwrap(),
                    format!("PGDMP {base} {}", "x".repeat(4000)).into_bytes(),
                );
            }
            ("tar", Some("-cf")) => {
                let v = &spec.montages[1].source;
                ecrire(
                    &spec.commande[2],
                    format!("archive {v}").repeat(100).into_bytes(),
                );
            }
            _ => {}
        }
        Sortie::default()
    });
    mots
}

pub async fn configurer(e: &Env) -> Value {
    reussi(
        &e.appel("admin", "PUT", "/backups/destination", Some(destination()))
            .await,
    )
}

pub async fn libre(e: &Env) {
    for _ in 0..500 {
        if e.state.sauvegardes().activite().is_none() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panic!("opération de sauvegarde sans fin");
}

pub async fn creer_cible(e: &Env, corps: Value) -> i64 {
    let r = e.post("admin", "/backups/targets", corps).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    r.json()["id"].as_i64().unwrap()
}

pub async fn lancer(e: &Env, cible: i64) -> Value {
    let r = e
        .post(
            "operateur",
            &format!("/backups/targets/{cible}/run"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let id = r.json()["run"]["id"].as_i64().unwrap();
    assert_eq!(r.json()["run"]["result"], "running");
    libre(e).await;
    reussi(&e.get("lecteur", &format!("/backups/runs/{id}")).await)
}

async fn mot_de_passe_pg(e: &Env) {
    reussi(
        &e.post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "commun", "key": "POSTGRES_PASSWORD", "value": MOT_DE_PASSE_PG, "secret": true}]}),
        )
        .await,
    );
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    e.moteur
        .creer_reseau("postgres-net", false, &Labels::new())
        .await
        .unwrap();
}

async fn service_web(e: &Env) {
    e.moteur.ajouter_image("ghcr.io/plblsfr/web", "1.2.0");
    let r = e
        .post(
            "admin",
            "/services",
            json!({"name": "web", "image": "ghcr.io/plblsfr/web", "tag": "1.2.0",
                "volumes": [{"source": "web-donnees", "target": "/data"}]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    reussi(&e.post("operateur", "/services/web/start", json!({})).await);
}

fn actions(e: &Rep) -> Vec<(String, String, String)> {
    e.json()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|x| {
            (
                x["action"].as_str().unwrap().to_string(),
                x["target"].as_str().unwrap().to_string(),
                x["result"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn noms(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn trois_genres_sauvegardes_de_bout_en_bout() {
    let e = env().await;
    let mots = simuler(&e);
    let r = e.get("lecteur", "/backups").await;
    assert_eq!(reussi(&r)["destination"]["configured"], false);
    let r = e.post("admin", "/backups/targets/1/run", json!({})).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let c = configurer(&e).await;
    assert_eq!(c["repository"], "created");
    assert_eq!(c["imported_key"], false);
    assert_eq!(c["destination"]["prefix"], "quai");
    assert_eq!(
        c["destination"]["endpoint"],
        "https://s3.gra.io.cloud.ovh.net"
    );
    assert_eq!(
        c["destination"]["key_fingerprint"].as_str().unwrap().len(),
        16
    );
    assert!(e.stockage.objets().contains_key("quai/config"));
    mot_de_passe_pg(&e).await;
    service_web(&e).await;
    let etat = creer_cible(
        &e,
        json!({"name": "etat", "kind": "etat", "schedule": "0 4 * * *"}),
    )
    .await;
    let pg = creer_cible(
        &e,
        json!({"name": "postgres-main", "kind": "postgres", "retention": {"daily": 7},
            "postgres": {"password": {"scope": "commun", "key": "POSTGRES_PASSWORD"}}}),
    )
    .await;
    let vol = creer_cible(
        &e,
        json!({"name": "volumes", "kind": "volumes", "volumes": [{"name": "web-donnees", "pause": true}]}),
    )
    .await;
    let r = e
        .post(
            "admin",
            "/backups/targets",
            json!({"name": "autre", "kind": "postgres", "postgres": {"password": {"scope": "commun", "key": "ABSENT"}}}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    let r = e
        .post(
            "admin",
            "/backups/targets",
            json!({"name": "etat", "kind": "etat"}),
        )
        .await;
    assert_eq!(r.json()["error"], "backup_target_exists");

    let x = lancer(&e, etat).await;
    assert_eq!(x["result"], "succeeded", "{x}");
    assert_eq!(x["trigger"], "manual");
    assert_eq!(x["author"]["sub"], "sub-operateur");
    assert_eq!(noms(&x["elements"]), ["quai.db"]);
    assert_eq!(x["elements"][0]["kind"], "etat");
    assert!(x["total_size"].as_i64().unwrap() > 0);

    let x = lancer(&e, pg).await;
    assert_eq!(x["result"], "succeeded", "{x}");
    assert_eq!(noms(&x["elements"]), ["plbls", "security"]);
    assert!(mots.lock().unwrap().iter().all(|m| m == MOT_DE_PASSE_PG));
    assert_eq!(mots.lock().unwrap().len(), 3);
    let specs = e.moteur.ephemeres();
    let dump = specs.iter().find(|s| s.commande[0] == "pg_dump").unwrap();
    assert_eq!(dump.image, "postgres:17-alpine");
    assert_eq!(dump.reseau.as_deref(), Some("postgres-net"));
    assert!(
        dump.commande
            .windows(2)
            .any(|w| w == ["-h", "postgres-main"])
    );
    assert!(dump.commande.contains(&"-Fc".to_string()));

    let x = lancer(&e, vol).await;
    assert_eq!(x["result"], "succeeded", "{x}");
    assert_eq!(noms(&x["elements"]), ["web-donnees"]);
    let ops = e.moteur.operations();
    let pause = ops
        .iter()
        .position(|o| o == "pause quai-web")
        .expect("pause");
    let tar = ops
        .iter()
        .position(|o| o == "executer alpine:3.21 tar")
        .unwrap();
    let reprise = ops.iter().position(|o| o == "reprendre quai-web").unwrap();
    assert!(pause < tar && tar < reprise, "{ops:?}");
    let archive = e
        .moteur
        .ephemeres()
        .into_iter()
        .find(|s| s.commande[0] == "tar")
        .unwrap();
    assert!(archive.montages[1].lecture_seule);
    assert_eq!(
        archive.labels.get(LABEL_EPHEMERE).map(String::as_str),
        Some("sauvegarde")
    );

    let transit = e.state.config().dossier_sauvegardes.join("executions");
    assert_eq!(std::fs::read_dir(&transit).unwrap().count(), 0);

    let r = reussi(&e.get("lecteur", "/backups/snapshots").await);
    let liste = r["snapshots"].as_array().unwrap();
    assert_eq!(liste.len(), 3);
    assert!(liste.iter().all(|s| s["verification"] == "unverified"));
    let s = reussi(
        &e.get("lecteur", "/backups/snapshots?target=postgres-main")
            .await,
    );
    let id = s["snapshots"][0]["id"].as_str().unwrap().to_string();
    let detail = reussi(&e.get("lecteur", &format!("/backups/snapshots/{id}")).await);
    assert_eq!(noms(&detail["elements"]), ["plbls", "security"]);

    let resume = reussi(&e.get("lecteur", "/backups").await);
    assert_eq!(resume["snapshots"], 3);
    assert!(resume["total_size"].as_i64().unwrap() > 0);
    assert_eq!(resume["activity"], Value::Null);
    assert_eq!(resume["verify_schedule"], "0 5 * * 0");
    let cibles = resume["targets"].as_array().unwrap();
    let t = cibles.iter().find(|t| t["name"] == "etat").unwrap();
    assert_eq!(t["last_run"]["result"], "succeeded");
    assert!(t["next_run_at"].is_string());
    assert!(t["last_snapshot"]["id"].is_string());
    let runs = reussi(&e.get("lecteur", "/backups/runs?target=volumes").await);
    assert_eq!(runs["runs"].as_array().unwrap().len(), 1);
    let runs = reussi(&e.get("lecteur", "/backups/runs?limit=2").await);
    assert_eq!(runs["runs"].as_array().unwrap().len(), 2);
    assert!(runs["next"].is_i64());

    let r = e
        .appel(
            "admin",
            "PUT",
            &format!("/backups/targets/{etat}"),
            Some(json!({"schedule": null, "enabled": false, "retention": {"daily": 3}})),
        )
        .await;
    let t = reussi(&r);
    assert_eq!(
        (
            t["schedule"].clone(),
            t["enabled"].clone(),
            t["next_run_at"].clone()
        ),
        (Value::Null, json!(false), Value::Null)
    );
    let r = e
        .appel(
            "admin",
            "PUT",
            &format!("/backups/targets/{etat}"),
            Some(json!({"name": "autre"})),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e.delete("admin", &format!("/backups/targets/{vol}")).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        reussi(&e.get("lecteur", "/backups/snapshots?target=volumes").await)["snapshots"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let journal = e.get("lecteur", "/audit").await;
    let a = actions(&journal);
    for attendu in [
        ("backup.destination.update", "backup:destination", "ok"),
        (
            "backup.target.create",
            &format!("backup:target/{pg}") as &str,
            "ok",
        ),
        ("backup.run", &format!("backup:target/{vol}"), "ok"),
        (
            "backup.target.update",
            &format!("backup:target/{etat}"),
            "failed",
        ),
        (
            "backup.target.delete",
            &format!("backup:target/{vol}"),
            "ok",
        ),
    ] {
        assert!(
            a.iter()
                .any(|(x, y, z)| (x.as_str(), y.as_str(), z.as_str()) == attendu),
            "{attendu:?} absent de {a:?}"
        );
    }
    assert!(e.alertes.alertes().is_empty());
}

#[tokio::test]
async fn element_en_echec_et_retention() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    e.moteur.creer_volume_externe("bon");
    e.moteur.creer_volume_externe("casse");
    let vol = creer_cible(
        &e,
        json!({"name": "volumes", "kind": "volumes", "volumes": [{"name": "bon"}, {"name": "casse"}]}),
    )
    .await;
    let x = lancer(&e, vol).await;
    assert_eq!(x["result"], "failed");
    assert_eq!(x["elements"][0]["result"], "succeeded");
    assert_eq!(x["elements"][1]["result"], "failed");
    assert!(
        x["elements"][1]["message"]
            .as_str()
            .unwrap()
            .contains("tar a échoué (code 2) : tar: /volume: lecture impossible"),
        "{x}"
    );
    let id = x["snapshot"].as_str().unwrap();
    let s = reussi(&e.get("lecteur", &format!("/backups/snapshots/{id}")).await);
    assert_eq!(noms(&s["elements"]), ["bon"]);
    let alertes = e.alertes.alertes();
    assert_eq!(alertes.len(), 1);
    assert_eq!(alertes[0].genre, GenreAlerte::Sauvegarde);
    assert!(alertes[0].message.contains("casse"));

    let etat = creer_cible(&e, json!({"name": "etat", "kind": "etat"})).await;
    let mut derniere = Value::Null;
    for _ in 0..3 {
        derniere = lancer(&e, etat).await;
        assert_eq!(derniere["result"], "succeeded");
    }
    assert_eq!(derniere["pruned_snapshots"], 1);
    let s = reussi(&e.get("lecteur", "/backups/snapshots?target=etat").await);
    let liste = s["snapshots"].as_array().unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0]["id"], derniere["snapshot"]);
    let manifestes = e
        .stockage
        .objets()
        .into_keys()
        .filter(|k| k.starts_with("quai/instantanes/etat/"))
        .count();
    assert_eq!(manifestes, 1);
    assert_eq!(
        reussi(&e.get("lecteur", "/backups/snapshots?target=volumes").await)["snapshots"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn verification_complete_et_bloc_altere() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    let etat = creer_cible(&e, json!({"name": "etat", "kind": "etat"})).await;
    let x = lancer(&e, etat).await;
    let id = x["snapshot"].as_str().unwrap().to_string();
    let r = e
        .post(
            "operateur",
            &format!("/backups/snapshots/{id}/verify"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    libre(&e).await;
    let s = reussi(&e.get("lecteur", &format!("/backups/snapshots/{id}")).await);
    assert_eq!(s["verification"], "verified", "{s}");
    assert!(s["verified_at"].is_string());
    let bloc = e
        .stockage
        .objets()
        .into_keys()
        .find(|k| k.starts_with("quai/blocs/"))
        .unwrap();
    let mut octets = e.stockage.objets()[&bloc].clone();
    let n = octets.len();
    octets[n - 1] ^= 0xff;
    e.stockage.remplacer(&bloc, octets);
    e.post(
        "operateur",
        &format!("/backups/snapshots/{id}/verify"),
        json!({}),
    )
    .await;
    libre(&e).await;
    let s = reussi(&e.get("lecteur", &format!("/backups/snapshots/{id}")).await);
    assert_eq!(s["verification"], "failed");
    assert!(
        s["verification_message"]
            .as_str()
            .unwrap()
            .contains("1 altéré"),
        "{s}"
    );
    let a = e.alertes.alertes();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].genre, GenreAlerte::Verification);
    assert_eq!(a[0].sujet, format!("backup:snapshot/{id}"));
    let r = e
        .post("operateur", "/backups/snapshots/inconnu/verify", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
}

async fn restaurer(e: &Env, qui: &str, id: &str, corps: Value) -> Rep {
    e.post(qui, &format!("/backups/snapshots/{id}/restore"), corps)
        .await
}

async fn restauree(e: &Env, id: &str, corps: Value) -> Value {
    let r = restaurer(e, "admin", id, corps).await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let rid = r.json()["restore"]["id"].as_i64().unwrap();
    libre(e).await;
    reussi(&e.get("lecteur", &format!("/backups/restores/{rid}")).await)
}

#[tokio::test]
async fn restaurations_vers_l_origine_et_vers_une_copie() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    mot_de_passe_pg(&e).await;
    service_web(&e).await;
    let pg = creer_cible(
        &e,
        json!({"name": "pg", "kind": "postgres", "postgres": {"password": {"scope": "commun", "key": "POSTGRES_PASSWORD"}, "databases": ["plbls"]}}),
    )
    .await;
    let vol = creer_cible(
        &e,
        json!({"name": "vol", "kind": "volumes", "volumes": [{"name": "web-donnees"}]}),
    )
    .await;
    let etat = creer_cible(&e, json!({"name": "etat", "kind": "etat"})).await;
    let s_pg = lancer(&e, pg).await["snapshot"]
        .as_str()
        .unwrap()
        .to_string();
    let s_vol = lancer(&e, vol).await["snapshot"]
        .as_str()
        .unwrap()
        .to_string();
    let s_etat = lancer(&e, etat).await["snapshot"]
        .as_str()
        .unwrap()
        .to_string();

    for (qui, statut) in [
        ("lecteur", StatusCode::FORBIDDEN),
        ("sauf-admin", StatusCode::FORBIDDEN),
    ] {
        let r = restaurer(
            &e,
            qui,
            &s_pg,
            json!({"element": "plbls", "mode": "copy", "confirm": true, "confirm_name": "plbls"}),
        )
        .await;
        assert_eq!(r.statut, statut);
        assert!(r.texte().contains("quai:admin"));
    }
    for corps in [
        json!({"element": "plbls", "mode": "original"}),
        json!({"element": "plbls", "mode": "original", "confirm": true}),
        json!({"element": "plbls", "mode": "original", "confirm": false, "confirm_name": "plbls"}),
        json!({"element": "plbls", "mode": "original", "confirm": true, "confirm_name": "security"}),
    ] {
        let r = restaurer(&e, "admin", &s_pg, corps.clone()).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
        assert_eq!(r.json()["error"], "confirmation_required");
    }
    let r = restaurer(&e, "admin", &s_etat, json!({"element": "quai.db", "mode": "original", "confirm": true, "confirm_name": "quai.db"})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = restaurer(
        &e,
        "admin",
        &s_pg,
        json!({"element": "absent", "mode": "copy", "confirm": true, "confirm_name": "absent"}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(
        e.moteur
            .ephemeres()
            .iter()
            .filter(|s| s.commande[0] == "pg_restore")
            .count(),
        0
    );

    let r = restauree(
        &e,
        &s_pg,
        json!({"element": "plbls", "mode": "original", "confirm": true, "confirm_name": "plbls"}),
    )
    .await;
    assert_eq!(r["result"], "succeeded", "{r}");
    assert_eq!(
        (
            r["mode"].as_str(),
            r["destination"].as_str(),
            r["kind"].as_str()
        ),
        (Some("original"), Some("plbls"), Some("postgres"))
    );
    let restore = e
        .moteur
        .ephemeres()
        .into_iter()
        .rfind(|s| s.commande[0] == "pg_restore")
        .unwrap();
    assert!(restore.commande.contains(&"--clean".to_string()));
    assert_eq!(apres(&restore, "-d"), Some("plbls"));
    assert_eq!(restore.commande.last().unwrap(), "/transit/plbls.dump");

    let r = restauree(
        &e,
        &s_pg,
        json!({"element": "plbls", "mode": "copy", "confirm": true, "confirm_name": "plbls"}),
    )
    .await;
    assert_eq!(r["result"], "succeeded", "{r}");
    let copie = r["destination"].as_str().unwrap().to_string();
    assert!(copie.starts_with("plbls_restauree_"), "{copie}");
    let specs = e.moteur.ephemeres();
    let createdb = specs.iter().rfind(|s| s.commande[0] == "createdb").unwrap();
    assert_eq!(createdb.commande.last(), Some(&copie));
    let restore = specs
        .iter()
        .rfind(|s| s.commande[0] == "pg_restore")
        .unwrap();
    assert!(!restore.commande.contains(&"--clean".to_string()));
    assert_eq!(apres(restore, "-d"), Some(copie.as_str()));

    let avant = e.moteur.operations().len();
    let r = restauree(&e, &s_vol, json!({"element": "web-donnees", "mode": "original", "confirm": true, "confirm_name": "web-donnees"})).await;
    assert_eq!(r["result"], "succeeded", "{r}");
    assert!(r["message"].as_str().unwrap().contains("quai-web"));
    let ops = e.moteur.operations()[avant..].to_vec();
    let arret = ops
        .iter()
        .position(|o| o.starts_with("arreter(") && o.ends_with("quai-web"))
        .unwrap();
    let vidage = ops
        .iter()
        .position(|o| o == "executer alpine:3.21 find")
        .unwrap();
    let extraction = ops
        .iter()
        .rposition(|o| o == "executer alpine:3.21 tar")
        .unwrap();
    let redemarrage = ops.iter().position(|o| o == "demarrer quai-web").unwrap();
    assert!(
        arret < vidage && vidage < extraction && extraction < redemarrage,
        "{ops:?}"
    );
    assert!(e.moteur.conteneur("quai-web").unwrap().etat.tourne());

    let r = restauree(&e, &s_vol, json!({"element": "web-donnees", "mode": "copy", "copy_name": "web-copie", "confirm": true, "confirm_name": "web-donnees"})).await;
    assert_eq!(r["result"], "succeeded", "{r}");
    assert!(
        e.moteur
            .volumes()
            .await
            .unwrap()
            .iter()
            .any(|v| v.nom == "web-copie")
    );
    let r = restauree(&e, &s_vol, json!({"element": "web-donnees", "mode": "copy", "copy_name": "web-copie", "confirm": true, "confirm_name": "web-donnees"})).await;
    assert_eq!(r["result"], "failed");
    assert!(r["message"].as_str().unwrap().contains("existe déjà"));
    assert_eq!(
        e.alertes.alertes().last().unwrap().genre,
        GenreAlerte::Restauration
    );

    let r = restauree(
        &e,
        &s_etat,
        json!({"element": "quai.db", "mode": "copy", "confirm": true, "confirm_name": "quai.db"}),
    )
    .await;
    assert_eq!(r["result"], "succeeded", "{r}");
    let fichier = PathBuf::from(r["destination"].as_str().unwrap());
    assert!(fichier.starts_with(e.state.config().dossier_sauvegardes.join("restaurations")));
    assert!(
        std::fs::read(&fichier)
            .unwrap()
            .starts_with(b"SQLite format 3")
    );

    let liste = reussi(&e.get("lecteur", "/backups/restores").await);
    assert_eq!(liste["restores"].as_array().unwrap().len(), 6);
    let tout = e.get("lecteur", "/audit?limit=200").await;
    let a = actions(&tout);
    assert!(
        a.iter()
            .filter(|(x, _, z)| x == "backup.restore" && z == "failed")
            .count()
            >= 6
    );
    assert_eq!(
        a.iter()
            .filter(|(x, _, z)| x == "backup.restore" && z == "ok")
            .count(),
        6
    );
}

fn redis_dokploy(etat: Etat) -> Conteneur {
    Conteneur {
        id: "id-dokploy-redis".into(),
        nom: "plbls-redis-1".into(),
        image: "redis:7-alpine".into(),
        etat,
        statut: String::new(),
        sante: None,
        cree: 0,
        labels: Labels::from([
            (LABEL_PROJET_COMPOSE.to_string(), "plbls".to_string()),
            (LABEL_SERVICE_COMPOSE.to_string(), "redis".to_string()),
        ]),
        reseaux: vec![],
        montages: vec![Montage {
            genre: TypeMontage::Volume,
            source: "plbls_redis-data".into(),
            cible: "/data".into(),
            lecture_seule: false,
        }],
        ports: vec![],
    }
}

#[tokio::test]
async fn volume_adopte_depuis_dokploy_sauvegarde_et_restaure() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    e.moteur.creer_volume_externe("plbls_redis-data");
    let r = e
        .post("admin", "/volumes/plbls_redis-data/adopt", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    e.moteur.ajouter_conteneur(redis_dokploy(Etat::EnCours));
    let vol = creer_cible(
        &e,
        json!({"name": "redis", "kind": "volumes", "volumes": [{"name": "plbls_redis-data", "pause": true}]}),
    )
    .await;
    let x = lancer(&e, vol).await;
    assert_eq!(x["result"], "succeeded", "{x}");
    assert_eq!(noms(&x["elements"]), ["plbls_redis-data"]);
    assert!(
        !e.moteur
            .operations()
            .iter()
            .any(|o| o == "pause plbls-redis-1")
    );
    let id = x["snapshot"].as_str().unwrap().to_string();
    let corps = json!({"element": "plbls_redis-data", "mode": "original", "confirm": true, "confirm_name": "plbls_redis-data"});

    let r = restauree(&e, &id, corps.clone()).await;
    assert_eq!(r["result"], "failed");
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("plbls-redis-1, hors des services Quai"),
        "{r}"
    );

    e.moteur.ajouter_conteneur(redis_dokploy(Etat::Arrete));
    let r = restauree(&e, &id, corps).await;
    assert_eq!(r["result"], "succeeded", "{r}");
    let v = reussi(&e.get("lecteur", "/volumes").await);
    let redis = v["volumes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "plbls_redis-data")
        .unwrap();
    assert_eq!(redis["managed"], true);
    assert_eq!(redis["adopted"]["released_at"], Value::Null);
}

#[tokio::test]
async fn une_operation_a_la_fois() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    let etat = creer_cible(&e, json!({"name": "etat", "kind": "etat"})).await;
    let id = lancer(&e, etat).await["snapshot"]
        .as_str()
        .unwrap()
        .to_string();
    let occupation = e
        .state
        .sauvegardes()
        .essayer(super::Activite::new("run", Some("etat"), None))
        .unwrap();
    for (qui, chemin, corps) in [
        (
            "operateur",
            format!("/backups/targets/{etat}/run"),
            json!({}),
        ),
        (
            "operateur",
            format!("/backups/snapshots/{id}/verify"),
            json!({}),
        ),
        (
            "admin",
            format!("/backups/snapshots/{id}/restore"),
            json!({"element": "quai.db", "mode": "copy", "confirm": true, "confirm_name": "quai.db"}),
        ),
        (
            "operateur",
            "/backups/snapshots/refresh".to_string(),
            json!({}),
        ),
    ] {
        let r = e.post(qui, &chemin, corps).await;
        assert_eq!(r.statut, StatusCode::CONFLICT, "{chemin}");
        assert_eq!(r.json()["error"], "backup_in_progress");
    }
    let r = e
        .appel("admin", "PUT", "/backups/destination", Some(destination()))
        .await;
    assert_eq!(r.json()["error"], "backup_in_progress");
    assert_eq!(
        reussi(&e.get("lecteur", "/backups").await)["activity"]["kind"],
        "run"
    );
    drop(occupation);
    let r = reussi(
        &e.post("operateur", "/backups/snapshots/refresh", json!({}))
            .await,
    );
    assert_eq!(r["snapshots"], 1);
}

#[tokio::test]
async fn cle_de_backup_incorrecte_et_reprise_sur_un_nouveau_vps() {
    let ancien = env().await;
    simuler(&ancien);
    configurer(&ancien).await;
    let etat = creer_cible(&ancien, json!({"name": "etat", "kind": "etat"})).await;
    let id = lancer(&ancien, etat).await["snapshot"]
        .as_str()
        .unwrap()
        .to_string();
    let r = ancien.post("admin", "/backups/key/reveal", json!({})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = ancien
        .post("operateur", "/backups/key/reveal", json!({"confirm": true}))
        .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let cle = reussi(
        &ancien
            .post("admin", "/backups/key/reveal", json!({"confirm": true}))
            .await,
    );
    let cle_b64 = cle["backup_key"].as_str().unwrap().to_string();
    assert_eq!(STANDARD.decode(&cle_b64).unwrap().len(), 32);
    assert_eq!(
        cle["key_fingerprint"],
        reussi(&ancien.get("lecteur", "/backups/destination").await)["key_fingerprint"]
    );

    let nouveau = env().await;
    simuler(&nouveau);
    for (k, v) in ancien.stockage.objets() {
        nouveau.stockage.remplacer(&k, v);
    }
    let r = nouveau
        .appel("admin", "PUT", "/backups/destination", Some(destination()))
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "backup_key_mismatch");
    let mut d = destination();
    d["backup_key"] = json!(STANDARD.encode([9u8; 32]));
    let r = nouveau
        .appel("admin", "PUT", "/backups/destination", Some(d.clone()))
        .await;
    assert_eq!(r.json()["error"], "backup_key_mismatch");
    assert_eq!(
        reussi(&nouveau.get("lecteur", "/backups/destination").await)["configured"],
        false
    );
    for faux in [json!("pas du base64 !"), json!(STANDARD.encode([1u8; 16]))] {
        d["backup_key"] = faux;
        let r = nouveau
            .appel("admin", "PUT", "/backups/destination", Some(d.clone()))
            .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    }
    let mut sans_secret = destination();
    sans_secret
        .as_object_mut()
        .unwrap()
        .remove("secret_access_key");
    let r = nouveau
        .appel("admin", "PUT", "/backups/destination", Some(sans_secret))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let mut http = destination();
    http["endpoint"] = json!("http://s3.example");
    let r = nouveau
        .appel("admin", "PUT", "/backups/destination", Some(http))
        .await;
    assert_eq!(
        (r.statut, r.json()["error"].clone()),
        (StatusCode::BAD_REQUEST, json!("invalid"))
    );

    d["backup_key"] = json!(cle_b64);
    let r = reussi(
        &nouveau
            .appel("admin", "PUT", "/backups/destination", Some(d))
            .await,
    );
    assert_eq!(r["repository"], "existing");
    assert_eq!(r["imported_key"], true);
    assert_eq!(r["snapshots"], 1);
    assert_eq!(r["destination"]["key_fingerprint"], cle["key_fingerprint"]);
    let s = reussi(
        &nouveau
            .get("lecteur", &format!("/backups/snapshots/{id}"))
            .await,
    );
    assert_eq!(s["target"], "etat");
    let r = restauree(
        &nouveau,
        &id,
        json!({"element": "quai.db", "mode": "copy", "confirm": true, "confirm_name": "quai.db"}),
    )
    .await;
    assert_eq!(r["result"], "succeeded", "{r}");
    let mut sans_secret = destination();
    sans_secret
        .as_object_mut()
        .unwrap()
        .remove("secret_access_key");
    let r = reussi(
        &nouveau
            .appel("admin", "PUT", "/backups/destination", Some(sans_secret))
            .await,
    );
    assert_eq!(r["imported_key"], false);
    assert_eq!(r["destination"]["key_fingerprint"], cle["key_fingerprint"]);
}

#[tokio::test]
async fn planification_des_sauvegardes_et_de_la_verification() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    creer_cible(
        &e,
        json!({"name": "etat", "kind": "etat", "schedule": "0 3 * * *"}),
    )
    .await;
    creer_cible(
        &e,
        json!({"name": "arretee", "kind": "etat", "schedule": "0 3 * * *", "enabled": false}),
    )
    .await;
    let l = |j, h, m| Local.with_ymd_and_hms(2026, 12, j, h, m, 0).unwrap();
    execution::tour_planifie(&e.state, &l(2, 2, 0), &l(2, 2, 59)).await;
    assert!(
        reussi(&e.get("lecteur", "/backups/runs").await)["runs"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    execution::tour_planifie(&e.state, &l(2, 2, 59), &l(2, 3, 0)).await;
    libre(&e).await;
    let runs = reussi(&e.get("lecteur", "/backups/runs").await);
    let runs = runs["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (
            runs[0]["target"].as_str(),
            runs[0]["trigger"].as_str(),
            runs[0]["result"].as_str()
        ),
        (Some("etat"), Some("scheduled"), Some("succeeded"))
    );
    assert_eq!(runs[0]["author"], Value::Null);
    execution::tour_planifie(&e.state, &l(6, 4, 59), &l(6, 5, 0)).await;
    libre(&e).await;
    let s = reussi(&e.get("lecteur", "/backups/snapshots").await);
    assert_eq!(s["snapshots"][0]["verification"], "verified");
}

#[tokio::test]
async fn interrompues_marquees_en_echec_au_redemarrage() {
    let e = env().await;
    simuler(&e);
    configurer(&e).await;
    let etat = creer_cible(&e, json!({"name": "etat", "kind": "etat"})).await;
    sqlx::query("INSERT INTO sauvegarde_executions (cible, nom_cible, genre, declenchement, debut, resultat) VALUES (?, 'etat', 'etat', 'manuel', 't', 'en_cours')")
        .bind(etat)
        .execute(e.state.base())
        .await
        .unwrap();
    sqlx::query("INSERT INTO sauvegarde_restaurations (cible, instantane, element, genre, mode, destination, sub, nom, debut, resultat) VALUES ('etat', 'x', 'quai.db', 'etat', 'copie', '', 's', 'n', 't', 'en_cours')")
        .execute(e.state.base())
        .await
        .unwrap();
    let transit = e.state.config().dossier_sauvegardes.join("executions/99");
    std::fs::create_dir_all(&transit).unwrap();
    std::fs::write(transit.join("reste.dump"), b"x").unwrap();
    assert_eq!(super::clore_interrompus(&e.state).await.unwrap(), 2);
    assert!(!transit.exists());
    let x = reussi(&e.get("lecteur", "/backups/runs").await);
    assert_eq!(x["runs"][0]["result"], "failed");
    assert!(
        x["runs"][0]["message"]
            .as_str()
            .unwrap()
            .contains("interrompu")
    );
    let r = reussi(&e.get("lecteur", "/backups/restores").await);
    assert_eq!(r["restores"][0]["result"], "failed");
}
