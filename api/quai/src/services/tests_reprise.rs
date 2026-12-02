use std::{
    net::IpAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use futures_util::FutureExt;
use serde_json::{Value, json};

use crate::{
    deploiement::{Resultat, depot},
    moteur::{
        Conteneur, Etat, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Labels, Montage, Moteur,
        Sante, TypeMontage, memoire::Regle,
    },
    proxy::{
        aiguilleur::Drainage,
        controle::{Aiguillage, FutProxy},
        route,
    },
    testutil::{Env, env_sur},
};

#[derive(Default)]
struct FauxProxy(Mutex<Vec<String>>);

impl Aiguillage for FauxProxy {
    fn recharger(&self) -> FutProxy<'_, usize> {
        self.0.lock().unwrap().push("reload".into());
        Box::pin(async { Ok(1) })
    }

    fn drainer(&self, cible: IpAddr, _delai: Duration) -> FutProxy<'_, Drainage> {
        self.0.lock().unwrap().push(format!("drain {cible}"));
        Box::pin(async {
            Ok(Drainage {
                restantes: 0,
                attendu_ms: 1,
            })
        })
    }
}

const IMAGE: &str = "ghcr.io/plblsfr/web";
const MOT_DE_PASSE: &str = "Redis-Secret-9f3k";
const ACL: &str = "Sablier-Secret-2b7q";

fn dokploy(service: &str, image: &str, reseaux: &[&str], volume: Option<&str>) -> Conteneur {
    Conteneur {
        id: format!("id-dokploy-{service}"),
        nom: format!("plbls-{service}-1"),
        image: image.into(),
        etat: Etat::EnCours,
        statut: "Up 3 days".into(),
        sante: Some(Sante::Saine),
        cree: 0,
        labels: Labels::from([
            (LABEL_PROJET_COMPOSE.to_string(), "plbls".to_string()),
            (LABEL_SERVICE_COMPOSE.to_string(), service.to_string()),
        ]),
        reseaux: reseaux.iter().map(|r| r.to_string()).collect(),
        montages: volume
            .map(|v| Montage {
                genre: TypeMontage::Volume,
                source: v.into(),
                cible: "/data".into(),
                lecture_seule: false,
            })
            .into_iter()
            .collect(),
        ports: vec![],
    }
}

fn reseau(e: &Env, nom: &str, interne: bool) {
    e.moteur
        .creer_reseau(nom, interne, &Labels::new())
        .now_or_never()
        .unwrap()
        .unwrap();
}

async fn banc(nom: &str, strategie: &str, routee: bool) -> (Env, Arc<FauxProxy>) {
    let proxy = Arc::new(FauxProxy::default());
    let e = env_sur(|_| {}, Some(proxy.clone())).await;
    reseau(&e, "plbls_default", false);
    let mut def = json!({
        "name": nom,
        "image": IMAGE,
        "tag": "1.2.0",
        "networks": ["plbls_default"],
        "healthcheck": {"test": ["CMD", "true"]},
        "strategy": strategie,
        "stop_timeout_s": 20,
        "origin": {"project": "plbls", "service": nom},
    });
    let volume = (strategie == "recreation").then(|| {
        e.moteur.creer_volume_externe("plbls_donnees");
        def["volumes"] = json!([{"source": "plbls_donnees", "target": "/data"}]);
        "plbls_donnees"
    });
    let r = e.post("admin", "/services", def).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    if routee {
        let r = e
            .post(
                "admin",
                "/routes",
                json!({"domain": "web.plbls.fr", "service": nom, "port": 80}),
            )
            .await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
    e.moteur.ajouter_conteneur(dokploy(
        nom,
        &format!("{IMAGE}:1.2.0"),
        &["plbls_default"],
        volume,
    ));
    e.moteur.regler_adresses(
        &format!("plbls-{nom}-1"),
        &[("plbls_default", "172.20.0.50")],
    );
    e.moteur.regler_image(
        &format!("{IMAGE}:1.2.0"),
        Regle {
            sante: Some(Sante::Saine),
            ..Default::default()
        },
    );
    (e, proxy)
}

async fn reprendre(e: &Env, nom: &str) -> i64 {
    let r = e
        .post("operateur", &format!("/services/{nom}/takeover"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let d = r.json()["deployment"].clone();
    assert_eq!(d["kind"], "takeover");
    d["id"].as_i64().unwrap()
}

async fn fin(e: &Env, nom: &str, id: i64) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let d = depot::lire(e.state.base(), id).await.unwrap().unwrap();
            if d.resultat != Resultat::EnCours && e.state.deploiements().get(id).is_none() {
                return e
                    .get("lecteur", &format!("/services/{nom}/deployments/{id}"))
                    .await
                    .json();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("reprise terminée")
}

fn etapes(d: &Value) -> Vec<String> {
    d["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "step")
        .map(|x| {
            format!(
                "{}:{}",
                x["data"]["step"].as_str().unwrap(),
                x["data"]["status"].as_str().unwrap()
            )
        })
        .collect()
}

fn position(ops: &[String], op: &str) -> usize {
    ops.iter()
        .position(|o| o == op)
        .unwrap_or_else(|| panic!("{op} absent de {ops:?}"))
}

fn etat(e: &Env, nom: &str) -> Option<Etat> {
    e.moteur.conteneur(nom).map(|c| c.etat)
}

async fn ecarts(e: &Env) -> Vec<(String, String)> {
    let r = e.get("lecteur", "/reconciliation").await.json();
    r["drifts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["kind"].as_str().unwrap().to_string(),
                d["service"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[tokio::test]
async fn reprise_bleu_vert_retour_arriere_puis_fin_de_migration() {
    let (e, proxy) = banc("web", "bleu-vert", true).await;
    let r = e.get("lecteur", "/services/web").await.json();
    assert_eq!(r["legacy_containers"][0]["name"], "plbls-web-1");
    assert_eq!(r["legacy_containers"][0]["state"], "running");
    assert_eq!(r["legacy_containers"][0]["health"], "healthy");
    assert_eq!(r["containers"], json!([]));
    assert_eq!(
        ecarts(&e).await,
        [("legacy_running".to_string(), "web".to_string())]
    );
    let rapport = e.get("lecteur", "/reconciliation").await.json();
    assert_eq!(
        (
            rapport["legacy_containers"].as_u64(),
            rapport["ignored_containers"].as_u64()
        ),
        (Some(1), Some(0))
    );
    let c = e.get("lecteur", "/containers").await.json();
    assert_eq!(c["containers"][0]["legacy_of"], "web");
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert!(
        ecarts(&e)
            .await
            .contains(&("legacy_running".to_string(), "web".to_string()))
    );
    e.post("operateur", "/services/web/stop", json!({})).await;

    let avant = e.moteur.operations().len();
    let id = reprendre(&e, "web").await;
    let d = fin(&e, "web", id).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert_eq!(
        etapes(&d),
        [
            "pull:started",
            "pull:done",
            "create:started",
            "create:done",
            "health:started",
            "health:done",
            "switch:started",
            "switch:done",
            "stop_origin:started",
            "stop_origin:done",
            "stop_old:started",
            "stop_old:done",
        ]
    );
    let ops = e.moteur.operations()[avant..].to_vec();
    assert!(
        position(&ops, "demarrer quai-web-vert") < position(&ops, "arreter(20s) plbls-web-1"),
        "{ops:?}"
    );
    assert!(
        position(&ops, "arreter(20s) plbls-web-1") < position(&ops, "supprimer quai-web"),
        "{ops:?}"
    );
    assert!(!ops.iter().any(|o| o == "supprimer plbls-web-1"), "{ops:?}");
    let spec = e.moteur.spec_creee("quai-web-vert").unwrap();
    assert_eq!(spec.reseaux, ["plbls_default"]);
    assert_eq!(spec.alias, ["web"]);
    let nouvelle =
        e.moteur.inspecter("quai-web-vert").await.unwrap().adresses["plbls_default"].clone();
    assert_eq!(
        route::cible(e.state.base(), "web")
            .await
            .unwrap()
            .unwrap()
            .to_string(),
        nouvelle
    );
    assert!(proxy.0.lock().unwrap().contains(&"reload".to_string()));
    assert_eq!(etat(&e, "plbls-web-1"), Some(Etat::Arrete));
    let r = e.get("lecteur", "/services/web").await.json();
    assert_eq!(r["desired_state"], "running");
    assert_eq!(r["legacy_containers"][0]["state"], "exited");
    assert!(ecarts(&e).await.is_empty(), "{:?}", ecarts(&e).await);
    let r = e
        .post("operateur", "/services/web/takeover", json!({}))
        .await;
    assert_eq!(r.json()["error"], "already_taken_over", "{}", r.texte());

    let avant = e.moteur.operations().len();
    let r = e
        .post("operateur", "/services/web/handback", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["desired_state"], "stopped");
    assert_eq!(v["action"]["legacy_started"], json!(["plbls-web-1"]));
    assert_eq!(v["action"]["removed"], json!(["quai-web-vert"]));
    assert_eq!(v["action"]["proxy_target"], "172.20.0.50");
    let ops = e.moteur.operations()[avant..].to_vec();
    assert!(
        position(&ops, "demarrer plbls-web-1") < position(&ops, "arreter(20s) quai-web-vert"),
        "{ops:?}"
    );
    assert!(ops.contains(&"supprimer quai-web-vert".to_string()));
    assert_eq!(
        route::cible(e.state.base(), "web")
            .await
            .unwrap()
            .unwrap()
            .to_string(),
        "172.20.0.50"
    );
    assert_eq!(etat(&e, "plbls-web-1"), Some(Etat::EnCours));
    assert!(e.moteur.conteneur("quai-web-vert").is_none());

    let r = e
        .post("admin", "/services/web/release-origin", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "legacy_running");
    let id = reprendre(&e, "web").await;
    assert_eq!(fin(&e, "web", id).await["result"], "succeeded");
    let r = e
        .post("operateur", "/services/web/release-origin", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let r = e
        .post("admin", "/services/web/release-origin", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["action"]["legacy_removed"], json!(["plbls-web-1"]));
    assert_eq!(r.json()["legacy_containers"], json!([]));
    assert!(e.moteur.conteneur("plbls-web-1").is_none());
    for chemin in ["/services/web/handback", "/services/web/takeover"] {
        let r = e.post("operateur", chemin, json!({})).await;
        assert_eq!(r.json()["error"], "no_legacy_container", "{chemin}");
    }
    let journal = e.get("lecteur", "/audit?target=service:web").await.json();
    let actions: Vec<(&str, &str)> = journal["entries"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|x| (x["action"].as_str().unwrap(), x["result"].as_str().unwrap()))
        .filter(|(a, _)| {
            a.starts_with("service.takeover")
                || a.starts_with("service.handback")
                || a.starts_with("service.release")
        })
        .collect();
    assert_eq!(
        actions,
        [
            ("service.takeover", "ok"),
            ("service.takeover", "failed"),
            ("service.handback", "ok"),
            ("service.release_origin", "failed"),
            ("service.takeover", "ok"),
            ("service.release_origin", "ok"),
            ("service.handback", "failed"),
            ("service.takeover", "failed"),
        ]
    );
}

#[tokio::test]
async fn reprise_recreation_arrete_l_origine_avant_de_demarrer() {
    let (e, _) = banc("cache", "recreation", false).await;
    e.moteur.ajouter_image(IMAGE, "1.2.0");
    e.moteur.regler_image(
        &format!("{IMAGE}:1.2.0"),
        Regle {
            sante: Some(Sante::Saine),
            ..Default::default()
        },
    );
    let avant = e.moteur.operations().len();
    let id = reprendre(&e, "cache").await;
    let d = fin(&e, "cache", id).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert!(etapes(&d).contains(&"switch:skipped".to_string()));
    let ops = e.moteur.operations()[avant..].to_vec();
    assert!(!ops.iter().any(|o| o.starts_with("tirer")), "{ops:?}");
    assert!(
        position(&ops, "arreter(20s) plbls-cache-1") < position(&ops, "creer quai-cache-vert"),
        "{ops:?}"
    );
    assert!(
        !ops.iter().any(|o| o.starts_with("creer_volume")),
        "{ops:?}"
    );
    assert_eq!(
        e.moteur.spec_creee("quai-cache-vert").unwrap().montages[0].source,
        "plbls_donnees"
    );
    assert_eq!(etat(&e, "plbls-cache-1"), Some(Etat::Arrete));
    assert_eq!(etat(&e, "quai-cache-vert"), Some(Etat::EnCours));

    let avant = e.moteur.operations().len();
    let r = e
        .post("operateur", "/services/cache/handback", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["action"]["proxy_target"], Value::Null);
    let ops = e.moteur.operations()[avant..].to_vec();
    assert!(
        position(&ops, "supprimer quai-cache-vert") < position(&ops, "demarrer plbls-cache-1"),
        "{ops:?}"
    );
}

#[tokio::test]
async fn sante_en_echec_l_origine_n_est_pas_touchee() {
    let (e, _) = banc("web", "bleu-vert", true).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.2.0"),
        Regle {
            sante: Some(Sante::Malsaine),
            ..Default::default()
        },
    );
    let avant = e.moteur.operations().len();
    let id = reprendre(&e, "web").await;
    let d = fin(&e, "web", id).await;
    assert_eq!(d["result"], "failed", "{d}");
    assert!(etapes(&d).contains(&"health:failed".to_string()));
    assert!(etapes(&d).contains(&"cleanup:done".to_string()));
    let ops = e.moteur.operations()[avant..].to_vec();
    assert!(!ops.iter().any(|o| o.ends_with("plbls-web-1")), "{ops:?}");
    assert!(e.moteur.conteneur("quai-web-vert").is_none());
    assert_eq!(etat(&e, "plbls-web-1"), Some(Etat::EnCours));
    assert_eq!(route::cible(e.state.base(), "web").await.unwrap(), None);
    assert_eq!(
        e.get("lecteur", "/services/web").await.json()["desired_state"],
        "stopped"
    );

    let (e, _) = banc("cache", "recreation", false).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.2.0"),
        Regle {
            sante: Some(Sante::Malsaine),
            ..Default::default()
        },
    );
    let id = reprendre(&e, "cache").await;
    let d = fin(&e, "cache", id).await;
    assert_eq!(d["result"], "failed", "{d}");
    assert!(
        d["message"]
            .as_str()
            .unwrap()
            .contains("conteneur d'origine redémarré"),
        "{d}"
    );
    assert!(etapes(&d).contains(&"restore:done".to_string()));
    assert_eq!(etat(&e, "plbls-cache-1"), Some(Etat::EnCours));
    assert!(e.moteur.conteneur("quai-cache-vert").is_none());
}

const COMPOSE: &str = r#"
name: plbls
services:
  redis:
    image: redis:8-alpine
    command: [redis-server, --requirepass, "${REDIS_PASSWORD}", --user, sablier, "on", ">${SABLIER_REDIS_PASSWORD}"]
    volumes: [redis-data:/data]
    networks: [redis]
    healthcheck:
      test: ["CMD-SHELL", "redis-cli ping"]
  web:
    image: ghcr.io/plblsfr/web:1.0.0
    networks: [redis, default]
networks:
  redis:
    internal: true
volumes:
  redis-data:
"#;

#[tokio::test]
async fn import_adopte_volumes_et_reseaux_et_masque_le_conteneur_d_origine() {
    let e = env_sur(|_| {}, None).await;
    e.moteur.creer_volume_externe("plbls_redis-data");
    reseau(&e, "plbls_default", false);
    reseau(&e, "plbls_redis", true);
    e.moteur.ajouter_conteneur(dokploy(
        "redis",
        "redis:8-alpine",
        &["plbls_redis"],
        Some("plbls_redis-data"),
    ));
    e.moteur.regler_detail(
        "plbls-redis-1",
        [
            "redis-server",
            "--requirepass",
            MOT_DE_PASSE,
            "--user",
            "sablier",
            "on",
            &format!(">{ACL}"),
        ]
        .map(String::from)
        .to_vec(),
        vec![
            ("REDIS_PASSWORD".into(), MOT_DE_PASSE.into()),
            ("REDIS_VERSION".into(), "8".into()),
        ],
    );
    e.moteur.ajouter_conteneur(dokploy(
        "web",
        "ghcr.io/plblsfr/web:1.0.0",
        &["plbls_default", "plbls_redis"],
        None,
    ));
    let debut = e.moteur.operations().len();

    let r = e.get("lecteur", "/containers/plbls-redis-1").await;
    assert_eq!(r.statut, StatusCode::OK);
    let texte = r.texte();
    assert!(
        !texte.contains(MOT_DE_PASSE) && !texte.contains(ACL),
        "{texte}"
    );
    assert_eq!(
        r.json()["command"],
        json!([
            "redis-server",
            "--requirepass",
            "***",
            "--user",
            "sablier",
            "on",
            ">***"
        ])
    );
    assert!(r.json().get("env").is_none());

    let r = e
        .post("admin", "/volumes/plbls_redis-data/adopt", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["adopted"]["by"]["sub"], "sub-admin");
    let r = e.post("admin", "/volumes/inconnu/adopt", json!({})).await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    e.post("admin", "/volumes", json!({"name": "a-quai"})).await;
    let r = e.post("admin", "/volumes/a-quai/adopt", json!({})).await;
    assert_eq!(r.json()["error"], "already_managed");
    let r = e.post("admin", "/volumes/a-quai/release", json!({})).await;
    assert_eq!(r.json()["error"], "not_adopted");

    let env = format!("REDIS_PASSWORD={MOT_DE_PASSE}\nSABLIER_REDIS_PASSWORD={ACL}\n");
    let r = e
        .post(
            "admin",
            "/import/compose",
            json!({"compose": COMPOSE, "env": env, "project": "plbls"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(
        v["adopted"]["networks"],
        json!(["plbls_default", "plbls_redis"])
    );
    assert_eq!(v["adopted"]["volumes"], json!(["plbls_redis-data"]));
    let web = e.get("lecteur", "/services/web").await.json();
    assert_eq!(web["networks"], json!(["plbls_default", "plbls_redis"]));
    assert_eq!(web["origin"], json!({"project": "plbls", "service": "web"}));
    assert_eq!(web["legacy_containers"][0]["name"], "plbls-web-1");
    let mut e_ = ecarts(&e).await;
    e_.sort();
    assert_eq!(
        e_,
        [
            ("legacy_running".to_string(), "redis".to_string()),
            ("legacy_running".to_string(), "web".to_string())
        ]
    );

    let vols = e.get("lecteur", "/volumes").await.json();
    let redis = vols["volumes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "plbls_redis-data")
        .unwrap()
        .clone();
    assert_eq!(redis["managed"], true);
    assert_eq!(redis["adopted"]["released_at"], Value::Null);
    let res = e.get("lecteur", "/networks").await.json();
    let interne = res["networks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "plbls_redis")
        .unwrap()
        .clone();
    assert_eq!(
        (interne["managed"].clone(), interne["internal"].clone()),
        (json!(true), json!(true))
    );
    let r = e
        .post("admin", "/networks/plbls_redis/adopt", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());

    let r = e.delete("admin", "/volumes/plbls_redis-data").await;
    assert_eq!(r.json()["error"], "adopted", "{}", r.texte());
    let r = e
        .post("admin", "/volumes/plbls_redis-data/release", json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert!(r.json()["adopted"]["released_at"].is_string());
    let r = e.delete("admin", "/volumes/plbls_redis-data").await;
    assert_eq!(r.json()["error"], "docker_conflict", "{}", r.texte());
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        e.moteur.spec_creee("quai-web").unwrap().reseaux,
        ["plbls_default", "plbls_redis"]
    );
    let ops = e.moteur.operations()[debut..].to_vec();
    assert!(ops.contains(&"creer quai-web".to_string()), "{ops:?}");
    assert!(
        !ops.iter().any(|o| o.starts_with("creer_reseau plbls")
            || o == "creer_volume plbls_redis-data"
            || o.starts_with("supprimer_volume plbls")),
        "{ops:?}"
    );

    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e.get("lecteur", "/containers/plbls-redis-1").await;
    assert_eq!(
        r.json()["command"],
        json!([
            "redis-server",
            "--requirepass",
            "${REDIS_PASSWORD}",
            "--user",
            "sablier",
            "on",
            ">${SABLIER_REDIS_PASSWORD}"
        ]),
        "{}",
        r.texte()
    );

    let journal = e
        .get("lecteur", "/audit?target=volume:plbls_redis-data")
        .await
        .json();
    let actions: Vec<&str> = journal["entries"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|x| x["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "volume.adopt",
            "volume.delete",
            "volume.release",
            "volume.delete"
        ]
    );
}
