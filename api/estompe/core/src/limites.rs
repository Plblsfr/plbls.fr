use std::collections::HashMap;

use axum::{
    body::Body,
    extract::State,
    http::StatusCode,
    response::Response,
    routing::{get, put},
};
use serde_json::{Map, Value, json};
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    administration::{Admin, journaliser},
    config::Config,
    db,
    http::{champ, decode, write_err, write_json},
    openapi,
    servers::{Params, bd, horodatage, mauvais, non_trouve, param, pool, rfc3339},
    state::AppState,
};

pub const EVENEMENT: &str = "limits.updated";

const KO: i64 = 1 << 10;
const MO: i64 = 1 << 20;
const GO: i64 = 1 << 30;
const TO: i64 = 1 << 40;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Limite {
    Stockage,
    Quota,
    EnvoiHeure,
    EnvoiJour,
    Fichier,
    Video,
    Vocal,
    Avatar,
    FondCamera,
    Emoji,
}

pub struct Definition {
    pub limite: Limite,
    pub cle: &'static str,
    pub libelle: &'static str,
    pub description: &'static str,
    pub bloc: Option<&'static str>,
    pub publique: bool,
    pub min: i64,
    pub max: i64,
}

pub const DEFINITIONS: &[Definition] = &[
    Definition {
        limite: Limite::Stockage,
        cle: "storage",
        libelle: "Stockage total",
        description: "Place occupée par tous les fichiers joints ; au-delà, plus aucun envoi (507 `storage_full`)",
        bloc: None,
        publique: false,
        min: MO,
        max: 64 * TO,
    },
    Definition {
        limite: Limite::Quota,
        cle: "user_quota",
        libelle: "Quota par compte",
        description: "Fichiers gardés par un même compte (413 `quota_exceeded`)",
        bloc: None,
        publique: false,
        min: MO,
        max: 64 * TO,
    },
    Definition {
        limite: Limite::EnvoiHeure,
        cle: "upload_hour",
        libelle: "Envois par heure",
        description: "Volume qu'un compte peut envoyer en une heure (429 `upload_rate_limited`)",
        bloc: None,
        publique: false,
        min: MO,
        max: 64 * TO,
    },
    Definition {
        limite: Limite::EnvoiJour,
        cle: "upload_day",
        libelle: "Envois par jour",
        description: "Volume qu'un compte peut envoyer en un jour (429 `upload_rate_limited`)",
        bloc: None,
        publique: false,
        min: MO,
        max: 64 * TO,
    },
    Definition {
        limite: Limite::Fichier,
        cle: "file",
        libelle: "Fichier joint",
        description: "Taille d'un fichier joint à un message",
        bloc: None,
        publique: true,
        min: 64 * KO,
        max: GO,
    },
    Definition {
        limite: Limite::Video,
        cle: "video",
        libelle: "Vidéo",
        description: "Taille d'une vidéo envoyée dans un message",
        bloc: Some("videos"),
        publique: true,
        min: MO,
        max: 2 * GO,
    },
    Definition {
        limite: Limite::Vocal,
        cle: "voice",
        libelle: "Message vocal",
        description: "Taille d'un message vocal",
        bloc: None,
        publique: true,
        min: 64 * KO,
        max: 100 * MO,
    },
    Definition {
        limite: Limite::Avatar,
        cle: "avatar",
        libelle: "Avatar et icône de serveur",
        description: "Image de profil, avatar propre à un serveur et icône d'un serveur",
        bloc: Some("avatars"),
        publique: true,
        min: 16 * KO,
        max: 10 * MO,
    },
    Definition {
        limite: Limite::FondCamera,
        cle: "camera_background",
        libelle: "Fond de caméra",
        description: "Image de fond de caméra personnalisée",
        bloc: Some("avatars"),
        publique: true,
        min: 64 * KO,
        max: 20 * MO,
    },
    Definition {
        limite: Limite::Emoji,
        cle: "emoji",
        libelle: "Emoji personnalisé",
        description: "Image d'un emoji de serveur",
        bloc: Some("emojis"),
        publique: true,
        min: 8 * KO,
        max: 2 * MO,
    },
];

impl Limite {
    pub fn plafond(self) -> i64 {
        DEFINITIONS
            .iter()
            .find(|d| d.limite == self)
            .map_or(0, |d| d.max)
    }

    pub fn defaut(self, c: &Config) -> i64 {
        match self {
            Limite::Stockage => c.max_storage_bytes,
            Limite::Quota => c.max_user_storage_bytes,
            Limite::EnvoiHeure => 200 * MO,
            Limite::EnvoiJour => GO,
            Limite::Fichier => 10 * MO,
            Limite::Video => c.max_video_bytes,
            Limite::Vocal => 5 * MO,
            Limite::Avatar => 256 * KO,
            Limite::FondCamera => MO,
            Limite::Emoji => 128 * KO,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Valeurs(HashMap<Limite, i64>);

impl Valeurs {
    #[cfg(test)]
    pub fn avec(mut self, l: Limite, octets: i64) -> Self {
        self.0.insert(l, octets);
        self
    }

    pub fn de(&self, l: Limite) -> i64 {
        self.0.get(&l).copied().unwrap_or(0)
    }

    pub fn publiques(&self) -> Value {
        let objet: Map<String, Value> = DEFINITIONS
            .iter()
            .filter(|d| d.publique)
            .map(|d| (d.cle.to_string(), json!(self.de(d.limite))))
            .collect();
        Value::Object(objet)
    }
}

fn par_defaut(c: &Config) -> Valeurs {
    Valeurs(
        DEFINITIONS
            .iter()
            .map(|d| (d.limite, d.limite.defaut(c)))
            .collect(),
    )
}

fn appliquer(v: &mut Valeurs, surcharges: &[(String, i64)]) {
    for (cle, octets) in surcharges {
        if let Some(d) = DEFINITIONS.iter().find(|d| d.cle == cle)
            && (d.min..=d.max).contains(octets)
        {
            v.0.insert(d.limite, *octets);
        }
    }
}

pub async fn lire(state: &AppState) -> Valeurs {
    let mut v = par_defaut(state.config());
    let Ok(pool) = state.pool() else {
        return v;
    };
    match sqlx::query_as::<_, (String, i64)>("SELECT key, bytes FROM storage_limits")
        .fetch_all(pool)
        .await
    {
        Ok(l) => appliquer(&mut v, &l),
        Err(e) => tracing::warn!("limites de stockage : {e}"),
    }
    v
}

pub async fn valeur(state: &AppState, l: Limite) -> i64 {
    lire(state).await.de(l)
}

pub fn lisible(octets: i64) -> String {
    let (unite, nom) = if octets >= TO {
        (TO, "To")
    } else if octets >= GO {
        (GO, "Go")
    } else if octets >= MO {
        (MO, "Mo")
    } else {
        (KO, "Ko")
    };
    let dixiemes = (octets * 10 + unite / 2) / unite;
    if dixiemes % 10 == 0 {
        format!("{} {nom}", dixiemes / 10)
    } else {
        format!("{},{} {nom}", dixiemes / 10, dixiemes % 10)
    }
}

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new()
        .route("/admin/limits", get(lister))
        .route("/admin/limits/{key}", put(modifier).delete(reinitialiser));
    for (methode, chemin, resume, reponses) in DOC {
        let op = openapi::operation("administration", resume, reponses, chemin);
        routeur = openapi::documenter(routeur, chemin, methode.clone(), op);
    }
    routeur
}

type Doc = (
    HttpMethod,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const NON_AUTH: (&str, &str) = ("401", "unauthorized");
const INTERDIT: (&str, &str) = ("403", "forbidden");
const INTROUVABLE: (&str, &str) = ("404", "not_found : limite inconnue ou bloc désactivé");

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/admin/limits",
        "Limites de stockage (valeur en octets, valeur par défaut, bornes) et place occupée par les fichiers. Permission `estompe:admin.limits`",
        &[("200", "ok — {limits, storage_bytes}"), NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Put,
        "/admin/limits/{key}",
        "Modifie une limite (`bytes`, entre `min` et `max`) ; les comptes connectés reçoivent `limits.updated`. Journalisé. Permission `estompe:admin.limits`",
        &[
            ("200", "ok"),
            ("400", "bad_request / invalid_limit"),
            NON_AUTH,
            INTERDIT,
            INTROUVABLE,
        ],
    ),
    (
        HttpMethod::Delete,
        "/admin/limits/{key}",
        "Rend sa valeur par défaut à une limite ; les comptes connectés reçoivent `limits.updated`. Journalisé. Permission `estompe:admin.limits`",
        &[("200", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
];

type Reponse = Result<Response, Response>;

fn actives(state: &AppState) -> impl Iterator<Item = &'static Definition> + '_ {
    DEFINITIONS.iter().filter(|d| {
        d.bloc
            .is_none_or(|b| state.blocs_actifs().iter().any(|a| a == b))
    })
}

fn trouver(state: &AppState, cle: &str) -> Result<&'static Definition, Response> {
    actives(state)
        .find(|d| d.cle == cle)
        .ok_or_else(|| non_trouve("limite inconnue"))
}

async fn modifiees(state: &AppState) -> Result<HashMap<String, String>, Response> {
    let requete = format!(
        "SELECT key, {} FROM storage_limits",
        horodatage("updated_at")
    );
    Ok(
        sqlx::query_as::<_, (String, String)>(sqlx::AssertSqlSafe(requete))
            .fetch_all(pool(state)?)
            .await
            .map_err(bd)?
            .into_iter()
            .collect(),
    )
}

fn entree(state: &AppState, d: &Definition, v: &Valeurs, dates: &HashMap<String, String>) -> Value {
    let defaut = d.limite.defaut(state.config());
    let octets = v.de(d.limite);
    json!({
        "key": d.cle,
        "label": d.libelle,
        "description": d.description,
        "bytes": octets,
        "default": defaut,
        "min": d.min,
        "max": d.max,
        "custom": dates.contains_key(d.cle),
        "updated_at": dates.get(d.cle).map(|s| rfc3339(s)),
    })
}

async fn lister(State(state): State<AppState>, _: Admin) -> Reponse {
    let pool = pool(&state)?;
    let v = lire(&state).await;
    let dates = modifiees(&state).await?;
    let limites: Vec<Value> = actives(&state)
        .map(|d| entree(&state, d, &v, &dates))
        .collect();
    let occupe = db::octets_stockes(pool).await.map_err(bd)?;
    Ok(write_json(
        StatusCode::OK,
        &json!({ "limits": limites, "storage_bytes": occupe }),
    ))
}

fn lire_octets(objet: &Map<String, Value>, d: &Definition) -> Result<i64, Response> {
    let n = match champ(objet, "bytes") {
        Some(Value::Number(n)) => n.as_i64().ok_or_else(mauvais)?,
        _ => return Err(mauvais()),
    };
    if !(d.min..=d.max).contains(&n) {
        return Err(write_err(
            StatusCode::BAD_REQUEST,
            "invalid_limit",
            &format!(
                "{} : entre {} et {}",
                d.libelle,
                lisible(d.min),
                lisible(d.max)
            ),
        ));
    }
    Ok(n)
}

async fn annoncer_et_repondre(state: &AppState, d: &Definition) -> Reponse {
    let v = lire(state).await;
    let mut ids: Vec<String> = state
        .hub()
        .clients()
        .into_iter()
        .map(|c| c.user_id)
        .collect();
    ids.sort();
    ids.dedup();
    if !ids.is_empty() {
        state.publier(&ids, EVENEMENT, &v.publiques());
    }
    let dates = modifiees(state).await?;
    Ok(write_json(StatusCode::OK, &entree(state, d, &v, &dates)))
}

async fn modifier(
    State(state): State<AppState>,
    Admin(idn): Admin,
    p: Params,
    corps: Body,
) -> Reponse {
    let pool = pool(&state)?;
    let d = trouver(&state, param(&p.0, "key"))?;
    let octets = lire_octets(&decode(corps).await?, d)?;
    let avant = valeur(&state, d.limite).await;
    sqlx::query(
        "INSERT INTO storage_limits (key, bytes) VALUES ($1, $2)
         ON CONFLICT (key) DO UPDATE SET bytes = EXCLUDED.bytes, updated_at = now()",
    )
    .bind(d.cle)
    .bind(octets)
    .execute(pool)
    .await
    .map_err(bd)?;
    let cible = format!("{} : {} → {}", d.libelle, lisible(avant), lisible(octets));
    journaliser(pool, &idn.sub, "limite de stockage modifiée", &cible).await;
    annoncer_et_repondre(&state, d).await
}

async fn reinitialiser(State(state): State<AppState>, Admin(idn): Admin, p: Params) -> Reponse {
    let pool = pool(&state)?;
    let d = trouver(&state, param(&p.0, "key"))?;
    let retiree = sqlx::query("DELETE FROM storage_limits WHERE key = $1")
        .bind(d.cle)
        .execute(pool)
        .await
        .map_err(bd)?
        .rows_affected();
    if retiree > 0 {
        let cible = format!(
            "{} : {}",
            d.libelle,
            lisible(d.limite.defaut(state.config()))
        );
        journaliser(pool, &idn.sub, "limite de stockage réinitialisée", &cible).await;
    }
    annoncer_et_repondre(&state, d).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        identity::Cred,
        servers::tests::{Env, appel, env_avec_blocs, membre},
        testutil::{self, Requete},
    };

    fn droits(r: &Requete) -> (u16, Vec<u8>) {
        testutil::reponse_droits(r, |sub, p| !testutil::est_admin(p) || sub == "sub-root")
    }

    async fn env(blocs: &[&str]) -> Option<(Env, String)> {
        let e = env_avec_blocs(droits, blocs.iter().map(|b| b.to_string()).collect(), &[]).await?;
        membre(&e, "root").await;
        let alice = membre(&e, "alice").await;
        Some((e, alice))
    }

    #[test]
    fn tailles_lisibles() {
        assert_eq!(lisible(64 * KO), "64 Ko");
        assert_eq!(lisible(10 * MO), "10 Mo");
        assert_eq!(lisible(3 * MO / 2), "1,5 Mo");
        assert_eq!(lisible(20 * GO), "20 Go");
        assert_eq!(lisible(2 * TO), "2 To");
    }

    #[test]
    fn surcharges_hors_bornes_ignorees() {
        let c = testutil::config();
        let mut v = par_defaut(&c);
        appliquer(
            &mut v,
            &[
                ("file".into(), 20 * MO),
                ("voice".into(), 1),
                ("inconnue".into(), MO),
            ],
        );
        assert_eq!(v.de(Limite::Fichier), 20 * MO);
        assert_eq!(v.de(Limite::Vocal), 5 * MO);
        assert_eq!(v.de(Limite::Stockage), c.max_storage_bytes);
        assert_eq!(v.de(Limite::Video), c.max_video_bytes);
        for d in DEFINITIONS {
            let defaut = d.limite.defaut(&c);
            assert!(d.min <= d.max, "{}", d.cle);
            assert!(d.publique || d.bloc.is_none(), "{}", d.cle);
            assert!(
                (d.min..=d.max).contains(&defaut),
                "{} : valeur par défaut hors bornes",
                d.cle
            );
        }
    }

    #[tokio::test]
    async fn droits_des_routes() {
        let Some((e, _)) = env(&[]).await else { return };
        for (m, c) in [
            ("GET", "/admin/limits"),
            ("PUT", "/admin/limits/file"),
            ("DELETE", "/admin/limits/file"),
        ] {
            let (s, v) = appel(&e, "alice", m, c, Some(r#"{"bytes":1048576}"#)).await;
            assert_eq!(
                (s, &v["error"]),
                (StatusCode::FORBIDDEN, &json!("forbidden")),
                "{m} {c}"
            );
            let (s, _) = appel(&e, "root", m, c, Some(r#"{"bytes":1048576}"#)).await;
            assert_eq!(s, StatusCode::OK, "{m} {c}");
        }
    }

    #[tokio::test]
    async fn modification_et_retour_a_la_valeur_par_defaut() {
        let Some((e, alice)) = env(&["emojis"]).await else {
            return;
        };
        let (s, v) = appel(&e, "root", "GET", "/admin/limits", None).await;
        assert_eq!(s, StatusCode::OK);
        let cles: Vec<&str> = v["limits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["key"].as_str().unwrap())
            .collect();
        assert_eq!(
            cles,
            [
                "storage",
                "user_quota",
                "upload_hour",
                "upload_day",
                "file",
                "voice",
                "emoji"
            ],
            "limites des blocs inactifs absentes"
        );
        assert!(v["storage_bytes"].is_i64());
        let fichier = &v["limits"][4];
        assert_eq!(
            (&fichier["bytes"], &fichier["default"], &fichier["custom"]),
            (&json!(10 * MO), &json!(10 * MO), &json!(false))
        );

        let (s, _) = appel(
            &e,
            "root",
            "PUT",
            "/admin/limits/avatar",
            Some(r#"{"bytes":1048576}"#),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND, "bloc avatars inactif");
        for corps in [r#"{"bytes":1}"#, r#"{"bytes":2147483648}"#] {
            let (s, v) = appel(&e, "root", "PUT", "/admin/limits/file", Some(corps)).await;
            assert_eq!(
                (s, &v["error"]),
                (StatusCode::BAD_REQUEST, &json!("invalid_limit")),
                "{corps}"
            );
        }
        let (s, v) = appel(
            &e,
            "root",
            "PUT",
            "/admin/limits/file",
            Some(r#"{"bytes":"1"}"#),
        )
        .await;
        assert_eq!(
            (s, &v["error"]),
            (StatusCode::BAD_REQUEST, &json!("bad_request"))
        );

        let mut rx = e
            .state
            .hub()
            .register(
                &alice,
                Cred {
                    value: "x".into(),
                    cookie: false,
                },
            )
            .1;
        let (s, v) = appel(
            &e,
            "root",
            "PUT",
            "/admin/limits/file",
            Some(r#"{"bytes":20971520}"#),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!((&v["bytes"], &v["custom"]), (&json!(20 * MO), &json!(true)));
        assert!(v["updated_at"].is_string());
        let recu: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(
            (&recu["type"], &recu["data"]["file"], &recu["data"]["emoji"]),
            (&json!(EVENEMENT), &json!(20 * MO), &json!(128 * KO))
        );
        assert!(
            recu["data"].get("storage").is_none(),
            "limites internes non diffusées"
        );
        let (_, moi) = appel(&e, "alice", "GET", "/me", None).await;
        assert_eq!(moi["limits"]["file"], 20 * MO);

        let (s, v) = appel(&e, "root", "DELETE", "/admin/limits/file", None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            (&v["bytes"], &v["custom"]),
            (&json!(10 * MO), &json!(false))
        );
        appel(&e, "root", "DELETE", "/admin/limits/file", None).await;
        let (s, _) = appel(
            &e,
            "root",
            "PUT",
            "/admin/limits/inconnue",
            Some(r#"{"bytes":1048576}"#),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        let journal: Vec<(String, String)> =
            sqlx::query_as("SELECT action, target FROM admin_log ORDER BY id")
                .fetch_all(e.state.pool().ok().unwrap())
                .await
                .unwrap();
        assert_eq!(
            journal,
            [
                (
                    "limite de stockage modifiée".to_string(),
                    "Fichier joint : 10 Mo → 20 Mo".to_string()
                ),
                (
                    "limite de stockage réinitialisée".to_string(),
                    "Fichier joint : 10 Mo".to_string()
                ),
            ]
        );
    }
}
