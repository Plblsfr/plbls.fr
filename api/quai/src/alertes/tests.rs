use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::http::StatusCode;
use chrono::Utc;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

use super::{
    Alerte, Genre,
    envoi::{self, CanalOuvert, Envoi, Expediteur, Fut},
    evaluation::{self, Action, CALME_PONCTUEL, Constat, EnCours, Entrees},
    modele::{DefinitionRegle, GenreCanal, GenreRegle, Regle, Severite, Silence},
    smtp::{Securite, Smtp},
};
use crate::{
    etat::AppState,
    metriques::hote::{CompteursHote, Disque, Memoire},
    testutil::{Env, Faux, env_avec, faux},
};

fn regle(id: i64, kind: GenreRegle, for_s: i64, threshold: Option<f64>) -> Regle {
    Regle {
        id,
        definition: DefinitionRegle {
            name: format!("r{id}"),
            kind,
            enabled: true,
            severity: Severite::Critique,
            threshold,
            for_s,
            service: None,
            notify_resolved: true,
            channels: vec![1],
        },
        cree_le: String::new(),
        modifie_le: String::new(),
    }
}

fn constat(kind: GenreRegle, sujet: &str, valeur: Option<f64>) -> Constat {
    Constat {
        genre: kind,
        sujet: sujet.into(),
        service: sujet.strip_prefix("service:").map(str::to_string),
        valeur,
        message: format!("{sujet} ko"),
    }
}

fn en_cours(id: i64, regle: i64, sujet: &str, dernier_le: i64) -> EnCours {
    EnCours {
        id,
        regle: Some(regle),
        sujet: sujet.into(),
        service: sujet.strip_prefix("service:").map(str::to_string),
        silencieuse: false,
        dernier_le,
    }
}

fn silence(rule_id: Option<i64>, service: Option<&str>) -> Silence {
    Silence {
        id: 1,
        scope: "x",
        rule_id,
        service: service.map(str::to_string),
        jusqu_a: String::new(),
        fin: 0,
        reason: None,
        created_by: String::new(),
        created_at: String::new(),
        active: true,
    }
}

fn evaluer(
    attentes: &mut HashMap<(i64, String), i64>,
    regles: &[Regle],
    constats: &[Constat],
    signaux: &[Constat],
    ouvertes: &[EnCours],
    silences: &[Silence],
    maintenant: i64,
) -> Vec<Action> {
    evaluation::evaluer(
        attentes,
        &Entrees {
            regles,
            constats,
            signaux,
            en_cours: ouvertes,
            silences,
            evalues: &GenreRegle::TOUS.iter().copied().collect(),
            maintenant,
        },
    )
}

#[test]
fn condition_durable_attend_son_delai_puis_se_resout() {
    let regles = [regle(1, GenreRegle::Disque, 300, Some(90.0))];
    let haut = [constat(GenreRegle::Disque, "host:disk:/", Some(95.0))];
    let bas = [constat(GenreRegle::Disque, "host:disk:/", Some(50.0))];
    let mut a = HashMap::new();
    assert!(evaluer(&mut a, &regles, &haut, &[], &[], &[], 1000).is_empty());
    assert_eq!(a.get(&(1, "host:disk:/".into())), Some(&1000));
    assert!(evaluer(&mut a, &regles, &haut, &[], &[], &[], 1299).is_empty());
    assert!(evaluer(&mut a, &regles, &bas, &[], &[], &[], 1300).is_empty());
    assert!(
        a.is_empty(),
        "condition retombée : l'attente repart de zéro"
    );
    assert!(evaluer(&mut a, &regles, &haut, &[], &[], &[], 1400).is_empty());
    let r = evaluer(&mut a, &regles, &haut, &[], &[], &[], 1700);
    assert!(
        matches!(
            &r[..],
            [Action::Ouvrir {
                regle: 1,
                silencieuse: false,
                occurrences: 1,
                ..
            }]
        ),
        "{r:?}"
    );
    let ouverte = [en_cours(7, 1, "host:disk:/", 1700)];
    assert!(evaluer(&mut a, &regles, &haut, &[], &ouverte, &[], 1800).is_empty());
    assert_eq!(
        evaluer(&mut a, &regles, &bas, &[], &ouverte, &[], 1900),
        [Action::Resoudre {
            id: 7,
            notifier: true
        }]
    );
    assert_eq!(
        evaluer(
            &mut a,
            &regles,
            &bas,
            &[],
            &ouverte,
            &[silence(None, None)],
            1900
        ),
        [Action::Resoudre {
            id: 7,
            notifier: false
        }]
    );
    let mut sans_retour = regles.clone();
    sans_retour[0].definition.notify_resolved = false;
    assert_eq!(
        evaluer(&mut a, &sans_retour, &bas, &[], &ouverte, &[], 1900),
        [Action::Resoudre {
            id: 7,
            notifier: false
        }]
    );
    let mut eteinte = regles.clone();
    eteinte[0].definition.enabled = false;
    assert_eq!(
        evaluer(&mut a, &eteinte, &haut, &[], &ouverte, &[], 1900),
        [Action::Resoudre {
            id: 7,
            notifier: false
        }]
    );
}

#[test]
fn seuils_filtres_et_silences_par_portee() {
    let mut r = regle(2, GenreRegle::ServiceTombe, 0, None);
    r.definition.service = Some("web".into());
    let cert = regle(3, GenreRegle::Certificat, 0, Some(14.0));
    let constats = [
        constat(GenreRegle::ServiceTombe, "service:web", None),
        constat(GenreRegle::ServiceTombe, "service:api", None),
        constat(GenreRegle::Certificat, "probe:1", Some(20.0)),
        constat(GenreRegle::Certificat, "probe:2", Some(13.0)),
    ];
    let mut a = HashMap::new();
    let ouvrir = |actions: &[Action]| -> Vec<(i64, String, bool)> {
        actions
            .iter()
            .filter_map(|x| match x {
                Action::Ouvrir {
                    regle,
                    constat,
                    silencieuse,
                    ..
                } => Some((*regle, constat.sujet.clone(), *silencieuse)),
                _ => None,
            })
            .collect()
    };
    let regles = [r.clone(), cert.clone()];
    assert_eq!(
        ouvrir(&evaluer(&mut a, &regles, &constats, &[], &[], &[], 0)),
        [
            (2, "service:web".into(), false),
            (3, "probe:2".into(), false)
        ]
    );
    for (s, attendu) in [
        (silence(Some(2), None), [true, false]),
        (silence(None, Some("web")), [true, false]),
        (silence(Some(3), Some("web")), [false, false]),
        (silence(None, None), [true, true]),
    ] {
        let o = ouvrir(&evaluer(&mut a, &regles, &constats, &[], &[], &[s], 0));
        assert_eq!(o.iter().map(|x| x.2).collect::<Vec<_>>(), attendu);
    }
}

#[test]
fn evenements_ponctuels_regroupes_puis_clos_au_calme() {
    let regles = [
        regle(4, GenreRegle::Deploiement, 0, None),
        regle(5, GenreRegle::Disque, 0, Some(90.0)),
    ];
    let s = constat(GenreRegle::Deploiement, "service:web", None);
    let mut a = HashMap::new();
    let r = evaluer(
        &mut a,
        &regles,
        &[],
        &[s.clone(), s.clone(), s.clone()],
        &[],
        &[],
        10,
    );
    assert!(
        matches!(
            &r[..],
            [Action::Ouvrir {
                regle: 4,
                occurrences: 3,
                ..
            }]
        ),
        "{r:?}"
    );
    let ouverte = [en_cours(9, 4, "service:web", 10)];
    let r = evaluer(
        &mut a,
        &regles,
        &[],
        &[s.clone(), s.clone()],
        &ouverte,
        &[],
        20,
    );
    assert!(
        matches!(
            &r[..],
            [Action::Repeter {
                id: 9,
                occurrences: 2,
                ..
            }]
        ),
        "{r:?}"
    );
    assert!(
        evaluer(
            &mut a,
            &regles,
            &[],
            &[],
            &ouverte,
            &[],
            10 + CALME_PONCTUEL - 1
        )
        .is_empty()
    );
    assert_eq!(
        evaluer(
            &mut a,
            &regles,
            &[],
            &[],
            &ouverte,
            &[],
            10 + CALME_PONCTUEL
        ),
        [Action::Resoudre {
            id: 9,
            notifier: false
        }]
    );
    assert!(
        evaluer(
            &mut a,
            &regles,
            &[],
            &[s],
            &ouverte,
            &[],
            10 + CALME_PONCTUEL
        )
        .iter()
        .all(|x| matches!(x, Action::Repeter { .. }))
    );
}

#[test]
fn signaux_traduits_en_constats() {
    let a = |genre, sujet: &str| Alerte {
        genre,
        sujet: sujet.into(),
        message: "m".into(),
    };
    let c = super::constats::signal(&a(Genre::Sauvegarde, "backup:target/1")).unwrap();
    assert_eq!((c.genre, c.service), (GenreRegle::Sauvegarde, None));
    let c = super::constats::signal(&a(Genre::Oom, "service:web")).unwrap();
    assert_eq!(
        (c.genre, c.service.as_deref()),
        (GenreRegle::Redemarrage, Some("web"))
    );
    let c = super::constats::signal(&a(Genre::Deploiement, "service:api")).unwrap();
    assert_eq!(c.genre, GenreRegle::Deploiement);
    for g in [
        Genre::Seuil,
        Genre::SondeEnEchec,
        Genre::SondeRetablie,
        Genre::Certificat,
    ] {
        assert!(super::constats::signal(&a(g, "host")).is_none());
    }
}

#[test]
fn formats_discord_ntfy_et_webhook() {
    let vue = |id: i64, status: &str, severity| super::depot::Vue {
        id,
        rule_id: Some(1),
        rule_name: "Disque presque plein".into(),
        kind: GenreRegle::Disque,
        severity,
        subject: "host:disk:/".into(),
        service: None,
        message: "disque / occupé à 95 %".into(),
        value: Some(95.0),
        threshold: Some(90.0),
        status: status.into(),
        started_at: "2026-12-02T10:00:00+00:00".into(),
        resolved_at: None,
        last_seen_at: "2026-12-02T10:00:00+00:00".into(),
        occurrences: 1,
        silenced: false,
        acknowledged_at: None,
        acknowledged_by: None,
    };
    let e = Envoi {
        test: false,
        alertes: (1..=12)
            .map(|i| vue(i, "firing", Severite::Avertissement))
            .collect(),
    };
    let d = envoi::discord(&e);
    assert_eq!(d["embeds"].as_array().unwrap().len(), 10);
    assert_eq!(d["embeds"][9]["title"], "et 3 autres alertes");
    assert_eq!(d["allowed_mentions"]["parse"], json!([]));
    let un = Envoi {
        test: false,
        alertes: vec![vue(1, "resolved", Severite::Critique)],
    };
    assert_eq!(envoi::discord(&un)["embeds"][0]["color"], 0x2ecc71);
    assert_eq!(un.titre(), "Quai : résolue, Disque presque plein");
    let n = envoi::ntfy(
        &Envoi {
            test: false,
            alertes: vec![
                vue(1, "firing", Severite::Critique),
                vue(2, "resolved", Severite::Info),
            ],
        },
        "ops",
    );
    assert_eq!(
        (n["topic"].as_str(), n["priority"].as_i64()),
        (Some("ops"), Some(5))
    );
    assert_eq!(n["title"], "Quai : 2 alertes (1 en cours, 1 résolues)");
    assert_eq!(envoi::ntfy(&un, "ops")["priority"], 3);
    let w = e.json();
    assert_eq!(
        (
            w["source"].as_str(),
            w["version"].as_i64(),
            w["test"].as_bool()
        ),
        (Some("quai"), Some(1), Some(false))
    );
    assert_eq!(w["alerts"][0]["kind"], "disk");
    assert_eq!(w["alerts"][0]["status"], "firing");
    assert_eq!(w["alerts"].as_array().unwrap().len(), 12);
}

async fn env_alertes() -> Env {
    env_avec(|c| {
        c.alertes_prives = true;
        c.alertes_regroupement = 0;
    })
    .await
}

async fn regle_de(e: &Env, kind: &str) -> Value {
    let r = e.get("lecteur", "/alerts/rules").await;
    assert_eq!(r.statut, StatusCode::OK);
    r.json()["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == kind)
        .cloned()
        .unwrap()
}

async fn brancher(e: &Env, kind: &str, canal: i64) -> i64 {
    let mut r = regle_de(e, kind).await;
    let id = r["id"].as_i64().unwrap();
    let o = r.as_object_mut().unwrap();
    for k in ["id", "created_at", "updated_at"] {
        o.remove(k);
    }
    o.insert("channels".into(), json!([canal]));
    let r = e
        .put(
            "admin",
            &format!("/alerts/rules/{id}"),
            Value::Object(o.clone()),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    id
}

async fn webhook(e: &Env, f: &Faux) -> i64 {
    let r = e
        .post(
            "admin",
            "/alerts/channels",
            json!({"name": "hook", "kind": "webhook", "secrets": {"url": format!("{}/hook?jeton=tres-secret", f.url), "secret": "0123456789abcdef"}}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    r.json()["id"].as_i64().unwrap()
}

fn signaler(state: &AppState, genre: Genre, sujet: &str, message: &str) {
    state.alerter(Alerte {
        genre,
        sujet: sujet.into(),
        message: message.into(),
    });
}

#[tokio::test]
async fn regles_par_defaut_et_validation() {
    let e = env_alertes().await;
    let r = e.get("lecteur", "/alerts/rules").await.json();
    let genres: Vec<&str> = r["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    assert_eq!(genres.len(), GenreRegle::TOUS.len());
    for g in GenreRegle::TOUS {
        assert!(genres.contains(&g.cle()), "{}", g.cle());
    }
    let disque = regle_de(&e, "disk").await;
    assert_eq!(
        (disque["threshold"].as_f64(), disque["for_s"].as_i64()),
        (Some(90.0), Some(300))
    );
    assert_eq!(
        e.post("lecteur", "/alerts/rules", json!({})).await.statut,
        StatusCode::FORBIDDEN
    );
    let r = e.post("admin", "/alerts/rules", json!({"name": "Disque critique", "kind": "disk", "threshold": 97, "severity": "critical"})).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id = r.json()["id"].as_i64().unwrap();
    for faux in [
        json!({"name": "x", "kind": "disk"}),
        json!({"name": "x", "kind": "service_down", "service": "inconnu"}),
        json!({"name": "x", "kind": "backup_failed", "channels": [999]}),
        json!({"name": "x", "kind": "backup_failed", "for_s": 10}),
    ] {
        assert_eq!(
            e.post("admin", "/alerts/rules", faux.clone()).await.statut,
            StatusCode::BAD_REQUEST,
            "{faux}"
        );
    }
    assert_eq!(
        e.delete("admin", &format!("/alerts/rules/{id}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.delete("admin", &format!("/alerts/rules/{id}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let audit = e.get("lecteur", "/audit?limit=20").await.json();
    let actions: Vec<&str> = audit["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["action"].as_str().unwrap())
        .collect();
    assert!(actions.contains(&"alert.rule.create") && actions.contains(&"alert.rule.delete"));
}

#[tokio::test]
async fn canaux_aux_secrets_masques() {
    let e = env_avec(|_| {}).await;
    let r = e
        .post("admin", "/alerts/channels", json!({"name": "d", "kind": "discord", "secrets": {"url": "https://discord.com/api/webhooks/1/jeton-discord"}}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let c = r.json();
    assert!(!r.texte().contains("jeton-discord"));
    assert_eq!(
        (c["secrets"].clone(), c["target"].clone()),
        (json!(["url"]), json!("discord.com"))
    );
    let id = c["id"].as_i64().unwrap();
    let r = e
        .put(
            "admin",
            &format!("/alerts/channels/{id}"),
            json!({"name": "Discord ops", "kind": "discord", "enabled": false}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        (r.json()["secrets"].clone(), r.json()["enabled"].clone()),
        (json!(["url"]), json!(false))
    );
    let ouverts = super::depot::secrets(e.state.base(), e.state.coffre(), id)
        .await
        .unwrap();
    assert_eq!(
        ouverts["url"],
        "https://discord.com/api/webhooks/1/jeton-discord"
    );
    let brut: Vec<u8> = sqlx::query_scalar("SELECT secrets FROM alertes_canaux WHERE id = ?")
        .bind(id)
        .fetch_one(e.state.base())
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&brut).contains("jeton-discord"));
    let liste = e.get("admin", "/alerts/channels").await;
    assert!(!liste.texte().contains("jeton-discord"));
    assert_eq!(liste.json()["smtp_configured"], false);
    assert_eq!(
        e.get("operateur", "/alerts/channels").await.statut,
        StatusCode::FORBIDDEN
    );
    for faux in [
        json!({"name": "w", "kind": "webhook", "secrets": {"url": "http://127.0.0.1:9/x"}}),
        json!({"name": "w", "kind": "webhook", "secrets": {"url": "https://192.168.1.2/x"}}),
        json!({"name": "w", "kind": "webhook"}),
        json!({"name": "Discord ops", "kind": "discord", "secrets": {"url": "https://discord.com/api/webhooks/1/a"}}),
        json!({"name": "n", "kind": "ntfy", "config": {"topic": "t", "server": "http://10.0.0.3"}}),
    ] {
        let r = e.post("admin", "/alerts/channels", faux.clone()).await;
        assert_ne!(r.statut, StatusCode::CREATED, "{faux}");
    }
    let audit = e.get("lecteur", "/audit?limit=50").await.texte();
    assert!(audit.contains("alert.channel.create") && !audit.contains("jeton-discord"));
    assert_eq!(
        e.delete("admin", &format!("/alerts/channels/{id}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn test_d_envoi_webhook_signe_sans_fuite_d_url() {
    let f = faux(|_| (200, json!({}))).await;
    let e = env_alertes().await;
    let id = webhook(&e, &f).await;
    let r = e
        .post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let q = f.requetes();
    assert_eq!(q.len(), 1);
    assert_eq!(
        (q[0].chemin.as_str(), q[0].requete.as_str()),
        ("/hook", "jeton=tres-secret")
    );
    assert_eq!(q[0].entete("x-quai-event"), "test");
    assert_eq!(
        q[0].entete("x-quai-signature"),
        envoi::signature("0123456789abcdef", &q[0].corps)
    );
    assert_eq!(q[0].json()["test"], true);
    let c = e.get("admin", "/alerts/channels").await.json();
    assert!(c["channels"][0]["last_sent_at"].is_string());
    let panne = faux(|_| (500, json!({}))).await;
    let r = e
        .put("admin", &format!("/alerts/channels/{id}"), json!({"name": "hook", "kind": "webhook", "secrets": {"url": format!("{}/x?jeton=tres-secret", panne.url)}}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["secrets"], json!(["secret", "url"]));
    let r = e
        .post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json()["error"], "channel_failed");
    assert!(!r.texte().contains("tres-secret"), "{}", r.texte());
    let c = e.get("admin", "/alerts/channels").await.texte();
    assert!(c.contains("HTTP 500") && !c.contains("tres-secret"));
}

#[tokio::test]
async fn discord_et_ntfy_recoivent_leur_format() {
    let f = faux(|_| (200, json!({}))).await;
    let e = env_alertes().await;
    let r = e.post("admin", "/alerts/channels", json!({"name": "d", "kind": "discord", "secrets": {"url": format!("{}/api/webhooks/1/x", f.url)}})).await;
    let d = r.json()["id"].as_i64().unwrap();
    let r = e
        .post("admin", "/alerts/channels", json!({"name": "n", "kind": "ntfy", "config": {"server": f.url, "topic": "quai-ops"}, "secrets": {"token": "tk_ntfy"}}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let n = r.json()["id"].as_i64().unwrap();
    for id in [d, n] {
        assert_eq!(
            e.post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
                .await
                .statut,
            StatusCode::OK
        );
    }
    let q = f.requetes();
    assert_eq!(q[0].chemin, "/api/webhooks/1/x");
    assert_eq!(q[0].json()["username"], "Quai");
    assert_eq!(q[1].chemin, "/");
    assert_eq!(q[1].entete("authorization"), "Bearer tk_ntfy");
    assert_eq!(q[1].json()["topic"], "quai-ops");
}

async fn faux_smtp() -> (u16, tokio::task::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let t = tokio::spawn(async move {
        let (c, _) = l.accept().await.unwrap();
        let mut f = BufReader::new(c);
        let mut journal = String::new();
        f.write_all(b"220 test ESMTP\r\n").await.unwrap();
        let mut donnees = false;
        loop {
            let mut ligne = String::new();
            if f.read_line(&mut ligne).await.unwrap() == 0 {
                break;
            }
            journal.push_str(&ligne);
            let reponse: &[u8] = if donnees {
                if ligne != ".\r\n" {
                    continue;
                }
                donnees = false;
                b"250 2.0.0 ok\r\n"
            } else {
                match ligne.get(..4).unwrap_or_default() {
                    "EHLO" => b"250-test\r\n250 8BITMIME\r\n",
                    "MAIL" | "RCPT" => b"250 ok\r\n",
                    "DATA" => {
                        donnees = true;
                        b"354 go\r\n"
                    }
                    "QUIT" => {
                        f.write_all(b"221 bye\r\n").await.unwrap();
                        break;
                    }
                    _ => b"502 non\r\n",
                }
            };
            f.write_all(reponse).await.unwrap();
        }
        journal
    });
    (port, t)
}

#[tokio::test]
async fn courriel_par_smtp() {
    let (port, serveur) = faux_smtp().await;
    let e = env_avec(move |c| {
        c.smtp = Some(Smtp {
            hote: "127.0.0.1".into(),
            port,
            securite: Securite::Aucune,
            utilisateur: None,
            mot_de_passe: None,
            expediteur: "quai@plbls.fr".into(),
        })
    })
    .await;
    let r = e.post("admin", "/alerts/channels", json!({"name": "m", "kind": "email", "config": {"to": ["ops@plbls.fr", "Astreinte@plbls.fr"]}})).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id = r.json()["id"].as_i64().unwrap();
    let r = e
        .post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let j = serveur.await.unwrap();
    assert!(j.contains("MAIL FROM:<quai@plbls.fr>\r\n"), "{j}");
    assert!(
        j.contains("RCPT TO:<ops@plbls.fr>\r\n") && j.contains("RCPT TO:<astreinte@plbls.fr>\r\n"),
        "{j}"
    );
    assert!(
        j.contains("Subject: Quai : notification de test\r\n"),
        "{j}"
    );
    assert!(j.contains("Content-Transfer-Encoding: base64\r\n"), "{j}");
    let s = Smtp {
        hote: "127.0.0.1".into(),
        port: 9,
        securite: Securite::Aucune,
        utilisateur: Some("u".into()),
        mot_de_passe: Some(zeroize::Zeroizing::new("mdp".into())),
        expediteur: "quai@plbls.fr".into(),
    };
    let (port, _serveur) = faux_smtp().await;
    let err = super::smtp::envoyer(&Smtp { port, ..s }, &["a@b.fr".into()], "s", "c")
        .await
        .unwrap_err();
    assert!(err.contains("sans TLS") && !err.contains("mdp"), "{err}");
}

#[tokio::test]
async fn signaux_regroupes_en_un_envoi_puis_accuses() {
    let f = faux(|_| (200, json!({}))).await;
    let e = env_avec(|c| {
        c.alertes_prives = true;
        c.alertes_regroupement = 30;
    })
    .await;
    let canal = webhook(&e, &f).await;
    brancher(&e, "deploy_failed", canal).await;
    brancher(&e, "backup_failed", canal).await;
    let t = Utc::now().timestamp();
    signaler(
        &e.state,
        Genre::Deploiement,
        "service:web",
        "déploiement de web en échec",
    );
    signaler(
        &e.state,
        Genre::Deploiement,
        "service:api",
        "déploiement de api en échec",
    );
    signaler(
        &e.state,
        Genre::Sauvegarde,
        "backup:target/1",
        "sauvegarde en échec",
    );
    signaler(&e.state, Genre::Seuil, "host", "ignoré par le moteur");
    super::tour(&e.state, t).await;
    assert!(f.requetes().is_empty(), "regroupement : rien avant 30 s");
    signaler(
        &e.state,
        Genre::Deploiement,
        "service:web",
        "déploiement de web encore en échec",
    );
    super::tour(&e.state, t + 30).await;
    let q = f.requetes();
    assert_eq!(q.len(), 1, "un seul envoi pour trois alertes");
    let corps = q[0].json();
    assert_eq!(corps["alerts"].as_array().unwrap().len(), 3);
    assert_eq!(q[0].entete("x-quai-event"), "alerts");
    let r = e.get("lecteur", "/alerts?status=firing").await.json();
    assert_eq!(r["firing"], 3);
    let web = r["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["subject"] == "service:web")
        .unwrap()
        .clone();
    assert_eq!(
        (web["occurrences"].as_i64(), web["service"].as_str()),
        (Some(2), Some("web"))
    );
    assert_eq!(web["message"], "déploiement de web encore en échec");
    let id = web["id"].as_i64().unwrap();
    assert_eq!(
        e.post("lecteur", &format!("/alerts/{id}/ack"), json!({}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    let r = e
        .post("operateur", &format!("/alerts/{id}/ack"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        (
            r.json()["status"].as_str(),
            r.json()["acknowledged_by"].as_str()
        ),
        (Some("resolved"), Some("operateur"))
    );
    assert_eq!(
        e.post("operateur", &format!("/alerts/{id}/ack"), json!({}))
            .await
            .statut,
        StatusCode::CONFLICT
    );
    super::tour(&e.state, t + 30 + CALME_PONCTUEL).await;
    assert_eq!(e.get("lecteur", "/alerts").await.json()["firing"], 0);
    assert_eq!(f.requetes().len(), 1, "clos au calme, sans notification");
}

#[tokio::test]
async fn disque_plein_apres_delai_puis_retour_a_la_normale() {
    let f = faux(|_| (200, json!({}))).await;
    let e = env_alertes().await;
    let canal = webhook(&e, &f).await;
    brancher(&e, "disk", canal).await;
    let disque = |libre: u64| CompteursHote {
        memoire: Memoire {
            totale: 100,
            disponible: 100,
            ..Default::default()
        },
        disques: vec![Disque {
            point: "/".into(),
            systeme: 1,
            total: 100,
            libre,
            disponible: libre,
        }],
        ..Default::default()
    };
    e.hote.regler(disque(5));
    crate::metriques::tour(&e.state, Utc::now()).await;
    let t = Utc::now().timestamp();
    super::tour(&e.state, t).await;
    let r = e.get("lecteur", "/alerts").await.json();
    assert_eq!(r["pending"][0]["subject"], "host:disk:/");
    assert_eq!(r["firing"], 0);
    super::tour(&e.state, t + 300).await;
    let q = f.requetes();
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].json()["alerts"][0]["status"], "firing");
    assert_eq!(q[0].json()["alerts"][0]["value"], 95.0);
    e.hote.regler(disque(60));
    crate::metriques::tour(&e.state, Utc::now()).await;
    super::tour(&e.state, t + 400).await;
    let q = f.requetes();
    assert_eq!(q.len(), 2);
    assert_eq!(q[1].json()["alerts"][0]["status"], "resolved");
    let r = e.get("lecteur", "/alerts?status=resolved").await.json();
    assert_eq!(r["alerts"][0]["kind"], "disk");
}

#[tokio::test]
async fn silence_global_puis_leve() {
    let f = faux(|_| (200, json!({}))).await;
    let e = env_alertes().await;
    let canal = webhook(&e, &f).await;
    brancher(&e, "backup_failed", canal).await;
    assert_eq!(
        e.post("lecteur", "/alerts/silences", json!({"duration_s": 3600}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        e.post("operateur", "/alerts/silences", json!({"duration_s": 10}))
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        e.post(
            "operateur",
            "/alerts/silences",
            json!({"duration_s": 600, "rule_id": 999})
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .post(
            "operateur",
            "/alerts/silences",
            json!({"duration_s": 3600, "reason": "maintenance"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(
        (r.json()["scope"].as_str(), r.json()["active"].as_bool()),
        (Some("global"), Some(true))
    );
    let sid = r.json()["id"].as_i64().unwrap();
    signaler(&e.state, Genre::Sauvegarde, "backup:target/1", "échec");
    super::tour(&e.state, Utc::now().timestamp()).await;
    assert!(f.requetes().is_empty());
    let r = e.get("lecteur", "/alerts").await.json();
    assert_eq!(
        (
            r["alerts"][0]["silenced"].as_bool(),
            r["silenced"].as_bool()
        ),
        (Some(true), Some(true))
    );
    assert_eq!(
        e.delete("operateur", &format!("/alerts/silences/{sid}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    signaler(&e.state, Genre::Sauvegarde, "backup:target/2", "échec");
    super::tour(&e.state, Utc::now().timestamp()).await;
    assert_eq!(f.requetes().len(), 1);
}

#[tokio::test]
async fn mise_a_jour_de_quai_detectee() {
    let gh = faux(|r| {
        assert_eq!(r.chemin, "/repos/Plblsfr/plbls.fr/releases");
        (200, json!([{"tag_name": "quai-v99.0.0", "html_url": "https://github.com/Plblsfr/plbls.fr/releases/tag/quai-v99.0.0"}, {"tag_name": "ui-v100.0.0"}]))
    })
    .await;
    let url = gh.url.clone();
    let e = env_avec(move |c| c.github_api_url = url).await;
    assert_eq!(
        e.get("lecteur", "/alerts/update").await.json()["available"],
        false
    );
    assert_eq!(
        e.post("lecteur", "/alerts/update/check", json!({}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    let r = e.post("operateur", "/alerts/update/check", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        (r.json()["latest"].as_str(), r.json()["available"].as_bool()),
        (Some("99.0.0"), Some(true))
    );
    super::tour(&e.state, Utc::now().timestamp()).await;
    let a = e.get("lecteur", "/alerts").await.json();
    assert_eq!(a["alerts"][0]["kind"], "quai_update");
    let e = env_avec(|c| c.mise_a_jour = None).await;
    assert_eq!(
        e.post("operateur", "/alerts/update/check", json!({}))
            .await
            .statut,
        StatusCode::CONFLICT
    );
}

struct PushFactice(Arc<Mutex<Vec<String>>>);

impl Expediteur for PushFactice {
    fn envoyer<'a>(&'a self, _: &'a AppState, canal: &'a CanalOuvert, envoi: &'a Envoi) -> Fut<'a> {
        Box::pin(async move {
            self.0.lock().unwrap().push(format!(
                "{} {}",
                canal.reglage("permission").unwrap_or_default(),
                envoi.titre()
            ));
            Ok(())
        })
    }
}

#[tokio::test]
async fn canal_estompe_push_extensible() {
    let e = env_alertes().await;
    let r = e
        .post(
            "admin",
            "/alerts/channels",
            json!({"name": "app", "kind": "estompe_push"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(r.json()["config"], json!({"permission": "quai:read"}));
    let id = r.json()["id"].as_i64().unwrap();
    let liste = e.get("admin", "/alerts/channels").await.json();
    assert!(
        !liste["available_kinds"]
            .as_array()
            .unwrap()
            .contains(&json!("estompe_push"))
    );
    let r = e
        .post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    let recus = Arc::new(Mutex::new(vec![]));
    e.state.alertes().enregistrer(
        GenreCanal::EstompePush,
        Arc::new(PushFactice(recus.clone())),
    );
    assert_eq!(
        e.post("admin", &format!("/alerts/channels/{id}/test"), json!({}))
            .await
            .statut,
        StatusCode::OK
    );
    assert_eq!(
        *recus.lock().unwrap(),
        ["quai:read Quai : notification de test"]
    );
}

#[tokio::test]
async fn canal_push_estompe_par_la_route_interne() {
    let reponse = Arc::new(Mutex::new((200u16, json!({"accounts": 2, "devices": 3}))));
    let r2 = reponse.clone();
    let f = faux(move |_| r2.lock().unwrap().clone()).await;
    let url = f.url.clone();
    let e = env_avec(move |c| {
        c.alertes_regroupement = 0;
        c.estompe = Some(super::estompe::Estompe {
            amont: super::estompe::Amont::Url(url),
            jeton: "jeton-quai-estompe".to_string().into(),
        });
    })
    .await;
    super::estompe::brancher(&e.state);
    let liste = e.get("admin", "/alerts/channels").await.json();
    assert!(
        liste["available_kinds"]
            .as_array()
            .unwrap()
            .contains(&json!("estompe_push"))
    );
    let r = e
        .post(
            "admin",
            "/alerts/channels",
            json!({"name": "ops", "kind": "estompe_push", "config": {"permission": "quai:operate"}}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id = r.json()["id"].as_i64().unwrap();
    let chemin = format!("/alerts/channels/{id}/test");
    let tester = || e.post("admin", &chemin, json!({}));
    let r = tester().await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let q = f.requetes();
    assert_eq!(
        (q[0].methode.as_str(), q[0].chemin.as_str()),
        ("POST", "/internal/quai/notify")
    );
    assert_eq!(q[0].entete("authorization"), "Bearer jeton-quai-estompe");
    assert_eq!(
        q[0].json(),
        json!({"permission": "quai:operate", "title": "Quai : notification de test",
            "body": "Ce canal reçoit bien les alertes de Quai.", "tag": "test"})
    );
    *reponse.lock().unwrap() = (200, json!({"accounts": 1, "devices": 0}));
    let r = tester().await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert!(r.texte().contains("aucun appareil"), "{}", r.texte());
    *reponse.lock().unwrap() = (503, json!({"error": "aegis_unavailable"}));
    let r = tester().await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    let c = e.get("admin", "/alerts/channels").await.texte();
    assert!(c.contains("HTTP 503 (aegis_unavailable)"), "{c}");
    assert!(!c.contains("jeton-quai-estompe"));
}

#[tokio::test]
async fn push_estompe_resout_l_amont_par_le_moteur() {
    use crate::moteur::{Conteneur, Etat, LABEL_PROJET_COMPOSE, LABEL_SERVICE_COMPOSE, Labels};
    let f = faux(|_| (200, json!({"accounts": 1, "devices": 1}))).await;
    let port: u16 = f.url.rsplit(':').next().unwrap().parse().unwrap();
    let e = env_avec(move |c| {
        c.estompe = Some(super::estompe::Estompe {
            amont: super::estompe::Amont::Service {
                nom: "web".into(),
                port,
            },
            jeton: "jeton-quai-estompe".to_string().into(),
        });
    })
    .await;
    super::estompe::brancher(&e.state);
    let r = e
        .post(
            "admin",
            "/alerts/channels",
            json!({"name": "app", "kind": "estompe_push"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let chemin = format!("/alerts/channels/{}/test", r.json()["id"].as_i64().unwrap());
    let tester = || e.post("admin", &chemin, json!({}));
    let r = tester().await;
    assert_eq!(r.statut, StatusCode::BAD_GATEWAY);
    assert!(r.texte().contains("Estompe injoignable"), "{}", r.texte());
    let dokploy = |nom: &str, etat: Etat| Conteneur {
        id: format!("id-{nom}"),
        nom: nom.into(),
        image: "ghcr.io/plblsfr/estompe".into(),
        etat,
        statut: String::new(),
        sante: None,
        cree: 0,
        labels: Labels::from([
            (LABEL_PROJET_COMPOSE.to_string(), "plbls".to_string()),
            (LABEL_SERVICE_COMPOSE.to_string(), "web".to_string()),
        ]),
        reseaux: vec!["plbls_default".into()],
        montages: vec![],
        ports: vec![],
    };
    e.moteur
        .ajouter_conteneur(dokploy("plbls-web-ancien", Etat::Arrete));
    e.moteur
        .regler_adresses("plbls-web-ancien", &[("plbls_default", "127.0.0.9")]);
    assert_eq!(
        tester().await.statut,
        StatusCode::BAD_GATEWAY,
        "conteneur arrêté ignoré"
    );
    e.moteur
        .ajouter_conteneur(dokploy("plbls-web-1", Etat::EnCours));
    e.moteur
        .regler_adresses("plbls-web-1", &[("plbls_default", "127.0.0.1")]);
    let r = tester().await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(f.requetes()[0].chemin, "/internal/quai/notify");
    let r = e
        .post("admin", "/services", json!({"name": "web", "image": "ghcr.io/plblsfr/estompe", "tag": "1.0.0", "networks": ["plbls_default"]}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(
        tester().await.statut,
        StatusCode::BAD_GATEWAY,
        "service géré sans conteneur ni origine : plus de repli sur Compose"
    );
    crate::proxy::route::ecrire_cible(e.state.base(), "web", "127.0.0.1".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(tester().await.statut, StatusCode::OK, "cible du proxy");
    assert_eq!(f.requetes().len(), 2);
}

#[test]
fn source_non_relevee_ne_resout_rien() {
    let regles = [regle(1, GenreRegle::Disque, 0, Some(90.0))];
    let ouverte = [en_cours(7, 1, "host:disk:/", 0)];
    let mut a = HashMap::new();
    let vide = std::collections::BTreeSet::new();
    let e = Entrees {
        regles: &regles,
        constats: &[],
        signaux: &[],
        en_cours: &ouverte,
        silences: &[],
        evalues: &vide,
        maintenant: 100,
    };
    assert!(
        evaluation::evaluer(&mut a, &e).is_empty(),
        "au démarrage, avant le premier échantillon"
    );
}
