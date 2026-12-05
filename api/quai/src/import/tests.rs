use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{
    compose::{self, Parametres},
    interpolation::Valeurs,
    variables,
};
use crate::{
    moteur::{Conteneur, Etat, Labels},
    services::{Condition, Definition},
    testutil::{Env, env},
};

const COMPOSE: &str = include_str!("../../../../deploy/docker-compose.yml");

const SECRETS: [&str; 6] = [
    "r3dis-Secret-0",
    "s4blier-Secret-1",
    "l1vekit-Secret-2",
    "oidc-Secret-3",
    "aegis-estompe-Secret-4",
    "db-Secret-5",
];

fn pool() -> Valeurs {
    [
        ("GATEWAY_TAG", "1.4.0"),
        ("MEDIAS_NETWORK", "medias-stack"),
        ("REGIE_GID", "1001"),
        ("REDIS_PASSWORD", SECRETS[0]),
        ("SABLIER_REDIS_PASSWORD", SECRETS[1]),
        ("LIVEKIT_API_SECRET", SECRETS[2]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn convertir(texte: &str, v: &Valeurs) -> compose::Import {
    let brut = compose::lire_yaml(texte).unwrap();
    compose::convertir(
        &brut,
        &Parametres {
            projet: brut.nom.as_deref().unwrap_or("plbls"),
            prefixe: "",
            valeurs: v,
            secret: &variables::est_secret,
        },
    )
}

fn definition<'a>(i: &'a compose::Import, nom: &str) -> &'a Definition {
    let s = i.services.iter().find(|s| s.nom == nom).unwrap();
    assert!(s.erreurs.is_empty(), "{nom} : {:?}", s.erreurs);
    s.definition.as_ref().unwrap()
}

#[test]
fn compose_reel_importe_entierement() {
    let i = convertir(COMPOSE, &pool());
    assert_eq!(i.projet, "plbls");
    assert_eq!(i.services.len(), 15);
    for s in &i.services {
        assert!(s.erreurs.is_empty(), "{} : {:?}", s.nom, s.erreurs);
        assert_eq!(s.nom, s.nom_compose);
        let d = s.definition.as_ref().unwrap();
        assert!(d.valider().is_ok());
        assert_eq!(d.origine.as_ref().unwrap().service, s.nom_compose);
        assert_eq!(d.origine.as_ref().unwrap().projet, "plbls");
        assert_eq!(d.redemarrage, crate::moteur::Redemarrage::SaufArret);
    }
    let texte = format!(
        "{:?}",
        i.services.iter().map(|s| &s.definition).collect::<Vec<_>>()
    );
    for s in SECRETS {
        assert!(!texte.contains(s), "{s}");
    }

    let gw = definition(&i, "auth-gateway");
    assert_eq!(
        (gw.image.as_str(), gw.tag.as_str()),
        ("ghcr.io/plblsfr/security", "1.4.0")
    );
    assert_eq!(gw.cap_drop, ["ALL"]);
    assert!(gw.sans_nouveaux_privileges && gw.racine_lecture_seule);
    assert_eq!(gw.tmpfs, ["/tmp"]);
    assert_eq!(
        gw.reseaux,
        ["plbls_default", "dokploy-network", "plbls_redis"]
    );
    assert_eq!(gw.dependances[0].service, "redis");
    assert_eq!(gw.dependances[0].condition, Condition::Sain);
    assert!(gw.variables.is_empty() && gw.commande.is_none());
    assert!(
        i.services
            .iter()
            .find(|s| s.nom == "auth-gateway")
            .unwrap()
            .env_file
    );

    let redis = definition(&i, "redis");
    assert_eq!(
        (redis.image.as_str(), redis.tag.as_str()),
        ("redis", "8-alpine")
    );
    let commande = redis.commande.as_ref().unwrap();
    assert_eq!(commande[4], "${REDIS_PASSWORD}");
    assert_eq!(commande[8], ">${SABLIER_REDIS_PASSWORD}");
    assert_eq!(commande[9], "~sablier:*");
    assert_eq!(commande.last().unwrap(), "+xgroup|create");
    assert!(redis.cap_drop.is_empty() && !redis.racine_lecture_seule);
    assert!(redis.sans_nouveaux_privileges);
    assert_eq!(redis.volumes[0].source, "plbls_redis-data");
    assert_eq!(redis.volumes[0].cible, "/data");
    assert_eq!(redis.reseaux, ["plbls_redis"]);
    let h = redis.healthcheck.as_ref().unwrap();
    assert_eq!(
        h.test,
        ["CMD-SHELL", "redis-cli ping | grep -Eq 'PONG|NOAUTH'"]
    );
    assert_eq!(
        (h.intervalle_s, h.delai_s, h.essais, h.demarrage_s),
        (10, 3, 5, 0)
    );
    let s = i.services.iter().find(|s| s.nom == "redis").unwrap();
    assert!(
        s.references.contains("REDIS_PASSWORD") && s.references.contains("SABLIER_REDIS_PASSWORD")
    );
    assert!(i.notes.iter().any(|n| n.service.as_deref() == Some("redis") && n.message.contains("sha256:71885d8c")));

    let aegis = definition(&i, "aegis");
    assert_eq!(aegis.ports.len(), 1);
    let p = &aegis.ports[0];
    assert_eq!(
        (p.ip.as_str(), p.hote, p.conteneur, p.protocole.as_str()),
        ("127.0.0.1", 7421, 8080, "tcp")
    );
    assert_eq!(
        aegis.reseaux,
        ["plbls_default", "postgres-net", "plbls_redis"]
    );
    assert_eq!(aegis.tag, "latest");

    let entracte = definition(&i, "entracte-api");
    assert_eq!(entracte.volumes[0].source, "/srv/medias");
    assert_eq!(entracte.volumes[0].cible, "/srv/medias");
    assert!(entracte.volumes[0].lecture_seule);
    assert_eq!(entracte.volumes[1].source, "plbls_entracte-transcodage");
    assert_eq!(entracte.volumes[2].source, "plbls_entracte-telechargements");
    assert_eq!(
        entracte.volumes[2].cible,
        "/var/lib/entracte/telechargements"
    );
    assert!(!entracte.racine_lecture_seule && entracte.tmpfs.is_empty());
    assert_eq!(entracte.cap_drop, ["ALL"]);
    assert_eq!(
        entracte.reseaux,
        [
            "plbls_default",
            "postgres-net",
            "medias-stack",
            "plbls_redis"
        ]
    );

    let regie = definition(&i, "regie-api");
    assert_eq!(regie.utilisateur.as_deref(), Some("65532:1001"));
    assert_eq!(regie.volumes[0].source, "/srv/medias/depots");
    assert!(!regie.volumes[0].lecture_seule);

    let web = definition(&i, "estompe-web");
    assert_eq!(web.variables["API_URL"], "");
    assert_eq!(web.variables.len(), 11);
    assert_eq!(web.healthcheck.as_ref().unwrap().intervalle_s, 30);
    assert_eq!(web.reseaux, ["plbls_default"]);

    let api = definition(&i, "estompe-api");
    assert_eq!(
        api.dependances
            .iter()
            .map(|d| (d.service.as_str(), d.condition))
            .collect::<Vec<_>>(),
        [("livekit", Condition::Demarre), ("redis", Condition::Sain)]
    );
    assert_eq!(api.volumes[0].source, "plbls_estompe-data");

    let lk = definition(&i, "livekit");
    assert_eq!(
        lk.variables["LIVEKIT_KEYS"],
        "estompe: ${LIVEKIT_API_SECRET}"
    );
    assert_eq!(
        lk.commande.as_ref().unwrap(),
        &["--config", "/etc/livekit.yaml"]
    );
    assert_eq!(lk.fichiers.len(), 1);
    assert_eq!(lk.fichiers[0].cible, "/etc/livekit.yaml");
    assert!(lk.fichiers[0].contenu.starts_with("port: 7880\nrtc:\n"));
    assert!(
        lk.fichiers[0]
            .contenu
            .contains("http://estompe-api:8080/voice/webhook")
    );
    assert_eq!(lk.ports.len(), 2);
    assert_eq!(
        (
            lk.ports[0].ip.as_str(),
            lk.ports[0].hote,
            lk.ports[0].conteneur
        ),
        ("0.0.0.0", 7881, 7881)
    );
    let u = &lk.ports[1];
    assert_eq!(
        (
            u.hote,
            u.hote_fin,
            u.conteneur,
            u.conteneur_fin,
            u.protocole.as_str()
        ),
        (50000, Some(50100), 50000, Some(50100), "udp")
    );
    assert_eq!(lk.tag, "v1.13.11");

    let tr = definition(&i, "transcribe");
    assert_eq!(
        (tr.image.as_str(), tr.tag.as_str()),
        ("ghcr.io/speaches-ai/speaches", "0.8.3-cpu")
    );
    assert_eq!(tr.volumes[0].cible, "/home/ubuntu/.cache/huggingface/hub");

    let va = definition(&i, "valhalla");
    assert_eq!(
        (va.image.as_str(), va.tag.as_str()),
        ("ghcr.io/valhalla/valhalla-scripted", "3.9.3")
    );
    assert_eq!(va.volumes.len(), 1);
    assert_eq!(va.volumes[0].source, "plbls_valhalla-data");
    assert_eq!(va.volumes[0].cible, "/custom_files");
    assert!(!va.volumes[0].lecture_seule);
    assert_eq!(
        va.variables["tile_urls"],
        "https://download.geofabrik.de/europe/france-latest.osm.pbf"
    );
    assert_eq!(va.variables["force_rebuild"], "False");
    assert_eq!(va.variables["server_threads"], "2");
    assert!(va.ports.is_empty());
    assert!(va.dependances.is_empty());
    assert_eq!(va.healthcheck.as_ref().unwrap().demarrage_s, 6 * 3600);
    assert!(!api.dependances.iter().any(|d| d.service == "valhalla"));

    let reseaux: BTreeMap<&str, (&str, bool, bool)> = i
        .reseaux
        .iter()
        .map(|r| {
            (
                r.name.as_str(),
                (r.docker_name.as_str(), r.external, r.internal),
            )
        })
        .collect();
    assert_eq!(reseaux["default"], ("plbls_default", false, false));
    assert_eq!(reseaux["redis"], ("plbls_redis", false, true));
    assert_eq!(reseaux["medias"], ("medias-stack", true, false));
    assert_eq!(reseaux["dokploy-network"], ("dokploy-network", true, false));
    assert_eq!(i.volumes.len(), 9);
    assert!(
        i.volumes
            .iter()
            .all(|v| v.docker_name == format!("plbls_{}", v.name))
    );
    for k in [
        "GATEWAY_TAG",
        "MEDIAS_NETWORK",
        "REGIE_GID",
        "ENTRACTE_MEDIAS",
        "API_URL",
    ] {
        assert!(i.resolues.contains(k), "{k}");
    }
    assert!(!i.resolues.contains("REDIS_PASSWORD"));
    assert!(i.avertissements.is_empty(), "{:?}", i.avertissements);
    assert!(i.notes.iter().any(|n| n.field.as_deref() == Some("expose")));
}

#[test]
fn compose_reel_sans_variable_obligatoire() {
    let i = convertir(COMPOSE, &Valeurs::new());
    let en_erreur: Vec<&str> = i
        .services
        .iter()
        .filter(|s| !s.erreurs.is_empty())
        .map(|s| s.nom.as_str())
        .collect();
    assert_eq!(en_erreur, ["entracte-api", "regie-api", "sillon-api"]);
    assert!(i.services[0].erreurs.is_empty());
    let redis = i.services.iter().find(|s| s.nom == "redis").unwrap();
    assert!(redis.erreurs.is_empty());
    assert!(redis.manquantes.contains("REDIS_PASSWORD"));
    let e = &i
        .services
        .iter()
        .find(|s| s.nom == "regie-api")
        .unwrap()
        .erreurs[0];
    assert!(e.contains("MEDIAS_NETWORK"), "{e}");
}

#[test]
fn champs_non_pris_en_charge_et_formes_compose() {
    let texte = r#"
name: infra
services:
  App_1:
    image: ghcr.io/x/app
    container_name: app
    privileged: true
    entrypoint: ["/bin/sh"]
    command: serve --port "8 080" $$HOME
    environment:
      - PASS=${APP_PASSWORD}
      - DEFAUT=${ABSENTE:-a$$b}
      - SEUL
    labels:
      autre: x
      traefik.http.routers.app.rule: Host(`app.plbls.fr`) && PathPrefix(`/api`)
      traefik.http.services.app.loadbalancer.server.port: "${APP_PORT:-9000}"
    ports:
      - target: 80
        published: "8080"
        host_ip: 127.0.0.1
      - "9000"
    volumes:
      - ./relatif:/data
      - type: tmpfs
        target: /cache
        tmpfs: { size: 1000 }
      - anonyme:/x:ro,z
    networks:
      interne:
        aliases: [a]
    healthcheck:
      test: curl -f http://localhost/
      interval: 1m30s
      timeout: 500ms
      start_period: 1.5s
      start_interval: 1s
    restart: on-failure:3
    stop_grace_period: 1m
    security_opt: [label:disable, no-new-privileges]
    depends_on: [autre, absent]
    secrets: [s]
  autre:
    image: nginx
  sans-image:
    build: .
networks:
  interne:
    driver: overlay
secrets:
  s: { file: ./s }
"#;
    let v: Valeurs = [("APP_PASSWORD".to_string(), "x".to_string())].into();
    let i = convertir(texte, &v);
    let app = i
        .services
        .iter()
        .find(|s| s.nom_compose == "App_1")
        .unwrap();
    assert_eq!(app.nom, "app-1");
    assert!(app.erreurs.is_empty(), "{:?}", app.erreurs);
    let d = app.definition.as_ref().unwrap();
    assert_eq!(
        d.commande.as_ref().unwrap(),
        &["serve", "--port", "8 080", "$$HOME"]
    );
    assert_eq!(d.variables["PASS"], "${APP_PASSWORD}");
    assert_eq!(d.variables["DEFAUT"], "a$$b");
    assert!(!d.variables.contains_key("SEUL"));
    assert_eq!(d.ports.len(), 1);
    assert_eq!(
        (
            d.ports[0].ip.as_str(),
            d.ports[0].hote,
            d.ports[0].conteneur
        ),
        ("127.0.0.1", 8080, 80)
    );
    assert_eq!(d.tmpfs, ["/cache:size=1000"]);
    assert_eq!(d.volumes.len(), 1);
    assert_eq!(d.volumes[0].source, "infra_anonyme");
    assert!(d.volumes[0].lecture_seule);
    assert_eq!(d.reseaux, ["infra_interne"]);
    let h = d.healthcheck.as_ref().unwrap();
    assert_eq!(h.test, ["CMD-SHELL", "curl -f http://localhost/"]);
    assert_eq!((h.intervalle_s, h.delai_s, h.demarrage_s), (90, 1, 2));
    assert_eq!(d.redemarrage, crate::moteur::Redemarrage::EnEchec);
    assert_eq!(d.delai_arret_s, 60);
    assert!(d.sans_nouveaux_privileges);
    assert_eq!(d.dependances.len(), 1);
    assert_eq!(
        app.labels["traefik.http.services.app.loadbalancer.server.port"],
        "9000"
    );
    let champs: Vec<String> = i
        .avertissements
        .iter()
        .filter(|a| a.service.as_deref() == Some("App_1"))
        .map(|a| format!("{}: {}", a.field.clone().unwrap_or_default(), a.message))
        .collect();
    for attendu in [
        "container_name",
        "privileged",
        "entrypoint",
        "secrets",
        "labels: labels non repris : autre",
        "ports: port 9000",
        "chemin relatif ./relatif",
        "networks.interne",
        "start_interval",
        "restart: nombre d'essais 3",
        "label:disable",
        "service absent absent du compose",
        "SEUL",
    ] {
        assert!(
            champs.iter().any(|c| c.contains(attendu)),
            "{attendu} absent de {champs:#?}"
        );
    }
    assert!(
        i.avertissements
            .iter()
            .any(|a| a.service.is_none() && a.field.as_deref() == Some("secrets"))
    );
    assert!(
        i.avertissements
            .iter()
            .any(|a| a.field.as_deref() == Some("networks.interne.driver"))
    );
    assert!(
        i.notes
            .iter()
            .any(|n| n.message.contains("500ms") || n.message.contains("0.5s"))
    );
    let sans = i.services.iter().find(|s| s.nom == "sans-image").unwrap();
    assert!(sans.erreurs[0].contains("build"));
    let autre = i.services.iter().find(|s| s.nom == "autre").unwrap();
    assert_eq!(
        autre.definition.as_ref().unwrap().redemarrage,
        crate::moteur::Redemarrage::Jamais
    );
    let (routes, _) = super::traefik::routes(&app.labels);
    assert_eq!(
        (
            routes[0].domaine.as_str(),
            routes[0].prefixe.as_str(),
            routes[0].port
        ),
        ("app.plbls.fr", "/api", 9000)
    );
}

#[test]
fn secret_hors_command_refuse_et_nom_reserve() {
    let texte = "services:\n  commun:\n    image: a\n  b:\n    image: b\n    healthcheck:\n      test: [\"CMD\", \"check\", \"${DB_PASSWORD}\"]\n";
    let v: Valeurs = [("DB_PASSWORD".to_string(), "chut".to_string())].into();
    let brut = compose::lire_yaml(texte).unwrap();
    let i = compose::convertir(
        &brut,
        &Parametres {
            projet: "p",
            prefixe: "",
            valeurs: &v,
            secret: &variables::est_secret,
        },
    );
    assert!(i.services[1].erreurs[0].contains("commun"));
    assert!(i.services[0].erreurs[0].contains("DB_PASSWORD"));
    assert!(!format!("{:?}", i.services[0].definition).contains("chut"));
    let i = compose::convertir(
        &brut,
        &Parametres {
            projet: "p",
            prefixe: "infra-",
            valeurs: &v,
            secret: &variables::est_secret,
        },
    );
    assert_eq!(i.services[1].nom, "infra-commun");
    assert!(i.services[1].erreurs.is_empty());
    assert!(compose::lire_yaml("a: [").is_err());
    assert!(compose::lire_yaml("- a").is_err());
    assert!(compose::lire_yaml("name: x").is_err());
}

fn labels(paires: &[(&str, &str)]) -> Labels {
    paires
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn conteneur_dokploy(service: &str, image: &str, traefik: &[(&str, &str)]) -> Conteneur {
    let mut l = labels(&[
        ("com.docker.compose.project", "plbls"),
        ("com.docker.compose.service", service),
    ]);
    l.extend(labels(traefik));
    Conteneur {
        id: format!("id-{service}"),
        nom: format!("plbls-{service}-1"),
        image: image.into(),
        etat: Etat::EnCours,
        statut: "Up".into(),
        sante: None,
        cree: 1,
        labels: l,
        reseaux: vec!["plbls_default".into()],
        montages: vec![],
        ports: vec![],
    }
}

fn domaine(routeur: &str, hote: &str) -> Vec<(String, String)> {
    vec![
        ("traefik.enable".into(), "true".into()),
        (
            format!("traefik.http.routers.{routeur}-web.rule"),
            format!("Host(`{hote}`)"),
        ),
        (
            format!("traefik.http.routers.{routeur}-web.middlewares"),
            "redirect-to-https@file".into(),
        ),
        (
            format!("traefik.http.routers.{routeur}-web.service"),
            format!("{routeur}-web"),
        ),
        (
            format!("traefik.http.routers.{routeur}-websecure.rule"),
            format!("Host(`{hote}`)"),
        ),
        (
            format!("traefik.http.routers.{routeur}-websecure.service"),
            format!("{routeur}-web"),
        ),
        (
            format!("traefik.http.routers.{routeur}-websecure.tls.certresolver"),
            "letsencrypt".into(),
        ),
        (
            format!("traefik.http.services.{routeur}-web.loadbalancer.server.port"),
            "8080".into(),
        ),
    ]
}

const ENV: &str = "GATEWAY_TAG=1.4.0\nAEGIS_TAG=latest\nMEDIAS_NETWORK=medias-stack\nREGIE_GID=\n\
DATABASE_PASSWORD=db-Secret-5\nREDIS_PASSWORD=r3dis-Secret-0\nSABLIER_REDIS_PASSWORD=s4blier-Secret-1\n\
GATEWAY__OIDC__CLIENT_SECRET=oidc-Secret-3\nAEGIS_TOKEN_ESTOMPE=aegis-estompe-Secret-4\n\
SILLON_SERVICE_TOKEN=${{vault.plbls.sillon:SILLON_SERVICE_TOKEN}}\nRUST_LOG=debug\nDATABASE_USER=plbls\n\
TIRELIRE_ENABLEBANKING_APP_ID=${{vault.plbls.tirelire:TIRELIRE_ENABLEBANKING_APP_ID}}\n";

fn peupler(e: &Env) {
    let m = &e.moteur;
    let env_backend: Vec<(String, String)> = [
        ("PATH", "/usr/bin"),
        ("REDIS_PASSWORD", SECRETS[0]),
        ("LIVEKIT_API_SECRET", SECRETS[2]),
        ("SILLON_SERVICE_TOKEN", "sillon-Secret-Conteneur"),
        ("DATABASE_PASSWORD", "ancien-db"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (s, image, traefik) in [
        (
            "auth-gateway",
            "ghcr.io/plblsfr/security:1.4.0",
            domaine("plbls-gw", "security.plbls.fr"),
        ),
        (
            "estompe-api",
            "ghcr.io/plblsfr/estompe:latest",
            domaine("plbls-api", "chat.plbls.fr"),
        ),
        (
            "estompe-web",
            "ghcr.io/plblsfr/estompe-web:latest",
            domaine("plbls-web", "estompe.plbls.fr"),
        ),
        (
            "livekit",
            "livekit/livekit-server:v1.13.11@sha256:25cd",
            vec![
                (
                    "traefik.http.routers.lk.rule".to_string(),
                    "Host(`voice.plbls.fr`) || Host(`voix.plbls.fr`)".to_string(),
                ),
                (
                    "traefik.http.services.lk.loadbalancer.server.port".to_string(),
                    "7880".to_string(),
                ),
            ],
        ),
        ("redis", "redis:8-alpine@sha256:71885d8c", vec![]),
    ] {
        let paires: Vec<(&str, &str)> = traefik
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        m.ajouter_conteneur(conteneur_dokploy(s, image, &paires));
        let env = match s {
            "auth-gateway" | "estompe-api" => env_backend.clone(),
            "livekit" => vec![("LIVEKIT_KEYS".into(), format!("estompe: {}", SECRETS[2]))],
            _ => vec![("REDIS_VERSION".into(), "8".into())],
        };
        let commande = if s == "redis" {
            vec![
                "redis-server".into(),
                "--requirepass".into(),
                SECRETS[0].into(),
            ]
        } else {
            vec![]
        };
        m.regler_detail(&format!("plbls-{s}-1"), commande, env);
    }
    m.creer_volume_externe("plbls_redis-data");
    for r in ["plbls_default", "plbls_redis", "postgres-net"] {
        futures_util::FutureExt::now_or_never(crate::moteur::Moteur::creer_reseau(
            &**m,
            r,
            false,
            &Labels::new(),
        ))
        .unwrap()
        .unwrap();
    }
}

fn corps(extra: Value) -> Value {
    let mut c = json!({"compose": COMPOSE, "env": ENV, "project": "plbls"});
    for (k, v) in extra.as_object().unwrap() {
        c[k] = v.clone();
    }
    c
}

fn sans_secret(quoi: &str, texte: &str) {
    for s in SECRETS
        .iter()
        .chain(["sillon-Secret-Conteneur", "ancien-db"].iter())
    {
        assert!(!texte.contains(s), "{s} dans {quoi}");
    }
}

fn variable<'a>(r: &'a Value, k: &str) -> &'a Value {
    r["variables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["key"] == k)
        .unwrap_or_else(|| panic!("{k} absente"))
}

fn service<'a>(r: &'a Value, n: &str) -> &'a Value {
    r["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == n)
        .unwrap()
}

#[tokio::test]
async fn import_du_compose_reel_de_bout_en_bout() {
    let e = env().await;
    peupler(&e);
    let ap = e
        .post("admin", "/import/compose/preview", corps(json!({})))
        .await;
    assert_eq!(ap.statut, StatusCode::OK, "{}", ap.texte());
    sans_secret("aperçu", &ap.texte());
    let r = ap.json();
    assert_eq!(r["project"], "plbls");
    assert_eq!(r["summary"]["services"]["new"], 15);
    assert!(r["env"]["errors"].as_array().unwrap().is_empty());
    for s in r["services"].as_array().unwrap() {
        assert!(s["errors"].as_array().unwrap().is_empty(), "{s}");
        assert_eq!(s["default_decision"], "create");
    }
    let redis = service(&r, "redis");
    assert_eq!(redis["definition"]["command"][4], "${REDIS_PASSWORD}");
    assert_eq!(redis["container"]["name"], "plbls-redis-1");
    assert_eq!(
        service(&r, "regie-api")["definition"]["user"],
        "65532:65532"
    );
    assert_eq!(
        service(&r, "livekit")["definition"]["files"][0]["target"],
        "/etc/livekit.yaml"
    );

    let routes: Vec<(String, String, String, u64)> = r["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["domain"].as_str().unwrap().into(),
                x["service"].as_str().unwrap().into(),
                x["status"].as_str().unwrap().into(),
                x["port"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(routes.len(), 5, "{routes:?}");
    assert!(routes.contains(&(
        "chat.plbls.fr".into(),
        "estompe-api".into(),
        "new".into(),
        8080
    )));
    assert!(routes.contains(&("voix.plbls.fr".into(), "livekit".into(), "new".into(), 7880)));
    assert!(
        r["routes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["source"] == "container")
    );

    let reseaux: BTreeMap<String, Value> = r["networks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["name"].as_str().unwrap().to_string(), x.clone()))
        .collect();
    assert_eq!(reseaux["redis"]["docker_name"], "plbls_redis");
    assert_eq!(reseaux["redis"]["exists"], true);
    assert_eq!(reseaux["redis"]["internal"], true);
    assert_eq!(reseaux["medias"]["docker_name"], "medias-stack");
    assert_eq!(reseaux["medias"]["exists"], false);
    let volumes: BTreeMap<String, Value> = r["volumes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["name"].as_str().unwrap().to_string(), x.clone()))
        .collect();
    assert_eq!(volumes["redis-data"]["exists"], true);
    assert_eq!(volumes["cdn-data"]["exists"], false);

    let v = variable(&r, "REDIS_PASSWORD");
    assert_eq!(v["scope"], "commun");
    assert_eq!(v["status"], "new");
    assert_eq!(v["secret"], true);
    assert!(v.get("value").is_none());
    let lecteurs: Vec<&str> = v["readers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(
        lecteurs.contains(&"redis")
            && lecteurs.contains(&"auth-gateway")
            && lecteurs.contains(&"estompe-api")
    );
    assert!(!lecteurs.contains(&"livekit") && !lecteurs.contains(&"estompe-web"));
    let v = variable(&r, "LIVEKIT_API_SECRET");
    assert_eq!(v["source"], "containers");
    assert_eq!(v["scope"], "commun");
    assert_eq!(v["readers"], json!(["livekit", "estompe-api"]));
    let v = variable(&r, "GATEWAY__OIDC__CLIENT_SECRET");
    assert_eq!(
        (
            v["scope"].as_str(),
            v["status"].as_str(),
            v["secret"].as_bool()
        ),
        (Some("auth-gateway"), Some("new"), Some(true))
    );
    let v = variable(&r, "AEGIS_TOKEN_ESTOMPE");
    assert_eq!(v["readers"], json!(["estompe-api", "aegis"]));
    assert_eq!(v["secret_detected"], "vault");
    let v = variable(&r, "SILLON_SERVICE_TOKEN");
    assert_eq!(v["source"], "containers");
    assert_eq!(v["readers"], json!(["sillon-api", "estompe-api"]));
    let v = variable(&r, "TIRELIRE_ENABLEBANKING_APP_ID");
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("to_decide"), Some("reference"))
    );
    assert_eq!(v["secret_detected"], "vault");
    for k in ["GATEWAY_TAG", "MEDIAS_NETWORK", "REGIE_GID", "AEGIS_TAG"] {
        assert_eq!(variable(&r, k)["reason"], "compose_only", "{k}");
    }
    assert_eq!(variable(&r, "DATABASE_USER")["reason"], "in_image");
    let v = variable(&r, "RUST_LOG");
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("to_decide"), Some("unknown"))
    );
    assert!(v["candidates"].as_array().unwrap().len() == 9);
    assert_eq!(v["value"], "debug");
    let v = variable(&r, "DATABASE_PASSWORD");
    assert_eq!(v["differs"], true);
    assert_eq!(v["source"], "env");
    assert!(
        r["variables"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["key"] != "PATH"
                && v["key"] != "LIVEKIT_KEYS"
                && v["key"] != "REDIS_VERSION")
    );
    let recus = &service(&r, "livekit")["variables"];
    assert_eq!(recus["inherited"], json!(["LIVEKIT_API_SECRET"]));
    assert_eq!(recus["receives"], json!(["LIVEKIT_API_SECRET"]));
    assert!(
        service(&r, "auth-gateway")["variables"]["receives"]
            .as_array()
            .unwrap()
            .contains(&json!("GATEWAY__OIDC__CLIENT_SECRET"))
    );
    assert!(
        r["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["field"] == "env_file")
    );
    assert!(
        r["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["field"] == "container" && n["message"].as_str().unwrap().contains("PATH"))
    );

    let ap2 = e
        .post(
            "admin",
            "/import/compose",
            corps(json!({"decisions": {"variables": {"RUST_LOG": "estompe-api"}}})),
        )
        .await;
    assert_eq!(ap2.statut, StatusCode::OK, "{}", ap2.texte());
    sans_secret("application", &ap2.texte());
    let a = ap2.json();
    assert_eq!(a["services"]["created"].as_array().unwrap().len(), 15);
    assert_eq!(a["routes"]["created"].as_array().unwrap().len(), 5);
    assert!(
        a["draft"]["errors"].as_array().unwrap().is_empty(),
        "{}",
        a["draft"]
    );
    let s = e.get("lecteur", "/services/redis").await.json();
    assert_eq!(s["desired_state"], "stopped");
    assert_eq!(s["command"][4], "${REDIS_PASSWORD}");
    assert_eq!(s["origin"], json!({"project": "plbls", "service": "redis"}));
    assert!(
        e.moteur
            .operations()
            .iter()
            .all(|o| !o.starts_with("creer ") && !o.starts_with("demarrer"))
    );
    let d = e.get("admin", "/vault/draft").await.json();
    let ops: Vec<(String, String, String)> = d["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["op"].as_str().unwrap().into(),
                o["scope"].as_str().unwrap().into(),
                o["key"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert!(ops.contains(&("set".into(), "commun".into(), "REDIS_PASSWORD".into())));
    assert!(ops.contains(&("inherit".into(), "redis".into(), "REDIS_PASSWORD".into())));
    assert!(ops.contains(&(
        "inherit".into(),
        "livekit".into(),
        "LIVEKIT_API_SECRET".into()
    )));
    assert!(ops.contains(&(
        "set".into(),
        "auth-gateway".into(),
        "GATEWAY__OIDC__CLIENT_SECRET".into()
    )));
    assert!(ops.contains(&("set".into(), "estompe-api".into(), "RUST_LOG".into())));
    assert!(!ops.iter().any(|(_, _, k)| k == "GATEWAY_TAG"
        || k == "TIRELIRE_ENABLEBANKING_APP_ID"
        || k == "DATABASE_USER"));
    let r = e.post("admin", "/vault/draft/apply", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());

    let journal = e.get("lecteur", "/audit?limit=200").await;
    sans_secret("journal", &journal.texte());
    let entree = journal.json()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["action"] == "import.compose")
        .unwrap()
        .clone();
    assert_eq!(entree["target"], "compose:plbls");
    assert_eq!(entree["result"], "ok");
    assert_eq!(
        entree["details"]["services_created"]
            .as_array()
            .unwrap()
            .len(),
        15
    );
    let brut: Vec<(String,)> = sqlx::query_as("SELECT details FROM journal")
        .fetch_all(e.state.base())
        .await
        .unwrap();
    sans_secret("journal en base", &format!("{brut:?}"));

    let re = e
        .post("admin", "/import/compose/preview", corps(json!({})))
        .await;
    assert_eq!(re.statut, StatusCode::OK);
    let r = re.json();
    sans_secret("réimport", &re.texte());
    assert_eq!(
        r["summary"]["services"],
        json!({"same": 15}),
        "{}",
        r["services"]
    );
    assert_eq!(r["summary"]["routes"], json!({"same": 5}));
    for v in r["variables"].as_array().unwrap() {
        assert!(
            matches!(v["status"].as_str(), Some("same" | "ignored" | "to_decide")),
            "{v}"
        );
        if v["status"] == "to_decide" {
            assert!(
                matches!(
                    v["key"].as_str(),
                    Some("TIRELIRE_ENABLEBANKING_APP_ID" | "RUST_LOG")
                ),
                "{v}"
            );
        }
    }
    let encore = e
        .post("admin", "/import/compose", corps(json!({})))
        .await
        .json();
    assert!(encore["services"]["created"].as_array().unwrap().is_empty());
    assert_eq!(encore["variables"]["operations"], 0);
    assert!(encore["routes"]["created"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn decisions_et_refus() {
    let e = env().await;
    peupler(&e);
    let r = e
        .post(
            "admin",
            "/import/compose/preview",
            json!({"compose": "a: ["}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .post(
            "admin",
            "/import/compose/preview",
            json!({"compose": COMPOSE, "project": "Plbls"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .post(
            "admin",
            "/import/compose/preview",
            json!({"compose": COMPOSE, "inconnu": 1}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .post(
            "admin",
            "/import/compose",
            json!({"compose": COMPOSE, "decisions": {"services": {"regie-api": "create"}}}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    assert!(r.texte().contains("MEDIAS_NETWORK"));
    let r = e
        .post("lecteur", "/import/compose/preview", corps(json!({})))
        .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let r = e
        .post("admin", "/import/compose", corps(json!({"decisions": {"variables": {"TIRELIRE_ENABLEBANKING_APP_ID": "tirelire-api"}}})))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("saisir"));
    let r = e
        .post(
            "admin",
            "/import/compose",
            corps(json!({"decisions": {"services": {"inconnu": "skip"}}})),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let services: Value = e.get("lecteur", "/services").await.json();
    assert!(services["services"].as_array().unwrap().is_empty());
    let r = e
        .post(
            "admin",
            "/routes",
            json!({"domain": "chat.plbls.fr", "service": "web", "port": 80}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let mut decisions = serde_json::Map::new();
    for s in [
        "auth-gateway",
        "aegis",
        "entracte-api",
        "sillon-api",
        "sablier-api",
        "tirelire-api",
        "griffon-api",
        "regie-api",
        "estompe-web",
        "livekit",
        "transcribe",
        "valhalla",
        "cdn",
        "redis",
    ] {
        decisions.insert(s.into(), json!("skip"));
    }
    let r = e
        .post("admin", "/import/compose", corps(json!({"decisions": {"services": decisions.clone(), "variables": {"REDIS_PASSWORD": "skip"}}})))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let a = r.json();
    assert_eq!(a["services"]["created"], json!(["estompe-api"]));
    assert_eq!(a["routes"]["created"].as_array().unwrap().len(), 1);
    assert!(
        a["variables"]["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["key"] == "GATEWAY__OIDC__CLIENT_SECRET")
    );
    let d = e.get("admin", "/vault/draft").await.json();
    assert!(d["errors"].as_array().unwrap().is_empty(), "{d}");
    assert!(
        !d["operations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["key"] == "REDIS_PASSWORD")
    );
    assert!(
        d["operations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["op"] == "inherit"
                && o["scope"] == "estompe-api"
                && o["key"] == "LIVEKIT_API_SECRET")
    );
    let mut modif = e.get("lecteur", "/services/estompe-api").await.json();
    modif["tag"] = json!("9.9.9");
    modif["strategy"] = json!("bleu-vert");
    for k in [
        "created_at",
        "updated_at",
        "desired_state",
        "containers",
        "legacy_containers",
    ] {
        modif.as_object_mut().unwrap().remove(k);
    }
    let r = e
        .appel("admin", "PUT", "/services/estompe-api", Some(modif.clone()))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert!(r.texte().contains("shared"), "{}", r.texte());
    modif["volumes"][0]["shared"] = json!(true);
    let r = e
        .appel("admin", "PUT", "/services/estompe-api", Some(modif))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e
        .post("admin", "/import/compose/preview", corps(json!({})))
        .await
        .json();
    let s = service(&r, "estompe-api");
    assert_eq!(s["status"], "different");
    assert_eq!(s["default_decision"], "skip");
    assert_eq!(s["definition"]["strategy"], "bleu-vert");
    assert_eq!(s["definition"]["volumes"][0]["shared"], true);
    assert_eq!(
        s["differences"],
        json!([{"field": "tag", "current": "9.9.9", "proposed": "latest"}])
    );
    let r = e
        .post(
            "admin",
            "/import/compose",
            corps(json!({"decisions": {"services": {"estompe-api": "create"}}})),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    let r = e
        .post(
            "admin",
            "/import/compose",
            corps(json!({"decisions": {"services": {"redis": "update"}}})),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    decisions.insert("estompe-api".into(), json!("update"));
    let r = e
        .post(
            "admin",
            "/import/compose",
            corps(json!({"decisions": {"services": decisions}})),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let s = e.get("lecteur", "/services/estompe-api").await.json();
    assert_eq!(
        (s["tag"].as_str(), s["strategy"].as_str()),
        (Some("latest"), Some("bleu-vert"))
    );
    let r = e
        .post(
            "admin",
            "/routes",
            json!({"domain": "estompe.plbls.fr", "service": "estompe-api", "port": 9000}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    let r = e
        .post("admin", "/import/compose/preview", corps(json!({})))
        .await
        .json();
    let conflit = r["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["domain"] == "estompe.plbls.fr")
        .unwrap();
    assert_eq!(conflit["status"], "conflict");
    assert_eq!(conflit["existing"]["service"], "estompe-api");
    let r = e.post("admin", "/import/compose", corps(json!({}))).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        r.json()["routes"]["conflicts"][0]["domain"],
        "estompe.plbls.fr"
    );
}
