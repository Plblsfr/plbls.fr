use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use aegis::{
    AppState, MIGRATIONS,
    settings::{
        Annuaire, Cache, Database, Gateway, Identity, Redis, Ressources, Server, Services, Settings,
    },
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use commun::identite as identity;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::Connection;
use tower::ServiceExt;

fn secret() -> &'static str {
    static SECRET: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SECRET.get_or_init(|| {
        use std::hash::BuildHasher;
        std::collections::hash_map::RandomState::new()
            .hash_one(std::process::id())
            .to_string()
    })
}

struct Banc {
    app: axum::Router,
    state: AppState,
    admin: String,
    base: String,
}

impl Drop for Banc {
    fn drop(&mut self) {
        let (admin, base) = (self.admin.clone(), self.base.clone());
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                if let Ok(mut c) = sqlx::PgConnection::connect(&admin).await {
                    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
                        "DROP DATABASE IF EXISTS \"{base}\" WITH (FORCE)"
                    )))
                    .execute(&mut c)
                    .await;
                }
            });
        })
        .join()
        .ok();
    }
}

fn url_de_base(url: &str, nom: &str) -> String {
    let (debut, requete) = url
        .split_once('?')
        .map_or((url, String::new()), |(d, r)| (d, format!("?{r}")));
    let racine = debut
        .rsplit_once('/')
        .expect("TEST_DATABASE_URL doit se terminer par /<base>")
        .0;
    format!("{racine}/{nom}{requete}")
}

static COMPTEUR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

async fn banc() -> Option<Banc> {
    banc_avec("", Gateway::default()).await
}

async fn banc_avec(hotes: &str, gateway: Gateway) -> Option<Banc> {
    let Ok(admin) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("ignoré : TEST_DATABASE_URL absent");
        return None;
    };
    let base = format!(
        "aegis_test_{}_{}",
        std::process::id(),
        COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let mut c = sqlx::PgConnection::connect(&admin)
        .await
        .expect("connexion");
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{base}\"")))
        .execute(&mut c)
        .await
        .expect("création de la base");
    let url = url_de_base(&admin, &base);
    let db = sqlx::PgPool::connect(&url).await.expect("pool");
    MIGRATIONS.run(&db).await.expect("migrations");
    let settings = Settings {
        server: Server {
            bind: "127.0.0.1:0".into(),
            admin_role: "administrateur".into(),
            taniere_token: "jeton-taniere".into(),
        },
        database: Database { url },
        identity: Identity {
            secret: secret().into(),
        },
        redis: Redis {
            url: std::env::var("TEST_REDIS_URL").unwrap_or_default(),
            prefix: base.clone(),
        },
        cache: Cache { ttl_secs: 600 },
        services: Services {
            tokens: "estompe:jeton-estompe,entracte:jeton-entracte".into(),
        },
        gateway,
        annuaire: Annuaire { sync_minutes: 15 },
        ressources: Ressources {
            allowed_hosts: hotes.into(),
        },
    };
    let state = AppState::new(settings, db).await.expect("état");
    state.cache.invalider_tout().await;
    Some(Banc {
        app: state.routeur(),
        state,
        admin,
        base,
    })
}

enum Qui<'a> {
    Service(&'a str),
    User(&'a str, &'a str, &'a str),
    Admin(&'a str),
}

impl Banc {
    async fn appel(
        &self,
        qui: Qui<'_>,
        methode: &str,
        chemin: &str,
        corps: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut r = Request::builder().method(methode).uri(chemin);
        match qui {
            Qui::Service(j) => r = r.header("authorization", format!("Bearer {j}")),
            Qui::Admin(sub) => {
                r = r
                    .header("authorization", "Bearer jeton-taniere")
                    .header(commun::taniere::SUB, sub)
            }
            Qui::User(sub, roles, email) => {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                r = r
                    .header("x-user-id", sub)
                    .header("x-user-roles", roles)
                    .header("x-user-email", email)
                    .header("x-client-id", "estompe")
                    .header("x-identity-ts", ts.to_string())
                    .header(
                        "x-identity-sig",
                        identity::sign(
                            secret(),
                            &identity::Champs {
                                id: sub,
                                roles,
                                client: "estompe",
                                ts,
                                name: "",
                                email,
                            },
                        ),
                    );
            }
        }
        let body = match corps {
            Some(v) => {
                r = r.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let res = self
            .app
            .clone()
            .oneshot(r.body(body).unwrap())
            .await
            .unwrap();
        let statut = res.status();
        let octets = res.into_body().collect().await.unwrap().to_bytes();
        (
            statut,
            serde_json::from_slice(&octets).unwrap_or(Value::Null),
        )
    }

    async fn admin(&self, methode: &str, chemin: &str, corps: Option<Value>) -> Value {
        let (s, v) = self.appel(Qui::Admin("root"), methode, chemin, corps).await;
        assert!(s.is_success(), "{methode} {chemin} → {s} {v}");
        v
    }

    async fn effectifs(&self, sub: &str) -> Value {
        let (s, v) = self
            .appel(
                Qui::Service("jeton-estompe"),
                "POST",
                "/v1/effective",
                Some(json!({"sub": sub})),
            )
            .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        v["permissions"].clone()
    }

    async fn autorise(&self, sub: &str, perm: &str, res: Option<&str>) -> bool {
        let (s, v) = self
            .appel(
                Qui::Service("jeton-estompe"),
                "POST",
                "/v1/check",
                Some(json!({"sub": sub, "permission": perm, "resource": res})),
            )
            .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        v["allowed"].as_bool().unwrap()
    }

    async fn manifeste(&self) {
        let (s, v) = self
            .appel(
                Qui::Service("jeton-estompe"),
                "PUT",
                "/v1/manifest",
                Some(manifeste_estompe()),
            )
            .await;
        assert_eq!(s, StatusCode::OK, "{v}");
    }

    async fn role(&self, nom: &str, regles: Value) -> String {
        self.admin(
            "POST",
            "/v1/admin/roles",
            Some(json!({"name": nom, "rules": regles})),
        )
        .await["id"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

fn manifeste_estompe() -> Value {
    json!({
        "app": "estompe", "name": "Estompe",
        "resource_types": [{"key": "server", "name": "Serveur"}],
        "permissions": [
            {"key": "access", "category": "Accès", "label": "Utiliser Estompe"},
            {"key": "gifs.use", "category": "Médias", "label": "GIF", "open_default": true},
            {"key": "vocal.screen", "category": "Vocal", "label": "Partager l'écran", "resource_type": "server", "open_default": true},
            {"key": "films.use", "category": "Médias", "label": "Films"}
        ]
    })
}

#[tokio::test]
async fn manifeste_ouvre_les_permissions_par_defaut_et_marque_les_obsoletes() {
    let Some(b) = banc().await else { return };
    let (s, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_estompe()),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["added"].as_array().unwrap().len(), 4);
    assert_eq!(
        v["opened_to_everyone"],
        json!(["estompe:gifs.use", "estompe:vocal.screen"])
    );
    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_estompe()),
        )
        .await;
    assert_eq!(v["changed"], false);
    let p = b.effectifs("alice").await;
    assert!(p.get("estompe:gifs.use").is_some() && p.get("estompe:access").is_none());

    let (s, _) = b
        .appel(
            Qui::Service("jeton-entracte"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_estompe()),
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = b
        .appel(
            Qui::User("alice", "user", ""),
            "PUT",
            "/v1/manifest",
            Some(manifeste_estompe()),
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    let mut m = manifeste_estompe();
    m["permissions"].as_array_mut().unwrap().remove(1);
    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(m),
        )
        .await;
    assert_eq!(v["obsolete"], json!(["estompe:gifs.use"]));
    assert!(!b.autorise("alice", "estompe:gifs.use", None).await);
    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_estompe()),
        )
        .await;
    assert_eq!(v["added"], json!([]));
    assert!(
        b.autorise("alice", "estompe:gifs.use", None).await,
        "réactivée avec ses règles"
    );
}

#[tokio::test]
async fn recherche_de_comptes_par_un_service_en_lecture_seule() {
    let Some(b) = banc().await else { return };
    sqlx::query(
        "INSERT INTO accounts (sub, email, display_name, in_keycloak) VALUES
         ('gina', 'gina@plbls.fr', 'Gina', true), ('hugo', 'hugo@plbls.fr', 'Hugo', false)",
    )
    .execute(&b.state.db)
    .await
    .unwrap();
    let chercher = |subs: Value| {
        b.appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/accounts/lookup",
            Some(json!({ "subs": subs })),
        )
    };
    let (s, v) = chercher(json!(["hugo", "inconnue", "gina"])).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        v,
        json!({"accounts": [
            {"sub": "gina", "display_name": "Gina", "in_keycloak": true},
            {"sub": "hugo", "display_name": "Hugo", "in_keycloak": false},
        ]})
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts WHERE sub = 'inconnue'")
        .fetch_one(&b.state.db)
        .await
        .unwrap();
    assert_eq!(n, 0);
    let vus: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM accounts WHERE sub IN ('gina', 'hugo') AND last_seen_at IS NOT NULL",
    )
    .fetch_one(&b.state.db)
    .await
    .unwrap();
    assert_eq!(vus, 0);
    let par_adresse = |corps: Value| {
        b.appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/accounts/lookup",
            Some(corps),
        )
    };
    let (s, v) = par_adresse(json!({"emails": [" Gina@Plbls.fr", "gina@plbls", "x@y.fr"]})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        v,
        json!({"accounts": [
            {"sub": "gina", "display_name": "Gina", "in_keycloak": true, "email": "gina@plbls.fr"},
        ]}),
        "adresse exacte, sans tenir compte de la casse"
    );
    let (_, v) = par_adresse(json!({"emails": ["personne@plbls.fr"]})).await;
    assert_eq!(v, json!({"accounts": []}));
    let (s, _) = par_adresse(json!({"emails": ["a@b.fr"], "subs": ["gina"]})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = chercher(json!([])).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let trop: Vec<String> = (0..501).map(|i| format!("s{i}")).collect();
    let (s, _) = chercher(json!(trop)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let corps = Some(json!({"subs": ["gina"]}));
    let (s, _) = b
        .appel(
            Qui::Service("faux"),
            "POST",
            "/v1/accounts/lookup",
            corps.clone(),
        )
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = b
        .appel(
            Qui::User(&b.admin, "user", ""),
            "POST",
            "/v1/accounts/lookup",
            corps,
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn verification_de_plusieurs_comptes() {
    let Some(b) = banc().await else { return };
    let (s, v) = b
        .appel(
            Qui::Service("jeton-entracte"),
            "PUT",
            "/v1/manifest",
            Some(json!({"app": "entracte", "name": "entracte", "permissions": [{"key": "request", "label": "Demander"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let groupe = b
        .admin(
            "POST",
            "/v1/admin/groups",
            Some(json!({"name": "Demandeurs"})),
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    for (genre, sujet, effet) in [
        ("account", "alice", "allow"),
        ("group", groupe.as_str(), "allow"),
        ("account", "carol", "deny"),
    ] {
        b.admin(
            "POST",
            "/v1/admin/rules",
            Some(json!({"subject_kind": genre, "subject_id": sujet, "permission": "entracte:request", "effect": effet})),
        )
        .await;
    }
    for sub in ["bob", "carol"] {
        b.admin(
            "PUT",
            &format!("/v1/admin/groups/{groupe}/members/{sub}"),
            Some(json!({})),
        )
        .await;
    }
    let verifier = |jeton: &'static str, subs: Value| {
        b.appel(
            Qui::Service(jeton),
            "POST",
            "/v1/check/batch",
            Some(json!({"subs": subs, "permission": "entracte:request"})),
        )
    };
    let (s, v) = verifier(
        "jeton-estompe",
        json!(["dave", "carol", "bob", "alice", "alice", " "]),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v, json!({"allowed": ["alice", "bob"]}));
    let inscrits: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts WHERE sub = 'dave'")
        .fetch_one(&b.state.db)
        .await
        .unwrap();
    assert_eq!(inscrits, 0, "aucun compte inscrit");
    assert_eq!(
        verifier("jeton-estompe", json!([])).await.0,
        StatusCode::BAD_REQUEST
    );
    let trop: Vec<String> = (0..501).map(|i| format!("s{i}")).collect();
    assert_eq!(
        verifier("jeton-estompe", json!(trop)).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        verifier("faux", json!(["alice"])).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (s, _) = b
        .appel(
            Qui::User("alice", "user", ""),
            "POST",
            "/v1/check/batch",
            Some(json!({"subs": ["alice"], "permission": "entracte:request"})),
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn administration_reservee() {
    let Some(b) = banc().await else { return };
    let (s, _) = b
        .appel(
            Qui::User("alice", "user", ""),
            "GET",
            "/v1/admin/roles",
            None,
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "GET",
            "/v1/admin/roles",
            None,
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = b
        .appel(
            Qui::Service("faux"),
            "POST",
            "/v1/effective",
            Some(json!({"sub": "a"})),
        )
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    b.admin("GET", "/v1/admin/roles", None).await;
    let perimee = json!({"app": "estompe", "name": "Estompe", "permissions": [
        {"key": "admin.view", "label": "Voir"}, {"key": "gifs.use", "label": "GIF"}]});
    let declarer = |corps: Value| {
        b.appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(corps),
        )
    };
    let (_, v) = declarer(perimee).await;
    assert_eq!(v["added"], json!(["estompe:gifs.use"]), "admin.* ignorée");
    let (_, v) = declarer(json!({"app": "estompe", "name": "Estompe", "permissions": [{"key": "admin", "label": "Tout"}]})).await;
    assert_eq!(v["changed"], false, "manifeste sans plus aucune permission");
}

#[tokio::test]
async fn refus_groupes_portee_et_expiration() {
    let Some(b) = banc().await else { return };
    b.manifeste().await;
    let films = b
        .role(
            "Équipe films",
            json!([{"permission": "estompe:films.use", "effect": "allow"},
            {"permission": "estompe:access", "effect": "allow"}]),
        )
        .await;
    let groupe = b
        .admin(
            "POST",
            "/v1/admin/groups",
            Some(json!({"name": "Cinéphiles"})),
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    b.admin(
        "POST",
        "/v1/admin/bindings",
        Some(json!({"role_id": films, "subject_kind": "group", "subject_id": groupe})),
    )
    .await;
    assert!(!b.autorise("bob", "estompe:films.use", None).await);
    b.admin(
        "PUT",
        &format!("/v1/admin/groups/{groupe}/members/bob"),
        Some(json!({})),
    )
    .await;
    assert!(
        b.autorise("bob", "estompe:films.use", None).await,
        "via le groupe"
    );

    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(json!({"subject_kind": "account", "subject_id": "bob", "permission": "estompe:films.use", "effect": "deny"})),
    )
    .await;
    assert!(
        !b.autorise("bob", "estompe:films.use", None).await,
        "le refus l'emporte"
    );

    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(json!({"subject_kind": "group", "subject_id": groupe, "permission": "estompe:vocal.screen",
            "resource": "srv-1", "effect": "deny"})),
    )
    .await;
    assert!(
        b.autorise("bob", "estompe:vocal.screen", Some("srv-2"))
            .await
    );
    assert!(
        !b.autorise("bob", "estompe:vocal.screen", Some("srv-1"))
            .await
    );

    let (s, v) = b
        .appel(
            Qui::Admin("root"),
            "POST",
            "/v1/admin/rules",
            Some(json!({"subject_kind": "account", "subject_id": "bob", "permission": "estompe:gifs.use",
                "resource": "srv-1", "effect": "allow"})),
        )
        .await;
    assert_eq!(
        s,
        StatusCode::BAD_REQUEST,
        "gifs.use n'a pas de type de ressource : {v}"
    );

    let modo = b
        .role(
            "Modérateur vocal",
            json!([{"permission": "estompe:vocal.screen", "effect": "allow"},
            {"permission": "estompe:films.use", "effect": "allow"}]),
        )
        .await;
    b.admin(
        "POST",
        "/v1/admin/bindings",
        Some(
            json!({"role_id": modo, "subject_kind": "account", "subject_id": "carol",
            "scope_type": "estompe:server", "scope_id": "srv-9"}),
        ),
    )
    .await;
    let p = b.effectifs("carol").await;
    assert!(
        p["estompe:vocal.screen"]["allow"]
            .as_array()
            .unwrap()
            .contains(&json!("srv-9"))
    );
    assert!(
        p.get("estompe:films.use").is_none(),
        "permission sans ce type ignorée par la portée"
    );

    let bientot = (chrono::Utc::now() + chrono::Duration::seconds(2)).to_rfc3339();
    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(
            json!({"subject_kind": "account", "subject_id": "dave", "permission": "estompe:access",
            "effect": "allow", "expires_at": bientot}),
        ),
    )
    .await;
    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/effective",
            Some(json!({"sub": "dave", "app": "estompe"})),
        )
        .await;
    assert!(v["permissions"].get("estompe:access").is_some());
    let validite =
        chrono::DateTime::parse_from_rfc3339(v["valid_until"].as_str().unwrap()).unwrap();
    assert!(validite <= chrono::DateTime::parse_from_rfc3339(&bientot).unwrap());
    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
    assert!(!b.autorise("dave", "estompe:access", None).await, "expirée");
    aegis::taches::expirer(&b.state, chrono::Utc::now() - chrono::Duration::minutes(1))
        .await
        .unwrap();
    let journal = b.admin("GET", "/v1/admin/audit?subject=dave", None).await;
    assert_eq!(journal[0]["action"], "expire");
}

#[tokio::test]
async fn fiche_compte_explication_simulation_copie() {
    let Some(b) = banc().await else { return };
    b.manifeste().await;
    let (_, _) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/effective",
            Some(json!({"sub": "erin", "email": "erin@plbls.fr", "display_name": "Erin"})),
        )
        .await;
    let mut page = Value::Null;
    for _ in 0..100 {
        page = b.admin("GET", "/v1/admin/accounts?q=erin", None).await;
        if page["accounts"][0]["last_seen_at"].is_string() {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(page["accounts"][0]["sub"], "erin");
    assert!(
        page["accounts"][0]["email"].is_null(),
        "e-mail d'un service ignoré : {page}"
    );
    sqlx::query(
        "UPDATE accounts SET email = 'erin@plbls.fr', display_name = 'Erin' WHERE sub = 'erin'",
    )
    .execute(&b.state.db)
    .await
    .unwrap();
    let page = b.admin("GET", "/v1/admin/accounts?q=ERIN@", None).await;
    assert_eq!(page["accounts"][0]["sub"], "erin");
    assert_eq!(page["accounts"][0]["email"], "erin@plbls.fr");

    let membre = b
        .role(
            "Membre",
            json!([{"permission": "estompe:access", "effect": "allow"}]),
        )
        .await;
    b.admin(
        "POST",
        "/v1/admin/bindings",
        Some(json!({"role_id": membre, "subject_kind": "account", "subject_id": "erin"})),
    )
    .await;
    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(json!({"subject_kind": "account", "subject_id": "erin", "permission": "estompe:gifs.use", "effect": "deny",
            "note": "abus"})),
    )
    .await;
    let e = b
        .admin("GET", "/v1/admin/accounts/erin/effective", None)
        .await;
    let etat = |p: &str| {
        e["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["permission"] == p)
            .unwrap()
            .clone()
    };
    assert_eq!(etat("estompe:access")["state"], "autorise");
    assert_eq!(etat("estompe:access")["rules"][0]["source"]["kind"], "role");
    assert_eq!(etat("estompe:gifs.use")["state"], "refuse");
    assert_eq!(etat("estompe:films.use")["state"], "non_defini");

    let d = b
        .admin(
            "POST",
            "/v1/admin/simulate",
            Some(json!({"sub": "erin", "permission": "estompe:gifs.use"})),
        )
        .await;
    assert_eq!(d["allowed"], false);
    assert_eq!(d["rules"][0]["source"]["kind"], "compte");

    let essai = b
        .admin(
            "POST",
            "/v1/admin/accounts/frank/copy",
            Some(json!({"from": "erin", "mode": "ajouter", "dry_run": true})),
        )
        .await;
    assert_eq!(
        (
            essai["bindings"].as_i64(),
            essai["rules"].as_i64(),
            essai["applied"].as_bool()
        ),
        (Some(1), Some(1), Some(false))
    );
    assert!(!b.autorise("frank", "estompe:access", None).await);
    b.admin(
        "POST",
        "/v1/admin/accounts/frank/copy",
        Some(json!({"from": "erin", "mode": "remplacer"})),
    )
    .await;
    assert!(b.autorise("frank", "estompe:access", None).await);
    assert!(!b.autorise("frank", "estompe:gifs.use", None).await);

    let fiche = b.admin("GET", "/v1/admin/accounts/frank", None).await;
    assert_eq!(fiche["bindings"][0]["role"], "Membre");
    let purge = b
        .admin("DELETE", "/v1/admin/accounts/frank/grants", None)
        .await;
    assert_eq!(purge["removed"], 2);

    let journal = b.admin("GET", "/v1/admin/audit?subject=erin", None).await;
    assert_eq!(journal[0]["action"], "rule.deny");
    assert_eq!(journal[0]["actor"], "root");
    assert_eq!(journal[0]["subject_account"]["email"], "erin@plbls.fr");

    let cat = b.admin("GET", "/v1/admin/catalog", None).await;
    let estompe = cat["apps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["key"] == "estompe")
        .unwrap();
    assert_eq!(estompe["permissions"].as_array().unwrap().len(), 4);
    let det = b
        .admin(
            "GET",
            "/v1/admin/permissions/estompe:gifs.use/holders",
            None,
        )
        .await;
    assert!(
        det.as_array()
            .unwrap()
            .iter()
            .any(|d| d["subject_label"] == "erin@plbls.fr")
    );
    assert!(
        det.as_array()
            .unwrap()
            .iter()
            .any(|d| d["subject_label"] == "Tout le monde")
    );
}

#[tokio::test]
async fn edition_d_un_role_et_tout_le_monde() {
    let Some(b) = banc().await else { return };
    b.manifeste().await;
    let roles = b.admin("GET", "/v1/admin/roles", None).await;
    let tlm = roles[0]["id"].as_str().unwrap().to_string();
    assert_eq!(roles[0]["system"], "tout-le-monde");
    let detail = b
        .admin("GET", &format!("/v1/admin/roles/{tlm}"), None)
        .await;
    assert_eq!(detail["rules"].as_array().unwrap().len(), 2);
    assert!(b.autorise("zoe", "estompe:gifs.use", None).await);
    b.admin(
        "PUT",
        &format!("/v1/admin/roles/{tlm}"),
        Some(json!({"name": "Tout le monde", "rules": [{"permission": "estompe:vocal.screen", "effect": "allow"}]})),
    )
    .await;
    assert!(
        !b.autorise("zoe", "estompe:gifs.use", None).await,
        "fermé à tous"
    );
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "POST",
            "/v1/admin/bindings",
            Some(json!({"role_id": tlm, "subject_kind": "account", "subject_id": "zoe"})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "PUT",
            &format!("/v1/admin/roles/{tlm}"),
            Some(json!({"name": "Tout le monde", "rules": [{"permission": "estompe:inconnue", "effect": "allow"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let detail = b
        .admin("GET", &format!("/v1/admin/roles/{tlm}"), None)
        .await;
    assert_eq!(
        detail["rules"].as_array().unwrap().len(),
        1,
        "transaction annulée"
    );
}

#[tokio::test]
async fn edition_d_un_role_qui_garde_une_permission_obsolete() {
    let Some(b) = banc().await else { return };
    b.manifeste().await;
    let id = b
        .role(
            "Cinéphiles",
            json!([
                {"permission": "estompe:films.use", "effect": "allow"},
                {"permission": "estompe:access", "effect": "allow"}
            ]),
        )
        .await;
    let mut m = manifeste_estompe();
    m["permissions"].as_array_mut().unwrap().remove(3);
    let (s, _) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(m),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    let detail = b.admin("GET", &format!("/v1/admin/roles/{id}"), None).await;
    let regles: Vec<Value> = detail["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!({"permission": r["permission"], "resource": r["resource"], "effect": r["effect"]}))
        .collect();
    assert_eq!(regles.len(), 2);
    b.admin(
        "PUT",
        &format!("/v1/admin/roles/{id}"),
        Some(json!({"name": "Cinéphiles 2", "rules": regles})),
    )
    .await;
    b.admin(
        "PUT",
        &format!("/v1/admin/roles/{id}"),
        Some(json!({"name": "Cinéphiles 2", "rules": [{"permission": "estompe:gifs.use", "effect": "deny"}]})),
    )
    .await;
    let detail = b.admin("GET", &format!("/v1/admin/roles/{id}"), None).await;
    let mut noms: Vec<&str> = detail["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["permission"].as_str().unwrap())
        .collect();
    noms.sort();
    assert_eq!(
        noms,
        ["estompe:films.use", "estompe:gifs.use"],
        "la règle obsolète est gardée telle quelle"
    );
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "PUT",
            &format!("/v1/admin/roles/{id}"),
            Some(json!({"name": "Cinéphiles 2", "rules": [{"permission": "estompe:films.use", "resource": "srv", "effect": "deny"}]})),
        )
        .await;
    assert_eq!(
        s,
        StatusCode::BAD_REQUEST,
        "nouvelle règle obsolète refusée"
    );
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "POST",
            "/v1/admin/roles",
            Some(json!({"name": "Autre", "rules": [{"permission": "estompe:films.use", "effect": "allow"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn cache_redis_et_invalidation() {
    let Some(b) = banc().await else { return };
    let Ok(url) = std::env::var("TEST_REDIS_URL") else {
        eprintln!("ignoré : TEST_REDIS_URL absent");
        return;
    };
    assert!(b.state.cache.actif());
    b.manifeste().await;
    let client = redis::Client::open(url).unwrap();
    let mut pubsub = client.get_async_pubsub().await.unwrap();
    pubsub.subscribe(b.state.cache.canal()).await.unwrap();
    let mut flux = pubsub.into_on_message();
    assert!(b.autorise("yan", "estompe:gifs.use", None).await);
    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(json!({"subject_kind": "account", "subject_id": "yan", "permission": "estompe:gifs.use", "effect": "deny"})),
    )
    .await;
    use futures_util::StreamExt;
    let msg: String = flux.next().await.unwrap().get_payload().unwrap();
    let v: Value = serde_json::from_str(&msg).unwrap();
    assert_eq!(
        (v["type"].as_str(), v["sub"].as_str()),
        (Some("compte"), Some("yan"))
    );
    assert!(
        !b.autorise("yan", "estompe:gifs.use", None).await,
        "cache invalidé"
    );
}

async fn amont() -> String {
    use axum::routing::get;
    let gros = || {
        let morceau = bytes_morceau();
        Body::from_stream(futures_util::stream::iter(
            (0..64).map(move |_| Ok::<_, std::io::Error>(morceau.clone())),
        ))
    };
    let app = axum::Router::new()
        .route(
            "/petite",
            get(|| async { axum::Json(json!([{"id": "1", "name": "Salon"}])) }),
        )
        .route("/grosse", get(move || async move { gros() }))
        .route(
            "/erreur",
            get(|| async { (StatusCode::IM_A_TEAPOT, "trace interne secrète") }),
        );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{adresse}")
}

fn bytes_morceau() -> axum::body::Bytes {
    axum::body::Bytes::from(vec![b' '; 32 * 1024])
}

fn manifeste_avec_listes(base: &str) -> Value {
    let mut m = manifeste_estompe();
    let types = m["resource_types"].as_array_mut().unwrap();
    for k in ["petite", "grosse", "erreur"] {
        types.push(json!({"key": k, "name": k, "list_url": format!("{base}/{k}")}));
    }
    m
}

#[tokio::test]
async fn list_url_refusee_sans_hotes_autorises() {
    let Some(b) = banc().await else { return };
    let (s, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_avec_listes("http://127.0.0.1:9")),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
}

#[tokio::test]
async fn liste_de_ressources_bornee() {
    let Some(b) = banc_avec("127.0.0.1", Gateway::default()).await else {
        return;
    };
    let base = amont().await;
    let (s, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(json!({"app": "estompe", "name": "Estompe", "permissions": [],
                "resource_types": [{"key": "server", "name": "Serveur", "list_url": "http://169.254.169.254/meta"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "hôte hors liste : {v}");
    let (s, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "PUT",
            "/v1/manifest",
            Some(manifeste_avec_listes(&base)),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let liste = async |k: &str| {
        b.appel(
            Qui::Admin("root"),
            "GET",
            &format!("/v1/admin/resources/estompe/{k}"),
            None,
        )
        .await
    };
    let (s, v) = liste("petite").await;
    assert_eq!(
        (s, v),
        (StatusCode::OK, json!([{"id": "1", "name": "Salon"}]))
    );
    let (s, v) = liste("grosse").await;
    assert_eq!(s, StatusCode::BAD_GATEWAY, "{v}");
    assert!(v["error"].as_str().unwrap().contains("trop grosse"), "{v}");
    let (s, v) = liste("erreur").await;
    assert_eq!(s, StatusCode::BAD_GATEWAY, "{v}");
    let message = v["error"].as_str().unwrap();
    assert!(
        !message.contains("418") && !message.contains("secrète"),
        "{v}"
    );
}

#[tokio::test]
async fn effectifs_limites_a_l_application_du_jeton() {
    let Some(b) = banc().await else { return };
    b.manifeste().await;
    let (s, v) = b
        .appel(
            Qui::Service("jeton-entracte"),
            "PUT",
            "/v1/manifest",
            Some(json!({"app": "entracte", "name": "entracte", "permissions": [{"key": "request", "label": "Demander"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    for p in ["estompe:gifs.use", "entracte:request"] {
        b.admin(
            "POST",
            "/v1/admin/rules",
            Some(json!({"subject_kind": "account", "subject_id": "zoe", "permission": p, "effect": "allow"})),
        )
        .await;
    }
    let banc = &b;
    let lire = |jeton: &'static str, corps: Value| async move {
        banc.appel(Qui::Service(jeton), "POST", "/v1/effective", Some(corps))
            .await
    };
    let (s, v) = lire("jeton-entracte", json!({"sub": "zoe"})).await;
    assert_eq!(s, StatusCode::OK);
    let mut cles: Vec<&str> = v["permissions"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    cles.sort();
    assert_eq!(cles, ["entracte:request"]);
    let (s, _) = lire("jeton-entracte", json!({"sub": "zoe", "app": "estompe"})).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = lire("jeton-estompe", json!({"sub": "zoe", "app": "estompe"})).await;
    assert_eq!(s, StatusCode::OK);
    assert!(v["permissions"].get("estompe:gifs.use").is_some());
    assert!(v["permissions"].get("entracte:request").is_none());
}

#[tokio::test]
async fn identite_signee_nom_et_email_encodes() {
    let Some(b) = banc().await else { return };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let (nom, email) = ("J%C3%A9r%C3%B4me", "j%C3%A9r%C3%B4me@plbls.fr");
    let requete = |email_envoye: &str| {
        Request::builder()
            .uri("/v1/me/effective")
            .header("x-user-id", "jerome")
            .header("x-user-roles", "administrateur")
            .header("x-user-name", nom)
            .header("x-user-email", email_envoye)
            .header("x-client-id", "plbls-gateway")
            .header("x-identity-ts", ts.to_string())
            .header(
                "x-identity-sig",
                identity::sign(
                    secret(),
                    &identity::Champs {
                        id: "jerome",
                        roles: "administrateur",
                        client: "plbls-gateway",
                        ts,
                        name: nom,
                        email,
                    },
                ),
            )
            .body(Body::empty())
            .unwrap()
    };
    let r = b
        .app
        .clone()
        .oneshot(requete("root@plbls.fr"))
        .await
        .unwrap();
    assert_eq!(
        r.status(),
        StatusCode::UNAUTHORIZED,
        "e-mail hors signature"
    );
    let r = b.app.clone().oneshot(requete(email)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

#[tokio::test]
async fn calcul_concurrent_d_une_invalidation_non_servi() {
    let Some(b) = banc().await else { return };
    if std::env::var("TEST_REDIS_URL").is_err() {
        eprintln!("ignoré : TEST_REDIS_URL absent");
        return;
    }
    let cache = &b.state.cache;
    let avant = cache.version("yan").await.unwrap();
    let perime = aegis::moteur::Effectifs::calculer(
        "yan",
        avant.generation,
        &[],
        chrono::Utc::now(),
        cache.ttl(),
    );
    cache.invalider_compte("yan").await;
    cache.ecrire(avant, &perime).await;
    let apres = cache.version("yan").await.unwrap();
    assert_ne!(apres, avant);
    assert_eq!(
        cache.lire(apres, "yan").await,
        None,
        "résultat calculé avant l'invalidation"
    );
}

type Comptes = std::sync::Arc<std::sync::Mutex<HashMap<&'static str, Vec<&'static str>>>>;

async fn passerelle(comptes: Comptes) -> Gateway {
    let suspension = |existe: bool| {
        let comptes = comptes.clone();
        move |axum::extract::Path(sub): axum::extract::Path<String>| async move {
            let mut c = comptes.lock().unwrap();
            if sub == "fantome" {
                return StatusCode::NOT_FOUND;
            }
            if existe {
                c.insert("mallory", vec!["user"]);
            } else {
                c.remove(sub.as_str());
            }
            StatusCode::NO_CONTENT
        }
    };
    let app = axum::Router::new()
        .route(
            "/internal/users/{sub}/suspension",
            axum::routing::put(suspension(false)).delete(suspension(true)),
        )
        .route(
            "/internal/users/{sub}/roles",
            axum::routing::get(
                move |axum::extract::Path(sub): axum::extract::Path<String>,
                      h: axum::http::HeaderMap| {
                    let roles = comptes.lock().unwrap().get(sub.as_str()).cloned();
                    async move {
                        assert_eq!(h["authorization"], "Bearer interne");
                        roles
                            .map(|mut r| {
                                let otp = r.iter().all(|x| *x != "sans-otp");
                                r.retain(|x| *x != "sans-otp");
                                axum::Json(json!({"roles": r, "second_factor": otp}))
                            })
                            .ok_or(StatusCode::NOT_FOUND)
                    }
                },
            ),
        );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Gateway {
        url,
        internal_token: "interne".into(),
    }
}

async fn roles_habituels(b: &Banc) -> (String, String) {
    b.manifeste().await;
    let messagerie = b
        .role(
            "Messagerie",
            json!([{"permission": "estompe:access", "effect": "allow"}]),
        )
        .await;
    let membre = b
        .role(
            "Membre complet",
            json!([{"permission": "estompe:films.use", "effect": "allow"}]),
        )
        .await;
    (messagerie, membre)
}

async fn inviter(b: &Banc, jeton: &str, sub: &str, inviter: &str) -> (StatusCode, Value) {
    b.appel(
        Qui::Service(jeton),
        "POST",
        "/v1/invited-access",
        Some(json!({"sub": sub, "inviter": inviter, "server": "La Bande"})),
    )
    .await
}

async fn invite_entre(b: &Banc, sub: &str, qui: &str) -> bool {
    let (s, v) = inviter(b, "jeton-estompe", sub, qui).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let donne = v["granted"].as_bool().unwrap();
    assert_eq!(b.autorise(sub, "estompe:access", None).await, donne);
    donne
}

#[tokio::test]
async fn une_invitation_n_ouvre_plbls_que_si_son_auteur_administre_encore() {
    let vus = Comptes::new(
        HashMap::from([
            ("root", vec!["user", "administrateur"]),
            ("alice", vec!["user", "administrateur", "sans-otp"]),
            ("oscar", vec!["user"]),
        ])
        .into(),
    );
    let Some(b) = banc_avec("", passerelle(vus.clone()).await).await else {
        return;
    };
    roles_habituels(&b).await;
    assert!(invite_entre(&b, "nina", "root").await, "rôle Keycloak");
    assert!(b.autorise("nina", "estompe:films.use", None).await);
    assert!(!invite_entre(&b, "paul", "oscar").await, "membre ordinaire");
    assert!(
        !invite_entre(&b, "paul", "paul").await,
        "invité par soi-même"
    );
    assert!(!invite_entre(&b, "paul", "inconnu").await);

    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "GET",
            "/v1/administrators",
            None,
        )
        .await;
    assert_eq!(v["subs"], json!(["root"]));
    for (sub, admin) in [("root", true), ("alice", false), ("oscar", false)] {
        let chemin = format!("/v1/administrators/{sub}");
        let (_, v) = b
            .appel(Qui::Service("jeton-entracte"), "GET", &chemin, None)
            .await;
        assert_eq!(v["admin"], admin, "{sub}");
    }

    let journal = b.admin("GET", "/v1/admin/audit?subject=nina", None).await;
    let e = &journal[0];
    assert_eq!(
        (&e["action"], &e["actor"]),
        (&json!("access.invite"), &json!("service:estompe")),
        "{journal}"
    );
    assert_eq!(
        e["detail"],
        json!({"inviter": "root", "server": "La Bande", "roles": ["Membre complet", "Messagerie"]})
    );

    vus.lock().unwrap().insert("root", vec!["user"]);
    assert!(
        !invite_entre(&b, "paul", "root").await,
        "ancien administrateur"
    );
    vus.lock().unwrap().remove("root");
    assert!(!invite_entre(&b, "paul", "root").await, "compte désactivé");

    let (s, _) = inviter(&b, "jeton-entracte", "paul", "root").await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "POST",
            "/v1/invited-access",
            Some(json!({"sub": "paul", "inviter": "root"})),
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn une_invitation_ne_rend_pas_un_acces_deja_retire_ou_refuse() {
    let vus = Comptes::new(HashMap::from([("root", vec!["administrateur"])]).into());
    let Some(b) = banc_avec("", passerelle(vus).await).await else {
        return;
    };
    assert!(
        !invite_entre(&b, "mallory", "root").await,
        "aucun rôle habituel"
    );
    roles_habituels(&b).await;
    b.admin(
        "POST",
        "/v1/admin/rules",
        Some(json!({"subject_kind": "account", "subject_id": "mallory", "permission": "estompe:access", "effect": "deny"})),
    )
    .await;
    assert!(!invite_entre(&b, "mallory", "root").await, "compte bloqué");
    b.admin("POST", "/v1/admin/accounts/noe/access", None).await;
    b.admin("DELETE", "/v1/admin/accounts/noe/grants", None)
        .await;
    assert!(!invite_entre(&b, "noe", "root").await, "accès retiré");

    let muette = Gateway {
        url: "http://127.0.0.1:9".into(),
        internal_token: "interne".into(),
    };
    let Some(b) = banc_avec("", muette).await else {
        return;
    };
    roles_habituels(&b).await;
    let (s, _) = inviter(&b, "jeton-estompe", "zoe", "root").await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    assert!(!b.autorise("zoe", "estompe:access", None).await);
}

#[tokio::test]
async fn donner_l_acces_d_un_coup_et_voir_qui_ne_peut_pas_entrer() {
    let Some(b) = banc().await else { return };
    let (s, _) = b
        .appel(
            Qui::Admin("root"),
            "POST",
            "/v1/admin/accounts/mallory/access",
            None,
        )
        .await;
    assert_eq!(
        s,
        StatusCode::BAD_REQUEST,
        "Plbls ne s'est pas encore déclaré"
    );
    let (messagerie, _) = roles_habituels(&b).await;
    let (s, _) = b
        .appel(
            Qui::User("mallory", "user", "mallory@plbls.fr"),
            "POST",
            "/v1/admin/accounts/mallory/access",
            None,
        )
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    for (sub, nom) in [
        ("alice", "Alice"),
        ("bob", "Bob"),
        ("chloe", "Chloé"),
        ("david", "David"),
        ("elsa", "Elsa"),
        ("mallory", "Mallory Roux"),
    ] {
        sqlx::query("INSERT INTO accounts (sub, display_name, last_seen_at) VALUES ($1, $2, now()) ON CONFLICT (sub) DO UPDATE SET display_name = $2")
            .bind(sub).bind(nom).execute(&b.state.db).await.unwrap();
    }
    b.admin(
        "POST",
        "/v1/admin/bindings",
        Some(json!({"role_id": messagerie, "subject_kind": "account", "subject_id": "alice"})),
    )
    .await;
    b.admin("POST", "/v1/admin/bindings", Some(json!({"role_id": messagerie, "subject_kind": "account", "subject_id": "bob", "scope_type": "estompe:server", "scope_id": "1"}))).await;
    let groupe = b
        .admin("POST", "/v1/admin/groups", Some(json!({"name": "Amis"})))
        .await;
    let groupe = groupe["id"].as_str().unwrap();
    b.admin(
        "PUT",
        &format!("/v1/admin/groups/{groupe}/members/chloe"),
        Some(json!({})),
    )
    .await;
    b.admin(
        "PUT",
        &format!("/v1/admin/groups/{groupe}/members/david"),
        Some(json!({})),
    )
    .await;
    b.admin(
        "POST",
        "/v1/admin/bindings",
        Some(json!({"role_id": messagerie, "subject_kind": "group", "subject_id": groupe})),
    )
    .await;
    b.admin("POST", "/v1/admin/rules", Some(json!({"subject_kind": "account", "subject_id": "david", "permission": "estompe:access", "effect": "deny"}))).await;
    b.admin("POST", "/v1/admin/rules", Some(json!({"subject_kind": "account", "subject_id": "elsa", "permission": "estompe:access", "effect": "allow"}))).await;

    let v = b.admin("GET", "/v1/admin/accounts", None).await;
    let vus: Vec<(&str, bool)> = v["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["sub"].as_str().unwrap(),
                c["can_enter"].as_bool().unwrap(),
            )
        })
        .collect();
    assert!(vus.is_sorted_by_key(|(_, entre)| *entre), "{vus:?}");
    for (sub, entre) in &vus {
        assert_eq!(
            b.autorise(sub, "estompe:access", None).await,
            *entre,
            "{sub}"
        );
    }
    assert_eq!(vus.iter().filter(|(_, e)| *e).count(), 3, "{vus:?}");
    for (sub, roles, ouvert) in [
        ("alice", json!(["Messagerie"]), true),
        ("bob", json!(["Messagerie"]), false),
        ("chloe", json!(["Messagerie"]), true),
        ("david", json!(["Messagerie"]), false),
        ("elsa", json!([]), true),
        ("mallory", json!([]), false),
    ] {
        let c = v["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["sub"] == sub)
            .unwrap();
        let ouverts: &[&str] = if ouvert { &["estompe:access"] } else { &[] };
        assert_eq!(
            (&c["roles"], &c["open"]),
            (&roles, &json!(ouverts)),
            "{sub}"
        );
    }

    let v = b
        .admin("POST", "/v1/admin/accounts/mallory/access", None)
        .await;
    assert_eq!(
        v,
        json!({"roles": ["Membre complet", "Messagerie"], "can_enter": true})
    );
    assert!(b.autorise("mallory", "estompe:films.use", None).await);
    let v = b
        .admin("POST", "/v1/admin/accounts/david/access", None)
        .await;
    assert_eq!(v["can_enter"], false, "le refus l'emporte");

    let v = b
        .admin("GET", "/v1/admin/accounts?q=roux&subs=bob,inconnu", None)
        .await;
    let vus: Vec<&str> = v["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["sub"].as_str().unwrap())
        .collect();
    assert_eq!(vus, ["bob", "mallory"]);
    let (_, v) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/accounts/search",
            Some(json!({"q": "ROUX"})),
        )
        .await;
    assert_eq!(v, json!({"subs": ["mallory"]}));
    let (s, _) = b
        .appel(
            Qui::Service("jeton-estompe"),
            "POST",
            "/v1/accounts/search",
            Some(json!({"q": " "})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn donner_l_acces_marche_sans_les_roles_habituels() {
    let Some(b) = banc().await else {
        return;
    };
    b.manifeste().await;
    b.role(
        "Membre complet",
        json!([{"permission": "estompe:films.use", "effect": "allow"}]),
    )
    .await;
    b.admin("POST", "/v1/admin/rules", Some(json!({"subject_kind": "account", "subject_id": "david", "permission": "estompe:access", "effect": "deny"}))).await;
    for (sub, entre) in [("mallory", true), ("david", false)] {
        let v = b
            .admin("POST", &format!("/v1/admin/accounts/{sub}/access"), None)
            .await;
        assert_eq!(v, json!({"roles": [], "can_enter": entre}), "{sub}");
        assert_eq!(b.autorise(sub, "estompe:access", None).await, entre);
    }
}

#[tokio::test]
async fn suspendre_un_compte_lui_ferme_tout_et_garde_ses_roles() {
    let vus = Comptes::new(
        HashMap::from([
            ("root", vec!["administrateur"]),
            ("alice", vec!["administrateur", "sans-otp"]),
            ("mallory", vec!["user"]),
        ])
        .into(),
    );
    let Some(b) = banc_avec("", passerelle(vus).await).await else {
        return;
    };
    roles_habituels(&b).await;
    b.admin("POST", "/v1/admin/accounts/mallory/access", None)
        .await;
    assert!(b.autorise("mallory", "estompe:access", None).await);
    let suspension = |qui: &'static str, methode: &'static str, sub: &'static str| {
        let (b, chemin) = (&b, format!("/v1/admin/accounts/{sub}/suspension"));
        async move { b.appel(Qui::Admin(qui), methode, &chemin, None).await.0 }
    };
    for (sub, attendu) in [
        ("root", StatusCode::BAD_REQUEST),
        ("alice", StatusCode::CONFLICT),
        ("fantome", StatusCode::NOT_FOUND),
        ("mallory", StatusCode::NO_CONTENT),
    ] {
        assert_eq!(suspension("root", "PUT", sub).await, attendu, "{sub}");
    }
    assert_eq!(b.effectifs("mallory").await, json!({}));
    let v = b.admin("GET", "/v1/admin/accounts?q=mallory", None).await;
    let c = &v["accounts"][0];
    assert_eq!(
        (&c["suspended"], &c["can_enter"], &c["open"]),
        (&json!(true), &json!(false), &json!([]))
    );
    assert_eq!(
        suspension("root", "DELETE", "mallory").await,
        StatusCode::NO_CONTENT
    );
    assert!(b.autorise("mallory", "estompe:access", None).await);
    let journal = b
        .admin("GET", "/v1/admin/audit?subject=mallory", None)
        .await;
    assert_eq!(journal[0]["action"], "account.restore");
    assert_eq!(journal[1]["action"], "account.suspend");
}

#[tokio::test]
async fn une_demande_d_acces_attend_puis_est_refusee_ou_reglee() {
    let vus = Comptes::new(HashMap::from([("root", vec!["administrateur"])]).into());
    let Some(b) = banc_avec("", passerelle(vus).await).await else {
        return;
    };
    roles_habituels(&b).await;
    let demander = |sub: &'static str| {
        let b = &b;
        async move {
            let corps = json!({"sub": sub, "permission": "estompe:access", "name": sub});
            let qui = Qui::Service("jeton-estompe");
            let (s, v) = b
                .appel(qui, "POST", "/v1/access-requests", Some(corps))
                .await;
            assert_eq!(s, StatusCode::OK, "{v}");
            (
                v["state"].as_str().unwrap().to_string(),
                v["created"] == true,
            )
        }
    };
    assert_eq!(demander("nina").await, ("pending".into(), true));
    assert_eq!(demander("nina").await, ("pending".into(), false));
    assert_eq!(demander("omar").await, ("pending".into(), true));
    b.admin("POST", "/v1/admin/accounts/omar/access", None)
        .await;
    let l = b.admin("GET", "/v1/admin/access-requests", None).await;
    assert_eq!(l.as_array().unwrap().len(), 1, "accès donné : réglée");
    assert_eq!(l[0]["sub"], "nina");
    assert_eq!(demander("omar").await, ("granted".into(), false));

    let chemin = format!("/v1/admin/access-requests/{}", l[0]["id"].as_str().unwrap());
    b.admin("DELETE", &chemin, None).await;
    let (s, _) = b.appel(Qui::Admin("root"), "DELETE", &chemin, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(demander("nina").await, ("refused".into(), false));
    let siennes = "/v1/access-requests?sub=nina";
    let (_, v) = b
        .appel(Qui::Service("jeton-estompe"), "GET", siennes, None)
        .await;
    assert_eq!(v["requests"], json!({"estompe:access": "refused"}));
    let (s, _) = b
        .appel(Qui::Service("jeton-entracte"), "GET", siennes, None)
        .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(!invite_entre(&b, "nina", "root").await, "demande refusée");
}
