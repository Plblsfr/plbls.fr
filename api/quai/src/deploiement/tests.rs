use std::{
    net::IpAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{EnCours, Resultat, depot};
use crate::{
    moteur::{Etat, Sante, memoire::Regle},
    proxy::{
        aiguilleur::Drainage,
        controle::{Aiguillage, FutProxy},
        route,
    },
    testutil::{Env, env_sur},
};

#[derive(Default)]
struct FauxProxy(Mutex<Vec<String>>);

impl FauxProxy {
    fn ops(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl Aiguillage for FauxProxy {
    fn recharger(&self) -> FutProxy<'_, usize> {
        self.0.lock().unwrap().push("reload".into());
        Box::pin(async { Ok(1) })
    }

    fn drainer(&self, cible: IpAddr, delai: Duration) -> FutProxy<'_, Drainage> {
        self.0
            .lock()
            .unwrap()
            .push(format!("drain {cible} {}s", delai.as_secs()));
        Box::pin(async {
            Ok(Drainage {
                restantes: 0,
                attendu_ms: 3,
            })
        })
    }
}

const IMAGE: &str = "ghcr.io/plblsfr/web";

fn service(strategie: &str) -> Value {
    let mut v = json!({
        "name": "web",
        "image": IMAGE,
        "tag": "1.2.0",
        "networks": ["plbls"],
        "healthcheck": {"test": ["CMD", "true"]},
        "strategy": strategie,
        "stop_timeout_s": 20,
        "drain_timeout_s": 45,
    });
    if strategie == "recreation" {
        v["ports"] = json!([{"host": 8080, "container": 80}]);
    }
    v
}

async fn banc(strategie: &str, route: bool) -> (Env, Arc<FauxProxy>) {
    let proxy = Arc::new(FauxProxy::default());
    let e = env_sur(|_| {}, Some(proxy.clone())).await;
    let r = e.post("admin", "/services", service(strategie)).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    if route {
        let r = e
            .post(
                "admin",
                "/routes",
                json!({"domain": "web.plbls.fr", "service": "web", "port": 80}),
            )
            .await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    (e, proxy)
}

async fn deployer(e: &Env, tag: &str) -> i64 {
    let r = e
        .post(
            "operateur",
            "/services/web/deployments",
            json!({"tag": tag}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let d = r.json()["deployment"].clone();
    assert_eq!(d["result"], "running");
    assert_eq!(d["author"]["sub"], "sub-operateur");
    d["id"].as_i64().unwrap()
}

async fn fin(e: &Env, id: i64) -> Value {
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

async fn attendre_evenement(e: &Env, id: i64, genre: &str) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if depot::evenements(e.state.base(), id)
                .await
                .unwrap()
                .iter()
                .any(|x| x.genre == genre)
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("évènement attendu");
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

fn en_cours(e: &Env) -> Vec<String> {
    let mut n: Vec<String> = e
        .moteur
        .noms()
        .into_iter()
        .filter(|n| e.moteur.conteneur(n).unwrap().etat == Etat::EnCours)
        .collect();
    n.sort();
    n
}

fn depuis(ops: &[String], n: usize) -> Vec<String> {
    ops[n..].to_vec()
}

#[tokio::test]
async fn bleu_vert_sain_bascule_puis_arrete_l_ancienne() {
    let (e, proxy) = banc("bleu-vert", true).await;
    let ancienne = route::cible(e.state.base(), "web").await.unwrap().unwrap();
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sante: Some(Sante::Saine),
            lignes: vec!["écoute sur :80".into()],
            sort: None,
        },
    );
    let avant = e.moteur.operations().len();
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert_eq!(d["switched"], true);
    assert!(d["digest"].as_str().unwrap().starts_with("sha256:"));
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
            "drain:started",
            "drain:done",
            "stop_old:started",
            "stop_old:done",
            "prune:done",
        ]
    );
    let evenements = d["events"].as_array().unwrap();
    assert!(
        evenements
            .iter()
            .any(|x| x["kind"] == "log" && x["data"]["line"] == "écoute sur :80")
    );
    assert!(
        evenements
            .iter()
            .any(|x| x["kind"] == "health" && x["data"]["ok"] == true)
    );
    assert_eq!(evenements.last().unwrap()["kind"], "result");
    assert_eq!(en_cours(&e), ["quai-web-vert"]);
    let ops = depuis(&e.moteur.operations(), avant);
    assert_eq!(
        ops[..5],
        [
            "tirer ghcr.io/plblsfr/web:1.3.0",
            "creer quai-web-vert",
            "demarrer quai-web-vert",
            "arreter(20s) quai-web",
            "supprimer quai-web",
        ]
    );
    assert_eq!(ops[5], format!("supprimer_image {IMAGE}:1.2.0"));
    assert!(ops[6].starts_with(&format!("supprimer_image {IMAGE}@sha256:")));
    assert_eq!(ops.len(), 7);
    let nouvelle = route::cible(e.state.base(), "web").await.unwrap().unwrap();
    assert_ne!(nouvelle, ancienne);
    assert!(proxy.ops().contains(&format!("drain {ancienne} 45s")));
    let vert = e.moteur.conteneur("quai-web-vert").unwrap();
    assert_eq!(
        vert.image,
        format!("{IMAGE}@{}", d["digest"].as_str().unwrap())
    );
    assert_eq!(vert.labels["fr.plbls.quai.couleur"], "vert");
    assert_eq!(vert.labels["fr.plbls.quai.deploiement"], id.to_string());
    let s = e.get("lecteur", "/services/web").await.json();
    assert_eq!(s["tag"], "1.3.0");
    assert_eq!(s["containers"][0]["up_to_date"], true);
    let suivant = deployer(&e, "1.4.0").await;
    assert_eq!(fin(&e, suivant).await["result"], "succeeded");
    assert_eq!(en_cours(&e), ["quai-web-bleu"]);
    let h = e.get("lecteur", "/services/web/deployments").await.json();
    let ids: Vec<i64> = h["deployments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, [suivant, id]);
    let audit = e.get("lecteur", "/audit?target=service:web").await.json();
    assert_eq!(audit["entries"][0]["action"], "deployment.create");
    assert_eq!(audit["entries"][0]["details"]["deployment"], suivant);
}

#[tokio::test]
async fn bleu_vert_malsain_laisse_l_ancienne_intacte() {
    let (e, proxy) = banc("bleu-vert", true).await;
    let ancienne = route::cible(e.state.base(), "web").await.unwrap();
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sante: Some(Sante::Malsaine),
            ..Default::default()
        },
    );
    let avant = e.moteur.operations().len();
    let recharges = proxy.ops().len();
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "failed");
    assert_eq!(d["switched"], false);
    assert!(d["message"].as_str().unwrap().contains("unhealthy"), "{d}");
    assert!(etapes(&d).contains(&"health:failed".to_string()));
    assert!(etapes(&d).contains(&"cleanup:done".to_string()));
    assert_eq!(en_cours(&e), ["quai-web"]);
    assert!(e.moteur.conteneur("quai-web-vert").is_none());
    let ops = depuis(&e.moteur.operations(), avant);
    assert!(!ops.iter().any(|o| o.ends_with(" quai-web")), "{ops:?}");
    assert_eq!(proxy.ops().len(), recharges);
    assert_eq!(route::cible(e.state.base(), "web").await.unwrap(), ancienne);
    assert_eq!(
        e.get("lecteur", "/services/web").await.json()["tag"],
        "1.2.0"
    );
    let r = e
        .post(
            "operateur",
            &format!("/services/web/deployments/{id}/rollback"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "not_rollbackable");
}

#[tokio::test]
async fn sortie_du_conteneur_pendant_la_sante() {
    let (e, _) = banc("bleu-vert", false).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sort: Some(Etat::Arrete),
            ..Default::default()
        },
    );
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "failed");
    assert!(d["message"].as_str().unwrap().contains("arrêté"), "{d}");
    assert_eq!(en_cours(&e), ["quai-web"]);
}

#[tokio::test]
async fn sans_route_demarrage_sante_puis_arret_de_l_ancienne() {
    let (e, proxy) = banc("bleu-vert", false).await;
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert!(etapes(&d).contains(&"switch:skipped".to_string()));
    assert!(!etapes(&d).iter().any(|x| x.starts_with("drain")));
    assert!(!proxy.ops().iter().any(|o| o.starts_with("drain")));
    assert_eq!(en_cours(&e), ["quai-web-vert"]);
}

#[tokio::test]
async fn annulation_avant_la_bascule_puis_verrou() {
    let (e, _) = banc("bleu-vert", true).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sante: Some(Sante::Demarrage),
            ..Default::default()
        },
    );
    let id = deployer(&e, "1.3.0").await;
    attendre_evenement(&e, id, "health").await;
    let r = e
        .post(
            "operateur",
            "/services/web/deployments",
            json!({"tag": "1.4.0"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "deployment_in_progress");
    let r = e.post("operateur", "/services/web/stop", json!({}));
    let arret = tokio::time::timeout(Duration::from_millis(50), r).await;
    assert!(arret.is_err(), "une action attend la fin du déploiement");
    let r = e
        .post(
            "operateur",
            &format!("/services/web/deployments/{id}/cancel"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "cancelled");
    assert_eq!(d["switched"], false);
    assert_eq!(en_cours(&e), ["quai-web"]);
    assert!(e.moteur.conteneur("quai-web-vert").is_none());
    let r = e
        .post(
            "operateur",
            &format!("/services/web/deployments/{id}/cancel"),
            json!({}),
        )
        .await;
    assert_eq!(r.json()["error"], "deployment_finished");
    let r = e
        .post(
            "operateur",
            "/services/web/deployments/999/cancel",
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let suivant = deployer(&e, "1.4.0").await;
    assert_eq!(fin(&e, suivant).await["result"], "succeeded");
}

#[test]
fn annulation_refusee_apres_la_bascule() {
    let e = EnCours::new();
    assert!(e.basculer());
    assert_eq!(e.annuler().unwrap_err().code, "cutover_done");
    assert!(!e.annulation.is_cancelled());
    let e = EnCours::new();
    e.annuler().unwrap();
    assert!(e.annulation.is_cancelled());
    assert!(!e.basculer());
}

#[tokio::test]
async fn rollback_reprend_le_digest_epingle() {
    let (e, _) = banc("bleu-vert", true).await;
    let premier = deployer(&e, "1.2.0").await;
    let d1 = fin(&e, premier).await;
    assert_eq!(d1["result"], "succeeded");
    let digest = d1["digest"].as_str().unwrap().to_string();
    let second = deployer(&e, "1.3.0").await;
    assert_eq!(fin(&e, second).await["result"], "succeeded");
    e.moteur.ajouter_image(IMAGE, "1.2.0");
    let r = e
        .post(
            "operateur",
            &format!("/services/web/deployments/{premier}/rollback"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    let retour = r.json()["deployment"]["id"].as_i64().unwrap();
    assert_eq!(r.json()["deployment"]["rollback_of"], premier);
    let d = fin(&e, retour).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    assert_eq!(d["digest"], digest);
    assert_eq!(d["tag"], "1.2.0");
    let actifs = en_cours(&e);
    assert_eq!(actifs.len(), 1);
    assert_eq!(
        e.moteur.conteneur(&actifs[0]).unwrap().image,
        format!("{IMAGE}@{digest}")
    );
    assert_eq!(
        e.get("lecteur", "/services/web").await.json()["tag"],
        "1.2.0"
    );
    let audit = e.get("lecteur", "/audit?target=service:web").await.json();
    assert_eq!(audit["entries"][0]["action"], "deployment.rollback");
}

#[tokio::test]
async fn recreation_arrete_puis_demarre() {
    let (e, _) = banc("recreation", false).await;
    let avant = e.moteur.operations().len();
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "succeeded", "{d}");
    let ops = depuis(&e.moteur.operations(), avant);
    assert_eq!(
        ops[..5],
        [
            "tirer ghcr.io/plblsfr/web:1.3.0",
            "arreter(20s) quai-web",
            "creer quai-web-vert",
            "demarrer quai-web-vert",
            "supprimer quai-web",
        ]
    );
    assert!(
        ops[5..]
            .iter()
            .all(|o| o.starts_with(&format!("supprimer_image {IMAGE}")))
    );
    assert_eq!(en_cours(&e), ["quai-web-vert"]);
    let r = e
        .post(
            "operateur",
            &format!("/services/web/deployments/{id}/cancel"),
            json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
}

#[tokio::test]
async fn recreation_malsaine_redemarre_l_ancienne() {
    let (e, _) = banc("recreation", false).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sante: Some(Sante::Malsaine),
            ..Default::default()
        },
    );
    let id = deployer(&e, "1.3.0").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "failed");
    assert!(
        d["message"]
            .as_str()
            .unwrap()
            .contains("ancienne version redémarrée")
    );
    assert!(etapes(&d).contains(&"restore:done".to_string()));
    assert_eq!(en_cours(&e), ["quai-web"]);
}

#[tokio::test]
async fn image_introuvable_et_requetes_invalides() {
    let (e, _) = banc("bleu-vert", false).await;
    let id = deployer(&e, "introuvable").await;
    let d = fin(&e, id).await;
    assert_eq!(d["result"], "failed");
    assert_eq!(etapes(&d), ["pull:started", "pull:failed"]);
    assert_eq!(en_cours(&e), ["quai-web"]);
    for corps in [
        json!({"tag": "-x"}),
        json!({}),
        json!({"tag": "1", "image": "x"}),
    ] {
        let r = e
            .post("operateur", "/services/web/deployments", corps)
            .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    }
    let r = e
        .post(
            "operateur",
            "/services/absent/deployments",
            json!({"tag": "1"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = e.get("lecteur", "/services/web/deployments/999").await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn suivi_en_direct_par_sse() {
    let (e, _) = banc("bleu-vert", true).await;
    e.moteur.regler_image(
        &format!("{IMAGE}:1.3.0"),
        Regle {
            sante: Some(Sante::Demarrage),
            lignes: vec!["prêt bientôt".into()],
            sort: None,
        },
    );
    let id = deployer(&e, "1.3.0").await;
    attendre_evenement(&e, id, "health").await;
    let app = e.app.clone();
    let flux = tokio::spawn(async move {
        crate::testutil::appel_sur(
            &app,
            Some("lecteur"),
            "GET",
            &format!("/services/web/deployments/{id}/events"),
            &[],
            None,
        )
        .await
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!flux.is_finished());
    e.moteur.regler_sante("quai-web-vert", Some(Sante::Saine));
    let r = tokio::time::timeout(Duration::from_secs(10), flux)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.entetes["content-type"], "text/event-stream");
    let texte = r.texte();
    for attendu in [
        "event: step",
        "event: health",
        "event: log",
        "prêt bientôt",
        "event: result",
        "event: end",
        "\"succeeded\"",
    ] {
        assert!(texte.contains(attendu), "{attendu} absent de {texte}");
    }
    let ids: Vec<i64> = texte
        .lines()
        .filter_map(|l| l.strip_prefix("id: "))
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(ids.windows(2).all(|w| w[1] == w[0] + 1), "{ids:?}");
    assert_eq!(ids.first(), Some(&1));
    let fini = e
        .get("lecteur", &format!("/services/web/deployments/{id}/events"))
        .await
        .texte();
    assert!(fini.contains("event: end"));
}

#[tokio::test]
async fn coffre_marque_pas_a_jour_et_redeploie_en_bleu_vert() {
    let (e, _) = banc("bleu-vert", true).await;
    let s = e.get("lecteur", "/services/web").await.json();
    assert_eq!(s["containers"][0]["up_to_date"], true);
    let r = e
        .post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "web", "key": "API_TOKEN", "value": "jeton-1", "secret": true}]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        e.post("admin", "/vault/draft/apply", json!({}))
            .await
            .statut,
        StatusCode::OK
    );
    let s = e.get("lecteur", "/services/web").await.json();
    assert_eq!(s["containers"][0]["up_to_date"], false);
    assert!(!s.to_string().contains("jeton-1"));
    let rapport = e.get("lecteur", "/reconciliation").await.json();
    assert!(
        rapport["drifts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["kind"] == "outdated")
    );
    e.post(
        "admin",
        "/vault/draft",
        json!({"operations": [{"op": "set", "scope": "web", "key": "API_TOKEN", "value": "jeton-2", "secret": true}]}),
    )
    .await;
    let r = e
        .post("admin", "/vault/draft/apply", json!({"redeploy": true}))
        .await
        .json();
    assert_eq!(r["redeploy"][0]["result"], "ok", "{r}");
    assert_eq!(r["redeploy"][0]["detail"]["mode"], "blue_green");
    assert_eq!(en_cours(&e), ["quai-web-vert"]);
    let env: std::collections::BTreeMap<String, String> = e
        .moteur
        .env_cree("quai-web-vert")
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(env["API_TOKEN"], "jeton-2");
    let s = e.get("lecteur", "/services/web").await.json();
    assert_eq!(s["containers"][0]["up_to_date"], true);
    let id = r["redeploy"][0]["detail"]["deployment"].as_i64().unwrap();
    let d = depot::lire(e.state.base(), id).await.unwrap().unwrap();
    assert_eq!(d.tag, "1.2.0");
    assert_eq!(d.auteur.sub, "sub-admin");
}

#[tokio::test]
async fn relance_des_conteneurs_arretes_au_demarrage() {
    let (e, _) = banc("recreation", false).await;
    e.post(
        "admin",
        "/services",
        json!({"name": "cron", "image": IMAGE, "tag": "1"}),
    )
    .await;
    e.post("operateur", "/services/cron/start", json!({})).await;
    e.post("operateur", "/services/cron/stop", json!({})).await;
    let id = e.moteur.conteneur("quai-web").unwrap().id;
    crate::moteur::Moteur::arreter(e.moteur.as_ref(), &id, Duration::from_secs(1))
        .await
        .unwrap();
    let relances = crate::reconciliation::relancer_apres_demarrage(&e.state)
        .await
        .unwrap();
    assert_eq!(relances, ["quai-web"]);
    assert_eq!(en_cours(&e), ["quai-web"]);
    sqlx::query("INSERT INTO deploiements (service, image, tag, strategie, sub, nom, debut, resultat) VALUES ('web', 'x', '1', 'recreation', 's', 'n', 't', 'en_cours')")
        .execute(e.state.base())
        .await
        .unwrap();
    assert_eq!(depot::clore_interrompus(e.state.base()).await.unwrap(), 1);
}
