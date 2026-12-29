use axum::{
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, TimeDelta, Utc};
use commun::evenements::{Donnees, Evenement, Trajet};
use serde::Deserialize;

use crate::{
    alertes::{Reponse, limiter},
    etat::AppState,
    garde::Personne,
    outils::{uuid_valide, write_err},
};

const ANCIENNETE_MAX: TimeDelta = TimeDelta::days(365);
const AVANCE_MAX: TimeDelta = TimeDelta::minutes(10);
const DISTANCE_MAX_M: u32 = 5_000_000;
const DUREE_MAX_S: u32 = 172_800;
const VITESSE_MAX_KMH: u32 = 300;
const NOMBRE_MAX: u32 = 10_000;
const CENTS_MAX: u32 = 1_000_000;

#[derive(Deserialize)]
struct Resume {
    id: String,
    fin: DateTime<Utc>,
    #[serde(flatten)]
    trajet: Trajet,
}

fn plausible(t: &Trajet) -> bool {
    let durees = [
        t.conduite_s,
        t.arret_s,
        t.bouchons_s,
        t.nuit_s,
        t.sans_pause_s,
        t.gagne_s,
    ];
    (1..=DISTANCE_MAX_M).contains(&t.distance_m)
        && t.conduite_s > 0
        && durees.iter().all(|d| *d <= DUREE_MAX_S)
        && t.vitesse_max_kmh <= VITESSE_MAX_KMH
        && t.detours <= NOMBRE_MAX
        && t.recalculs <= NOMBRE_MAX
        && t.carburant_cents <= CENTS_MAX
        && t.peage_cents <= CENTS_MAX
}

fn evenement(sub: &str, octets: &[u8], maintenant: DateTime<Utc>) -> Option<Evenement> {
    let r: Resume = serde_json::from_slice(octets).ok()?;
    let age = maintenant - r.fin;
    if !uuid_valide(&r.id) || !plausible(&r.trajet) || age > ANCIENNETE_MAX || age < -AVANCE_MAX {
        return None;
    }
    let donnees = Donnees::VirageTrajet(r.trajet);
    Some(Evenement {
        id: format!("virage:{sub}:{}", r.id.to_ascii_lowercase()),
        sub: sub.to_string(),
        source: donnees.source(),
        date: r.fin,
        importe: false,
        donnees,
    })
}

async fn publier(state: &AppState, e: &Evenement) -> Reponse {
    state.emetteur().publier(e).await.map_err(|motif| {
        tracing::warn!("statistiques de Virage non transmises : {motif}");
        write_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "statistics_unavailable",
            "statistiques indisponibles, à renvoyer plus tard",
        )
    })?;
    Ok(StatusCode::ACCEPTED.into_response())
}

pub async fn recevoir(State(state): State<AppState>, p: Personne, octets: Bytes) -> Reponse {
    limiter(
        &state.limiteur_statistiques,
        &p,
        state.config().requetes_minute,
    )?;
    let e = evenement(p.sub(), &octets, Utc::now())
        .ok_or_else(|| write_err(StatusCode::BAD_REQUEST, "invalid_trip", "trajet invalide"))?;
    publier(&state, &e).await
}

pub async fn effacer(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    limiter(
        &state.limiteur_statistiques,
        &p,
        state.config().requetes_minute,
    )?;
    let e = Evenement::nouveau(p.sub(), Donnees::VirageEffacement {});
    publier(&state, &e).await
}

#[cfg(test)]
mod tests {
    use commun::emission::Emetteur;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::{config::Config, routes, testutil};

    const ID: &str = "0B5E6C1E-1111-4222-8333-444455556666";

    fn maintenant() -> DateTime<Utc> {
        "2026-12-24T10:00:00Z".parse().unwrap()
    }

    fn resume() -> Value {
        json!({"id": ID, "fin": "2026-12-24T09:30:00Z", "sans_destination": true,
            "distance_m": 12_000, "conduite_s": 1500, "vitesse_max_kmh": 92})
    }

    #[test]
    fn seules_les_mesures_connues_partent() {
        let mut v = resume();
        v["position"] = json!({"lat": 48.1, "lon": -1.6});
        v["destination"] = json!("rue de Brest");
        let e = evenement("sub-alice", v.to_string().as_bytes(), maintenant()).unwrap();
        assert_eq!(
            e.id,
            "virage:sub-alice:0b5e6c1e-1111-4222-8333-444455556666"
        );
        assert_eq!(e.verifier(), Ok(()));
        let json = e.json();
        assert!(!json.contains("48.1") && !json.contains("Brest"), "{json}");
        let Donnees::VirageTrajet(t) = e.donnees else {
            panic!("type");
        };
        assert_eq!(
            t,
            Trajet {
                sans_destination: true,
                distance_m: 12_000,
                conduite_s: 1500,
                vitesse_max_kmh: 92,
                ..Trajet::default()
            }
        );
    }

    #[test]
    fn trajets_refuses() {
        let lu = |v: &Value| evenement("s", v.to_string().as_bytes(), maintenant()).is_some();
        assert!(lu(&resume()));
        for (cle, valeur) in [
            ("id", json!("abc")),
            ("fin", json!("hier")),
            ("fin", json!("2026-12-24T10:30:00Z")),
            ("fin", json!("2025-12-01T10:00:00Z")),
            ("distance_m", json!(0)),
            ("distance_m", json!(-5)),
            ("distance_m", json!(6_000_000)),
            ("conduite_s", json!(0)),
            ("arret_s", json!(200_000)),
            ("vitesse_max_kmh", json!(900)),
            ("peage_cents", json!(2_000_000)),
        ] {
            let mut v = resume();
            v[cle] = valeur;
            assert!(!lu(&v), "{v}");
        }
        assert!(evenement("s", b"[]", maintenant()).is_none());
    }

    async fn appel(emetteur: Emetteur, qui: &str, methode: &str, corps: &Value) -> StatusCode {
        let gateway = testutil::faux_gateway().await;
        let aegis = testutil::faux_aegis(testutil::droits_par_defaut()).await;
        let mut cfg = Config::pour_tests("postgres://127.0.0.1:1/escale");
        cfg.gateway_url = gateway.url.clone();
        cfg.aegis_virage = Some((aegis.url.clone(), "jeton-virage".into()));
        let pool = sqlx::PgPool::connect_lazy(&cfg.database_url).unwrap();
        let app = routes::routeur(AppState::avec_emetteur(cfg, pool, emetteur));
        let req = axum::http::Request::builder()
            .method(methode)
            .uri("/virage/statistiques")
            .header("authorization", format!("Bearer {qui}"))
            .body(axum::body::Body::from(corps.to_string()))
            .unwrap();
        app.oneshot(req).await.unwrap().status()
    }

    #[tokio::test]
    async fn sans_file_le_telephone_doit_renvoyer() {
        let mut v = resume();
        v["fin"] = json!(Utc::now());
        let inactif = Emetteur::inactif;
        for (qui, methode, corps, attendu) in [
            ("pilote", "POST", &v, StatusCode::SERVICE_UNAVAILABLE),
            ("pilote", "DELETE", &v, StatusCode::SERVICE_UNAVAILABLE),
            ("pilote", "POST", &json!({}), StatusCode::BAD_REQUEST),
            ("voyageur", "POST", &v, StatusCode::FORBIDDEN),
        ] {
            assert_eq!(
                appel(inactif(), qui, methode, corps).await,
                attendu,
                "{qui}"
            );
        }
    }

    #[tokio::test]
    async fn trajet_puis_effacement_dans_la_file() {
        let Ok(url) = std::env::var("TEST_REDIS_URL") else {
            eprintln!("ignoré : TEST_REDIS_URL absent");
            return;
        };
        let cle = format!("sablier:test:escale:{}", std::process::id());
        let mut v = resume();
        v["fin"] = json!(Utc::now());
        for methode in ["POST", "DELETE"] {
            let emetteur = Emetteur::sur(&url, &cle, 100);
            assert_eq!(
                appel(emetteur, "pilote", methode, &v).await,
                StatusCode::ACCEPTED
            );
        }
        let mut c = redis::Client::open(url)
            .unwrap()
            .get_multiplexed_async_connection()
            .await
            .unwrap();
        let lues: Vec<(String, Vec<String>)> = redis::cmd("XRANGE")
            .arg(&cle)
            .arg("-")
            .arg("+")
            .query_async(&mut c)
            .await
            .unwrap();
        let types: Vec<(String, &str)> = lues
            .iter()
            .map(|(_, champs)| Evenement::lire(&champs[1]).unwrap())
            .map(|e| (e.sub.clone(), e.donnees.nom()))
            .collect();
        assert_eq!(
            types,
            [
                ("sub-pilote".to_string(), "virage.trajet"),
                ("sub-pilote".to_string(), "virage.effacement"),
            ]
        );
        let _: i64 = redis::cmd("DEL")
            .arg(&cle)
            .query_async(&mut c)
            .await
            .unwrap();
    }
}
