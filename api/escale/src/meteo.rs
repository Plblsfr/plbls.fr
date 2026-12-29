use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{Query, State},
    http::StatusCode,
};
use serde_json::{Value, json};

use crate::{
    alertes::{Params, Reponse, limiter, param},
    etat::AppState,
    garde::Personne,
    geo::{Point, en_france},
    import::lire_borne,
    outils::{write_err, write_json},
};

const VALIDITE: Duration = Duration::from_secs(600);
const REPONSE_MAX: usize = 64 << 10;
const CASES_MAX: usize = 1000;

type Case = (i32, i32);

pub struct Meteo {
    url: String,
    http: reqwest::Client,
    cases: Mutex<HashMap<Case, (Instant, bool)>>,
}

fn case(p: Point) -> Case {
    ((p.lat * 10.0).round() as i32, (p.lon * 10.0).round() as i32)
}

fn lire(v: &Value) -> Option<bool> {
    Some(v["current"]["precipitation"].as_f64()? > 0.0)
}

impl Meteo {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            http: commun::http::client(Duration::from_secs(10)),
            cases: Mutex::default(),
        }
    }

    pub async fn pluie(&self, p: Point) -> Option<bool> {
        if self.url.is_empty() {
            return None;
        }
        let cle = case(p);
        let connue = self
            .cases
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&cle)
            .copied();
        if let Some((lu, pluie)) = connue
            && lu.elapsed() < VALIDITE
        {
            return Some(pluie);
        }
        let reponse = self
            .http
            .get(format!(
                "{}/v1/forecast?latitude={:.1}&longitude={:.1}&current=precipitation",
                self.url,
                f64::from(cle.0) / 10.0,
                f64::from(cle.1) / 10.0
            ))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let octets = lire_borne(reponse, REPONSE_MAX).await?;
        let pluie = lire(&serde_json::from_slice(&octets).ok()?)?;
        let mut cases = self.cases.lock().unwrap_or_else(|e| e.into_inner());
        if cases.len() >= CASES_MAX {
            cases.retain(|_, (lu, _)| lu.elapsed() < VALIDITE);
        }
        cases.insert(cle, (Instant::now(), pluie));
        Some(pluie)
    }
}

pub async fn pluie(State(state): State<AppState>, p: Personne, Query(params): Params) -> Reponse {
    let reel = |nom: &str| param(&params, nom).and_then(|v| v.parse::<f64>().ok());
    let position = reel("lat")
        .zip(reel("lon"))
        .map(|(lat, lon)| Point::new(lat, lon))
        .filter(|p| en_france(*p))
        .ok_or_else(|| {
            write_err(
                StatusCode::BAD_REQUEST,
                "invalid_position",
                "lat et lon attendus, en France",
            )
        })?;
    limiter(
        &state.limiteur_recherche,
        &p,
        state.config().requetes_minute,
    )?;
    Ok(write_json(
        StatusCode::OK,
        &json!({"pluie": state.meteo.pluie(position).await}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pluie_lue_et_position_arrondie() {
        let v = |mm: f64| json!({"current": {"interval": 900, "precipitation": mm}});
        assert_eq!(lire(&v(0.0)), Some(false));
        assert_eq!(lire(&v(0.3)), Some(true));
        assert_eq!(lire(&json!({"error": true})), None);
        assert_eq!(case(Point::new(48.8566, 2.3522)), (489, 24));
    }
}
