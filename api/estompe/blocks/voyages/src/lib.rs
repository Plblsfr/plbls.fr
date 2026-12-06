#![allow(clippy::result_large_err)]

mod calcul;
mod carburant;
mod chronologie;
mod geo;
mod hebergements;
mod heure;
mod import;
mod modele;
mod nuit;
mod partage;
mod peage;
mod reglages;
mod valhalla;

use std::{sync::Arc, time::Duration};

use axum::{
    Extension,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::{get, patch, post, put},
};
use estompe_core::{
    api::ActiveUser,
    http::{champ, decode, write_err, write_json},
    openapi,
    ratelimit::RateLimiter,
    servers,
    state::AppState,
};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

pub use reglages::Reglages;

use crate::{
    calcul::ErreurCalcul,
    geo::{Point, en_france},
    modele::{Etape, TypeEtape, Voyage},
    valhalla::ErreurRoutage,
};

const VOYAGES_MAX: i64 = 100;
const LISTE_MAX: i64 = 200;
const CALCULS_PAR_MINUTE: usize = 10;
const RECHERCHES_PAR_MINUTE: usize = 60;

pub struct Voyages {
    reglages: Reglages,
    valhalla: valhalla::Client,
    limiteur_calcul: RateLimiter,
    limiteur_recherche: RateLimiter,
}

impl Voyages {
    pub fn new(reglages: Reglages) -> Self {
        Self {
            valhalla: valhalla::Client::new(&reglages.valhalla_url),
            reglages,
            limiteur_calcul: RateLimiter::default(),
            limiteur_recherche: RateLimiter::default(),
        }
    }

    pub fn depuis_env(env: &commun::env::Env) -> Self {
        Self::new(Reglages::depuis(|k| env.get(k)))
    }
}

type Reponse = Result<Response, Response>;
type LigneResume = (
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<Value>,
);
type Ctx = Extension<Arc<Voyages>>;

fn introuvable() -> Response {
    servers::non_trouve("voyage introuvable")
}

fn bd(e: sqlx::Error) -> Response {
    servers::bd(e)
}

fn refus(code: &str, message: &str) -> Response {
    write_err(StatusCode::BAD_REQUEST, code, message)
}

fn etapes_invalides(message: String) -> Response {
    refus("invalid_steps", &message)
}

fn trop_de_requetes() -> Response {
    let mut r = write_err(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_requests",
        "trop de requêtes",
    );
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    r
}

async fn proprio(pool: &PgPool, id: &str, user: &str) -> Result<Voyage, Response> {
    match modele::voyage(pool, id).await.map_err(bd)? {
        Some(v) if v.user_id == user => Ok(v),
        _ => Err(introuvable()),
    }
}

async fn rendre(pool: &PgPool, id: &str, statut: StatusCode) -> Reponse {
    let v = modele::voyage(pool, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let m = modele::voyage_json(pool, &v).await.map_err(bd)?;
    Ok(write_json(statut, &Value::Object(m)))
}

async fn lister_vehicules(State(state): State<AppState>, ActiveUser(u): ActiveUser) -> Reponse {
    let pool = servers::pool(&state)?;
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM voyage_vehicules WHERE user_id=$1::uuid ORDER BY created_at, id",
        modele::COLONNES_VEHICULE
    )))
    .bind(&u.id)
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let l = lignes
        .iter()
        .map(|r| modele::vehicule_de(r).map(|v| v.json()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(bd)?;
    Ok(write_json(StatusCode::OK, &Value::Array(l)))
}

async fn lire_vehicule(corps: Body) -> Result<modele::Vehicule, Response> {
    let o = decode(corps).await?;
    modele::lire_vehicule(&o).map_err(|m| refus("invalid_vehicle", &m))
}

async fn creer_vehicule(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    corps: Body,
) -> Reponse {
    let mut v = lire_vehicule(corps).await?;
    let pool = servers::pool(&state)?;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM voyage_vehicules WHERE user_id=$1::uuid")
        .bind(&u.id)
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    if n >= 50 {
        return Err(refus("invalid_vehicle", "50 véhicules au plus"));
    }
    v.id = sqlx::query_scalar(
        "INSERT INTO voyage_vehicules (user_id, nom, carburant, conso_l_100, autonomie_km, classe_peage)
         VALUES ($1::uuid, $2, $3, $4, $5, $6) RETURNING id::text",
    )
    .bind(&u.id)
    .bind(&v.nom)
    .bind(&v.carburant)
    .bind(v.conso_l_100)
    .bind(v.autonomie_km)
    .bind(v.classe_peage)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    Ok(write_json(StatusCode::CREATED, &v.json()))
}

async fn modifier_vehicule(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(vid): Path<String>,
    corps: Body,
) -> Reponse {
    if !servers::uuid_valide(&vid) {
        return Err(introuvable());
    }
    let mut v = lire_vehicule(corps).await?;
    let pool = servers::pool(&state)?;
    let res = sqlx::query(
        "UPDATE voyage_vehicules SET nom=$3, carburant=$4, conso_l_100=$5, autonomie_km=$6, classe_peage=$7
         WHERE id=$1::uuid AND user_id=$2::uuid",
    )
    .bind(&vid)
    .bind(&u.id)
    .bind(&v.nom)
    .bind(&v.carburant)
    .bind(v.conso_l_100)
    .bind(v.autonomie_km)
    .bind(v.classe_peage)
    .execute(pool)
    .await
    .map_err(bd)?;
    if res.rows_affected() == 0 {
        return Err(introuvable());
    }
    sqlx::query("UPDATE voyages SET updated_at=now() WHERE vehicule_id=$1::uuid")
        .bind(&vid)
        .execute(pool)
        .await
        .map_err(bd)?;
    v.id = vid;
    Ok(write_json(StatusCode::OK, &v.json()))
}

async fn supprimer_vehicule(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(vid): Path<String>,
) -> Reponse {
    if !servers::uuid_valide(&vid) {
        return Err(introuvable());
    }
    let pool = servers::pool(&state)?;
    let res = sqlx::query("DELETE FROM voyage_vehicules WHERE id=$1::uuid AND user_id=$2::uuid")
        .bind(&vid)
        .bind(&u.id)
        .execute(pool)
        .await
        .map_err(bd)?;
    if res.rows_affected() == 0 {
        return Err(introuvable());
    }
    Ok(servers::sans_contenu())
}

async fn lister_voyages(State(state): State<AppState>, ActiveUser(u): ActiveUser) -> Reponse {
    let pool = servers::pool(&state)?;
    let lignes: Vec<LigneResume> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT v.id::text, v.titre,
                (SELECT {} FROM voyage_etapes e WHERE e.voyage_id=v.id AND e.type='depart' LIMIT 1),
                {}, {},
                CASE WHEN v.calcul IS NULL THEN NULL ELSE jsonb_build_object(
                    'jours', jsonb_array_length(coalesce(v.calcul->'jours', '[]'::jsonb)),
                    'distance_m', coalesce(v.calcul->'totaux'->'distance_m', '0'::jsonb),
                    'duree_conduite_s', coalesce(v.calcul->'totaux'->'duree_conduite_s', '0'::jsonb),
                    'total_cents', coalesce(v.calcul->'totaux'->'total_cents', '0'::jsonb)) END
             FROM voyages v WHERE v.user_id=$1::uuid ORDER BY v.updated_at DESC, v.id LIMIT $2",
            servers::horodatage("e.depart_at"),
            servers::horodatage("v.updated_at"),
            servers::horodatage("v.calcule_at"),
        )))
        .bind(&u.id)
        .bind(LISTE_MAX)
        .fetch_all(pool)
        .await
        .map_err(bd)?;
    let l: Vec<Value> = lignes
        .into_iter()
        .map(|(id, titre, depart, maj, calcule, resume)| {
            json!({
                "id": id, "titre": titre,
                "depart_at": depart.map(|d| servers::rfc3339(&d)),
                "updated_at": servers::rfc3339(&maj),
                "calcule_at": calcule.map(|d| servers::rfc3339(&d)),
                "resume": resume,
            })
        })
        .collect();
    Ok(write_json(StatusCode::OK, &Value::Array(l)))
}

fn titre(o: &Map<String, Value>) -> Result<Option<String>, Response> {
    match champ(o, "titre") {
        None => Ok(None),
        Some(Value::String(s)) => servers::nom_propre(s, 120)
            .map(Some)
            .ok_or_else(|| refus("invalid_trip", "titre : 1 à 120 caractères")),
        Some(_) => Err(refus("invalid_trip", "titre : 1 à 120 caractères")),
    }
}

async fn vehicule_choisi(
    pool: &PgPool,
    o: &Map<String, Value>,
    user: &str,
) -> Result<Option<Option<String>>, Response> {
    match champ(o, "vehicule_id") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(id)) => match modele::vehicule(pool, id, user).await.map_err(bd)? {
            Some(v) => Ok(Some(Some(v.id))),
            None => Err(refus("invalid_vehicle", "véhicule inconnu")),
        },
        Some(_) => Err(refus("invalid_vehicle", "véhicule inconnu")),
    }
}

fn lire_liste(v: Option<&Value>, anciennes: &[Etape]) -> Result<Vec<Etape>, Response> {
    let liste = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(l)) => l,
        Some(_) => return Err(etapes_invalides("etapes : tableau attendu".into())),
    };
    if liste.len() > modele::ETAPES_MAX {
        return Err(etapes_invalides(format!(
            "{} étapes au plus",
            modele::ETAPES_MAX
        )));
    }
    let mut prises: Vec<String> = Vec::new();
    let mut sortie = Vec::new();
    for (i, e) in liste.iter().enumerate() {
        let ancienne = e
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_lowercase)
            .filter(|id| !prises.contains(id))
            .and_then(|id| {
                anciennes
                    .iter()
                    .find(|a| a.id.as_deref() == Some(id.as_str()))
            });
        if let Some(id) = ancienne.and_then(|a| a.id.clone()) {
            prises.push(id);
        }
        sortie.push(
            modele::lire_etape(e, ancienne)
                .map_err(|m| etapes_invalides(format!("étape {} : {m}", i + 1)))?,
        );
    }
    modele::valider_brouillon(&sortie).map_err(etapes_invalides)?;
    Ok(sortie)
}

async fn creer_voyage(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    corps: Body,
) -> Reponse {
    let o = decode(corps).await?;
    let titre = titre(&o)?.ok_or_else(|| refus("invalid_trip", "titre : 1 à 120 caractères"))?;
    let etapes = lire_liste(champ(&o, "etapes"), &[])?;
    let pool = servers::pool(&state)?;
    let vehicule = vehicule_choisi(pool, &o, &u.id).await?.flatten();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM voyages WHERE user_id=$1::uuid")
        .bind(&u.id)
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    if n >= VOYAGES_MAX {
        return Err(write_err(
            StatusCode::CONFLICT,
            "too_many_trips",
            "100 voyages au plus",
        ));
    }
    let mut tx = pool.begin().await.map_err(bd)?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO voyages (user_id, titre, vehicule_id) VALUES ($1::uuid, $2, $3::uuid) RETURNING id::text",
    )
    .bind(&u.id)
    .bind(&titre)
    .bind(&vehicule)
    .fetch_one(&mut *tx)
    .await
    .map_err(bd)?;
    modele::ecrire_etapes(&mut tx, &id, &etapes)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    rendre(pool, &id, StatusCode::CREATED).await
}

async fn lire_voyage(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    rendre(pool, &v.id, StatusCode::OK).await
}

async fn modifier_voyage(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
    corps: Body,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    let o = decode(corps).await?;
    let titre = titre(&o)?.unwrap_or(v.titre.clone());
    let vehicule = vehicule_choisi(pool, &o, &u.id)
        .await?
        .unwrap_or(v.vehicule_id.clone());
    let (mut actives, mut toutes, mut duree) =
        (v.pauses_actives, v.pause_toutes_min, v.pause_duree_min);
    match champ(&o, "pauses") {
        None | Some(Value::Null) => {}
        Some(Value::Object(p)) => {
            let invalide = || {
                refus(
                    "invalid_trip",
                    "pauses : actives, toutes_min (30 à 480), duree_min (5 à 120)",
                )
            };
            if let Some(a) = champ(p, "actives") {
                actives = a.as_bool().ok_or_else(invalide)?;
            }
            if let Some(t) = champ(p, "toutes_min") {
                toutes = t
                    .as_i64()
                    .filter(|t| (30..=480).contains(t))
                    .ok_or_else(invalide)? as i16;
            }
            if let Some(d) = champ(p, "duree_min") {
                duree = d
                    .as_i64()
                    .filter(|d| (5..=120).contains(d))
                    .ok_or_else(invalide)? as i16;
            }
        }
        Some(_) => return Err(refus("invalid_trip", "pauses : objet attendu")),
    }
    let prix = match champ(&o, "prix_litre_manuel_mil") {
        None => v.prix_litre_manuel_mil,
        Some(Value::Null) => None,
        Some(p) => Some(
            p.as_i64()
                .filter(|p| (100..=9999).contains(p))
                .ok_or_else(|| refus("invalid_trip", "prix_litre_manuel_mil : de 100 à 9999"))?
                as i32,
        ),
    };
    sqlx::query(
        "UPDATE voyages SET titre=$2, vehicule_id=$3::uuid, pauses_actives=$4, pause_toutes_min=$5, pause_duree_min=$6,
            prix_litre_manuel_mil=$7, updated_at=now() WHERE id=$1::uuid",
    )
    .bind(&v.id)
    .bind(&titre)
    .bind(&vehicule)
    .bind(actives)
    .bind(toutes)
    .bind(duree)
    .bind(prix)
    .execute(pool)
    .await
    .map_err(bd)?;
    rendre(pool, &v.id, StatusCode::OK).await
}

async fn supprimer_voyage(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    sqlx::query("DELETE FROM voyages WHERE id=$1::uuid")
        .bind(&v.id)
        .execute(pool)
        .await
        .map_err(bd)?;
    Ok(servers::sans_contenu())
}

async fn enregistrer_etapes(pool: &PgPool, id: &str, etapes: &[Etape]) -> Result<(), Response> {
    let mut tx = pool.begin().await.map_err(bd)?;
    modele::ecrire_etapes(&mut tx, id, etapes)
        .await
        .map_err(bd)?;
    sqlx::query("UPDATE voyages SET updated_at=now() WHERE id=$1::uuid")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)
}

async fn remplacer_etapes(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
    corps: Body,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    let o = decode(corps).await?;
    if !matches!(champ(&o, "etapes"), Some(Value::Array(_))) {
        return Err(etapes_invalides("etapes : tableau attendu".into()));
    }
    let anciennes = modele::charger_etapes(pool, &v.id).await.map_err(bd)?;
    let etapes = lire_liste(champ(&o, "etapes"), &anciennes)?;
    enregistrer_etapes(pool, &v.id, &etapes).await?;
    rendre(pool, &v.id, StatusCode::OK).await
}

async fn modifier_etape(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path((id, eid)): Path<(String, String)>,
    corps: Body,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    let mut etapes = modele::charger_etapes(pool, &v.id).await.map_err(bd)?;
    let eid = eid.to_lowercase();
    let i = etapes
        .iter()
        .position(|e| e.id.as_deref() == Some(eid.as_str()))
        .ok_or_else(|| servers::non_trouve("étape introuvable"))?;
    let o = decode(corps).await?;
    let invalide = |m: String| etapes_invalides(m);
    let e = &mut etapes[i];
    let avant = e.point;
    if let Some(nom) = champ(&o, "nom") {
        let nom = nom
            .as_str()
            .ok_or_else(|| invalide("nom : texte attendu".into()))?
            .trim();
        if nom.chars().count() > 120 {
            return Err(invalide("nom : 120 caractères au plus".into()));
        }
        e.nom = nom.to_string();
    }
    if let Some(p) = modele::point_de(&o, "étape").map_err(invalide)? {
        e.point = p;
    }
    if let Some(Value::Object(n)) = champ(&o, "nuit") {
        e.nuit = modele::lire_nuit(n, &e.nuit).map_err(invalide)?;
    }
    if let Some(Value::Object(h)) = champ(&o, "hotel") {
        e.hotel = modele::lire_hotel(h, &e.hotel).map_err(invalide)?;
    }
    if let Some(Value::Object(op)) = champ(&o, "options") {
        e.options = modele::lire_options(op, &e.options).map_err(invalide)?;
    }
    if champ(&o, "peage_manuel_cents").is_some() {
        e.peage_manuel_cents = modele::peage_manuel(&o).map_err(invalide)?;
    }
    if e.point != avant {
        e.hebergement = None;
    }
    match champ(&o, "hebergement_id") {
        None => {}
        Some(Value::Null) => {
            if e.hebergement.take().is_some()
                && modele::point_de(&o, "étape").ok().flatten().is_none()
            {
                e.point = None;
            }
        }
        Some(Value::String(hid)) => {
            if e.type_ != TypeEtape::Nuit {
                return Err(invalide("un hébergement se choisit sur une nuit".into()));
            }
            let (h, p) = hebergements::par_id(pool, hid)
                .await
                .map_err(bd)?
                .ok_or_else(|| servers::non_trouve("hébergement inconnu"))?;
            if champ(&o, "nom").is_none() {
                e.nom = h.nom.chars().take(120).collect();
            }
            e.point = Some(p);
            e.hebergement = Some(h);
        }
        Some(_) => return Err(invalide("hebergement_id : texte ou null".into())),
    }
    if e.type_ != TypeEtape::Nuit {
        e.hebergement = None;
    }
    modele::valider_brouillon(&etapes).map_err(invalide)?;
    enregistrer_etapes(pool, &v.id, &etapes).await?;
    rendre(pool, &v.id, StatusCode::OK).await
}

async fn calculer(
    State(state): State<AppState>,
    Extension(ctx): Ctx,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
) -> Reponse {
    let pool = servers::pool(&state)?;
    let v = proprio(pool, &id, &u.id).await?;
    if !ctx
        .limiteur_calcul
        .allow(&u.id, CALCULS_PAR_MINUTE, Duration::from_secs(60))
    {
        return Err(trop_de_requetes());
    }
    let etapes = modele::charger_etapes(pool, &v.id).await.map_err(bd)?;
    let resultat = calcul::calculer(&ctx, pool, &v, &etapes)
        .await
        .map_err(|e| match e {
            ErreurCalcul::Incomplet(m) => {
                write_err(StatusCode::UNPROCESSABLE_ENTITY, "invalid_steps", &m)
            }
            ErreurCalcul::Routage(ErreurRoutage::NonConfigure) => write_err(
                StatusCode::NOT_IMPLEMENTED,
                "no_routing",
                "calcul d'itinéraire non configuré",
            ),
            ErreurCalcul::Routage(ErreurRoutage::SansItineraire) => write_err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "no_route",
                "aucun itinéraire entre ces étapes",
            ),
            ErreurCalcul::Routage(ErreurRoutage::Injoignable) => write_err(
                StatusCode::BAD_GATEWAY,
                "routing_unavailable",
                "calcul d'itinéraire injoignable",
            ),
            ErreurCalcul::Base(e) => bd(e),
        })?;
    sqlx::query("UPDATE voyages SET calcul=$2, calcule_at=now() WHERE id=$1::uuid")
        .bind(&v.id)
        .bind(&resultat)
        .execute(pool)
        .await
        .map_err(bd)?;
    Ok(write_json(StatusCode::OK, &resultat))
}

async fn rechercher_hebergements(
    State(state): State<AppState>,
    Extension(ctx): Ctx,
    ActiveUser(u): ActiveUser,
    Query(params): Query<Vec<(String, String)>>,
) -> Reponse {
    let param = |nom: &str| params.iter().find(|(k, _)| k == nom).map(|(_, v)| v.trim());
    let reel = |nom: &str| {
        param(nom)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|x| x.is_finite())
    };
    let position = match (reel("lat"), reel("lon")) {
        (Some(lat), Some(lon)) => Point::new(lat, lon),
        _ => return Err(refus("invalid_position", "lat et lon attendus")),
    };
    if !en_france(position) {
        return Err(refus("invalid_position", "position hors de France"));
    }
    let rayon = match param("rayon_km") {
        None | Some("") => 15.0,
        Some(r) => r
            .parse::<f64>()
            .ok()
            .filter(|r| (1.0..=50.0).contains(r))
            .ok_or_else(|| refus("invalid_position", "rayon_km : de 1 à 50"))?,
    };
    if !ctx
        .limiteur_recherche
        .allow(&u.id, RECHERCHES_PAR_MINUTE, Duration::from_secs(60))
    {
        return Err(trop_de_requetes());
    }
    let pool = servers::pool(&state)?;
    let liste = hebergements::rechercher(pool, position, rayon)
        .await
        .map_err(bd)?;
    let maj = import::maj(pool, &[import::Source::Datatourisme])
        .await
        .map_err(bd)?;
    Ok(write_json(
        StatusCode::OK,
        &json!({"maj_at": maj, "hebergements": liste}),
    ))
}

async fn lire_partage(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Path(id): Path<String>,
    Query(params): Query<Vec<(String, String)>>,
) -> Reponse {
    let sans = || write_err(StatusCode::NOT_FOUND, "no_share", "voyage non partagé");
    let message = params
        .iter()
        .find(|(k, _)| k == "message")
        .and_then(|(_, v)| v.trim().parse::<i64>().ok())
        .ok_or_else(sans)?;
    let pool = servers::pool(&state)?;
    let v = modele::voyage(pool, &id)
        .await
        .map_err(bd)?
        .ok_or_else(sans)?;
    let auteur = partage::auteur_du_partage(pool, message, &u.id, &v.id)
        .await
        .map_err(bd)?
        .ok_or_else(sans)?;
    if auteur != v.user_id {
        return Err(sans());
    }
    let mut m = modele::voyage_json(pool, &v).await.map_err(bd)?;
    m.remove("vehicule_id");
    let pseudo: String = sqlx::query_scalar("SELECT pseudo FROM users WHERE id=$1::uuid")
        .bind(&v.user_id)
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    m.insert(
        "proprietaire".into(),
        json!({"id": v.user_id, "pseudo": pseudo}),
    );
    m.insert("lecture_seule".into(), json!(true));
    Ok(write_json(StatusCode::OK, &Value::Object(m)))
}

type Doc = (
    HttpMethod,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const NON_AUTH: (&str, &str) = ("401", "Non authentifié");
const INTERDIT: (&str, &str) = ("403", "not_activated / forbidden");
const INTROUVABLE: (&str, &str) = ("404", "not_found");

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/voyages/vehicules",
        "Véhicules de l'utilisateur",
        &[("200", "ok"), NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Post,
        "/voyages/vehicules",
        "Crée un véhicule (nom, carburant, conso_l_100, autonomie_km, classe_peage)",
        &[
            ("201", "ok"),
            ("400", "invalid_vehicle"),
            NON_AUTH,
            INTERDIT,
        ],
    ),
    (
        HttpMethod::Put,
        "/voyages/vehicules/{vid}",
        "Modifie un véhicule",
        &[
            ("200", "ok"),
            ("400", "invalid_vehicle"),
            NON_AUTH,
            INTERDIT,
            INTROUVABLE,
        ],
    ),
    (
        HttpMethod::Delete,
        "/voyages/vehicules/{vid}",
        "Supprime un véhicule",
        &[("204", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
    (
        HttpMethod::Get,
        "/voyages",
        "Voyages de l'utilisateur, du plus récent au plus ancien (200 au plus)",
        &[("200", "ok"), NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Post,
        "/voyages",
        "Crée un voyage (titre, vehicule_id, etapes) ; 100 voyages au plus par compte",
        &[
            ("201", "ok"),
            ("400", "invalid_trip / invalid_steps / invalid_vehicle"),
            NON_AUTH,
            INTERDIT,
            ("409", "too_many_trips"),
        ],
    ),
    (
        HttpMethod::Get,
        "/voyages/{id}",
        "Voyage, étapes et dernier calcul",
        &[("200", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
    (
        HttpMethod::Patch,
        "/voyages/{id}",
        "Modifie titre, véhicule, pauses et prix manuel du litre",
        &[
            ("200", "ok"),
            ("400", "invalid_trip / invalid_vehicle"),
            NON_AUTH,
            INTERDIT,
            INTROUVABLE,
        ],
    ),
    (
        HttpMethod::Delete,
        "/voyages/{id}",
        "Supprime un voyage",
        &[("204", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
    (
        HttpMethod::Put,
        "/voyages/{id}/etapes",
        "Remplace la liste ordonnée des étapes ({\"etapes\": [...]})",
        &[
            ("200", "ok"),
            ("400", "invalid_steps"),
            NON_AUTH,
            INTERDIT,
            INTROUVABLE,
        ],
    ),
    (
        HttpMethod::Patch,
        "/voyages/{id}/etapes/{eid}",
        "Modifie une étape : hébergement choisi (fixe la nuit), hôtel, règles de nuit, options, péage saisi",
        &[
            ("200", "ok"),
            ("400", "invalid_steps"),
            NON_AUTH,
            INTERDIT,
            ("404", "not_found (voyage, étape ou hébergement)"),
        ],
    ),
    (
        HttpMethod::Post,
        "/voyages/{id}/calcul",
        "Calcule l'itinéraire, les heures de passage, les nuits et les coûts, et l'enregistre ; 10 par minute",
        &[
            ("200", "ok"),
            NON_AUTH,
            INTERDIT,
            INTROUVABLE,
            ("422", "invalid_steps / no_route"),
            ("429", "too_many_requests (en-tête Retry-After)"),
            ("501", "no_routing"),
            ("502", "routing_unavailable"),
        ],
    ),
    (
        HttpMethod::Get,
        "/voyages/hebergements",
        "Hébergements DATAtourisme dans un rayon (lat, lon, rayon_km de 1 à 50), triés par distance, 100 au plus ; 60 par minute",
        &[
            ("200", "ok"),
            ("400", "invalid_position"),
            NON_AUTH,
            INTERDIT,
            ("429", "too_many_requests (en-tête Retry-After)"),
        ],
    ),
    (
        HttpMethod::Get,
        "/voyages/partages/{id}",
        "Voyage en lecture seule, partagé par un message (`message`) lisible, qui contient son lien et dont l'auteur est le propriétaire",
        &[("200", "ok"), NON_AUTH, INTERDIT, ("404", "no_share")],
    ),
];

pub fn routes(v: Arc<Voyages>) -> OpenApiRouter<AppState> {
    let mut r = OpenApiRouter::new()
        .route(
            "/voyages/vehicules",
            get(lister_vehicules).post(creer_vehicule),
        )
        .route(
            "/voyages/vehicules/{vid}",
            put(modifier_vehicule).delete(supprimer_vehicule),
        )
        .route("/voyages", get(lister_voyages).post(creer_voyage))
        .route("/voyages/hebergements", get(rechercher_hebergements))
        .route("/voyages/partages/{id}", get(lire_partage))
        .route(
            "/voyages/{id}",
            get(lire_voyage)
                .patch(modifier_voyage)
                .delete(supprimer_voyage),
        )
        .route("/voyages/{id}/etapes", put(remplacer_etapes))
        .route("/voyages/{id}/etapes/{eid}", patch(modifier_etape))
        .route("/voyages/{id}/calcul", post(calculer));
    for (methode, chemin, resume, reponses) in DOC {
        let op = openapi::operation("voyages", resume, reponses, chemin);
        r = openapi::documenter(r, chemin, methode.clone(), op);
    }
    r.layer(Extension(v))
}

pub fn mount(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router.merge(routes(Arc::new(Voyages::depuis_env(
        &commun::env::Env::charger(),
    ))))
}

pub fn brancher(state: &AppState) {
    let env = commun::env::Env::charger();
    let reglages = Arc::new(Reglages::depuis(|k| env.get(k)));
    Arc::new(import::Planificateur::new(state.clone(), reglages)).lancer();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{decoder_polyline6, distance_m, encoder_polyline6};
    use axum::{Router, body::to_bytes, http::Request};
    use estompe_core::{
        db::migrate_embarquees,
        testutil::{self, BasePostgres, Faux, faux},
    };
    use tower::ServiceExt;

    const DEPART: &str = "2027-07-14T06:00:00Z";

    fn nord(km: f64) -> f64 {
        43.0 + km / 111.195
    }

    fn lieux(corps: &Value) -> Vec<(Point, bool)> {
        corps["locations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                (
                    Point::new(l["lat"].as_f64().unwrap(), l["lon"].as_f64().unwrap()),
                    l["type"] == "break",
                )
            })
            .collect()
    }

    fn route_factice(corps: &Value, peage: bool) -> (u16, Value) {
        let l = lieux(corps);
        if l.iter().any(|(p, _)| p.lat >= 51.0) {
            return (
                400,
                json!({"error_code": 442, "error": "No path could be found"}),
            );
        }
        let exclure = corps["costing_options"]["auto"]["exclude_tolls"]
            .as_bool()
            .unwrap_or(false);
        let toll = peage && !exclure;
        let lent = if peage && exclure { 1.2 } else { 1.0 };
        let mut legs = Vec::new();
        let mut forme = vec![l[0].0];
        let mut manoeuvres: Vec<Value> = Vec::new();
        let mut longueur = 0.0;
        for w in l.windows(2) {
            let ((a, _), (b, arret)) = (w[0], w[1]);
            let d = distance_m(a, b);
            let n = ((d / 10_000.0).round() as usize).max(1);
            for k in 1..=n {
                let t = k as f64 / n as f64;
                forme.push(Point::new(
                    a.lat + (b.lat - a.lat) * t,
                    a.lon + (b.lon - a.lon) * t,
                ));
                let pas = d / n as f64;
                manoeuvres.push(json!({
                    "time": (pas / 100_000.0 * 3600.0 * lent * 10.0).round() / 10.0,
                    "length": pas / 1000.0,
                    "begin_shape_index": forme.len() - 2,
                    "end_shape_index": forme.len() - 1,
                    "toll": toll,
                    "street_names": ["A75"],
                }));
                longueur += pas / 1000.0;
            }
            if arret {
                legs.push(json!({
                    "shape": encoder_polyline6(&forme),
                    "maneuvers": std::mem::take(&mut manoeuvres),
                    "summary": {"length": longueur, "has_toll": toll},
                }));
                forme = vec![b];
                longueur = 0.0;
            }
        }
        (
            200,
            json!({"trip": {"legs": legs, "summary": {"has_toll": toll}}}),
        )
    }

    fn peages_factices(corps: &Value) -> Value {
        let points = decoder_polyline6(corps["encoded_polyline"].as_str().unwrap()).unwrap();
        let t = crate::geo::Trace::new(points.clone());
        let l = t.longueur_m();
        let forme = [
            points[0],
            t.point_a(1000.0),
            t.point_a(l - 1000.0),
            points[points.len() - 1],
        ];
        json!({
            "shape": encoder_polyline6(&forme),
            "edges": [
                {"toll": false, "begin_shape_index": 0, "end_shape_index": 1, "end_node": {"type": "toll_booth"}},
                {"toll": true, "begin_shape_index": 1, "end_shape_index": 2, "end_node": {"type": "toll_booth"}},
                {"toll": false, "begin_shape_index": 2, "end_shape_index": 3, "end_node": {"type": "street_intersection"}}
            ]
        })
    }

    struct Env {
        app: Router,
        state: AppState,
        pool: PgPool,
        valhalla: Faux,
        _faux: (Faux, Faux),
        _pg: BasePostgres,
    }

    async fn env(peage: bool) -> Option<Env> {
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
        let permission = testutil::faux_aegis(|_, _| true).await;
        let valhalla = faux(move |r| {
            let corps: Value = serde_json::from_slice(&r.corps).unwrap_or(Value::Null);
            match r.chemin.as_str() {
                "/route" => {
                    let (s, v) = route_factice(&corps, peage);
                    (s, v.to_string().into_bytes())
                }
                "/trace_attributes" => (200, peages_factices(&corps).to_string().into_bytes()),
                _ => (404, vec![]),
            }
        })
        .await;
        let (pg, url) = testutil::postgres().await?;
        let pool = PgPool::connect(&url).await.unwrap();
        migrate_embarquees(&pool).await.unwrap();
        for nom in ["alice", "bob", "carole"] {
            sqlx::query("INSERT INTO users (keycloak_sub, pseudo) VALUES ($1, $2)")
                .bind(format!("sub-{nom}"))
                .bind(nom)
                .execute(&pool)
                .await
                .unwrap();
        }
        let state = AppState::new(
            testutil::config_avec(&[
                ("GATEWAY_URL", gateway.url.as_str()),
                ("AEGIS_URL", permission.url.as_str()),
            ]),
            vec![],
        );
        state.set_pool(pool.clone());
        let reglages =
            Reglages::depuis(|k| (k == "VOYAGES_VALHALLA_URL").then(|| valhalla.url.clone()));
        Some(Env {
            app: Router::from(routes(Arc::new(Voyages::new(reglages)))).with_state(state.clone()),
            state,
            pool,
            valhalla,
            _faux: (gateway, permission),
            _pg: pg,
        })
    }

    impl Env {
        fn app_avec(&self, valhalla_url: &str) -> Router {
            let r = Reglages::depuis(|k| {
                (k == "VOYAGES_VALHALLA_URL").then(|| valhalla_url.to_string())
            });
            Router::from(routes(Arc::new(Voyages::new(r)))).with_state(self.state.clone())
        }

        fn routes_valhalla(&self) -> Vec<Value> {
            self.valhalla
                .requetes()
                .into_iter()
                .filter(|r| r.chemin == "/route")
                .map(|r| serde_json::from_slice(&r.corps).unwrap())
                .collect()
        }

        async fn id_de(&self, nom: &str) -> String {
            sqlx::query_scalar("SELECT id::text FROM users WHERE pseudo=$1")
                .bind(nom)
                .fetch_one(&self.pool)
                .await
                .unwrap()
        }
    }

    async fn appel_sur(
        app: &Router,
        nom: &str,
        methode: &str,
        chemin: &str,
        corps: Value,
    ) -> (StatusCode, Value) {
        let corps = if corps.is_null() {
            String::new()
        } else {
            corps.to_string()
        };
        let rep = app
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
        let s = rep.status();
        let c = to_bytes(rep.into_body(), 1 << 22).await.unwrap();
        (s, serde_json::from_slice(&c).unwrap_or(Value::Null))
    }

    async fn appel(
        e: &Env,
        nom: &str,
        methode: &str,
        chemin: &str,
        corps: Value,
    ) -> (StatusCode, Value) {
        appel_sur(&e.app, nom, methode, chemin, corps).await
    }

    async fn ok(e: &Env, nom: &str, methode: &str, chemin: &str, corps: Value) -> Value {
        let (s, v) = appel(e, nom, methode, chemin, corps).await;
        assert!(s.is_success(), "{methode} {chemin} : {s} {v}");
        v
    }

    fn depart(km: f64) -> Value {
        json!({"type": "depart", "nom": "A", "lat": nord(km), "lon": 3.0, "depart_at": DEPART})
    }

    fn etape(type_: &str, km: f64) -> Value {
        json!({"type": type_, "nom": type_, "lat": nord(km), "lon": 3.0})
    }

    async fn voyage(e: &Env, nom: &str, etapes: Value) -> Value {
        let (s, v) = appel(
            e,
            nom,
            "POST",
            "/voyages",
            json!({"titre": "Été", "etapes": etapes}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        v
    }

    async fn calcul(e: &Env, id: &str) -> Value {
        ok(
            e,
            "alice",
            "POST",
            &format!("/voyages/{id}/calcul"),
            Value::Null,
        )
        .await
    }

    fn proche(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    #[tokio::test]
    async fn crud_reserve_au_proprietaire() {
        let Some(e) = env(false).await else { return };
        let (s, veh) = appel(
            &e,
            "alice",
            "POST",
            "/voyages/vehicules",
            json!({"nom": "Clio", "carburant": "gazole", "conso_l_100": 5.5, "autonomie_km": 900}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{veh}");
        let vid = veh["id"].as_str().unwrap().to_string();
        assert_eq!(veh["classe_peage"], 1);
        let modif = json!({"nom": "Clio 4", "carburant": "e10", "conso_l_100": 6.0, "autonomie_km": 700, "classe_peage": 2});
        assert_eq!(
            appel(
                &e,
                "bob",
                "PUT",
                &format!("/voyages/vehicules/{vid}"),
                modif.clone()
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            appel(
                &e,
                "bob",
                "DELETE",
                &format!("/voyages/vehicules/{vid}"),
                Value::Null
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ok(&e, "bob", "GET", "/voyages/vehicules", Value::Null).await,
            json!([])
        );
        let v = ok(
            &e,
            "alice",
            "PUT",
            &format!("/voyages/vehicules/{vid}"),
            modif,
        )
        .await;
        assert_eq!(
            (v["nom"].as_str(), v["classe_peage"].as_i64()),
            (Some("Clio 4"), Some(2))
        );
        let (s, v) = appel(
            &e,
            "alice",
            "POST",
            "/voyages/vehicules",
            json!({"nom": "X", "carburant": "kero"}),
        )
        .await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("invalid_vehicle"))
        );

        let (s, v) = appel(
            &e,
            "alice",
            "POST",
            "/voyages",
            json!({"titre": "Été", "vehicule_id": vid, "etapes": [depart(0.0), {"type": "arret", "lat": nord(250.0), "lon": 3.0, "duree_min": 30}, etape("destination", 500.0)]}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        assert_eq!(v["vehicule"]["nom"], "Clio 4");
        assert_eq!(v["etapes"].as_array().unwrap().len(), 3);
        assert_eq!(v["etapes"][0]["depart_at"], DEPART);
        assert_eq!(v["etapes"][1]["duree_min"], 30);
        assert_eq!(
            (v["calcul"].clone(), v["calcul_perime"].clone()),
            (Value::Null, json!(false))
        );
        let arret_id = v["etapes"][1]["id"].as_str().unwrap().to_string();
        let liste = ok(&e, "alice", "GET", "/voyages", Value::Null).await;
        assert_eq!(liste.as_array().unwrap().len(), 1);
        assert_eq!(
            (liste[0]["depart_at"].as_str(), liste[0]["resume"].clone()),
            (Some(DEPART), Value::Null)
        );
        assert_eq!(
            ok(&e, "bob", "GET", "/voyages", Value::Null).await,
            json!([])
        );

        let base = format!("/voyages/{id}");
        for (methode, chemin, corps) in [
            ("GET", base.clone(), Value::Null),
            ("PATCH", base.clone(), json!({"titre": "à moi"})),
            ("PUT", format!("{base}/etapes"), json!({"etapes": []})),
            (
                "PATCH",
                format!("{base}/etapes/{arret_id}"),
                json!({"nom": "x"}),
            ),
            ("POST", format!("{base}/calcul"), Value::Null),
            ("DELETE", base.clone(), Value::Null),
            ("GET", "/voyages/x".to_string(), Value::Null),
        ] {
            let (s, v) = appel(&e, "bob", methode, &chemin, corps).await;
            assert_eq!(
                (s, v["error"].as_str()),
                (StatusCode::NOT_FOUND, Some("not_found")),
                "{methode} {chemin}"
            );
        }
        let (s, v) = appel(
            &e,
            "bob",
            "POST",
            "/voyages",
            json!({"titre": "T", "vehicule_id": vid}),
        )
        .await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("invalid_vehicle"))
        );

        for (corps, code) in [
            (json!({"titre": ""}), "invalid_trip"),
            (
                json!({"titre": "T", "etapes": [etape("destination", 0.0), depart(10.0)]}),
                "invalid_steps",
            ),
            (
                json!({"titre": "T", "etapes": [depart(0.0), {"type": "nuit"}, etape("destination", 10.0)]}),
                "invalid_steps",
            ),
            (
                json!({"titre": "T", "etapes": [depart(0.0), {"type": "passage", "lat": 40.4, "lon": -3.7}, etape("destination", 10.0)]}),
                "invalid_steps",
            ),
            (
                json!({"titre": "T", "etapes": [etape("arret", 0.0), depart(10.0)]}),
                "invalid_steps",
            ),
        ] {
            let (s, v) = appel(&e, "alice", "POST", "/voyages", corps.clone()).await;
            assert_eq!(
                (s, v["error"].as_str()),
                (StatusCode::BAD_REQUEST, Some(code)),
                "{corps}"
            );
        }
        let brouillon = voyage(&e, "alice", json!([])).await;
        let chemin = format!("/voyages/{}/etapes", brouillon["id"].as_str().unwrap());
        let v = ok(
            &e,
            "alice",
            "PUT",
            &chemin,
            json!({"etapes": [depart(0.0)]}),
        )
        .await;
        assert_eq!(v["etapes"].as_array().map(Vec::len), Some(1));
        let v = ok(
            &e,
            "alice",
            "PUT",
            &chemin,
            json!({"etapes": [depart(0.0), etape("passage", 5.0)]}),
        )
        .await;
        assert_eq!(v["etapes"][1]["type"], "passage");
        let (s, v) = appel(
            &e,
            "alice",
            "POST",
            &format!("/voyages/{}/calcul", brouillon["id"].as_str().unwrap()),
            json!({}),
        )
        .await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("invalid_steps"))
        );
        let (s, v) = appel(
            &e,
            "alice",
            "PUT",
            &format!("{base}/etapes"),
            json!({"etapes": {}}),
        )
        .await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("invalid_steps"))
        );
        let (s, _) = appel(
            &e,
            "alice",
            "PATCH",
            &base,
            json!({"prix_litre_manuel_mil": 50}),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);

        let v = ok(&e, "alice", "PATCH", &base, json!({"titre": "Vacances", "pauses": {"actives": false, "duree_min": 15}, "prix_litre_manuel_mil": 1799})).await;
        assert_eq!(v["titre"], "Vacances");
        assert_eq!(
            v["pauses"],
            json!({"actives": false, "toutes_min": 120, "duree_min": 15})
        );
        assert_eq!(v["prix_litre_manuel_mil"], 1799);
        let mut etapes = v["etapes"].as_array().unwrap().clone();
        etapes[1]["duree_min"] = json!(45);
        etapes.insert(2, json!({"type": "nuit", "nuit": {"heure_limite": "19:00"}, "hotel": {"prix_nuit_cents": 7500}}));
        let v = ok(
            &e,
            "alice",
            "PUT",
            &format!("{base}/etapes"),
            json!({"etapes": etapes}),
        )
        .await;
        assert_eq!(v["etapes"][1]["id"].as_str(), Some(arret_id.as_str()));
        assert_eq!(v["etapes"][1]["duree_min"], 45);
        assert_eq!(v["etapes"][2]["nuit"]["heure_limite"], "19:00");
        assert_eq!(v["etapes"][2]["hotel"]["prix_nuit_cents"], 7500);
        assert_eq!(v["etapes"][2]["fixee"], false);
        let nuit = v["etapes"][2]["id"].as_str().unwrap().to_string();
        let v = ok(
            &e,
            "alice",
            "PATCH",
            &format!("{base}/etapes/{nuit}"),
            json!({"hotel": {"nuits": 2, "lien": "https://h.fr"}, "nuit": {"rayon_km": 25}}),
        )
        .await;
        assert_eq!(
            v["etapes"][2]["hotel"],
            json!({"prix_nuit_cents": 7500, "nuits": 2, "lien": "https://h.fr"})
        );
        assert_eq!(v["etapes"][2]["nuit"]["rayon_km"], 25);
        let (s, _) = appel(
            &e,
            "alice",
            "PATCH",
            &format!("{base}/etapes/{nuit}"),
            json!({"nuit": {"heure_limite": null}}),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let (s, _) = appel(
            &e,
            "alice",
            "PATCH",
            &format!("{base}/etapes/{nuit}"),
            json!({"hebergement_id": "inconnu"}),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        assert_eq!(
            appel(
                &e,
                "alice",
                "DELETE",
                &format!("/voyages/vehicules/{vid}"),
                Value::Null
            )
            .await
            .0,
            StatusCode::NO_CONTENT
        );
        let v = ok(&e, "alice", "GET", &base, Value::Null).await;
        assert_eq!(
            (v["vehicule_id"].clone(), v["vehicule"].clone()),
            (Value::Null, Value::Null)
        );
        assert_eq!(
            appel(&e, "alice", "DELETE", &base, Value::Null).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            appel(&e, "alice", "GET", &base, Value::Null).await.0,
            StatusCode::NOT_FOUND
        );

        let alice = e.id_de("alice").await;
        sqlx::query("INSERT INTO voyages (user_id, titre) SELECT $1::uuid, 'v' || g FROM generate_series(1, 100) g")
            .bind(&alice)
            .execute(&e.pool)
            .await
            .unwrap();
        let (s, v) = appel(
            &e,
            "alice",
            "POST",
            "/voyages",
            json!({"titre": "Un de trop"}),
        )
        .await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::CONFLICT, Some("too_many_trips"))
        );
    }

    #[tokio::test]
    async fn calcul_depart_arret_destination() {
        let Some(e) = env(false).await else { return };
        let v = voyage(
            &e,
            "alice",
            json!([depart(0.0), {"type": "arret", "nom": "B", "lat": nord(250.0), "lon": 3.0, "duree_min": 30}, etape("destination", 500.0)]),
        )
        .await;
        let id = v["id"].as_str().unwrap();
        let c = calcul(&e, id).await;
        let j = &c["jours"][0];
        assert_eq!(c["jours"].as_array().unwrap().len(), 1);
        assert!(j["geometrie"].as_str().is_some_and(|g| !g.is_empty()));
        assert!(
            decoder_polyline6(c["apercu"].as_str().unwrap())
                .unwrap()
                .len()
                <= 200
        );
        let (a, b, cc) = (
            Point::new(nord(0.0), 3.0),
            Point::new(nord(250.0), 3.0),
            Point::new(nord(500.0), 3.0),
        );
        assert_eq!(
            j["distance_m"].as_i64(),
            Some((distance_m(a, b) + distance_m(b, cc)).round() as i64)
        );
        assert_eq!(j["duree_conduite_s"], 18_000);
        assert_eq!(j["duree_totale_s"], 18_000 + 1_800 + 2 * 1_200);
        assert_eq!(j["passages"][0]["arrivee"], "2027-07-14T08:50:00Z");
        assert_eq!(j["passages"][0]["depart"], "2027-07-14T09:20:00Z");
        assert_eq!(j["passages"][0]["type"], "arret");
        assert_eq!(j["pauses"].as_array().unwrap().len(), 2);
        assert_eq!(j["pauses"][0]["debut"], "2027-07-14T08:00:00Z");
        assert_eq!(j["arrivee"]["heure"], "2027-07-14T12:10:00Z");
        assert_eq!(j["date"], "2027-07-14");
        assert_eq!(j["grandes_routes"], json!(["A75"]));
        assert_eq!(
            (
                j["peage"]["statut"].as_str(),
                j["carburant"].clone(),
                j["sans_peage"].clone()
            ),
            (Some("aucun"), Value::Null, Value::Null)
        );
        assert_eq!(c["totaux"]["distance_m"], j["distance_m"]);
        assert_eq!(e.routes_valhalla().len(), 1);
        let l = lieux(&e.routes_valhalla()[0]);
        assert_eq!(
            l.iter().map(|x| x.1).collect::<Vec<_>>(),
            [true, true, true]
        );
        let v = ok(&e, "alice", "GET", &format!("/voyages/{id}"), Value::Null).await;
        assert_eq!(
            (
                v["calcul"]["jours"][0]["duree_conduite_s"].as_i64(),
                v["calcul_perime"].as_bool()
            ),
            (Some(18_000), Some(false))
        );
        let liste = ok(&e, "alice", "GET", "/voyages", Value::Null).await;
        assert_eq!(liste[0]["resume"]["jours"], 1);
        let v = ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}"),
            json!({"pauses": {"actives": false}}),
        )
        .await;
        assert_eq!(v["calcul_perime"], true);
        let c = calcul(&e, id).await;
        assert_eq!(c["jours"][0]["duree_totale_s"], 18_000 + 1_800);

        let mut etapes = v["etapes"].as_array().unwrap().clone();
        etapes[1] = json!({"type": "passage", "lat": nord(250.0), "lon": 3.01});
        let v = ok(
            &e,
            "alice",
            "PUT",
            &format!("/voyages/{id}/etapes"),
            json!({"etapes": etapes}),
        )
        .await;
        let c = calcul(&e, id).await;
        assert_eq!(
            c["jours"][0]["passages"][0]["arrivee"],
            c["jours"][0]["passages"][0]["depart"]
        );
        assert_eq!(
            lieux(e.routes_valhalla().last().unwrap())
                .iter()
                .map(|x| x.1)
                .collect::<Vec<_>>(),
            [true, false, true]
        );
        let _ = v;

        let vide = voyage(&e, "alice", json!([])).await;
        let vide = format!("/voyages/{}/calcul", vide["id"].as_str().unwrap());
        let (s, r) = appel(&e, "alice", "POST", &vide, Value::Null).await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("invalid_steps"))
        );
        let loin = voyage(
            &e,
            "alice",
            json!([depart(0.0), {"type": "destination", "lat": 51.2, "lon": 2.5}]),
        )
        .await;
        let (s, r) = appel(
            &e,
            "alice",
            "POST",
            &format!("/voyages/{}/calcul", loin["id"].as_str().unwrap()),
            Value::Null,
        )
        .await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("no_route"))
        );
        let chemin = format!("/voyages/{id}/calcul");
        let (s, r) = appel_sur(&e.app_avec(""), "alice", "POST", &chemin, Value::Null).await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::NOT_IMPLEMENTED, Some("no_routing"))
        );
        let (s, r) = appel_sur(
            &e.app_avec("http://127.0.0.1:1"),
            "alice",
            "POST",
            &chemin,
            Value::Null,
        )
        .await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::BAD_GATEWAY, Some("routing_unavailable"))
        );
        let app = e.app_avec(&e.valhalla.url);
        for _ in 0..CALCULS_PAR_MINUTE {
            assert_eq!(
                appel_sur(&app, "bob", "POST", &vide, Value::Null).await.0,
                StatusCode::NOT_FOUND
            );
            assert_eq!(
                appel_sur(&app, "alice", "POST", &vide, Value::Null).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }
        let (s, r) = appel_sur(&app, "alice", "POST", &vide, Value::Null).await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::TOO_MANY_REQUESTS, Some("too_many_requests"))
        );
    }

    async fn serveur_de_donnees() -> Faux {
        let carburants = json!([
            {"id": 1, "geom": {"lat": nord(111.0), "lon": 3.0}, "gazole_prix": 1.8, "gazole_maj": "2026-12-04T08:00:00Z"},
            {"id": 2, "latitude": format!("{}", (nord(333.0) * 100_000.0).round()), "longitude": "300000", "gazole_prix": "1,9"},
            {"id": 3, "geom": {"lat": nord(111.0), "lon": 4.0}, "gazole_prix": 1.0},
            {"id": 4, "geom": {"lat": 40.0, "lon": -3.7}, "gazole_prix": 1.0}
        ])
        .to_string();
        let carburants = crate::import::tests::gzip(carburants.as_bytes());
        let n = nord(300.0);
        let hebergements = format!(
            "Nom_du_POI;Categories_de_POI;Latitude;Longitude;Adresse_postale;Code_postal_et_commune;Contacts_du_POI;URI_ID_du_POI\n\
             Hôtel Proche;core#Hotel;{};3,0;1 rue;63000 Ville;#https://proche.fr#;h1\n\
             Gîte Moyen;core#Accommodation;{};3,1;;;;h2\n\
             Hôtel Loin;core#Hotel;{};3,0;;;;h3\n\
             Musée;core#Museum;{};3,0;;;;m1\n",
            format!("{:.4}", n + 0.01).replace('.', ","),
            format!("{n:.4}").replace('.', ","),
            format!("{:.4}", n + 0.5).replace('.', ","),
            format!("{n:.4}").replace('.', ","),
        );
        let hebergements = crate::import::tests::zip("export/flux.csv", hebergements.as_bytes());
        let gares = format!(
            "@lat\t@lon\tname\n{}\t3.0\tPéage de A\n{}\t3.0\tGare de B\n{}\t3.0\tBarrière de C\n",
            nord(0.0),
            nord(250.0),
            nord(500.0)
        );
        let tarifs = "Entrée;Sortie;Classe 1;Classe 2\nA;B;20,00;30,00\n".to_string();
        faux(move |r| match r.chemin.as_str() {
            "/carburants" => (200, carburants.clone()),
            "/hebergements" => (200, hebergements.clone()),
            "/gares" => (200, gares.clone().into_bytes()),
            "/tarifs" => (200, tarifs.clone().into_bytes()),
            "/casse" => (200, b"pas du json".to_vec()),
            _ => (404, vec![]),
        })
        .await
    }

    fn reglages_imports(base: &str, carburants: &str) -> Reglages {
        let mut r = Reglages::depuis(|k| {
            Some(match k {
                "VOYAGES_CARBURANTS_URL" => format!("{base}{carburants}"),
                "VOYAGES_DATATOURISME_URL" => format!("{base}/hebergements"),
                "VOYAGES_PEAGES_GARES_URL" => format!("{base}/gares"),
                "VOYAGES_PEAGES_TARIFS_URL" => format!("{base}/tarifs"),
                _ => return None,
            })
        });
        r.prives = true;
        r
    }

    async fn importer(e: &Env, donnees: &Faux) {
        import::Planificateur::new(
            e.state.clone(),
            Arc::new(reglages_imports(&donnees.url, "/carburants")),
        )
        .passage()
        .await;
    }

    #[tokio::test]
    async fn imports_planifies() {
        let Some(e) = env(false).await else { return };
        let donnees = serveur_de_donnees().await;
        importer(&e, &donnees).await;
        let etat: Vec<(String, i32, String, bool)> =
            sqlx::query_as("SELECT source, lignes, erreur, reussi_at IS NOT NULL FROM voyage_imports ORDER BY source")
                .fetch_all(&e.pool)
                .await
                .unwrap();
        assert_eq!(
            etat,
            [
                ("carburants".to_string(), 3, String::new(), true),
                ("datatourisme".to_string(), 3, String::new(), true),
                ("peages_gares".to_string(), 3, String::new(), true),
                ("peages_tarifs".to_string(), 2, String::new(), true),
            ]
        );
        let prix: Vec<(i64, Option<i32>, Option<String>)> =
            sqlx::query_as("SELECT id, gazole, to_char(prix_maj_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') FROM voyage_stations ORDER BY id")
                .fetch_all(&e.pool)
                .await
                .unwrap();
        assert_eq!(prix[0], (1, Some(1800), Some("2026-12-04".into())));
        assert_eq!(prix[1].1, Some(1900));
        let appels = donnees.appels();
        importer(&e, &donnees).await;
        assert_eq!(donnees.appels(), appels, "rien à refaire avant la période");
        sqlx::query("UPDATE voyage_imports SET reussi_at = now() - interval '2 hours', essai_at = now() - interval '2 hours' WHERE source='carburants'")
            .execute(&e.pool)
            .await
            .unwrap();
        import::Planificateur::new(
            e.state.clone(),
            Arc::new(reglages_imports(&donnees.url, "/casse")),
        )
        .passage()
        .await;
        let (n, erreur): (i64, String) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM voyage_stations), erreur FROM voyage_imports WHERE source='carburants'",
        )
        .fetch_one(&e.pool)
        .await
        .unwrap();
        assert_eq!(n, 3, "un import raté garde les anciennes données");
        assert!(erreur.contains("illisible"), "{erreur}");
    }

    #[tokio::test]
    async fn nuit_a_regles_puis_hebergement_choisi() {
        let Some(e) = env(false).await else { return };
        let donnees = serveur_de_donnees().await;
        importer(&e, &donnees).await;
        let v = voyage(
            &e,
            "alice",
            json!([depart(0.0), {"type": "nuit", "nuit": {"distance_max_km": 300, "heure_limite": "22:00", "rayon_km": 15}, "hotel": {"prix_nuit_cents": 8000}}, etape("destination", 500.0)]),
        )
        .await;
        let id = v["id"].as_str().unwrap().to_string();
        let nuit = v["etapes"][1]["id"].as_str().unwrap().to_string();
        let c = calcul(&e, &id).await;
        assert_eq!(c["jours"].as_array().unwrap().len(), 2);
        let n = &c["jours"][0]["nuit"];
        assert_eq!(
            (n["raison"].as_str(), n["km"].as_f64(), n["fixee"].as_bool()),
            (Some("distance"), Some(300.0), Some(false))
        );
        assert!(proche(n["lat"].as_f64().unwrap(), nord(300.0), 1e-4), "{n}");
        assert_eq!(c["jours"][0]["hotel"]["montant_cents"], 8000);
        assert_eq!(c["jours"][1]["depart"]["heure"], "2027-07-15T06:00:00Z");
        assert_eq!(c["jours"][1]["date"], "2027-07-15");
        let routes = e.routes_valhalla();
        assert_eq!(routes.len(), 2);
        assert!(proche(lieux(&routes[0])[1].0.lat, nord(500.0), 1e-9));
        assert!(proche(lieux(&routes[1])[0].0.lat, nord(300.0), 1e-4));

        let (s, h) = appel(
            &e,
            "alice",
            "GET",
            &format!(
                "/voyages/hebergements?lat={}&lon=3.0&rayon_km=15",
                nord(300.0)
            ),
            Value::Null,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{h}");
        let noms: Vec<&str> = h["hebergements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["nom"].as_str().unwrap())
            .collect();
        assert_eq!(noms, ["Hôtel Proche", "Gîte Moyen"]);
        assert!(h["maj_at"].as_str().is_some());
        assert_eq!(h["hebergements"][0]["site_web"], "https://proche.fr");
        assert!(proche(
            h["hebergements"][0]["distance_km"].as_f64().unwrap(),
            1.1,
            0.1
        ));
        for q in [
            "lat=40.4&lon=-3.7",
            "lat=x&lon=3",
            "lat=45&lon=3&rayon_km=80",
        ] {
            let (s, r) = appel(
                &e,
                "alice",
                "GET",
                &format!("/voyages/hebergements?{q}"),
                Value::Null,
            )
            .await;
            assert_eq!(
                (s, r["error"].as_str()),
                (StatusCode::BAD_REQUEST, Some("invalid_position")),
                "{q}"
            );
        }

        let v = ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}/etapes/{nuit}"),
            json!({"hebergement_id": "h1"}),
        )
        .await;
        let et = &v["etapes"][1];
        assert_eq!(
            (
                et["fixee"].as_bool(),
                et["nom"].as_str(),
                et["hebergement"]["id"].as_str()
            ),
            (Some(true), Some("Hôtel Proche"), Some("h1"))
        );
        let hotel_lat = et["lat"].as_f64().unwrap();
        assert!(proche(hotel_lat, nord(300.0) + 0.01, 1e-3));
        assert_eq!(v["calcul_perime"], true);
        let c = calcul(&e, &id).await;
        let n = &c["jours"][0]["nuit"];
        assert_eq!(
            (
                n["raison"].as_str(),
                n["fixee"].as_bool(),
                n["hebergement"]["id"].as_str()
            ),
            (Some("fixee"), Some(true), Some("h1"))
        );
        let routes = e.routes_valhalla();
        assert_eq!(lieux(&routes[2])[1].0.lat, hotel_lat);
        assert_eq!(
            lieux(&routes[3])[0].0.lat,
            hotel_lat,
            "le jour suivant repart de l'hôtel"
        );
        let v = ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}/etapes/{nuit}"),
            json!({"hebergement_id": null}),
        )
        .await;
        assert_eq!(
            (
                v["etapes"][1]["fixee"].as_bool(),
                v["etapes"][1]["lat"].clone()
            ),
            (Some(false), Value::Null)
        );
    }

    #[tokio::test]
    async fn couts_carburant_peage_et_hotel() {
        let Some(e) = env(true).await else { return };
        let donnees = serveur_de_donnees().await;
        importer(&e, &donnees).await;
        let veh = ok(
            &e,
            "alice",
            "POST",
            "/voyages/vehicules",
            json!({"nom": "Break", "carburant": "gazole", "conso_l_100": 6.0, "autonomie_km": 300}),
        )
        .await;
        let (s, v) = appel(
            &e,
            "alice",
            "POST",
            "/voyages",
            json!({"titre": "Sud-Nord", "vehicule_id": veh["id"], "etapes": [depart(0.0),
                {"type": "nuit", "nom": "B", "lat": nord(250.0), "lon": 3.0, "hotel": {"prix_nuit_cents": 8900, "nuits": 1}},
                etape("destination", 500.0)]}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        let depart_id = v["etapes"][0]["id"].as_str().unwrap().to_string();
        let c = calcul(&e, &id).await;
        let (j0, j1) = (&c["jours"][0], &c["jours"][1]);
        assert_eq!(
            (
                j0["peage"]["statut"].as_str(),
                j0["peage"]["montant_cents"].as_i64()
            ),
            (Some("exact"), Some(2000))
        );
        assert_eq!(j0["peage"]["troncons"][0]["entree"], "Péage de A");
        assert_eq!(j1["peage"]["statut"], "estime");
        let km1 = j1["peage"]["km_peage"].as_f64().unwrap();
        assert!(proche(km1, 248.0, 0.5), "{km1}");
        assert!(proche(
            j1["peage"]["montant_cents"].as_f64().unwrap(),
            km1 * 9.0,
            5.0
        ));
        assert_eq!(j0["nuit"]["raison"], "fixee");
        let carb = &j0["carburant"];
        assert_eq!(
            (
                carb["source"].as_str(),
                carb["prix_litre_mil"].as_i64(),
                carb["stations"].as_i64()
            ),
            (Some("trajet"), Some(1800), Some(1))
        );
        assert!(proche(carb["litres"].as_f64().unwrap(), 15.0, 0.05));
        let attendu = j0["distance_m"].as_f64().unwrap() / 1000.0 * 6.0 / 100.0 * 180.0;
        assert!(
            proche(carb["montant_cents"].as_f64().unwrap(), attendu, 1.0),
            "{carb}"
        );
        assert_eq!(j1["carburant"]["prix_litre_mil"], 1900);
        assert_eq!(
            j0["hotel"],
            json!({"prix_nuit_cents": 8900, "nuits": 1, "montant_cents": 8900, "lien": ""})
        );
        assert_eq!(j1["hotel"], Value::Null);
        for j in [j0, j1] {
            let somme = j["peage"]["montant_cents"].as_i64().unwrap()
                + j["carburant"]["montant_cents"].as_i64().unwrap()
                + j["hotel"]["montant_cents"].as_i64().unwrap_or(0);
            assert_eq!(j["total_cents"].as_i64(), Some(somme));
        }
        let t = &c["totaux"];
        assert_eq!(
            t["total_cents"].as_i64(),
            Some(j0["total_cents"].as_i64().unwrap() + j1["total_cents"].as_i64().unwrap())
        );
        assert_eq!(t["hotel_cents"], 8900);
        assert_eq!(
            t["peage_cents"].as_i64(),
            Some(2000 + j1["peage"]["montant_cents"].as_i64().unwrap())
        );
        let sans = &j0["sans_peage"];
        assert!(sans["ecart_s"].as_i64().unwrap() > 0, "{sans}");
        assert_eq!(
            sans["ecart_cents"].as_i64(),
            Some(sans["total_cents"].as_i64().unwrap() - j0["total_cents"].as_i64().unwrap())
        );
        let sans_peage = e
            .routes_valhalla()
            .iter()
            .filter(|r| r["costing_options"]["auto"]["exclude_tolls"] == true)
            .count();
        assert_eq!(sans_peage, 2);
        assert_eq!(j0["pleins"].as_array().unwrap().len(), 1);
        assert_eq!(j0["pleins"][0]["station_id"], 1);
        assert_eq!(j1["pleins"][0]["station_id"], 2);
        assert!(proche(j1["pleins"][0]["km"].as_f64().unwrap(), 83.0, 1.0));
        assert!(c["donnees"]["carburants_maj_at"].as_str().is_some());

        ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}"),
            json!({"prix_litre_manuel_mil": 2000}),
        )
        .await;
        let c = calcul(&e, &id).await;
        let carb = &c["jours"][0]["carburant"];
        assert_eq!(
            (carb["source"].as_str(), carb["prix_litre_mil"].as_i64()),
            (Some("manuel"), Some(2000))
        );
        assert!(proche(carb["montant_cents"].as_f64().unwrap(), 3000.0, 1.0));
        ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}"),
            json!({"prix_litre_manuel_mil": null}),
        )
        .await;
        sqlx::query("DELETE FROM voyage_stations WHERE id IN (1, 2)")
            .execute(&e.pool)
            .await
            .unwrap();
        let c = calcul(&e, &id).await;
        let carb = &c["jours"][0]["carburant"];
        assert_eq!(
            (carb["source"].as_str(), carb["prix_litre_mil"].as_i64()),
            (Some("national"), Some(1000))
        );

        let v = ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}/etapes/{depart_id}"),
            json!({"peage_manuel_cents": 1234}),
        )
        .await;
        assert_eq!(v["etapes"][0]["peage_manuel_cents"], 1234);
        let c = calcul(&e, &id).await;
        let p = &c["jours"][0]["peage"];
        assert_eq!(
            (
                p["statut"].as_str(),
                p["montant_cents"].as_i64(),
                p["calcule_cents"].as_i64()
            ),
            (Some("manuel"), Some(1234), Some(2000))
        );

        ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}/etapes/{depart_id}"),
            json!({"peage_manuel_cents": null, "options": {"eviter_peages": true}}),
        )
        .await;
        let avant = e.routes_valhalla().len();
        let c = calcul(&e, &id).await;
        let j0 = &c["jours"][0];
        assert_eq!(
            (j0["peage"]["statut"].as_str(), j0["sans_peage"].clone()),
            (Some("aucun"), Value::Null)
        );
        assert_eq!(j0["options"]["eviter_peages"], true);
        let nouvelles = &e.routes_valhalla()[avant..];
        let depuis_a: Vec<&Value> = nouvelles
            .iter()
            .filter(|r| lieux(r)[0].0.lat == nord(0.0))
            .collect();
        assert_eq!(
            depuis_a.len(),
            1,
            "pas de second appel quand on évite les péages"
        );
        assert_eq!(
            depuis_a[0]["costing_options"]["auto"]["exclude_tolls"],
            true
        );
    }

    async fn message(
        pool: &PgPool,
        dm: Option<&str>,
        salon: Option<&str>,
        auteur: &str,
        contenu: &str,
    ) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO messages (dm_id, channel_id, author_id, content) VALUES ($1::uuid, $2::uuid, $3::uuid, $4) RETURNING id",
        )
        .bind(dm)
        .bind(salon)
        .bind(auteur)
        .bind(contenu)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn partage_par_message() {
        let Some(e) = env(false).await else { return };
        let veh = ok(
            &e,
            "alice",
            "POST",
            "/voyages/vehicules",
            json!({"nom": "Clio", "carburant": "sp95", "conso_l_100": 5.0, "autonomie_km": 600}),
        )
        .await;
        let v = ok(&e, "alice", "POST", "/voyages", json!({"titre": "Été", "vehicule_id": veh["id"], "etapes": [depart(0.0), etape("destination", 100.0)]})).await;
        let id = v["id"].as_str().unwrap().to_string();
        calcul(&e, &id).await;
        let (alice, bob) = (e.id_de("alice").await, e.id_de("bob").await);
        let (ua, ub) = if alice < bob {
            (&alice, &bob)
        } else {
            (&bob, &alice)
        };
        let dm: String = sqlx::query_scalar("INSERT INTO dm_conversations (user_a, user_b) VALUES ($1::uuid, $2::uuid) RETURNING id::text")
            .bind(ua)
            .bind(ub)
            .fetch_one(&e.pool)
            .await
            .unwrap();
        let lien = format!("🚗 Été · 1 jour · 100 km\nhttps://estompe.test/#/voyages/partage/{id}");
        let de_alice = message(&e.pool, Some(&dm), None, &alice, &lien).await;
        let de_bob = message(&e.pool, Some(&dm), None, &bob, &lien).await;
        let sans_lien = message(&e.pool, Some(&dm), None, &alice, "bonjour").await;
        let chemin = |m: i64| format!("/voyages/partages/{id}?message={m}");
        let (s, p) = appel(&e, "bob", "GET", &chemin(de_alice), Value::Null).await;
        assert_eq!(s, StatusCode::OK, "{p}");
        assert_eq!(p["proprietaire"], json!({"id": alice, "pseudo": "alice"}));
        assert_eq!(
            (p["lecture_seule"].as_bool(), p.get("vehicule_id")),
            (Some(true), None)
        );
        assert_eq!(p["titre"], "Été");
        assert_eq!(p["etapes"].as_array().unwrap().len(), 2);
        assert!(p["calcul"]["jours"].is_array());
        for (qui, chemin) in [
            ("carole", chemin(de_alice)),
            ("bob", chemin(de_bob)),
            ("bob", chemin(sans_lien)),
            ("bob", format!("/voyages/partages/{id}")),
            ("bob", "/voyages/partages/x?message=1".to_string()),
        ] {
            let (s, r) = appel(&e, qui, "GET", &chemin, Value::Null).await;
            assert_eq!(
                (s, r["error"].as_str()),
                (StatusCode::NOT_FOUND, Some("no_share")),
                "{qui} {chemin}"
            );
        }
        let serveur: String = sqlx::query_scalar(
            "INSERT INTO servers (name, owner_id) VALUES ('S', $1::uuid) RETURNING id::text",
        )
        .bind(&alice)
        .fetch_one(&e.pool)
        .await
        .unwrap();
        for u in [&alice, &bob] {
            sqlx::query(
                "INSERT INTO server_members (server_id, user_id) VALUES ($1::uuid, $2::uuid)",
            )
            .bind(&serveur)
            .bind(u)
            .execute(&e.pool)
            .await
            .unwrap();
        }
        let salon: String = sqlx::query_scalar("INSERT INTO channels (server_id, name, kind) VALUES ($1::uuid, 'general', 'text') RETURNING id::text")
            .bind(&serveur)
            .fetch_one(&e.pool)
            .await
            .unwrap();
        let dans_salon = message(&e.pool, None, Some(&salon), &alice, &lien).await;
        let (s, _) = appel(&e, "bob", "GET", &chemin(dans_salon), Value::Null).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "salon sans view_channel");
        sqlx::query("INSERT INTO roles (server_id, name, position, permissions, is_default) VALUES ($1::uuid, '@everyone', 0, $2, true)")
            .bind(&serveur)
            .bind(estompe_core::salons::VOIR_SALON)
            .execute(&e.pool)
            .await
            .unwrap();
        assert_eq!(
            appel(&e, "bob", "GET", &chemin(dans_salon), Value::Null)
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            appel(&e, "carole", "GET", &chemin(dans_salon), Value::Null)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }
}
