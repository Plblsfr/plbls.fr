use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::StatusCode,
};
use serde_json::Value;

use crate::{
    alertes::{Params, Reponse, limiter, param},
    etat::AppState,
    garde::Personne,
    geo::{Point, Trace, en_france},
    import::lire_borne,
    outils::{write_err, write_json},
};

const RECHERCHES_PAR_MINUTE: usize = 120;
const TEXTE_MAX: usize = 200;
const REPONSE_MAX: usize = 1 << 20;
const ECARTES: [&str; 14] = [
    "highway",
    "public_transport",
    "place",
    "boundary",
    "landuse",
    "emergency",
    "information",
    "railway:platform",
    "railway:stop",
    "railway:tram_stop",
    "shop:gas",
    "amenity:charging_station",
    "amenity:bicycle_rental",
    "amenity:bicycle_parking",
];

pub struct Photon {
    url: String,
    http: reqwest::Client,
}

impl Photon {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            http: commun::http::client(Duration::from_secs(5)),
        }
    }

    async fn chercher(
        &self,
        texte: &str,
        autour: Option<Point>,
        rayon_km: Option<f64>,
    ) -> Option<Value> {
        let mut champs: Vec<(&str, String)> = [
            ("q", texte),
            ("lang", "fr"),
            ("countrycode", "FR"),
            ("limit", "20"),
        ]
        .map(|(k, v)| (k, v.to_string()))
        .to_vec();
        champs.extend(ECARTES.map(|t| ("osm_tag", format!("!{t}"))));
        if let Some(p) = autour {
            champs.extend([("lat", p.lat.to_string()), ("lon", p.lon.to_string())]);
            if let Some(r) = rayon_km {
                let (so, ne) = Trace::new(vec![p]).bbox(r * 1000.0);
                champs.push((
                    "bbox",
                    format!("{:.4},{:.4},{:.4},{:.4}", so.lon, so.lat, ne.lon, ne.lat),
                ));
            }
        }
        let url = reqwest::Url::parse_with_params(&format!("{}/api", self.url), &champs).ok()?;
        let reponse = self
            .http
            .get(url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        serde_json::from_slice(&lire_borne(reponse, REPONSE_MAX).await?).ok()
    }
}

pub async fn chercher(
    State(state): State<AppState>,
    p: Personne,
    Query(params): Params,
) -> Reponse {
    let refus = |code: &str, m: &str| write_err(StatusCode::BAD_REQUEST, code, m);
    let reel = |nom: &str| param(&params, nom).map(|v| v.parse::<f64>().ok());
    let texte = param(&params, "q")
        .filter(|q| !q.is_empty() && q.chars().count() <= TEXTE_MAX)
        .ok_or_else(|| refus("invalid_query", "q attendu, 200 caractères au plus"))?;
    let autour = match (reel("lat"), reel("lon")) {
        (None, None) => None,
        (lat, lon) => Some(
            lat.flatten()
                .zip(lon.flatten())
                .map(|(lat, lon)| Point::new(lat, lon))
                .filter(|p| en_france(*p))
                .ok_or_else(|| refus("invalid_position", "lat et lon attendus, en France"))?,
        ),
    };
    let rayon = match reel("rayon_km") {
        None => None,
        Some(r) => Some(
            r.filter(|r| (1.0..=200.0).contains(r))
                .ok_or_else(|| refus("invalid_position", "rayon_km : de 1 à 200"))?,
        ),
    };
    limiter(&state.limiteur_photon, &p, RECHERCHES_PAR_MINUTE)?;
    let trouves = state
        .photon
        .chercher(texte, autour, rayon)
        .await
        .ok_or_else(|| {
            write_err(
                StatusCode::BAD_GATEWAY,
                "search_unavailable",
                "recherche de lieux indisponible",
            )
        })?;
    Ok(write_json(StatusCode::OK, &trouves))
}
