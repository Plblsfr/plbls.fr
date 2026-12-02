use std::collections::HashSet;

use chrono::{DateTime, Datelike, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};

type Periode<Tz> = fn(&DateTime<Tz>) -> (i32, u32, u32, u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retention {
    #[serde(rename = "hourly", default)]
    pub horaire: u32,
    #[serde(rename = "daily", default)]
    pub quotidien: u32,
    #[serde(rename = "weekly", default)]
    pub hebdomadaire: u32,
    #[serde(rename = "monthly", default)]
    pub mensuel: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tri {
    pub garder: Vec<String>,
    pub supprimer: Vec<String>,
}

pub fn appliquer<Tz: TimeZone>(
    politique: &Retention,
    instantanes: &[(String, DateTime<Utc>)],
    fuseau: &Tz,
) -> Tri {
    let mut tries: Vec<&(String, DateTime<Utc>)> = instantanes.iter().collect();
    tries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    let mut gardes: HashSet<&str> = HashSet::new();
    if let Some((id, _)) = tries.first() {
        gardes.insert(id);
    }
    let regles: [(u32, Periode<Tz>); 4] = [
        (politique.horaire, |d| {
            (d.year(), d.month(), d.day(), d.hour())
        }),
        (politique.quotidien, |d| (d.year(), d.month(), d.day(), 0)),
        (politique.hebdomadaire, |d| {
            let s = d.iso_week();
            (s.year(), s.week(), 0, 0)
        }),
        (politique.mensuel, |d| (d.year(), d.month(), 0, 0)),
    ];
    for (nombre, cle) in regles {
        let mut vus = 0;
        let mut derniere = None;
        for (id, date) in &tries {
            if vus >= nombre {
                break;
            }
            let k = cle(&date.with_timezone(fuseau));
            if derniere != Some(k) {
                derniere = Some(k);
                vus += 1;
                gardes.insert(id);
            }
        }
    }
    let (garder, supprimer): (Vec<String>, Vec<String>) = tries
        .iter()
        .map(|(id, _)| id.clone())
        .partition(|id| gardes.contains(id.as_str()));
    Tri { garder, supprimer }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, FixedOffset};

    fn r(horaire: u32, quotidien: u32, hebdomadaire: u32, mensuel: u32) -> Retention {
        Retention {
            horaire,
            quotidien,
            hebdomadaire,
            mensuel,
        }
    }

    fn serie(depart: &str, pas: Duration, n: usize) -> Vec<(String, DateTime<Utc>)> {
        let d0 = DateTime::parse_from_rfc3339(depart)
            .unwrap()
            .with_timezone(&Utc);
        (0..n)
            .map(|i| {
                let d = d0 + pas * i as i32;
                (d.format("%Y%m%dT%H%M%SZ").to_string(), d)
            })
            .collect()
    }

    fn utc() -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }

    #[test]
    fn tout_a_zero_garde_le_plus_recent() {
        let s = serie("2026-01-01T00:00:00Z", Duration::hours(1), 10);
        let t = appliquer(&r(0, 0, 0, 0), &s, &utc());
        assert_eq!(t.garder, vec!["20260101T090000Z"]);
        assert_eq!(t.supprimer.len(), 9);
        assert_eq!(t.supprimer[0], "20260101T080000Z");
        assert_eq!(appliquer(&r(3, 3, 3, 3), &[], &utc()), Tri::default());
    }

    #[test]
    fn horaire() {
        let s = serie("2026-01-01T00:00:00Z", Duration::minutes(20), 12);
        let t = appliquer(&r(2, 0, 0, 0), &s, &utc());
        assert_eq!(t.garder, vec!["20260101T034000Z", "20260101T024000Z"]);
        assert_eq!(t.supprimer.len(), 10);
    }

    #[test]
    fn quotidien_en_heure_locale() {
        let s = serie("2026-01-01T20:00:00Z", Duration::hours(2), 6);
        let t = appliquer(&r(0, 5, 0, 0), &s, &utc());
        assert_eq!(t.garder, vec!["20260102T060000Z", "20260101T220000Z"]);
        let paris = FixedOffset::east_opt(3600).unwrap();
        let t = appliquer(&r(0, 5, 0, 0), &s, &paris);
        assert_eq!(t.garder, vec!["20260102T060000Z", "20260101T220000Z"]);
        let plus3 = FixedOffset::east_opt(3 * 3600).unwrap();
        let t = appliquer(&r(0, 5, 0, 0), &s, &plus3);
        assert_eq!(t.garder, vec!["20260102T060000Z", "20260101T200000Z"]);
    }

    #[test]
    fn hebdomadaire_iso() {
        let s = serie("2026-01-01T12:00:00Z", Duration::days(1), 15);
        let t = appliquer(&r(0, 0, 3, 0), &s, &utc());
        assert_eq!(
            t.garder,
            vec!["20260115T120000Z", "20260111T120000Z", "20260104T120000Z"]
        );
        let s = serie("2025-12-28T12:00:00Z", Duration::days(1), 2);
        let t = appliquer(&r(0, 0, 5, 0), &s, &utc());
        assert_eq!(t.garder.len(), 2);
    }

    #[test]
    fn mensuel() {
        let s = serie("2026-01-15T00:00:00Z", Duration::days(10), 10);
        let t = appliquer(&r(0, 0, 0, 2), &s, &utc());
        assert_eq!(t.garder, vec!["20260415T000000Z", "20260326T000000Z"]);
        assert_eq!(t.supprimer.len(), 8);
    }

    #[test]
    fn regles_qui_se_chevauchent() {
        let s = serie("2026-01-01T00:00:00Z", Duration::hours(6), 4 * 40);
        let t = appliquer(&r(4, 7, 4, 3), &s, &utc());
        let mut attendus: Vec<String> = Vec::new();
        for id in [
            "20260209T180000Z",
            "20260209T120000Z",
            "20260209T060000Z",
            "20260209T000000Z",
            "20260208T180000Z",
            "20260207T180000Z",
            "20260206T180000Z",
            "20260205T180000Z",
            "20260204T180000Z",
            "20260203T180000Z",
            "20260201T180000Z",
            "20260125T180000Z",
            "20260131T180000Z",
        ] {
            attendus.push(id.to_string());
        }
        let mut garder = t.garder.clone();
        garder.sort();
        attendus.sort();
        assert_eq!(garder, attendus);
        assert_eq!(t.garder.len() + t.supprimer.len(), 160);
    }

    #[test]
    fn json() {
        let p: Retention =
            serde_json::from_str(r#"{"hourly":1,"daily":7,"weekly":4,"monthly":6}"#).unwrap();
        assert_eq!(p, r(1, 7, 4, 6));
        assert_eq!(
            serde_json::from_str::<Retention>("{}").unwrap(),
            r(0, 0, 0, 0)
        );
        assert!(serde_json::from_str::<Retention>(r#"{"yearly":1}"#).is_err());
    }
}
