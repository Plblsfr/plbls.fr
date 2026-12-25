use std::{sync::Arc, time::Duration};

use axum::{
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    carburant::{CARBURANTS, FRAICHEUR_JOURS},
    etat::AppState,
    garde::Personne,
    geo::{Point, Trace, decoder_polyline6, distance_m, en_france},
    import::{self, Source},
    outils::{RateLimiter, bd, horodatage, rfc3339, write_err, write_json},
    trafic::{Etat, traverse},
};

const COTE_MAX: f64 = 1.5;
const ALERTES_MAX: usize = 3000;
const LIEUX_MAX: i64 = 60;
pub const REQUETES_PAR_MINUTE: usize = 60;
const MARGE_LIGNES: f64 = 0.2;
const DOUBLON_M: f64 = 500.0;

pub type Reponse = Result<Response, Response>;
pub type Params = Query<Vec<(String, String)>>;

pub fn param<'a>(params: &'a [(String, String)], nom: &str) -> Option<&'a str> {
    params.iter().find(|(k, _)| k == nom).map(|(_, v)| v.trim())
}

pub fn limiter(limiteur: &RateLimiter, p: &Personne, par_minute: usize) -> Result<(), Response> {
    if limiteur.allow(p.sub(), par_minute, Duration::from_secs(60)) {
        return Ok(());
    }
    let mut r = write_err(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_requests",
        "trop de requêtes",
    );
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    Err(r)
}

pub fn lire_bbox(texte: &str) -> Option<(Point, Point)> {
    let n: Vec<f64> = texte
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
        .collect::<Option<_>>()?;
    let [ouest, sud, est, nord] = n[..] else {
        return None;
    };
    let (so, ne) = (Point::new(sud, ouest), Point::new(nord, est));
    let cotes = [nord - sud, est - ouest];
    let borne = |p: Point| (-90.0..=90.0).contains(&p.lat) && (-180.0..=180.0).contains(&p.lon);
    (borne(so) && borne(ne) && cotes.iter().all(|c| *c > 0.0 && *c <= COTE_MAX)).then_some((so, ne))
}

fn dehors(lon: f64, lat: f64, so: Point, ne: Point) -> bool {
    lat < so.lat || lat > ne.lat || lon < so.lon || lon > ne.lon
}

fn touche(alerte: &Value, so: Point, ne: Point) -> bool {
    let c = &alerte["geometry"]["coordinates"];
    let dedans = |p: &Value| match (p[0].as_f64(), p[1].as_f64()) {
        (Some(lon), Some(lat)) => !dehors(lon, lat, so, ne),
        _ => false,
    };
    match c.as_array() {
        Some(l) if l.first().is_some_and(Value::is_array) => l.iter().any(dedans),
        _ => dedans(c),
    }
}

fn depart(alerte: &Value) -> Option<Point> {
    let c = &alerte["geometry"]["coordinates"];
    let p = if c[0].is_array() { &c[0] } else { c };
    Some(Point::new(p[1].as_f64()?, p[0].as_f64()?))
}

fn fusionner(
    mut incidents: Vec<Value>,
    trafic: &[Arc<Vec<Value>>],
    so: Point,
    ne: Point,
) -> Vec<Value> {
    let connus: Vec<(Point, Value)> = incidents
        .iter()
        .filter_map(|i| Some((depart(i)?, i["properties"]["genre"].clone())))
        .collect();
    let mut vus = std::collections::HashSet::new();
    for t in trafic.iter().flat_map(|l| l.iter()) {
        if !touche(t, so, ne) || !vus.insert(t["properties"]["id"].to_string()) {
            continue;
        }
        let doublon = depart(t).is_some_and(|p| {
            connus.iter().any(|(q, genre)| {
                *genre == t["properties"]["genre"] && distance_m(p, *q) < DOUBLON_M
            })
        });
        if !doublon {
            incidents.push(t.clone());
        }
    }
    incidents
}

type LigneZone = (String, i32, Option<i16>, String);

async fn lire_zones(pool: &PgPool, so: Point, ne: Point) -> Result<Vec<LigneZone>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, longueur_m, cap, geometrie FROM alerte_zones
         WHERE lat_max >= $1 AND lat_min <= $2 AND lon_max >= $3 AND lon_min <= $4 ORDER BY id",
    )
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .fetch_all(pool)
    .await
}

pub async fn compter_zones(pool: &PgPool, route: &Trace) -> Result<usize, sqlx::Error> {
    let (so, ne) = route.bbox(0.0);
    let zones = lire_zones(pool, so, ne).await?;
    Ok(zones
        .iter()
        .filter(|(_, _, cap, geometrie)| {
            decoder_polyline6(geometrie)
                .is_some_and(|points| traverse(&Trace::new(points), *cap, route))
        })
        .count())
}

async fn zones(pool: &PgPool, so: Point, ne: Point) -> Result<Vec<Value>, sqlx::Error> {
    Ok(lire_zones(pool, so, ne)
        .await?
        .into_iter()
        .filter_map(|(id, longueur, cap, geometrie)| {
            Some(json!({
                "type": "Feature",
                "geometry": ligne(&geometrie)?,
                "properties": {"id": format!("z-{id}"), "genre": "zone_danger", "titre": "Zone de danger",
                    "longueur_m": longueur, "cap": cap, "source": "zones"},
            }))
        })
        .collect())
}

fn ligne(geometrie: &str) -> Option<Value> {
    let points: Vec<[f64; 2]> = decoder_polyline6(geometrie)?
        .iter()
        .map(|p| [p.lon, p.lat])
        .collect();
    Some(json!({"type": "LineString", "coordinates": points}))
}

async fn incidents(pool: &PgPool, so: Point, ne: Point) -> Result<Vec<Value>, sqlx::Error> {
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id, genre, titre, route, lat, lon, cap, longueur_m, {}, {}, kmh, geometrie FROM alerte_incidents,
            LATERAL (SELECT CASE WHEN geometrie IS NULL THEN 0 ELSE {MARGE_LIGNES} END AS marge) m
         WHERE lat BETWEEN $1 - marge AND $2 + marge AND lon BETWEEN $3 - marge AND $4 + marge
           AND debut_at <= now() AND (fin_at IS NULL OR fin_at > now()) ORDER BY id",
        horodatage("debut_at"),
        horodatage("fin_at")
    )))
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .fetch_all(pool)
    .await?;
    lignes
        .iter()
        .map(|r| {
            let (lat, lon): (f64, f64) = (r.try_get(4)?, r.try_get(5)?);
            let geometrie = r
                .try_get::<Option<String>, _>(11)?
                .and_then(|g| ligne(&g))
                .unwrap_or_else(|| json!({"type": "Point", "coordinates": [lon, lat]}));
            Ok(json!({
                "type": "Feature",
                "geometry": geometrie,
                "properties": {
                    "id": format!("b-{}", r.try_get::<String, _>(0)?),
                    "genre": r.try_get::<String, _>(1)?,
                    "titre": r.try_get::<String, _>(2)?,
                    "route": r.try_get::<String, _>(3)?,
                    "cap": r.try_get::<Option<i16>, _>(6)?,
                    "longueur_m": r.try_get::<Option<i32>, _>(7)?,
                    "debut_at": rfc3339(&r.try_get::<String, _>(8)?),
                    "fin_at": r.try_get::<Option<String>, _>(9)?.map(|t| rfc3339(&t)),
                    "kmh": r.try_get::<Option<i16>, _>(10)?,
                    "source": "bison_fute",
                },
            }))
        })
        .collect()
}

pub async fn fermetures(pool: &PgPool) -> Result<Vec<Value>, sqlx::Error> {
    let mut liste = incidents(pool, Point::new(-90.0, -180.0), Point::new(90.0, 180.0)).await?;
    liste.retain(|i| i["properties"]["genre"] == "fermeture");
    Ok(liste)
}

pub async fn lister(State(state): State<AppState>, p: Personne, Query(params): Params) -> Reponse {
    let Some((so, ne)) = param(&params, "bbox").and_then(lire_bbox) else {
        return Err(write_err(
            StatusCode::BAD_REQUEST,
            "invalid_bbox",
            "bbox attendue : ouest,sud,est,nord, 1,5° de côté au plus",
        ));
    };
    limiter(&state.limiteur_recherche, &p, REQUETES_PAR_MINUTE)?;
    let pool = state.pool();
    let avec_trafic = param(&params, "trafic") != Some("non");
    let (etat_trafic, trafic) = if avec_trafic {
        state.trafic.dans(so, ne).await
    } else {
        (Etat::Absent, Vec::new())
    };
    let mut alertes = zones(pool, so, ne).await.map_err(bd)?;
    let routiers = incidents(pool, so, ne).await.map_err(bd)?;
    alertes.extend(fusionner(routiers, &trafic, so, ne));
    alertes.truncate(ALERTES_MAX);
    let reglages = &state.config().reglages;
    let mut sources = serde_json::Map::new();
    for (nom, source) in [("zones", Source::Radars), ("incidents", Source::BisonFute)] {
        let (e, maj) = import::fraicheur(pool, source, reglages)
            .await
            .map_err(bd)?;
        sources.insert(nom.into(), json!({"etat": e.code(), "maj_at": maj}));
    }
    sources.insert(
        "trafic".into(),
        json!({"etat": etat_trafic.code(), "active": avec_trafic && state.trafic.actif()}),
    );
    Ok(write_json(
        StatusCode::OK,
        &json!({"type": "FeatureCollection", "features": alertes, "sources": sources}),
    ))
}

pub async fn lieux(State(state): State<AppState>, p: Personne, Query(params): Params) -> Reponse {
    let refus = |code: &str, m: &str| write_err(StatusCode::BAD_REQUEST, code, m);
    let reel = |nom: &str| param(&params, nom).and_then(|v| v.parse::<f64>().ok());
    let position = reel("lat")
        .zip(reel("lon"))
        .map(|(lat, lon)| Point::new(lat, lon))
        .filter(|p| en_france(*p))
        .ok_or_else(|| refus("invalid_position", "lat et lon attendus, en France"))?;
    let rayon = match param(&params, "rayon_km") {
        None | Some("") => 10.0,
        Some(_) => reel("rayon_km")
            .filter(|r| (1.0..=50.0).contains(r))
            .ok_or_else(|| refus("invalid_position", "rayon_km : de 1 à 50"))?,
    };
    let (genre, source) = match param(&params, "genre") {
        Some("carburant") => ("carburant", Source::Carburants),
        Some("recharge") => ("recharge", Source::Bornes),
        Some("parking") => ("parking", Source::Parkings),
        _ => {
            return Err(refus(
                "invalid_kind",
                "genre : carburant, recharge ou parking",
            ));
        }
    };
    limiter(&state.limiteur_recherche, &p, REQUETES_PAR_MINUTE)?;
    let pool = state.pool();
    let table = if genre == "carburant" {
        let prix: Vec<String> = CARBURANTS.iter().map(|c| format!("'{c}', {c}")).collect();
        format!(
            "(SELECT 'carburant' AS genre, id::text AS id, coalesce(e.nom, '') AS nom, trim(adresse || ', ' || cp || ' ' || ville, ', ') AS adresse,
                lat, lon, jsonb_build_object('prix_mil', jsonb_strip_nulls(jsonb_build_object({})), 'prix_maj_at', {}, 'prix_majs', majs) AS details
              FROM voyage_stations LEFT JOIN station_enseignes e USING (id) WHERE prix_maj_at > now() - make_interval(days => {FRAICHEUR_JOURS})) l",
            prix.join(", "),
            horodatage("prix_maj_at"),
        )
    } else {
        "lieux_proches l".into()
    };
    let (so, ne) = Trace::new(vec![position]).bbox(rayon * 1000.0);
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id, nom, adresse, lat, lon, details, d FROM (
            SELECT *, 2 * 6371008.8 * asin(least(1, sqrt(power(sin(radians(lat - $1) / 2), 2)
                + cos(radians($1)) * cos(radians(lat)) * power(sin(radians(lon - $2) / 2), 2)))) AS d
            FROM {table} WHERE genre = $3 AND lat BETWEEN $4 AND $5 AND lon BETWEEN $6 AND $7) x
         WHERE d <= $8 ORDER BY d, id LIMIT {LIEUX_MAX}"
    )))
    .bind(position.lat)
    .bind(position.lon)
    .bind(genre)
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .bind(rayon * 1000.0)
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let liste = lignes
        .iter()
        .map(|r| {
            let mut details: Value = r.try_get(5)?;
            if let Some(maj) = details.get("prix_maj_at").and_then(Value::as_str) {
                details["prix_maj_at"] = json!(rfc3339(maj));
            }
            Ok(json!({
                "id": r.try_get::<String, _>(0)?,
                "nom": r.try_get::<String, _>(1)?,
                "adresse": r.try_get::<String, _>(2)?,
                "lat": r.try_get::<f64, _>(3)?,
                "lon": r.try_get::<f64, _>(4)?,
                "distance_m": r.try_get::<f64, _>(6)?.round() as i64,
                "details": details,
            }))
        })
        .collect::<Result<Vec<Value>, sqlx::Error>>()
        .map_err(bd)?;
    let maj = import::maj(pool, &[source]).await.map_err(bd)?;
    Ok(write_json(
        StatusCode::OK,
        &json!({"genre": genre, "maj_at": maj, "lieux": liste}),
    ))
}
