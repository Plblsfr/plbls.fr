use super::{PAR_SERVEUR, TAILLE_MAX, format_audio, mount};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use estompe_core::{
    db::migrate_embarquees,
    identity::Cred,
    state::{AppState, ParticipantsVocal, Vocal, VocalInjoignable},
    testutil::{self, BasePostgres, Faux, faux, faux_aegis},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::mpsc::Receiver;
use tower::ServiceExt;
use utoipa_axum::router::OpenApiRouter;

#[derive(Default)]
struct FauxVocal(Mutex<HashMap<String, Vec<Value>>>, AtomicBool);

impl FauxVocal {
    fn presents(&self, salon: &str, ids: &[&str]) {
        self.0.lock().unwrap().insert(
            salon.to_string(),
            ids.iter()
                .map(|id| json!({ "user_id": id, "pseudo": "x" }))
                .collect(),
        );
    }
}

impl Vocal for FauxVocal {
    fn sortir_du_serveur<'a>(
        &'a self,
        _serveur: &'a str,
        _membre: &'a str,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {})
    }

    fn participants<'a>(
        &'a self,
        salon: &'a str,
    ) -> Pin<Box<dyn Future<Output = ParticipantsVocal> + Send + 'a>> {
        Box::pin(async move {
            if self.1.load(Ordering::SeqCst) {
                return Err(VocalInjoignable);
            }
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(salon)
                .cloned()
                .unwrap_or_default())
        })
    }
}

struct Env {
    app: Router,
    state: AppState,
    pool: sqlx::PgPool,
    vocal: Arc<FauxVocal>,
    ids: HashMap<&'static str, String>,
    serveur: String,
    autre: String,
    vocal_id: String,
    texte_id: String,
    _faux: (Faux, Faux),
    _pg: BasePostgres,
}

async fn env(avec_vocal: bool) -> Option<Env> {
    let gateway = faux(|r| {
        let nom = r.entete("authorization").replace("Bearer ", "");
        (
            200,
            json!({ "id": format!("sub-{nom}"), "name": nom })
                .to_string()
                .into_bytes(),
        )
    })
    .await;
    let permission = faux_aegis(|_, _| true).await;
    let (pg, url) = testutil::postgres().await?;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    migrate_embarquees(&pool).await.unwrap();
    let mut ids = HashMap::new();
    for nom in ["alice", "bob", "carol"] {
        let id: String = sqlx::query_scalar(
            "INSERT INTO users (keycloak_sub, pseudo) VALUES ($1, $2) RETURNING id::text",
        )
        .bind(format!("sub-{nom}"))
        .bind(nom)
        .fetch_one(&pool)
        .await
        .unwrap();
        ids.insert(nom, id);
    }
    let mut serveurs = Vec::new();
    for (proprio, membres) in [("alice", ["alice", "bob"]), ("carol", ["carol", "carol"])] {
        let serveur: String = sqlx::query_scalar(
            "INSERT INTO servers (name, owner_id) VALUES ('S', $1::uuid) RETURNING id::text",
        )
        .bind(&ids[proprio])
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO server_members (server_id, user_id) SELECT $1::uuid, id FROM users WHERE pseudo = ANY($2) ON CONFLICT DO NOTHING",
        )
        .bind(&serveur)
        .bind(membres.to_vec())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO roles (server_id, name, position, permissions, is_default) VALUES ($1::uuid,'@tout le monde',0,$2,true)",
        )
        .bind(&serveur)
        .bind(estompe_core::roles::EVERYONE as i64)
        .execute(&pool)
        .await
        .unwrap();
        serveurs.push(serveur);
    }
    let mut salons = Vec::new();
    for (nom, kind) in [("vocal", "voice"), ("texte", "text")] {
        salons.push(
            sqlx::query_scalar::<_, String>(
                "INSERT INTO channels (server_id, name, kind) VALUES ($1::uuid,$2,$3) RETURNING id::text",
            )
            .bind(&serveurs[0])
            .bind(nom)
            .bind(kind)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let state = AppState::new(
        testutil::config_avec(&[
            ("GATEWAY_URL", gateway.url.as_str()),
            ("AEGIS_URL", permission.url.as_str()),
        ]),
        vec![],
    );
    state.set_pool(pool.clone());
    let vocal = Arc::new(FauxVocal::default());
    if avec_vocal {
        state.definir_vocal(vocal.clone());
    }
    let app = Router::from(mount(OpenApiRouter::new())).with_state(state.clone());
    Some(Env {
        app,
        state,
        pool,
        vocal,
        ids,
        serveur: serveurs[0].clone(),
        autre: serveurs[1].clone(),
        vocal_id: salons[0].clone(),
        texte_id: salons[1].clone(),
        _faux: (gateway, permission),
        _pg: pg,
    })
}

impl Env {
    fn ecouter(&self, nom: &str) -> Receiver<String> {
        let (_c, rx, _) = self.state.hub().register(
            &self.ids[nom],
            Cred {
                value: nom.into(),
                cookie: false,
            },
        );
        rx
    }

    async fn appel(
        &self,
        nom: &str,
        methode: &str,
        chemin: &str,
        corps: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let rep = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(methode)
                    .uri(chemin)
                    .header(header::AUTHORIZATION, format!("Bearer {nom}"))
                    .body(Body::from(corps))
                    .unwrap(),
            )
            .await
            .unwrap();
        let (s, h) = (rep.status(), rep.headers().clone());
        let c = to_bytes(rep.into_body(), 4 << 20).await.unwrap();
        (s, h, c.to_vec())
    }

    async fn json(&self, nom: &str, methode: &str, chemin: &str, corps: Vec<u8>) -> (u16, Value) {
        let (s, _, c) = self.appel(nom, methode, chemin, corps).await;
        (
            s.as_u16(),
            serde_json::from_slice(&c).unwrap_or(Value::Null),
        )
    }

    async fn son(&self, serveur: &str, nom: &str) -> String {
        sqlx::query_scalar(
            "INSERT INTO server_sounds (server_id, name, mime, data, created_by)
             SELECT $1::uuid, $2, 'audio/mpeg', 'ID3x'::bytea, owner_id FROM servers WHERE id=$1::uuid RETURNING id::text",
        )
        .bind(serveur)
        .bind(nom)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

fn mp3() -> Vec<u8> {
    b"ID3\x04\0\0\0\0\0\0son".to_vec()
}

#[test]
fn formats_acceptes() {
    assert_eq!(format_audio(&mp3()), Some("audio/mpeg"));
    assert_eq!(format_audio(b"\xFF\xFB\x90\x64"), Some("audio/mpeg"));
    assert_eq!(format_audio(b"\xFF\xF1\x50\x80"), None);
    assert_eq!(format_audio(b"OggS\0\x02\0\0"), Some("audio/ogg"));
    assert_eq!(format_audio(b"RIFF\x24\0\0\0WAVEfmt "), Some("audio/wav"));
    assert_eq!(format_audio(b"\x89PNG\r\n\x1a\n\0\0"), None);
    assert_eq!(format_audio(b"<html>"), None);
    assert_eq!(format_audio(b""), None);
}

#[tokio::test]
async fn parcours_complet() {
    let Some(e) = env(true).await else { return };
    let mut rx = e.ecouter("alice");
    let base = format!("/servers/{}/sounds", e.serveur);

    let (s, v) = e
        .json(
            "bob",
            "POST",
            &format!("{base}?name=Klaxon%20%F0%9F%93%AF"),
            mp3(),
        )
        .await;
    assert_eq!(
        (s, v["name"].as_str(), v["server_id"].as_str()),
        (201, Some("Klaxon 📯"), Some(e.serveur.as_str()))
    );
    let sid = v["id"].as_str().unwrap().to_string();
    let msg: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
    assert_eq!(msg["type"], "sound.updated");
    assert_eq!(msg["data"]["server_id"], e.serveur.as_str());

    let un = format!("{base}/{sid}");
    let nom = |n: &str| json!({ "name": n }).to_string().into_bytes();
    assert_eq!(e.json("bob", "PATCH", &un, nom("Corne")).await.0, 204);
    assert!(rx.recv().await.unwrap().contains("sound.updated"));
    assert_eq!(e.json("alice", "PATCH", &un, nom(" x")).await.0, 400);
    assert_eq!(e.json("alice", "PATCH", &un, nom("")).await.0, 400);
    assert_eq!(
        e.json("alice", "PATCH", &un, nom(&"a".repeat(33))).await.0,
        400
    );
    assert_eq!(e.json("alice", "PATCH", &un, b"{".to_vec()).await.0, 400);
    assert_eq!(e.json("carol", "PATCH", &un, nom("intrus")).await.0, 404);

    let (s, v) = e
        .json("alice", "POST", &format!("{base}?name=corne"), mp3())
        .await;
    assert_eq!((s, v["error"].as_str()), (409, Some("sound_taken")));
    let (s, v) = e
        .json("alice", "POST", &format!("{base}?name="), mp3())
        .await;
    assert_eq!((s, v["error"].as_str()), (400, Some("invalid_name")));
    assert_eq!(
        e.json("alice", "POST", &format!("{base}?name=Ah"), mp3())
            .await
            .0,
        201
    );
    rx.recv().await.unwrap();
    assert_eq!(
        e.json("carol", "POST", &format!("{base}?name=intrus"), mp3())
            .await
            .0,
        404
    );

    let (s, v) = e.json("alice", "GET", "/sounds", vec![]).await;
    let noms: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert_eq!((s, noms), (200, vec!["Ah", "Corne"]));
    assert_eq!(e.json("carol", "GET", "/sounds", vec![]).await.1, json!([]));

    let (s, h, c) = e
        .appel("bob", "GET", &format!("/sounds/{sid}/audio"), vec![])
        .await;
    assert_eq!((s, c), (StatusCode::OK, mp3()));
    assert_eq!(h[header::CONTENT_TYPE], "audio/mpeg");
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        h[header::CACHE_CONTROL],
        "private, max-age=86400, immutable"
    );
    assert_eq!(
        e.appel("carol", "GET", &format!("/sounds/{sid}/audio"), vec![])
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.appel("alice", "GET", "/sounds/zzz/audio", vec![]).await.0,
        StatusCode::NOT_FOUND
    );

    assert_eq!(e.json("carol", "DELETE", &un, vec![]).await.0, 404);
    assert_eq!(e.json("alice", "DELETE", &un, vec![]).await.0, 204);
    assert!(rx.recv().await.unwrap().contains("sound.updated"));
    assert_eq!(e.json("alice", "DELETE", &un, vec![]).await.0, 404);
}

#[tokio::test]
async fn auteur_ou_proprietaire_seulement() {
    let Some(e) = env(true).await else { return };
    let sid = e.son(&e.serveur, "Ah").await;
    let un = format!("/servers/{}/sounds/{sid}", e.serveur);
    let nom = json!({ "name": "Oh" }).to_string().into_bytes();
    assert_eq!(e.json("bob", "PATCH", &un, nom.clone()).await.0, 404);
    assert_eq!(e.json("bob", "DELETE", &un, vec![]).await.0, 404);
    assert_eq!(e.json("alice", "PATCH", &un, nom).await.0, 204);
}

#[tokio::test]
async fn validation_du_son() {
    let Some(e) = env(true).await else { return };
    let chemin = format!("/servers/{}/sounds?name=son", e.serveur);
    let (s, v) = e
        .json("bob", "POST", &chemin, b"\x89PNG\r\n\x1a\n\0\0".to_vec())
        .await;
    assert_eq!((s, v["error"].as_str()), (400, Some("invalid_sound")));
    assert_eq!(e.json("bob", "POST", &chemin, vec![]).await.0, 400);
    let mut gros = mp3();
    gros.resize(TAILLE_MAX, 0);
    assert_eq!(e.json("bob", "POST", &chemin, gros.clone()).await.0, 201);
    gros.push(0);
    let (s, v) = e
        .json("bob", "POST", &chemin.replace("=son", "=gros"), gros)
        .await;
    assert_eq!((s, v["error"].as_str()), (413, Some("too_large")));
}

#[tokio::test]
async fn plafond_par_serveur() {
    let Some(e) = env(true).await else { return };
    for i in 0..PAR_SERVEUR {
        e.son(&e.serveur, &format!("s{i}")).await;
    }
    let chemin = format!("/servers/{}/sounds?name=de_trop", e.serveur);
    let (s, v) = e.json("bob", "POST", &chemin, mp3()).await;
    assert_eq!((s, v["error"].as_str()), (409, Some("too_many_sounds")));
}

#[tokio::test]
async fn jouer_dans_le_salon_vocal() {
    let Some(e) = env(true).await else { return };
    let sid = e.son(&e.serveur, "Ah").await;
    let etranger = e.son(&e.autre, "Oh").await;
    let jouer = |salon: &str, son: &str| format!("/voice/{salon}/sounds/{son}");
    let mut rx_alice = e.ecouter("alice");
    let mut rx_carol = e.ecouter("carol");

    let (s, v) = e
        .json("bob", "POST", &jouer(&e.vocal_id, &sid), vec![])
        .await;
    assert_eq!((s, v["error"].as_str()), (403, Some("not_in_voice")));
    let (s, v) = e
        .json("bob", "POST", &jouer(&e.texte_id, &sid), vec![])
        .await;
    assert_eq!((s, v["error"].as_str()), (400, Some("not_voice_channel")));
    assert_eq!(
        e.json("carol", "POST", &jouer(&e.vocal_id, &sid), vec![])
            .await
            .0,
        404
    );

    e.vocal
        .presents(&e.vocal_id, &[&e.ids["alice"], &e.ids["bob"]]);
    assert_eq!(
        e.json("bob", "POST", &jouer(&e.vocal_id, &etranger), vec![])
            .await
            .0,
        404
    );
    assert_eq!(
        e.json("bob", "POST", &jouer(&e.vocal_id, "zzz"), vec![])
            .await
            .0,
        404
    );
    assert_eq!(
        e.json("bob", "POST", &jouer(&e.vocal_id, &sid), vec![])
            .await
            .0,
        204
    );
    let msg: Value = serde_json::from_str(&rx_alice.recv().await.unwrap()).unwrap();
    assert_eq!(msg["type"], "sound.played");
    assert_eq!(
        msg["data"],
        json!({
            "server_id": e.serveur,
            "channel_id": e.vocal_id,
            "sound_id": sid,
            "user_id": e.ids["bob"],
        })
    );
    assert!(rx_carol.try_recv().is_err());

    for _ in 1..super::LECTURES_MAX {
        assert_eq!(
            e.json("bob", "POST", &jouer(&e.vocal_id, &sid), vec![])
                .await
                .0,
            204
        );
    }
    let (s, h, _) = e
        .appel("bob", "POST", &jouer(&e.vocal_id, &sid), vec![])
        .await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(h[header::RETRY_AFTER], "10");

    sqlx::query(
        "INSERT INTO voice_mod (channel_id, user_id, mic_off) VALUES ($1::uuid, $2::uuid, true)",
    )
    .bind(&e.vocal_id)
    .bind(&e.ids["alice"])
    .execute(&e.pool)
    .await
    .unwrap();
    let (s, v) = e
        .json("alice", "POST", &jouer(&e.vocal_id, &sid), vec![])
        .await;
    assert_eq!((s, v["error"].as_str()), (403, Some("muted")));

    e.vocal.1.store(true, Ordering::SeqCst);
    sqlx::query("DELETE FROM voice_mod")
        .execute(&e.pool)
        .await
        .unwrap();
    let (s, v) = e
        .json("alice", "POST", &jouer(&e.vocal_id, &sid), vec![])
        .await;
    assert_eq!((s, v["error"].as_str()), (502, Some("voice_unavailable")));
}

#[tokio::test]
async fn jouer_sans_droit_de_parler() {
    let Some(e) = env(true).await else { return };
    let sid = e.son(&e.serveur, "Ah").await;
    e.vocal.presents(&e.vocal_id, &[&e.ids["bob"]]);
    sqlx::query("UPDATE roles SET permissions = $2 WHERE server_id=$1::uuid")
        .bind(&e.serveur)
        .bind((estompe_core::roles::EVERYONE & !estompe_core::roles::SPEAK) as i64)
        .execute(&e.pool)
        .await
        .unwrap();
    let (s, v) = e
        .json(
            "bob",
            "POST",
            &format!("/voice/{}/sounds/{sid}", e.vocal_id),
            vec![],
        )
        .await;
    assert_eq!((s, v["error"].as_str()), (403, Some("forbidden")));
}

#[tokio::test]
async fn jouer_sans_vocal() {
    let Some(e) = env(false).await else { return };
    let sid = e.son(&e.serveur, "Ah").await;
    let (s, v) = e
        .json(
            "bob",
            "POST",
            &format!("/voice/{}/sounds/{sid}", e.vocal_id),
            vec![],
        )
        .await;
    assert_eq!((s, v["error"].as_str()), (501, Some("no_voice")));
}
