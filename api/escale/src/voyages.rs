use std::time::Duration;

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use serde_json::{Map, Value, json};
use sqlx::PgPool;

use crate::{
    calcul::{self, ErreurCalcul},
    carburant::CARBURANTS,
    etat::AppState,
    garde::Personne,
    geo::{Point, en_france},
    hebergements, import, modele,
    modele::{Etape, TypeEtape, Voyage},
    outils::{self as servers, champ, decode, write_err, write_json},
    partage,
    valhalla::{ErreurRoutage, Options},
};

const LISTE_MAX: i64 = 200;

type Reponse = Result<Response, Response>;
type LigneResume = (
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<Value>,
    Vec<String>,
);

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
        Some(v) if v.user_sub == user => Ok(v),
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

pub async fn lister_vehicules(State(state): State<AppState>, p: Personne) -> Reponse {
    let pool = state.pool();
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM voyage_vehicules WHERE user_sub=$1 ORDER BY created_at, id",
        modele::COLONNES_VEHICULE
    )))
    .bind(p.sub())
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

pub async fn creer_vehicule(State(state): State<AppState>, p: Personne, corps: Body) -> Reponse {
    let mut v = lire_vehicule(corps).await?;
    let pool = state.pool();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM voyage_vehicules WHERE user_sub=$1")
        .bind(p.sub())
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    if n >= 50 {
        return Err(refus("invalid_vehicle", "50 véhicules au plus"));
    }
    v.id = sqlx::query_scalar(
        "INSERT INTO voyage_vehicules (user_sub, nom, carburant, conso_l_100, autonomie_km, classe_peage)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id::text",
    )
    .bind(p.sub())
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

pub async fn modifier_vehicule(
    State(state): State<AppState>,
    p: Personne,
    Path(vid): Path<String>,
    corps: Body,
) -> Reponse {
    if !servers::uuid_valide(&vid) {
        return Err(introuvable());
    }
    let mut v = lire_vehicule(corps).await?;
    let pool = state.pool();
    let res = sqlx::query(
        "UPDATE voyage_vehicules SET nom=$3, carburant=$4, conso_l_100=$5, autonomie_km=$6, classe_peage=$7
         WHERE id=$1::uuid AND user_sub=$2",
    )
    .bind(&vid)
    .bind(p.sub())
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

pub async fn supprimer_vehicule(
    State(state): State<AppState>,
    p: Personne,
    Path(vid): Path<String>,
) -> Reponse {
    if !servers::uuid_valide(&vid) {
        return Err(introuvable());
    }
    let pool = state.pool();
    let res = sqlx::query("DELETE FROM voyage_vehicules WHERE id=$1::uuid AND user_sub=$2")
        .bind(&vid)
        .bind(p.sub())
        .execute(pool)
        .await
        .map_err(bd)?;
    if res.rows_affected() == 0 {
        return Err(introuvable());
    }
    Ok(servers::sans_contenu())
}

pub async fn lister_voyages(State(state): State<AppState>, p: Personne) -> Reponse {
    let pool = state.pool();
    let lignes: Vec<LigneResume> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT v.id::text, v.titre,
                (SELECT {} FROM voyage_etapes e WHERE e.voyage_id=v.id AND e.type='depart' LIMIT 1),
                {}, {},
                CASE WHEN v.calcul IS NULL THEN NULL ELSE jsonb_build_object(
                    'jours', jsonb_array_length(coalesce(v.calcul->'jours', '[]'::jsonb)),
                    'distance_m', coalesce(v.calcul->'totaux'->'distance_m', '0'::jsonb),
                    'duree_conduite_s', coalesce(v.calcul->'totaux'->'duree_conduite_s', '0'::jsonb),
                    'total_cents', coalesce(v.calcul->'totaux'->'total_cents', '0'::jsonb),
                    'fin_at', v.calcul->'jours'->-1->'arrivee'->'heure',
                    'apercu', v.calcul->'apercu') END,
                ARRAY(SELECT e.nom FROM voyage_etapes e WHERE e.voyage_id=v.id AND e.nom<>'' ORDER BY e.position)
             FROM voyages v WHERE v.user_sub=$1 ORDER BY v.updated_at DESC, v.id LIMIT $2",
            servers::horodatage("e.depart_at"),
            servers::horodatage("v.updated_at"),
            servers::horodatage("v.calcule_at"),
        )))
        .bind(p.sub())
        .bind(LISTE_MAX)
        .fetch_all(pool)
        .await
        .map_err(bd)?;
    let l: Vec<Value> = lignes
        .into_iter()
        .map(|(id, titre, depart, maj, calcule, resume, lieux)| {
            json!({
                "id": id, "titre": titre,
                "depart_at": depart.map(|d| servers::rfc3339(&d)),
                "updated_at": servers::rfc3339(&maj),
                "calcule_at": calcule.map(|d| servers::rfc3339(&d)),
                "resume": resume,
                "lieux": lieux,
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

pub async fn creer_voyage(State(state): State<AppState>, p: Personne, corps: Body) -> Reponse {
    let o = decode(corps).await?;
    let titre = titre(&o)?.ok_or_else(|| refus("invalid_trip", "titre : 1 à 120 caractères"))?;
    let etapes = lire_liste(champ(&o, "etapes"), &[])?;
    let pool = state.pool();
    let vehicule = vehicule_choisi(pool, &o, p.sub()).await?.flatten();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM voyages WHERE user_sub=$1")
        .bind(p.sub())
        .fetch_one(pool)
        .await
        .map_err(bd)?;
    if n >= state.config().voyages_max {
        return Err(write_err(
            StatusCode::CONFLICT,
            "too_many_trips",
            &format!("{} voyages au plus", state.config().voyages_max),
        ));
    }
    let mut tx = pool.begin().await.map_err(bd)?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO voyages (user_sub, titre, vehicule_id) VALUES ($1, $2, $3::uuid) RETURNING id::text",
    )
    .bind(p.sub())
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

pub async fn lire_voyage(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
    rendre(pool, &v.id, StatusCode::OK).await
}

pub async fn modifier_voyage(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Body,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
    let o = decode(corps).await?;
    let titre = titre(&o)?.unwrap_or(v.titre.clone());
    let vehicule = vehicule_choisi(pool, &o, p.sub())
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

pub async fn supprimer_voyage(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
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

pub async fn remplacer_etapes(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Body,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
    let o = decode(corps).await?;
    if !matches!(champ(&o, "etapes"), Some(Value::Array(_))) {
        return Err(etapes_invalides("etapes : tableau attendu".into()));
    }
    let anciennes = modele::charger_etapes(pool, &v.id).await.map_err(bd)?;
    let etapes = lire_liste(champ(&o, "etapes"), &anciennes)?;
    enregistrer_etapes(pool, &v.id, &etapes).await?;
    rendre(pool, &v.id, StatusCode::OK).await
}

pub async fn modifier_etape(
    State(state): State<AppState>,
    p: Personne,
    Path((id, eid)): Path<(String, String)>,
    corps: Body,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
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

fn erreur_calcul(e: ErreurCalcul) -> Response {
    match e {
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
    }
}

fn position(v: Option<&Value>, nom: &str) -> Result<Point, Response> {
    let reel = |cle: &str| v.and_then(|l| l.get(cle)).and_then(Value::as_f64);
    match (reel("lat"), reel("lon")) {
        (Some(lat), Some(lon)) if en_france(Point::new(lat, lon)) => Ok(Point::new(lat, lon)),
        (Some(_), Some(_)) => Err(refus(
            "invalid_position",
            &format!("{nom} : position hors de France"),
        )),
        _ => Err(refus(
            "invalid_position",
            &format!("{nom} : lat et lon attendus"),
        )),
    }
}

fn preferences(o: &Map<String, Value>) -> Options {
    let vrai = |cle: &str| champ(o, cle) == Some(&Value::Bool(true));
    Options {
        exclure_peages: vrai("eviter_peages"),
        eviter_autoroutes: vrai("eviter_autoroutes"),
        eviter_ferries: vrai("eviter_ferries"),
        ..Options::default()
    }
}

pub async fn calculer_trajets(State(state): State<AppState>, p: Personne, corps: Body) -> Reponse {
    let o = decode(corps).await?;
    let depart = position(champ(&o, "depart"), "depart")?;
    let arrivee = position(champ(&o, "arrivee"), "arrivee")?;
    let cap = champ(&o, "depart")
        .and_then(|l| l["cap"].as_u64())
        .filter(|c| *c < 360)
        .map(|c| c as u16);
    let mut points = vec![depart, arrivee];
    let donne = |cle: &str| !champ(&o, cle).is_none_or(Value::is_null);
    if donne("etape") {
        points.insert(1, position(champ(&o, "etape"), "etape")?);
    }
    let options = Options {
        guidage: true,
        cap,
        ..preferences(&o)
    };
    let carburant = donne("carburant")
        .then(|| modele::lire_carburant(&o))
        .transpose()
        .map_err(|m| refus("invalid_fuel", &m))?;
    let conso_l_100 = donne("conso_l_100")
        .then(|| modele::lire_conso(&o))
        .transpose()
        .map_err(|m| refus("invalid_consumption", &m))?;
    let pool = state.pool();
    let vehicule = match vehicule_choisi(pool, &o, p.sub()).await?.flatten() {
        Some(id) => modele::vehicule(pool, &id, p.sub()).await.map_err(bd)?,
        None => None,
    };
    if !state.limiteur_calcul.allow(
        p.sub(),
        state.config().calculs_minute,
        Duration::from_secs(60),
    ) {
        return Err(trop_de_requetes());
    }
    let demande = calcul::Demande {
        points: &points,
        options,
        recalcul: champ(&o, "recalcul") == Some(&Value::Bool(true)),
        carburant,
        conso_l_100,
    };
    let resultat = calcul::trajets(&state, pool, demande, vehicule.as_ref())
        .await
        .map_err(erreur_calcul)?;
    Ok(write_json(StatusCode::OK, &resultat))
}

pub async fn carburant_du_trajet(
    State(state): State<AppState>,
    p: Personne,
    corps: Body,
) -> Reponse {
    let o = decode(corps).await?;
    let points = champ(&o, "geometrie")
        .and_then(Value::as_str)
        .and_then(crate::geo::decoder_polyline6)
        .filter(|l| l.len() > 1 && l.iter().all(|p| en_france(*p)))
        .ok_or_else(|| refus("invalid_geometry", "geometrie attendue en polyline6"))?;
    let carburant = champ(&o, "carburant")
        .and_then(Value::as_str)
        .filter(|c| CARBURANTS.contains(c))
        .ok_or_else(|| refus("invalid_fuel", "carburant inconnu"))?;
    if !state.limiteur_calcul.allow(
        p.sub(),
        state.config().calculs_minute,
        Duration::from_secs(60),
    ) {
        return Err(trop_de_requetes());
    }
    let lieux = calcul::stations_du_trajet(&state, carburant, points, &preferences(&o))
        .await
        .map_err(erreur_calcul)?;
    Ok(write_json(StatusCode::OK, &json!({"lieux": lieux})))
}

pub async fn calculer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Reponse {
    let pool = state.pool();
    let v = proprio(pool, &id, p.sub()).await?;
    if !state.limiteur_calcul.allow(
        p.sub(),
        state.config().calculs_minute,
        Duration::from_secs(60),
    ) {
        return Err(trop_de_requetes());
    }
    let etapes = modele::charger_etapes(pool, &v.id).await.map_err(bd)?;
    let resultat = calcul::calculer(&state, pool, &v, &etapes)
        .await
        .map_err(erreur_calcul)?;
    sqlx::query("UPDATE voyages SET calcul=$2, calcule_at=now() WHERE id=$1::uuid")
        .bind(&v.id)
        .bind(&resultat)
        .execute(pool)
        .await
        .map_err(bd)?;
    Ok(write_json(StatusCode::OK, &resultat))
}

pub async fn rechercher_hebergements(
    State(state): State<AppState>,
    p: Personne,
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
    if !state.limiteur_recherche.allow(
        p.sub(),
        state.config().requetes_minute,
        Duration::from_secs(60),
    ) {
        return Err(trop_de_requetes());
    }
    let pool = state.pool();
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

pub async fn lire_partage(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    Query(params): Query<Vec<(String, String)>>,
) -> Reponse {
    let sans = || write_err(StatusCode::NOT_FOUND, "no_share", "voyage non partagé");
    let message = params
        .iter()
        .find(|(k, _)| k == "message")
        .and_then(|(_, v)| v.trim().parse::<i64>().ok())
        .ok_or_else(sans)?;
    let pool = state.pool();
    let v = modele::voyage(pool, &id)
        .await
        .map_err(bd)?
        .ok_or_else(sans)?;
    let auteur = partage::auteur_du_partage(&state, message, p.sub(), &v.id)
        .await
        .map_err(|r| match r {
            partage::Refus::NonPartage => sans(),
            partage::Refus::Indisponible => write_err(
                StatusCode::BAD_GATEWAY,
                "estompe_unavailable",
                "La messagerie ne répond pas",
            ),
        })?;
    if auteur.sub != v.user_sub {
        return Err(sans());
    }
    let mut m = modele::voyage_json(pool, &v).await.map_err(bd)?;
    m.remove("vehicule_id");
    m.insert(
        "proprietaire".into(),
        json!({"id": v.user_sub, "pseudo": auteur.pseudo}),
    );
    m.insert("lecture_seule".into(), json!(true));
    Ok(write_json(StatusCode::OK, &Value::Object(m)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{
        config::Config,
        geo::{decoder_polyline6, distance_m, encoder_polyline6},
        reglages::Reglages,
        routes,
        testutil::{self, BasePostgres, Faux, faux},
    };
    use axum::{Router, body::to_bytes, http::Request};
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
        let mut l = lieux(corps);
        if corps["exclude_locations"].is_array() {
            let milieu = Point::new((l[0].0.lat + l[1].0.lat) / 2.0, l[0].0.lon + 0.2);
            l.insert(1, (milieu, false));
        }
        if l.iter().any(|(p, _)| p.lat >= 51.0) {
            return (
                400,
                json!({"error_code": 442, "error": "No path could be found"}),
            );
        }
        let exclure = corps["costing_options"]["auto"]["exclude_tolls"]
            .as_bool()
            .unwrap_or(false);
        if exclure && l.iter().any(|(p, _)| p.lat >= 50.0) {
            return (500, Value::Null);
        }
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
                {"toll": true, "speed_limit": 130, "begin_shape_index": 1, "end_shape_index": 2, "end_node": {"type": "toll_booth"}},
                {"toll": false, "begin_shape_index": 2, "end_shape_index": 3, "end_node": {"type": "street_intersection"}}
            ]
        })
    }

    fn autoroute_factice(corps: &Value) -> Value {
        let l = &corps["locations"][0];
        json!([{"edges": [{"correlated_lat": l["lat"], "correlated_lon": l["lon"], "distance": 3.0, "heading": 0.0,
            "edge": {"classification": {"classification": "motorway", "link": false}},
            "edge_info": {"speed_limit": 130}}]}])
    }

    struct Env {
        app: Router,
        state: AppState,
        pool: PgPool,
        valhalla: Faux,
        estompe: Faux,
        url: String,
        _faux: (Faux, Faux),
        _pg: BasePostgres,
    }

    fn faux_estompe(r: &testutil::Requete) -> (u16, Vec<u8>) {
        if r.entete("authorization") != "Bearer jeton-estompe" {
            return (401, vec![]);
        }
        let params: Vec<(&str, &str)> = r
            .query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .collect();
        let param = |k: &str| {
            params
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| *v)
                .unwrap_or_default()
        };
        let lecteur = param("lecteur");
        let auteur = match (r.chemin.as_str(), lecteur) {
            ("/internal/escale/partages/1", "sub-bob") => "alice",
            ("/internal/escale/partages/2", "sub-bob") => "bob",
            ("/internal/escale/partages/3", _) => return (500, vec![]),
            _ => return (404, vec![]),
        };
        (
            200,
            json!({"auteur": format!("sub-{auteur}"), "pseudo": auteur})
                .to_string()
                .into_bytes(),
        )
    }

    fn etat(e_url: &str, pool: PgPool, regler: impl FnOnce(&mut Config)) -> AppState {
        let mut cfg = Config::pour_tests(e_url);
        regler(&mut cfg);
        AppState::new(cfg, pool)
    }

    async fn env(peage: bool) -> Option<Env> {
        let gateway = testutil::faux_gateway().await;
        let aegis = testutil::faux_aegis(testutil::droits_par_defaut()).await;
        let estompe = faux(faux_estompe).await;
        let valhalla = faux(move |r| {
            let corps: Value = serde_json::from_slice(&r.corps).unwrap_or(Value::Null);
            match r.chemin.as_str() {
                "/route" => {
                    let (s, v) = route_factice(&corps, peage);
                    (s, v.to_string().into_bytes())
                }
                "/trace_attributes" => (200, peages_factices(&corps).to_string().into_bytes()),
                "/locate" => (200, autoroute_factice(&corps).to_string().into_bytes()),
                _ => (404, vec![]),
            }
        })
        .await;
        let (pg, url) = testutil::postgres().await?;
        let pool = PgPool::connect(&url).await.unwrap();
        crate::MIGRATIONS.run(&pool).await.unwrap();
        let (g, a, es, va) = (
            gateway.url.clone(),
            aegis.url.clone(),
            estompe.url.clone(),
            valhalla.url.clone(),
        );
        let state = etat(&url, pool.clone(), move |c| {
            c.gateway_url = g;
            c.aegis = Some((a.clone(), "jeton-aegis".into()));
            c.aegis_virage = Some((a, "jeton-virage".into()));
            c.estompe = Some((es, "jeton-estompe".into()));
            c.reglages = Reglages::depuis(|k| match k {
                "ESCALE_VALHALLA_URL" => Some(va.clone()),
                "ESCALE_METEO_URL" | "ESCALE_TRAFIC_URL" => Some(String::new()),
                _ => commun::env::reglage_du_depot(k).or(Some(String::new())),
            })
            .unwrap();
        });
        Some(Env {
            app: routes::routeur(state.clone()),
            state,
            pool,
            valhalla,
            estompe,
            url,
            _faux: (gateway, aegis),
            _pg: pg,
        })
    }

    impl Env {
        fn app_avec(&self, valhalla_url: &str) -> Router {
            let base = self.state.config().clone();
            let va = valhalla_url.to_string();
            routes::routeur(etat(&self.url, self.pool.clone(), move |c| {
                *c = base;
                c.reglages = Reglages::depuis(|k| match k {
                    "ESCALE_VALHALLA_URL" => Some(va.clone()),
                    "ESCALE_METEO_URL" => Some(String::new()),
                    _ => commun::env::reglage_du_depot(k).or(Some(String::new())),
                })
                .unwrap();
            }))
        }

        fn routes_valhalla(&self) -> Vec<Value> {
            self.valhalla
                .requetes()
                .into_iter()
                .filter(|r| r.chemin == "/route")
                .map(|r| serde_json::from_slice::<Value>(&r.corps).unwrap())
                .filter(|v| v["locations"][1]["heading"].is_null())
                .collect()
        }

        fn id_de(&self, nom: &str) -> String {
            format!("sub-{nom}")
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
    async fn droits_escale_et_virage_separes() {
        let Some(e) = env(false).await else { return };
        let trajet = json!({"depart": {"lat": nord(0.0), "lon": 3.0}, "arrivee": {"lat": nord(250.0), "lon": 3.0}});
        let lieux = format!("/lieux?genre=parking&lat={}&lon=3.0", nord(110.0));
        let virage = [
            ("POST", "/trajets", trajet),
            ("POST", "/trajets/carburant", json!({})),
            ("GET", "/alertes?bbox=2.5,46.0,3.0,46.5", Value::Null),
            ("GET", lieux.as_str(), Value::Null),
            ("GET", "/meteo?lat=46.0&lon=3.0", Value::Null),
            ("GET", "/recherche?q=super+u", Value::Null),
            ("GET", "/virage/invitation", Value::Null),
            ("GET", "/carte-routiere", Value::Null),
            ("GET", "/carte-routiere/1/2/818660", Value::Null),
        ];
        for (methode, chemin, corps) in virage {
            let (s, r) = appel(&e, "voyageur", methode, chemin, corps.clone()).await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{chemin}");
            assert_eq!(r["message"], "permission virage:access requise");
            let (s, _) = appel(&e, "pilote", methode, chemin, corps).await;
            assert_ne!(s, StatusCode::FORBIDDEN, "{chemin}");
        }
        let (s, r) = appel(&e, "pilote", "GET", "/voyages", Value::Null).await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        assert_eq!(r["message"], "permission escale:access requise");
        ok(&e, "voyageur", "GET", "/voyages", Value::Null).await;
        for (qui, acces) in [("voyageur", true), ("pilote", false)] {
            let moi = ok(&e, qui, "GET", "/me", Value::Null).await;
            assert_eq!(moi["permissions"]["access"], acces);
        }
    }

    #[tokio::test]
    async fn crud_reserve_au_proprietaire() {
        let Some(e) = env(false).await else { return };
        let (s, v) = appel(&e, "personne", "GET", "/voyages", Value::Null).await;
        assert_eq!(
            (s, v["error"].as_str()),
            (StatusCode::FORBIDDEN, Some("forbidden"))
        );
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
            liste[0]["lieux"],
            v["etapes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["nom"].clone())
                .filter(|nom| nom != "")
                .collect::<Value>()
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

        let alice = e.id_de("alice");
        sqlx::query("INSERT INTO voyages (user_sub, titre) SELECT $1, 'v' || g FROM generate_series(1, 100) g")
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
                j["carburant"]["source"].as_str(),
                j["carburant"]["par_defaut"].as_bool(),
                j["sans_peage"].clone()
            ),
            (Some("aucun"), Some("aucune"), Some(true), Value::Null)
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
        assert_eq!(liste[0]["resume"]["apercu"], v["calcul"]["apercu"]);
        assert_eq!(
            liste[0]["resume"]["fin_at"],
            v["calcul"]["jours"][0]["arrivee"]["heure"]
        );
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
        for _ in 0..10 {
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

    fn maj_recente() -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now() - chrono::Duration::days(2)
    }

    fn lambert_nord(km: f64) -> f64 {
        let (mut bas, mut haut) = (6_000_000.0, 7_200_000.0);
        for _ in 0..60 {
            let milieu = (bas + haut) / 2.0;
            if crate::geo::depuis_lambert93(700_000.0, milieu).lat < nord(km) {
                bas = milieu;
            } else {
                haut = milieu;
            }
        }
        bas
    }

    async fn faux_trafic(bornes: &[(u16, f64)], etats: &[(&str, &str)]) -> Faux {
        let bornes: String = bornes
            .iter()
            .flat_map(|(pr, km)| {
                ['D', 'G'].map(|cote| {
                    format!(
                        "01/01/2026;N0009;3;N;{pr};0;0;700000,0;{};0;{cote}\n",
                        lambert_nord(*km)
                    )
                })
            })
            .collect();
        let quand = chrono::Utc::now().to_rfc3339();
        let sites: String = etats
            .iter()
            .map(|(id, etat)| {
                format!(
                    r#"<m><measurementSiteReference id="{id}"/><measurementTimeDefault>{quand}</measurementTimeDefault><trafficStatusValue>{etat}</trafficStatusValue></m>"#
                )
            })
            .collect();
        faux(move |r| {
            let corps = match r.chemin.as_str() {
                "/bornes" => bornes.clone(),
                "/QTV-DIR/refDir.csv" => String::new(),
                "/TRAFICOLOR-DIR/" => r#"<a href="Centre/">Centre</a>"#.into(),
                "/TRAFICOLOR-DIR/Centre/" => r#"<a href="etats.xml">etats</a>"#.into(),
                "/TRAFICOLOR-DIR/Centre/etats.xml" => format!("<d>{sites}</d>"),
                _ => return (404, vec![]),
            };
            (200, corps.into_bytes())
        })
        .await
    }

    fn avec_trafic(e: &Env, trafic: &Faux) -> axum::Router {
        let (base, url) = (e.state.config().clone(), trafic.url.clone());
        routes::routeur(etat(&e.url, e.pool.clone(), move |c| {
            *c = base;
            c.reglages.trafic_url = format!("{url}/");
            c.reglages.reperes_url = format!("{url}/bornes");
            c.reglages.prives = true;
        }))
    }

    async fn serveur_de_donnees() -> Faux {
        let carburants = json!([
            {"id": 1, "geom": {"lat": nord(111.0), "lon": 3.0}, "gazole_prix": 1.8, "gazole_maj": maj_recente().to_rfc3339()},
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
        let radars = format!(
            "Num\u{e9}ro de radar;Type de radar;Date de mise en service;VMA ;Latitude; Longitude\n4248;ETF;14/01/2006 00:00;130;+{};+3.0000\n9002;ETF;14/01/2006 00:00;130;+40.1;+3.0\n",
            nord(200.0)
        );
        let radars: Vec<u8> = radars.chars().map(|c| c as u8).collect();
        let bornes = format!(
            "nom_enseigne,nom_station,adresse_station,id_pdc_itinerance,puissance_nominale,prise_type_ef,prise_type_2,prise_type_combo_ccs,prise_type_chademo,gratuit,condition_acces,station_deux_roues,consolidated_longitude,consolidated_latitude\n\
             Rapide,Aire,\"A75, Aire\",P1,150000,false,true,TRUE,false,False,Accès libre,false,3.0,{0}\n\
             Rapide,Aire,\"A75, Aire\",P1,150000,false,true,TRUE,false,False,Accès libre,false,3.0,{0}\n\
             Rapide,Aire,\"A75, Aire\",P2,22,false,true,false,false,False,Accès libre,false,3.0,{0}\n\
             Privée,Garage,,P3,22,false,true,false,false,,Accès réservé,false,3.0,{0}\n",
            nord(201.0)
        );
        let parkings = format!(
            "id;nom;adresse;type_usagers;gratuit;nb_places;hauteur_max;Xlong;Ylat;tarif_1h\r\nP-1;Gare;1 rue;tous;0;222;190;3.0;{0};2.50\r\nP-2;Privé;;abonnés;0;11;200;3.0;{0};\r\n",
            nord(202.0)
        );
        faux(move |r| match r.chemin.as_str() {
            "/radars" => (
                200,
                json!({"resources": [{
                    "type": "main",
                    "format": "csv",
                    "created_at": "2025-12-30T13:42:47",
                    "url": format!("http://{}/radars.csv", r.entete("host")),
                }]})
                .to_string()
                .into_bytes(),
            ),
            "/radars.csv" => (200, radars.clone()),
            "/fiches/4248" => (
                200,
                json!({
                    "radardirection": "Sud vers Nord",
                    "radargeolocalisation": format!("POINT (3.0 {})", nord(200.0)),
                })
                .to_string()
                .into_bytes(),
            ),
            "/bornes" => (200, bornes.clone().into_bytes()),
            "/parkings" => (200, parkings.clone().into_bytes()),
            "/enseignes" => (
                200,
                b"id_station_officiel,nom_normalise\n1,Avia\n99,Esso\n".to_vec(),
            ),
            "/bison" => (200, crate::import::bison_factice().into_bytes()),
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
                "ESCALE_CARBURANTS_URL" => format!("{base}{carburants}"),
                "ESCALE_DATATOURISME_URL" => format!("{base}/hebergements"),
                "ESCALE_PEAGES_GARES_URL" => format!("{base}/gares"),
                "ESCALE_PEAGES_TARIFS_URL" => format!("{base}/tarifs"),
                "ESCALE_BISON_FUTE_URL" => format!("{base}/bison"),
                "ESCALE_RADARS_URL" => format!("{base}/radars"),
                "ESCALE_RADARS_FICHES_URL" => format!("{base}/fiches"),
                "GEOPF_URL" => base.to_string(),
                "ESCALE_BORNES_URL" => format!("{base}/bornes"),
                "ESCALE_PARKINGS_URL" => format!("{base}/parkings"),
                "ESCALE_ENSEIGNES_URL" => format!("{base}/enseignes"),
                _ => return commun::env::reglage_du_depot(k).or(Some(String::new())),
            })
        })
        .unwrap();
        r.prives = true;
        r
    }

    async fn importer(e: &Env, donnees: &Faux) {
        import::Planificateur::new(
            e.state.clone(),
            Arc::new(reglages_imports(&donnees.url, "/carburants")),
        )
        .passage(&import::SOURCES)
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
                ("bison_fute".to_string(), 3, String::new(), true),
                ("bornes".to_string(), 1, String::new(), true),
                ("carburants".to_string(), 3, String::new(), true),
                ("datatourisme".to_string(), 3, String::new(), true),
                ("enseignes".to_string(), 2, String::new(), true),
                ("parkings".to_string(), 1, String::new(), true),
                ("peages_gares".to_string(), 3, String::new(), true),
                ("peages_tarifs".to_string(), 2, String::new(), true),
                ("radars".to_string(), 1, String::new(), true),
            ]
        );
        let prix: Vec<(i64, Option<i32>, Option<String>)> =
            sqlx::query_as("SELECT id, gazole, to_char(prix_maj_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') FROM voyage_stations ORDER BY id")
                .fetch_all(&e.pool)
                .await
                .unwrap();
        assert_eq!(
            prix[0],
            (
                1,
                Some(1800),
                Some(maj_recente().format("%Y-%m-%d").to_string())
            )
        );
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
        .passage(&import::SOURCES)
        .await;
        let (n, erreur): (i64, String) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM voyage_stations), erreur FROM voyage_imports WHERE source='carburants'",
        )
        .fetch_one(&e.pool)
        .await
        .unwrap();
        assert_eq!(n, 3, "un import raté garde les anciennes données");
        assert!(erreur.contains("illisible"), "{erreur}");
        sqlx::query(
            "INSERT INTO alerte_zones (id, longueur_m, cap, geometrie, lat_min, lon_min, lat_max, lon_max)
             SELECT 'autre' || n, longueur_m, cap, geometrie, lat_min, lon_min, lat_max, lon_max
             FROM alerte_zones, generate_series(1, 3) n",
        )
        .execute(&e.pool)
        .await
        .unwrap();
        sqlx::query("UPDATE voyage_imports SET reussi_at = now() - interval '8 days', essai_at = now() - interval '8 days' WHERE source='radars'")
            .execute(&e.pool)
            .await
            .unwrap();
        importer(&e, &donnees).await;
        let (n, erreur): (i64, String) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM alerte_zones), erreur FROM voyage_imports WHERE source='radars'",
        )
        .fetch_one(&e.pool)
        .await
        .unwrap();
        assert_eq!(n, 4, "une liste amputée garde les zones en place");
        assert!(erreur.contains("1 radars"), "{erreur}");
    }

    #[tokio::test]
    async fn alertes_et_lieux_autour_de_soi() {
        let Some(e) = env(false).await else { return };
        let bbox = format!("/alertes?bbox=2.5,{},3.5,{}", nord(150.0), nord(300.0));
        let v = ok(&e, "alice", "GET", &bbox, Value::Null).await;
        assert_eq!(v["features"], json!([]));
        for source in ["zones", "incidents", "trafic"] {
            assert_eq!(v["sources"][source]["etat"], "absente", "{v}");
        }
        assert_eq!(v["sources"]["trafic"]["active"], false);

        let donnees = serveur_de_donnees().await;
        importer(&e, &donnees).await;
        let trafic = faux_trafic(
            &[
                (1, 200.5),
                (2, 201.6),
                (3, 250.0),
                (4, 250.5),
                (50, 400.0),
                (51, 401.0),
            ],
            &[
                ("03N0009T001_02D", "congested"),
                ("03N0009T002_00D", "unknown"),
                ("03N0009T050_00D", "congested"),
            ],
        )
        .await;
        let app = avec_trafic(&e, &trafic);
        let (s, v) = appel_sur(&app, "alice", "GET", &bbox, Value::Null).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        for source in ["zones", "incidents", "trafic"] {
            assert_eq!(v["sources"][source]["etat"], "fraiche", "{v}");
        }
        let genres: Vec<&str> = v["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["properties"]["genre"].as_str().unwrap())
            .collect();
        assert_eq!(genres, ["zone_danger", "accident", "bouchon"]);
        let bouchon = &v["features"][2]["properties"];
        assert_eq!(
            (bouchon["retard_s"].as_i64(), bouchon["cap"].as_i64()),
            (Some(114), Some(0))
        );
        let zone = &v["features"][0];
        let sommets: Vec<Point> = zone["geometry"]["coordinates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| Point::new(c[1].as_f64().unwrap(), c[0].as_f64().unwrap()))
            .collect();
        let trace = crate::geo::Trace::new(sommets.clone());
        let radar = Point::new(nord(200.0), 3.0);
        let (m, ecart) = trace.projeter(radar);
        assert!(proche(trace.longueur_m(), 4000.0, 5.0) && ecart < 2.0);
        assert!((m / 4000.0 - 0.5).abs() > 0.09, "radar au centre : {m}");
        assert!(sommets.iter().all(|s| distance_m(*s, radar) > 500.0));
        assert!(!v.to_string().contains("4248"));
        assert_eq!(
            zone["properties"]["cap"], 0,
            "sens lu sur la carte officielle"
        );
        let appels = trafic.appels();
        appel_sur(&app, "alice", "GET", &bbox, Value::Null).await;
        assert_eq!(trafic.appels(), appels, "trafic gardé deux minutes");
        let en_panne = avec_trafic(&e, &faux(|_| (500, vec![])).await);
        let (_, v) = appel_sur(&en_panne, "alice", "GET", &bbox, Value::Null).await;
        assert_eq!(
            v["sources"]["trafic"],
            json!({"etat": "absente", "active": true})
        );
        assert_eq!(v["features"].as_array().unwrap().len(), 2);

        let v = ok(
            &e,
            "alice",
            "GET",
            "/alertes?bbox=4.0,45.65,4.88,46.0",
            Value::Null,
        )
        .await;
        let limitation = v["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["properties"]["genre"] == "limitation")
            .expect("limitation dont le début est hors du rectangle");
        assert_eq!(limitation["properties"]["kmh"], 70);
        assert_eq!(limitation["geometry"]["type"], "LineString");

        let meteo = faux(|r| {
            assert_eq!(r.query, "latitude=45.7&longitude=4.9&current=precipitation");
            (
                200,
                json!({"current": {"precipitation": 0.4}})
                    .to_string()
                    .into_bytes(),
            )
        })
        .await;
        let (base, url) = (e.state.config().clone(), meteo.url.clone());
        let sous_la_pluie = routes::routeur(etat(&e.url, e.pool.clone(), move |c| {
            *c = base;
            c.reglages.meteo_url = url;
        }));
        for lieu in ["lat=45.7252&lon=4.9231", "lat=45.7411&lon=4.8999"] {
            let chemin = format!("/meteo?{lieu}");
            let (_, v) = appel_sur(&sous_la_pluie, "alice", "GET", &chemin, Value::Null).await;
            assert_eq!(v, json!({"pluie": true}));
        }
        assert_eq!(meteo.appels(), 1, "météo gardée dix minutes");
        let v = ok(&e, "alice", "GET", "/meteo?lat=45.7&lon=4.9", Value::Null).await;
        assert_eq!(v, json!({"pluie": null}));

        let photon = faux(|r| {
            assert!(r.query.starts_with(
                "q=super+u+%26+co&lang=fr&countrycode=FR&limit=20&osm_tag=%21highway&"
            ));
            assert!(
                r.query
                    .ends_with("&lat=48.39&lon=-4.49&bbox=-4.8963%2C48.1202%2C-4.0837%2C48.6598")
            );
            (200, b"{\"features\": []}".to_vec())
        })
        .await;
        let (base, url) = (e.state.config().clone(), photon.url.clone());
        let avec_photon = routes::routeur(etat(&e.url, e.pool.clone(), move |c| {
            *c = base;
            c.reglages.photon_url = url;
        }));
        let cherche = "/recherche?q=super+u+%26+co&lat=48.39&lon=-4.49&rayon_km=30";
        let r = appel_sur(&avec_photon, "alice", "GET", cherche, Value::Null).await;
        assert_eq!(r, (StatusCode::OK, json!({"features": []})));
        for (requete, statut, code) in [
            ("lat=48.39&lon=-4.49", 400, "invalid_query"),
            ("q=ikea&lat=48.39", 400, "invalid_position"),
            ("q=ikea&lat=10&lon=10", 400, "invalid_position"),
            ("q=ikea&rayon_km=0", 400, "invalid_position"),
            ("q=ikea", 502, "search_unavailable"),
        ] {
            let chemin = format!("/recherche?{requete}");
            let (s, r) = appel(&e, "alice", "GET", &chemin, Value::Null).await;
            assert_eq!(
                (s.as_u16(), &r["error"]),
                (statut, &json!(code)),
                "{requete}"
            );
        }

        for mauvaise in ["", "?bbox=1,2,3", "?bbox=2,45,5,46", "?bbox=3,46,2,45"] {
            let (s, r) = appel(
                &e,
                "alice",
                "GET",
                &format!("/alertes{mauvaise}"),
                Value::Null,
            )
            .await;
            assert_eq!(
                (s, r["error"].as_str()),
                (StatusCode::BAD_REQUEST, Some("invalid_bbox")),
                "{mauvaise}"
            );
        }

        let autour = |genre: &str| {
            format!(
                "/lieux?genre={genre}&lat={}&lon=3.0&rayon_km=50",
                nord(200.0)
            )
        };
        let v = ok(&e, "alice", "GET", &autour("recharge"), Value::Null).await;
        assert_eq!(v["lieux"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(v["lieux"][0]["nom"], "Rapide");
        assert_eq!(
            v["lieux"][0]["details"],
            json!({"prises": 2, "puissance_kw": 150, "types": ["type_2", "ccs"], "gratuit": false})
        );
        let v = ok(&e, "alice", "GET", &autour("parking"), Value::Null).await;
        assert_eq!(
            v["lieux"][0]["details"],
            json!({"places": 222, "hauteur_cm": 190, "gratuit": false, "tarif_1h_cents": 250})
        );
        let v = ok(
            &e,
            "alice",
            "GET",
            &format!("/lieux?genre=carburant&lat={}&lon=3.0", nord(110.0)),
            Value::Null,
        )
        .await;
        assert_eq!(v["lieux"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(
            v["lieux"][0]["details"]["prix_mil"],
            json!({"gazole": 1800})
        );
        assert_eq!(v["lieux"][0]["nom"], "Avia");
        assert_eq!(
            v["lieux"][0]["details"]["prix_majs"]["gazole"],
            v["lieux"][0]["details"]["prix_maj_at"]
        );
        assert!(
            v["lieux"][0]["details"]["prix_maj_at"]
                .as_str()
                .unwrap()
                .ends_with('Z')
        );
        for mauvais in ["genre=police&lat=46&lon=3", "genre=parking&lat=20&lon=3"] {
            let (s, _) = appel(
                &e,
                "alice",
                "GET",
                &format!("/lieux?{mauvais}"),
                Value::Null,
            )
            .await;
            assert_eq!(s, StatusCode::BAD_REQUEST);
        }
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
        let avant = e.routes_valhalla().len();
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
        let routes = e.routes_valhalla().split_off(avant);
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
        let routes = e.routes_valhalla().split_off(avant);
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
            json!({"vehicule_id": null}),
        )
        .await;
        let c = calcul(&e, &id).await;
        let j0 = &c["jours"][0];
        let carb = &j0["carburant"];
        assert_eq!(
            (carb["par_defaut"].as_bool(), carb["conso_l_100"].as_f64()),
            (Some(true), Some(6.5))
        );
        let attendu = j0["distance_m"].as_f64().unwrap() / 1000.0 * 6.5 / 100.0 * 200.0;
        assert!(
            proche(carb["montant_cents"].as_f64().unwrap(), attendu, 1.0),
            "{carb}"
        );
        assert_eq!(j0["pleins"].as_array().unwrap().len(), 0);
        ok(
            &e,
            "alice",
            "PATCH",
            &format!("/voyages/{id}"),
            json!({"vehicule_id": veh["id"]}),
        )
        .await;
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

    #[tokio::test]
    async fn trajets_rapide_et_sans_peage() {
        let Some(e) = env(true).await else { return };
        let donnees = serveur_de_donnees().await;
        importer(&e, &donnees).await;
        let lieu = |km: f64| json!({"lat": nord(km), "lon": 3.0});
        let demande = |km: f64| json!({"depart": lieu(0.0), "arrivee": lieu(km)});
        let mut avec_cap = demande(250.0);
        avec_cap["depart"]["cap"] = json!(359);
        let avant = e.routes_valhalla().len();
        let r = ok(&e, "alice", "POST", "/trajets", avec_cap).await;
        for envoye in e.routes_valhalla().split_off(avant) {
            assert_eq!(envoye["directions_type"], "instructions");
            assert_eq!(envoye["turn_lanes"], true);
            assert_eq!(envoye["locations"][0]["heading"], 359);
            assert_eq!(envoye["locations"][1]["heading"], Value::Null);
        }
        let t = r["trajets"].as_array().unwrap();
        assert_eq!(
            t.iter().map(|x| x["type"].as_str()).collect::<Vec<_>>(),
            [Some("rapide"), Some("sans_peage")]
        );
        assert_eq!(
            (&t[0]["peage"]["statut"], &t[0]["peage"]["montant_cents"]),
            (&json!("exact"), &json!(2000))
        );
        assert_eq!(t[1]["peage"]["montant_cents"], 0);
        assert!(t[1]["duree_s"].as_i64() > t[0]["duree_s"].as_i64());
        assert_eq!(t[0]["routes"], json!(["A75"]));
        assert_eq!(t[0]["radars"], 1);
        assert_eq!(t[0]["carburant"]["par_defaut"], true);
        let points = decoder_polyline6(t[0]["geometrie"].as_str().unwrap()).unwrap();
        assert!(proche(points[0].lat, nord(0.0), 1e-5));
        assert!(proche(points.last().unwrap().lat, nord(250.0), 1e-5));
        let manoeuvres = t[0]["manoeuvres"].as_array().unwrap();
        assert_eq!(manoeuvres.len(), 25);
        assert_eq!(manoeuvres[1]["debut"], 1);
        assert_eq!(manoeuvres[1]["rue"], "A75");
        assert_eq!(
            (&manoeuvres[1]["numero"], &manoeuvres[1]["voies"]),
            (&json!(""), &json!([]))
        );
        for x in t {
            assert_eq!(
                x["total_cents"].as_i64().unwrap(),
                x["peage"]["montant_cents"].as_i64().unwrap()
                    + x["carburant"]["montant_cents"].as_i64().unwrap()
            );
        }
        let enregistres: i64 = sqlx::query_scalar("SELECT count(*) FROM voyages")
            .fetch_one(&e.pool)
            .await
            .unwrap();
        assert_eq!(enregistres, 0);

        let mut recalcul = demande(250.0);
        recalcul["recalcul"] = json!(true);
        let avant = e.routes_valhalla().len();
        let r = ok(&e, "alice", "POST", "/trajets", recalcul).await;
        assert_eq!(e.routes_valhalla().len(), avant + 1, "un seul calcul");
        let seul = r["trajets"].as_array().unwrap();
        assert_eq!((seul.len(), &seul[0]["type"]), (1, &json!("rapide")));
        assert_eq!(seul[0]["geometrie"], t[0]["geometrie"]);
        assert_eq!(seul[0]["radars"], Value::Null);

        let veh = ok(
            &e,
            "alice",
            "POST",
            "/voyages/vehicules",
            json!({"nom": "Break", "carburant": "gazole", "conso_l_100": 6.0, "autonomie_km": 900}),
        )
        .await;
        let mut avec = demande(250.0);
        avec["vehicule_id"] = veh["id"].clone();
        let r = ok(&e, "alice", "POST", "/trajets", avec.clone()).await;
        assert_eq!(r["trajets"][0]["carburant"]["conso_l_100"], 6.0);
        assert_eq!(r["trajets"][0]["carburant"]["par_defaut"], false);

        avec["carburant"] = json!("e85");
        avec["conso_l_100"] = json!(8.5);
        let r = ok(&e, "alice", "POST", "/trajets", avec.clone()).await;
        let c = &r["trajets"][0]["carburant"];
        assert_eq!(
            (&c["carburant"], &c["conso_l_100"], &c["par_defaut"]),
            (&json!("e85"), &json!(8.5), &json!(false)),
            "les valeurs envoyées passent avant le véhicule"
        );

        let refus = async |qui: &str, corps: Value| {
            let (s, v) = appel(&e, qui, "POST", "/trajets", corps).await;
            (
                s.as_u16(),
                v["error"].as_str().unwrap_or_default().to_string(),
            )
        };
        let attendu = |s: u16, code: &str| (s, code.to_string());
        assert_eq!(
            refus("bob", avec).await,
            attendu(400, "invalid_vehicle"),
            "véhicule d'un autre compte"
        );
        for (cle, valeur, code) in [
            ("carburant", json!("kerosene"), "invalid_fuel"),
            ("conso_l_100", json!(0), "invalid_consumption"),
            ("conso_l_100", json!("6"), "invalid_consumption"),
        ] {
            let mut corps = demande(250.0);
            corps[cle] = valeur;
            assert_eq!(refus("alice", corps).await, attendu(400, code));
        }
        assert_eq!(
            refus("alice", json!({"depart": lieu(0.0)})).await,
            attendu(400, "invalid_position")
        );
        assert_eq!(
            refus(
                "alice",
                json!({"depart": lieu(0.0), "arrivee": {"lat": 40.0, "lon": 3.0}})
            )
            .await,
            attendu(400, "invalid_position")
        );
        assert_eq!(
            refus("alice", demande(900.0)).await,
            attendu(422, "no_route")
        );
        assert_eq!(refus("personne", demande(250.0)).await.0, 403);
    }

    #[tokio::test]
    async fn trajet_sans_bouchon_et_limites() {
        let Some(e) = env(true).await else { return };
        let trafic = faux_trafic(
            &[(1, 100.0), (2, 101.0), (3, 103.0), (4, 104.0)],
            &[
                ("03N0009T001_00D", "congested"),
                ("03N0009T002_05D", "congested"),
                ("03N0009T003_05D", "freeFlow"),
                ("03N0009T001_00G", "congested"),
            ],
        )
        .await;
        let app = avec_trafic(&e, &trafic);
        let lieu = |km: f64| json!({"lat": nord(km), "lon": 3.0});
        let demande = json!({"depart": lieu(0.0), "arrivee": lieu(250.0)});
        let (s, r) = appel_sur(&app, "alice", "POST", "/trajets", demande.clone()).await;
        assert_eq!(s, StatusCode::OK, "{r}");
        let t = r["trajets"].as_array().unwrap();
        assert_eq!(
            t.iter()
                .map(|x| (x["type"].as_str().unwrap(), x["retard_s"].as_i64().unwrap()))
                .collect::<Vec<_>>(),
            [("rapide", 312), ("sans_bouchon", 0), ("sans_peage", 312)]
        );
        assert_eq!(t[0]["fermeture"], false);
        for (x, suivi_m) in t.iter().zip([4000, 0, 4000]) {
            assert_eq!(
                x["trafic"],
                json!({"etat": "fraiche", "active": true, "verifie_m": suivi_m})
            );
        }
        assert_eq!(
            t[0]["limites"].as_array().unwrap()[..3],
            [
                json!([0, null, false]),
                json!([1, 130, false]),
                json!([2, null, false])
            ]
        );
        let mut recalcul = demande.clone();
        recalcul["recalcul"] = json!(true);
        let (_, r) = appel_sur(&app, "alice", "POST", "/trajets", recalcul).await;
        assert_eq!(r["trajets"].as_array().unwrap().len(), 1);
        assert_eq!(r["trajets"][0]["type"], "sans_bouchon");

        let exclus = &e.routes_valhalla()[1]["exclude_locations"];
        for p in exclus.as_array().unwrap() {
            let lat = p["lat"].as_f64().unwrap();
            assert!(lat > nord(100.0) && lat < nord(103.1) && p["lon"] == 3.0);
        }

        let mut sans_peage = demande.clone();
        sans_peage["eviter_peages"] = json!(true);
        sans_peage["eviter_autoroutes"] = json!(true);
        sans_peage["etape"] = lieu(50.0);
        let avant = e.routes_valhalla().len();
        let (_, r) = appel_sur(&app, "alice", "POST", "/trajets", sans_peage).await;
        assert_eq!(r["trajets"][0]["type"], "sans_peage");
        assert_eq!(r["trajets"][0]["peage"]["montant_cents"], 0);
        for envoye in &e.routes_valhalla()[avant..] {
            assert_eq!(envoye["costing_options"]["auto"]["exclude_tolls"], true);
            assert_eq!(envoye["costing_options"]["auto"]["use_highways"], 0.0);
            assert_eq!(envoye["costing_options"]["auto"]["use_ferry"], 0.5);
            assert_eq!(envoye["locations"][1]["lat"], nord(50.0));
        }
        let r = ok(&e, "alice", "POST", "/trajets", demande.clone()).await;
        assert_eq!(
            r["trajets"].as_array().unwrap().len(),
            2,
            "sans source de trafic"
        );
        assert_eq!(
            r["trajets"][0]["trafic"],
            json!({"etat": "absente", "active": false, "verifie_m": 0})
        );

        let ligne = encoder_polyline6(&[220.0, 222.0].map(|k| Point::new(nord(k), 3.0)));
        for geometrie in [Some(ligne), None] {
            sqlx::query("DELETE FROM alerte_incidents")
                .execute(&e.pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO alerte_incidents (id, genre, titre, lat, lon, debut_at, geometrie)
                 VALUES ('f', 'fermeture', 'Route fermée', $1, 3.0, now() - interval '1 hour', $2)",
            )
            .bind(nord(220.0))
            .bind(geometrie)
            .execute(&e.pool)
            .await
            .unwrap();
            let avant = e.routes_valhalla().len();
            let r = ok(&e, "alice", "POST", "/trajets", demande.clone()).await;
            assert_eq!(
                r["trajets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| (x["type"].as_str().unwrap(), x["fermeture"] == true))
                    .collect::<Vec<_>>(),
                [
                    ("rapide", true),
                    ("sans_bouchon", false),
                    ("sans_peage", true)
                ]
            );
            assert_eq!(r["trajets"][0]["retard_s"], 0);
            let exclus = &e.routes_valhalla()[avant + 1]["exclude_locations"][0];
            let lat = exclus["lat"].as_f64().unwrap();
            assert!(lat > nord(219.9) && lat < nord(222.1), "{exclus}");
        }
    }

    #[tokio::test]
    async fn sans_peage_en_panne_garde_le_rapide() {
        let Some(e) = env(true).await else { return };
        let lieu = |km: f64| json!({"lat": nord(km), "lon": 3.0});
        let demande = json!({"depart": lieu(0.0), "arrivee": lieu(800.0)});
        let r = ok(&e, "alice", "POST", "/trajets", demande).await;
        let t = r["trajets"].as_array().unwrap();
        assert_eq!((t.len(), &t[0]["type"]), (1, &json!("rapide")));
        assert_eq!(e.routes_valhalla().len(), 2);
    }

    #[tokio::test]
    async fn stations_reparties_selon_les_preferences() {
        let Some(e) = env(false).await else { return };
        let loin = (0..25_i64).map(|i| (100 + i, 590.0 + i as f64 / 10.0, 1500));
        for (id, km, prix) in [(1, 40.0, 1900), (2, 45.0, 1950), (3, 250.0, 1800)]
            .into_iter()
            .chain(loin)
        {
            sqlx::query(
                "INSERT INTO voyage_stations (id, adresse, cp, ville, lat, lon, e10, prix_maj_at)
                 VALUES ($1, 'Rue', '03000', 'Moulins', $2, 3.001, $3, now())",
            )
            .bind(id)
            .bind(nord(km))
            .bind(prix)
            .execute(&e.pool)
            .await
            .unwrap();
        }
        let trace: Vec<Point> = (0..=600)
            .map(|k| Point::new(nord(f64::from(k)), 3.0))
            .collect();
        let mut corps = json!({"geometrie": encoder_polyline6(&trace), "carburant": "e10"});
        let r = ok(&e, "alice", "POST", "/trajets/carburant", corps.clone()).await;
        let l = r["lieux"].as_array().unwrap();
        assert_eq!(l.len(), 6);
        let ids: Vec<&str> = l.iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert!(ids.contains(&"1") && ids.contains(&"3"), "{ids:?}");
        assert!(l.is_sorted_by_key(|x| x["prix_mil"].as_i64()));
        let auto = |r: &Value| r["costing_options"]["auto"].clone();
        assert!(
            e.routes_valhalla()
                .iter()
                .all(|r| auto(r)["exclude_tolls"] == false && auto(r)["use_highways"] == 1.0)
        );
        let avant = e.routes_valhalla().len();
        for cle in ["eviter_peages", "eviter_autoroutes", "eviter_ferries"] {
            corps[cle] = json!(true);
        }
        ok(&e, "alice", "POST", "/trajets/carburant", corps).await;
        let envoyes = e.routes_valhalla().split_off(avant);
        assert!(!envoyes.is_empty());
        for r in &envoyes {
            assert_eq!(auto(r)["exclude_tolls"], true);
            assert_eq!(auto(r)["use_highways"], 0.0);
            assert_eq!(auto(r)["use_ferry"], 0.0);
        }
    }

    #[tokio::test]
    async fn stations_du_trajet_par_prix() {
        let Some(e) = env(false).await else { return };
        for (id, km, lon, prix) in [
            (1_i64, 60.0, 3.001, 1800),
            (2, 120.0, 3.01, 1700),
            (3, 130.0, 3.2, 1000),
        ] {
            sqlx::query(
                "INSERT INTO voyage_stations (id, adresse, cp, ville, lat, lon, e10, prix_maj_at, majs)
                 VALUES ($1, 'Rue', '03000', 'Moulins', $2, $3, $4, now(), jsonb_build_object('e10', '2026-12-2' || $1))",
            )
            .bind(id)
            .bind(nord(km))
            .bind(lon)
            .bind(prix)
            .execute(&e.pool)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO station_enseignes (id, nom) VALUES (2, 'Avia')")
            .execute(&e.pool)
            .await
            .unwrap();
        let trace: Vec<Point> = (0..=250)
            .map(|k| Point::new(nord(f64::from(k)), 3.0))
            .collect();
        let corps = |carburant: &str| json!({"geometrie": encoder_polyline6(&trace), "carburant": carburant});
        let r = ok(&e, "alice", "POST", "/trajets/carburant", corps("e10")).await;
        let l = r["lieux"].as_array().unwrap();
        assert_eq!(
            l.iter()
                .map(|x| (x["id"].as_str().unwrap(), x["prix_mil"].as_i64().unwrap()))
                .collect::<Vec<_>>(),
            [("2", 1700), ("1", 1800)]
        );
        assert_eq!(
            l.iter()
                .map(|x| (
                    x["nom"].as_str().unwrap(),
                    x["prix_maj_at"].as_str().unwrap()
                ))
                .collect::<Vec<_>>(),
            [("Avia", "2026-12-22"), ("", "2026-12-21")]
        );
        assert!(proche(
            l[0]["distance_m"].as_f64().unwrap(),
            120_000.0,
            200.0
        ));
        assert!(l[0]["detour_s"].as_i64().unwrap() < 60);
        for (corps, code) in [
            (corps("eau"), "invalid_fuel"),
            (json!({"carburant": "e10"}), "invalid_geometry"),
        ] {
            let (s, r) = appel(&e, "alice", "POST", "/trajets/carburant", corps).await;
            assert_eq!((s.as_u16(), r["error"].as_str()), (400, Some(code)));
        }
    }

    #[tokio::test]
    async fn trajet_unique_sans_peage() {
        let Some(e) = env(false).await else { return };
        let r = ok(
            &e,
            "alice",
            "POST",
            "/trajets",
            json!({"depart": {"lat": nord(0.0), "lon": 3.0}, "arrivee": {"lat": nord(50.0), "lon": 3.0}}),
        )
        .await;
        assert_eq!(r["trajets"].as_array().unwrap().len(), 1);
        assert_eq!(e.routes_valhalla().len(), 1);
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
        let chemin = |m: i64| format!("/voyages/partages/{id}?message={m}");
        let (s, p) = appel(&e, "bob", "GET", &chemin(1), Value::Null).await;
        assert_eq!(s, StatusCode::OK, "{p}");
        assert_eq!(
            p["proprietaire"],
            json!({"id": "sub-alice", "pseudo": "alice"})
        );
        assert_eq!(
            (p["lecture_seule"].as_bool(), p.get("vehicule_id")),
            (Some(true), None)
        );
        assert_eq!(p["titre"], "Été");
        assert_eq!(p["etapes"].as_array().unwrap().len(), 2);
        assert!(p["calcul"]["jours"].is_array());
        let demande = e.estompe.requetes().into_iter().last().unwrap();
        assert_eq!(demande.chemin, "/internal/escale/partages/1");
        assert_eq!(demande.query, format!("lecteur=sub-bob&voyage={id}"));
        for (qui, chemin) in [
            ("carole", chemin(1)),
            ("bob", chemin(2)),
            ("bob", chemin(4)),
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
        let (s, r) = appel(&e, "bob", "GET", &chemin(3), Value::Null).await;
        assert_eq!(
            (s, r["error"].as_str()),
            (StatusCode::BAD_GATEWAY, Some("estompe_unavailable"))
        );
        let sans_estompe = {
            let base = e.state.config().clone();
            routes::routeur(etat(&e.url, e.pool.clone(), move |c| {
                *c = base;
                c.estompe = None;
            }))
        };
        let (s, _) = appel_sur(&sans_estompe, "bob", "GET", &chemin(1), Value::Null).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }
}
