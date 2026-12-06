use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    geo::{Point, Trace},
    modele::Hebergement,
};

pub const RESULTATS_MAX: i64 = 100;

pub async fn rechercher(pool: &PgPool, p: Point, rayon_km: f64) -> Result<Vec<Value>, sqlx::Error> {
    let (so, ne) = Trace::new(vec![p]).bbox(rayon_km * 1000.0);
    let lignes = sqlx::query(
        "SELECT id, nom, categorie, adresse, commune, lat, lon, site_web, telephone, d FROM (
            SELECT *, 2 * 6371.0088 * asin(least(1, sqrt(power(sin(radians(lat - $1) / 2), 2)
                + cos(radians($1)) * cos(radians(lat)) * power(sin(radians(lon - $2) / 2), 2)))) AS d
            FROM voyage_hebergements WHERE lat BETWEEN $3 AND $4 AND lon BETWEEN $5 AND $6) h
         WHERE d <= $7 ORDER BY d, nom LIMIT $8",
    )
    .bind(p.lat)
    .bind(p.lon)
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .bind(rayon_km)
    .bind(RESULTATS_MAX)
    .fetch_all(pool)
    .await?;
    lignes
        .iter()
        .map(|r| {
            Ok(json!({
                "id": r.try_get::<String, _>(0)?,
                "nom": r.try_get::<String, _>(1)?,
                "categorie": r.try_get::<String, _>(2)?,
                "adresse": r.try_get::<String, _>(3)?,
                "commune": r.try_get::<String, _>(4)?,
                "lat": r.try_get::<f64, _>(5)?,
                "lon": r.try_get::<f64, _>(6)?,
                "site_web": r.try_get::<String, _>(7)?,
                "telephone": r.try_get::<String, _>(8)?,
                "distance_km": (r.try_get::<f64, _>(9)? * 10.0).round() / 10.0,
            }))
        })
        .collect()
}

pub async fn par_id(pool: &PgPool, id: &str) -> Result<Option<(Hebergement, Point)>, sqlx::Error> {
    let r = sqlx::query("SELECT id, nom, site_web, lat, lon FROM voyage_hebergements WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some(r) = r else { return Ok(None) };
    Ok(Some((
        Hebergement {
            id: r.try_get(0)?,
            nom: r.try_get(1)?,
            site_web: r.try_get(2)?,
        },
        Point::new(r.try_get(3)?, r.try_get(4)?),
    )))
}
