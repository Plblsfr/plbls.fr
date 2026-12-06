use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value, json};

const CORPS_MAX: usize = 1 << 20;

pub fn write_json(status: StatusCode, value: &Value) -> Response {
    (
        status,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        format!("{value}\n"),
    )
        .into_response()
}

pub fn write_err(status: StatusCode, code: &str, message: &str) -> Response {
    write_json(status, &json!({ "error": code, "message": message }))
}

pub fn champ<'a>(objet: &'a Map<String, Value>, nom: &str) -> Option<&'a Value> {
    objet
        .iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case(nom))
        .map(|(_, v)| v)
}

pub async fn decode(body: Body) -> Result<Map<String, Value>, Response> {
    let invalide = || write_err(StatusCode::BAD_REQUEST, "bad_request", "JSON invalide");
    let octets = to_bytes(body, CORPS_MAX).await.map_err(|_| invalide())?;
    let premier = serde_json::Deserializer::from_slice(&octets)
        .into_iter::<Value>()
        .next()
        .and_then(Result::ok);
    match premier {
        Some(Value::Object(m)) => Ok(m),
        Some(Value::Null) => Ok(Map::new()),
        _ => Err(invalide()),
    }
}

pub fn bd(e: sqlx::Error) -> Response {
    tracing::warn!("base : {e}");
    write_err(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "erreur interne",
    )
}

pub fn non_trouve(message: &str) -> Response {
    write_err(StatusCode::NOT_FOUND, "not_found", message)
}

pub fn sans_contenu() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

pub fn uuid_valide(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

pub fn nom_propre(s: &str, max: usize) -> Option<String> {
    let s = s.trim();
    let n = s.chars().count();
    (1..=max)
        .contains(&n)
        .then_some(s)
        .filter(|s| !s.chars().any(char::is_control))
        .map(str::to_string)
}

pub fn rfc3339(s: &str) -> String {
    match s.split_once('.') {
        Some((debut, fraction)) => match fraction.trim_end_matches('0') {
            "" => format!("{debut}Z"),
            f => format!("{debut}.{f}Z"),
        },
        None => format!("{s}Z"),
    }
}

pub fn horodatage(colonne: &str) -> String {
    format!("to_char({colonne} AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US')")
}

#[derive(Default)]
struct Coups {
    coups: HashMap<String, Vec<Instant>>,
    balayage: Option<Instant>,
}

#[derive(Default)]
pub struct RateLimiter(Mutex<Coups>);

impl RateLimiter {
    pub fn allow(&self, cle: &str, max: usize, fenetre: Duration) -> bool {
        let maintenant = Instant::now();
        let mut etat = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let depuis = |t: Instant| maintenant.saturating_duration_since(t);
        if etat.balayage.is_none_or(|b| depuis(b) >= fenetre) {
            etat.coups
                .retain(|_, hs| hs.last().is_some_and(|t| depuis(*t) < fenetre));
            etat.balayage = Some(maintenant);
        }
        let coups = etat.coups.entry(cle.to_string()).or_default();
        coups.retain(|t| depuis(*t) < fenetre);
        if coups.len() >= max {
            return false;
        }
        coups.push(maintenant);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utilitaires() {
        assert!(uuid_valide("0b5e6c1e-1111-4222-8333-444455556666"));
        assert!(!uuid_valide("0b5e6c1e"));
        assert_eq!(nom_propre("  Été  ", 120).as_deref(), Some("Été"));
        assert_eq!(nom_propre("", 120), None);
        assert_eq!(
            rfc3339("2027-07-14T06:00:00.500000"),
            "2027-07-14T06:00:00.5Z"
        );
        assert_eq!(
            rfc3339("2027-07-14T06:00:00.000000"),
            "2027-07-14T06:00:00Z"
        );
        let l = RateLimiter::default();
        assert!(l.allow("a", 1, Duration::from_secs(60)));
        assert!(!l.allow("a", 1, Duration::from_secs(60)));
        assert!(l.allow("b", 1, Duration::from_secs(60)));
    }
}
