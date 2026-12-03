use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    moteur::{Etat, TypeMontage},
    routes,
    testutil::{Env, Rep, appel_sur, env, env_avec, faux_cloudflare, journaux},
};

const CLE_SAUVEGARDE: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";

const SECRETS: [&str; 8] = [
    "r3dis-S3CRET-commun",
    "g1phy-S3CRET-web",
    "t0ken-S3CRET-web",
    "f1chier-S3CRET-web",
    "n0uveau-S3CRET-web",
    crate::sauvegarde::tests_api::SECRET_S3,
    CLE_SAUVEGARDE,
    "cl0udflare-S3CRET-commun",
];

fn service(nom: &str) -> Value {
    json!({
        "name": nom,
        "image": "ghcr.io/plblsfr/web",
        "tag": "1.2.0",
        "env": {"RUST_LOG": "info"},
    })
}

async fn services(e: &Env) {
    e.moteur.ajouter_image("ghcr.io/plblsfr/web", "1.2.0");
    for nom in ["web", "api"] {
        let r = e.post("admin", "/services", service(nom)).await;
        assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    }
}

fn reussi(r: &Rep) -> Value {
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    r.json()
}

struct Journal(Vec<Rep>);

impl Journal {
    fn garder(&mut self, r: Rep) -> Value {
        let v = reussi(&r);
        self.0.push(r);
        v
    }
}

async fn peupler(e: &Env, j: &mut Journal) {
    services(e).await;
    let collage = format!(
        "DATABASE_URL=postgres://postgres-main:5432\nREDIS_PASSWORD=\"{}\"\nPUBLIC_URL=https://plbls.fr\n",
        SECRETS[0]
    );
    let ap = j.garder(
        e.post(
            "admin",
            "/vault/import/preview",
            json!({"scope": "commun", "text": collage}),
        )
        .await,
    );
    assert_eq!(ap["summary"]["new"], 3);
    j.garder(
        e.post(
            "admin",
            "/vault/import",
            json!({"scope": "commun", "text": collage}),
        )
        .await,
    );
    j.garder(e.post("admin", "/vault/draft/apply", json!({})).await);
    let r = j.garder(e.post("admin", "/services/web/start", json!({})).await);
    assert_eq!(r["desired_state"], "running");
    let collage = format!(
        "# export de Dokploy\nRUST_LOG=info,web=debug\nGIPHY_API_KEY={}\n\
         LIVEKIT_API_SECRET=${{{{vault.plbls.estompe:LIVEKIT_API_SECRET}}}}\n\
         DATABASE_URL=postgres://postgres-main:5432\nAPI_TOKEN='{}'\n",
        SECRETS[1], SECRETS[2]
    );
    let ap = j.garder(
        e.post(
            "admin",
            "/vault/import/preview",
            json!({"scope": "web", "text": collage}),
        )
        .await,
    );
    let statuts: Vec<(&str, &str)> = ap["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["key"].as_str().unwrap(), x["status"].as_str().unwrap()))
        .collect();
    assert_eq!(
        statuts,
        vec![
            ("RUST_LOG", "new"),
            ("GIPHY_API_KEY", "new"),
            ("LIVEKIT_API_SECRET", "to_decide"),
            ("DATABASE_URL", "to_decide"),
            ("API_TOKEN", "new"),
        ]
    );
    assert_eq!(ap["entries"][1]["secret"], true);
    assert_eq!(ap["entries"][3]["reason"], "common_duplicate");
    assert_eq!(ap["ignored_lines"], 1);
    let d = j.garder(
        e.post(
            "admin",
            "/vault/import",
            json!({"scope": "web", "text": collage}),
        )
        .await,
    );
    assert_eq!(d["added"], 4);
    let d = j.garder(
        e.post(
            "admin",
            "/vault/draft",
            json!({"operations": [
                {"op": "set", "scope": "web", "key": "TLS_KEY", "value": SECRETS[3], "secret": true, "injection": "file", "description": "clé TLS"},
                {"op": "inherit", "scope": "web", "key": "REDIS_PASSWORD"},
                {"op": "inherit", "scope": "api", "key": "PUBLIC_URL"},
            ]}),
        )
        .await,
    );
    assert_eq!(d["errors"], json!([]));
    assert_eq!(d["services"], json!(["api", "web"]));
    assert_eq!(d["operations"].as_array().unwrap().len(), 7);
    assert_eq!(d["operations"][1]["has_value"], true);
}

#[tokio::test]
async fn import_brouillon_puis_application_avec_redeploiement() {
    let e = env().await;
    let mut j = Journal(vec![]);
    peupler(&e, &mut j).await;
    let resume = j.garder(e.get("admin", "/vault").await);
    let web = resume["scopes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["scope"] == "web")
        .unwrap();
    assert_eq!(web["draft_changes"], 6);
    assert_eq!(resume["scopes"][0]["scope"], "commun");
    assert_eq!(resume["draft"]["services"], json!(["api", "web"]));
    let r = j.garder(
        e.post("admin", "/vault/draft/apply", json!({"redeploy": true}))
            .await,
    );
    assert_eq!(r["services"], json!(["api", "web"]));
    let redeploiement = r["redeploy"].as_array().unwrap();
    assert_eq!(redeploiement[0]["service"], "api");
    assert_eq!(redeploiement[0]["detail"]["mode"], "removed_stopped");
    assert_eq!(redeploiement[1]["detail"]["mode"], "recreated", "{r}");
    let c = e.moteur.conteneur("quai-web").unwrap();
    assert_eq!(c.etat, Etat::EnCours);
    let env_web: std::collections::BTreeMap<String, String> =
        e.moteur.env_cree("quai-web").unwrap().into_iter().collect();
    assert_eq!(env_web["RUST_LOG"], "info,web=debug");
    assert_eq!(env_web["GIPHY_API_KEY"], SECRETS[1]);
    assert_eq!(env_web["API_TOKEN"], SECRETS[2]);
    assert_eq!(env_web["REDIS_PASSWORD"], SECRETS[0]);
    assert_eq!(env_web["DATABASE_URL"], "postgres://postgres-main:5432");
    assert!(!env_web.contains_key("LIVEKIT_API_SECRET"));
    assert!(!env_web.contains_key("TLS_KEY"));
    assert!(!env_web.contains_key("PUBLIC_URL"));
    let m = c
        .montages
        .iter()
        .find(|m| m.cible == "/run/secrets/TLS_KEY")
        .unwrap();
    assert_eq!(m.genre, TypeMontage::Hote);
    assert!(m.lecture_seule);
    assert_eq!(std::fs::read_to_string(&m.source).unwrap(), SECRETS[3]);
    assert!(m.source.starts_with(&*e.secrets.path().to_string_lossy()));
    let d = j.garder(e.get("admin", "/vault/draft").await);
    assert_eq!(d["operations"], json!([]));
    assert_eq!(d["changes"], 0);
    let web = j.garder(e.get("lecteur", "/vault/scopes/web").await);
    let cles: Vec<&str> = web["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        cles,
        vec!["API_TOKEN", "GIPHY_API_KEY", "RUST_LOG", "TLS_KEY"]
    );
    assert_eq!(web["secrets"], 3);
    let tls = &web["entries"][3];
    assert_eq!(tls["injection"], "file");
    assert_eq!(tls["value"], Value::Null);
    assert!(tls["rotated_at"].is_string());
    let herites: Vec<&str> = web["inherited"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["key"].as_str().unwrap())
        .collect();
    assert_eq!(herites, vec!["DATABASE_URL", "REDIS_PASSWORD"]);
    let commun = j.garder(e.get("lecteur", "/vault/scopes/commun").await);
    let redis = commun["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["key"] == "REDIS_PASSWORD")
        .unwrap();
    assert_eq!(redis["used_by"], json!(["web"]));
    assert_eq!(redis["inherited_by"], json!(["web"]));
    assert_eq!(web["entries"][0]["inherited_by"], json!([]));
    let audit = j.garder(e.get("lecteur", "/audit?limit=200").await);
    let actions: Vec<&str> = audit["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["action"].as_str().unwrap())
        .collect();
    for a in [
        "vault.import",
        "vault.draft.add",
        "vault.apply",
        "service.recreate",
    ] {
        assert!(actions.contains(&a), "{a} absent : {actions:?}");
    }
}

#[tokio::test]
async fn une_cle_absente_du_collage_n_est_jamais_supprimee() {
    let e = env().await;
    services(&e).await;
    reussi(
        &e.post(
            "admin",
            "/vault/import",
            json!({"scope": "web", "text": "A=1\nB_TOKEN=x\nC=3\n"}),
        )
        .await,
    );
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    let d = reussi(
        &e.post(
            "admin",
            "/vault/import",
            json!({"scope": "web", "text": "A=2\n", "detect_secrets": false}),
        )
        .await,
    );
    assert_eq!(d["added"], 1);
    assert_eq!(d["operations"][0]["op"], "set");
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    let web = reussi(&e.get("lecteur", "/vault/scopes/web").await);
    let cles: Vec<(&str, &Value)> = web["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["key"].as_str().unwrap(), &x["value"]))
        .collect();
    assert_eq!(
        cles,
        vec![
            ("A", &json!("2")),
            ("B_TOKEN", &Value::Null),
            ("C", &json!("3"))
        ]
    );
}

#[tokio::test]
async fn brouillon_par_auteur_abandon_et_conflit() {
    let e = env().await;
    services(&e).await;
    let r = e
        .post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "commun", "key": "A", "value": "1"}]}),
        )
        .await;
    reussi(&r);
    let autre = reussi(&e.get("sauf-operate", "/vault/draft").await);
    assert_eq!(autre["operations"], json!([]));
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    for qui in ["admin", "sauf-operate"] {
        reussi(
            &e.post(
                qui,
                "/vault/draft",
                json!({"operations": [{"op": "delete", "scope": "commun", "key": "A"}]}),
            )
            .await,
        );
    }
    reussi(
        &e.post("sauf-operate", "/vault/draft/apply", json!({}))
            .await,
    );
    let d = reussi(&e.get("admin", "/vault/draft").await);
    assert_eq!(d["errors"][0]["message"], "commun n'a pas de clé A");
    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "draft_conflict");
    let r = reussi(&e.delete("admin", "/vault/draft").await);
    assert_eq!(r["discarded"], 1);
    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.json()["error"], "draft_empty");
    for (corps, attendu) in [
        (json!({"operations": []}), "operations"),
        (
            json!({"operations": [{"op": "set", "scope": "commun", "key": "a-b", "value": "1"}]}),
            "key",
        ),
        (
            json!({"operations": [{"op": "set", "scope": "commun", "key": "A", "valeur": "1"}]}),
            "valeur",
        ),
        (json!({"ops": []}), "ops"),
    ] {
        let r = e.post("admin", "/vault/draft", corps.clone()).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
        assert!(r.texte().contains(attendu), "{corps} : {}", r.texte());
    }
    let r = e
        .post(
            "admin",
            "/vault/import/preview",
            json!({"scope": "inconnu", "text": "A=1"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = e
        .post(
            "admin",
            "/vault/import",
            json!({"scope": "web", "text": "A=1\nsans egal\n"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("ligne 2"));
}

#[tokio::test]
async fn lecture_d_une_valeur_confirmee_et_auditee() {
    let e = env().await;
    services(&e).await;
    reussi(
        &e.post(
            "admin",
            "/vault/draft",
            json!({"operations": [{"op": "set", "scope": "web", "key": "API_TOKEN", "value": SECRETS[2], "secret": true}]}),
        )
        .await,
    );
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    let chemin = "/vault/scopes/web/API_TOKEN/reveal";
    let r = e.post("admin", chemin, json!({})).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(!r.texte().contains(SECRETS[2]));
    let r = e.post("lecteur", chemin, json!({"confirm": true})).await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let r = reussi(&e.post("admin", chemin, json!({"confirm": true})).await);
    assert_eq!(r["value"], SECRETS[2]);
    assert_eq!(r["secret"], true);
    let r = e
        .post(
            "admin",
            "/vault/scopes/web/ABSENTE/reveal",
            json!({"confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let audit = reussi(&e.get("lecteur", "/audit?target=vault:web/API_TOKEN").await);
    let resultats: Vec<&str> = audit["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["result"].as_str().unwrap())
        .collect();
    assert_eq!(resultats, vec!["ok", "failed"]);
    assert_eq!(audit["entries"][0]["action"], "vault.reveal");
}

#[tokio::test]
async fn recherche_globale() {
    let e = env().await;
    let mut j = Journal(vec![]);
    peupler(&e, &mut j).await;
    reussi(&e.post("admin", "/vault/draft/apply", json!({})).await);
    let r = reussi(&e.get("lecteur", "/vault/search?q=postgres").await);
    let trouves: Vec<(&str, &str)> = r["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["scope"].as_str().unwrap(), x["key"].as_str().unwrap()))
        .collect();
    assert_eq!(trouves, vec![("commun", "DATABASE_URL")]);
    assert_eq!(r["results"][0]["matches"], json!(["value"]));
    let r = reussi(&e.get("lecteur", "/vault/search?q=token").await);
    assert_eq!(r["results"][0]["key"], "API_TOKEN");
    assert_eq!(r["results"][0]["value"], Value::Null);
    let r = reussi(&e.get("lecteur", "/vault/search?q=S3CRET").await);
    assert_eq!(r["results"], json!([]));
    let r = reussi(&e.get("lecteur", "/vault/search?q=WEB").await);
    assert_eq!(r["services"], json!(["web"]));
    assert!(r["results"].as_array().unwrap().len() >= 4);
    let r = e.get("lecteur", "/vault/search").await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

fn chemin_reel(chemin: &str) -> String {
    chemin
        .split('/')
        .map(|s| match s {
            "{name}" | "{scope}" => "web",
            "{zone}" => "plbls.fr",
            "{domain}" => "web.plbls.fr",
            "{key}" => "API_TOKEN",
            s if s.starts_with('{') => "1",
            s => s,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn sans_secret(quoi: &str, texte: &str) {
    for s in SECRETS {
        assert!(!texte.contains(s), "{s} dans {quoi} : {texte}");
    }
}

async fn sauvegardes(e: &Env, j: &mut Journal) {
    use crate::{
        moteur::Moteur,
        sauvegarde::tests_api::{destination, lancer, simuler},
    };
    let mots = simuler(e);
    e.moteur
        .creer_reseau("postgres-net", false, &Default::default())
        .await
        .unwrap();
    let mut d = destination();
    d["backup_key"] = json!(CLE_SAUVEGARDE);
    let r = j.garder(
        e.appel("admin", "PUT", "/backups/destination", Some(d))
            .await,
    );
    assert_eq!(r["repository"], "created");
    let r = e
        .post(
            "admin",
            "/backups/targets",
            json!({"name": "pg", "kind": "postgres", "postgres": {"password": {"scope": "commun", "key": "REDIS_PASSWORD"}, "databases": ["plbls"]}}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let pg = r.json()["id"].as_i64().unwrap();
    j.0.push(r);
    let x = lancer(e, pg).await;
    assert_eq!(x["result"], "succeeded", "{x}");
    assert_eq!(*mots.lock().unwrap(), [SECRETS[0]]);
    let id = x["snapshot"].as_str().unwrap();
    j.garder(e.get("lecteur", &format!("/backups/snapshots/{id}")).await);
    j.garder(
        e.get("lecteur", &format!("/backups/runs/{}", x["id"]))
            .await,
    );
    let r = e
        .post(
            "admin",
            &format!("/backups/snapshots/{id}/restore"),
            json!({"element": "plbls", "mode": "copy", "confirm": true, "confirm_name": "plbls"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    j.0.push(r);
    crate::sauvegarde::tests_api::libre(e).await;
    assert_eq!(*mots.lock().unwrap(), [SECRETS[0]; 3]);
}

#[tokio::test]
async fn aucune_valeur_secrete_dans_les_reponses_ni_les_logs_ni_en_clair_en_base() {
    let logs = journaux();
    let cf = faux_cloudflare(SECRETS[5], &[("zone1", "plbls.fr")]).await;
    let url = cf.faux.url.clone();
    let e = env_avec(move |c| {
        c.cloudflare_api = url;
        c.ipv4 = Some("51.15.20.30".parse().unwrap());
    })
    .await;
    let mut j = Journal(vec![]);
    peupler(&e, &mut j).await;
    j.garder(
        e.post(
            "admin",
            "/vault/draft",
            json!({"operations": [
                {"op": "set", "scope": "commun", "key": "QUAI_CLOUDFLARE_API_TOKEN", "value": SECRETS[5], "secret": true},
            ]}),
        )
        .await,
    );
    let texte_base = |lignes: Vec<(Option<String>, Option<Vec<u8>>)>| {
        lignes
            .into_iter()
            .map(|(a, b)| format!("{a:?}{}", String::from_utf8_lossy(&b.unwrap_or_default())))
            .collect::<String>()
    };
    let blobs: Vec<(Option<String>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT operation, valeur FROM brouillons")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    sans_secret("brouillons", &texte_base(blobs));
    j.garder(
        e.post("admin", "/vault/draft/apply", json!({"redeploy": true}))
            .await,
    );
    let lignes: Vec<(Option<String>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT valeur, chiffre FROM coffre")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    assert!(lignes.iter().any(|(_, c)| c.is_some()));
    sans_secret("coffre", &texte_base(lignes));
    let d = j.garder(e.get("lecteur", "/dns").await);
    assert_eq!(d["configured"], true, "{d}");
    assert_eq!(d["zones"][0]["name"], "plbls.fr");
    let d = j.garder(
        e.appel(
            "admin",
            "PUT",
            "/dns/domains/web.plbls.fr",
            Some(json!({"proxied": true})),
        )
        .await,
    );
    assert_eq!(d["result"], "created");
    j.garder(e.get("lecteur", "/dns/zones/plbls.fr/records").await);
    assert!(
        cf.faux
            .requetes()
            .iter()
            .all(|r| r.entete("authorization") == format!("Bearer {}", SECRETS[5]))
    );
    cf.etat.lock().unwrap().erreur = Some((
        400,
        json!({"success": false, "errors": [{"code": 6003, "message": format!("en-tête refusé : Bearer {}", SECRETS[5])}]}),
    ));
    let d = j.garder(e.get("lecteur", "/dns").await);
    assert!(d["error"].as_str().unwrap().contains("6003"), "{d}");
    let r = e.get("lecteur", "/dns/domains/web.plbls.fr").await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    sans_secret("erreur du fournisseur DNS", &r.texte());
    cf.etat.lock().unwrap().erreur = None;
    let journal: Vec<(String, String)> =
        sqlx::query_as("SELECT details, coalesce(message, '') FROM journal")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    sans_secret("journal", &format!("{journal:?}"));
    sauvegardes(&e, &mut j).await;
    j.garder(
        e.post(
            "admin",
            "/vault/draft",
            json!({"operations": [
                {"op": "set", "scope": "web", "key": "API_TOKEN", "value": SECRETS[4]},
                {"op": "set_secret", "scope": "web", "key": "GIPHY_API_KEY", "secret": false},
                {"op": "rename", "scope": "commun", "key": "REDIS_PASSWORD", "new_key": "REDIS_PASS"},
            ]}),
        )
        .await,
    );
    j.garder(
        e.post("admin", "/vault/import/preview", json!({"scope": "web", "text": format!("API_TOKEN={}\nGIPHY_API_KEY={}\n", SECRETS[2], SECRETS[1])}))
            .await,
    );
    let mut vues = 0;
    for (route, _) in routes::table() {
        let chemin = chemin_reel(route.chemin);
        if chemin.ends_with("/reveal")
            || chemin.ends_with("/apply")
            || chemin.ends_with("/logs/stream")
            || route.methode == "DELETE"
        {
            continue;
        }
        for qui in ["admin", "lecteur"] {
            let r = appel_sur(
                &e.app,
                Some(qui),
                route.methode.as_str(),
                &chemin,
                &[],
                None,
            )
            .await;
            sans_secret(&format!("{} {chemin}", route.methode), &r.texte());
            vues += 1;
        }
    }
    assert!(vues >= 20);
    crate::sauvegarde::tests_api::libre(&e).await;
    for r in &j.0 {
        sans_secret("réponse", &r.texte());
    }
    let r = reussi(
        &e.post(
            "admin",
            "/vault/scopes/web/API_TOKEN/reveal",
            json!({"confirm": true}),
        )
        .await,
    );
    assert_eq!(r["value"], SECRETS[2]);
    let r = reussi(
        &e.post("admin", "/backups/key/reveal", json!({"confirm": true}))
            .await,
    );
    assert_eq!(r["backup_key"], CLE_SAUVEGARDE);
    let scelles: Vec<(Vec<u8>, Vec<u8>)> =
        sqlx::query_as("SELECT secret_chiffre, cle_chiffree FROM sauvegarde_destination")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    let cle: Vec<u8> = (0u8..32).collect();
    for (secret, chiffree) in &scelles {
        sans_secret("destination", &String::from_utf8_lossy(secret));
        assert!(!chiffree.windows(32).any(|w| w == cle.as_slice()));
    }
    let journal: Vec<(String, String)> =
        sqlx::query_as("SELECT details, coalesce(message, '') FROM journal")
            .fetch_all(e.state.base())
            .await
            .unwrap();
    sans_secret("journal", &format!("{journal:?}"));
    let logs = logs.texte();
    assert!(logs.contains("vault.apply"), "logs non capturés");
    assert!(logs.contains("vault.reveal"));
    assert!(logs.contains("backup.key.reveal"));
    assert!(logs.contains("backup.run"));
    assert!(logs.contains("dns.upsert"));
    assert!(logs.contains("6003"));
    sans_secret("logs", &logs);
}
