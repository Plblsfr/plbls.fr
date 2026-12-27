use std::collections::{HashMap, HashSet};

use axum::{
    body::Bytes,
    extract::{Query, State},
    response::Response,
};
use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    etat::AppState,
    http::{bd, invalide, ok, sans_contenu},
};

pub const CONSERVATION_JOURS: i32 = 30;
const DISQUES_MAX: usize = 32;
const TEXTE_MAX: usize = 64;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Mesure {
    horodatage: DateTime<FixedOffset>,
    pi: Pi,
    disques: Vec<Disque>,
    volume: Volume,
    onduleur: Onduleur,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pi {
    #[serde(deserialize_with = "Option::deserialize")]
    temperature_c: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    bridage: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    charge_cpu: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    ram_utilisee_pct: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize", rename = "uptimeS")]
    uptime: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Disque {
    nom: String,
    #[serde(deserialize_with = "Option::deserialize")]
    temperature_c: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    smart_ok: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    secteurs_reallouees: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    secteurs_en_attente: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Volume {
    #[serde(deserialize_with = "Option::deserialize")]
    total_octets: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    libre_octets: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    erreurs_btrfs: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Onduleur {
    #[serde(deserialize_with = "Option::deserialize")]
    etat: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    batterie_pct: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize", rename = "autonomieS")]
    autonomie: Option<i64>,
}

fn borne(champ: &str, valeur: Option<f64>, min: f64, max: f64) -> Result<(), String> {
    match valeur {
        Some(v) if !(min..=max).contains(&v) => Err(format!("{champ} : entre {min} et {max}")),
        _ => Ok(()),
    }
}

fn positif(champ: &str, valeur: Option<i64>) -> Result<(), String> {
    match valeur {
        Some(v) if v < 0 => Err(format!("{champ} : positif ou nul")),
        _ => Ok(()),
    }
}

fn texte(champ: &str, valeur: &str) -> Result<(), String> {
    if valeur.trim().is_empty()
        || valeur.chars().count() > TEXTE_MAX
        || valeur.chars().any(char::is_control)
    {
        return Err(format!("{champ} : de 1 à {TEXTE_MAX} caractères"));
    }
    Ok(())
}

fn hexadecimal(valeur: &str) -> bool {
    valeur.strip_prefix("0x").is_some_and(|h| {
        h.chars().all(|c| c.is_ascii_hexdigit()) && u32::from_str_radix(h, 16).is_ok()
    })
}

fn lire(corps: &[u8]) -> Result<Mesure, String> {
    let m: Mesure = serde_json::from_slice(corps).map_err(|e| e.to_string())?;
    borne("pi.temperatureC", m.pi.temperature_c, -50.0, 150.0)?;
    if m.pi.bridage.as_deref().is_some_and(|b| !hexadecimal(b)) {
        return Err("pi.bridage : hexadécimal attendu, par exemple 0x0".into());
    }
    borne("pi.chargeCpu", m.pi.charge_cpu, 0.0, 10_000.0)?;
    borne("pi.ramUtiliseePct", m.pi.ram_utilisee_pct, 0.0, 100.0)?;
    positif("pi.uptimeS", m.pi.uptime)?;
    if m.disques.len() > DISQUES_MAX {
        return Err(format!("disques : {DISQUES_MAX} au plus"));
    }
    let mut noms = HashSet::new();
    for d in &m.disques {
        texte("disques.nom", &d.nom)?;
        if !noms.insert(&d.nom) {
            return Err(format!("disques.nom : {} en double", d.nom));
        }
        borne("disques.temperatureC", d.temperature_c, -50.0, 150.0)?;
        positif("disques.secteursReallouees", d.secteurs_reallouees)?;
        positif("disques.secteursEnAttente", d.secteurs_en_attente)?;
    }
    positif("volume.totalOctets", m.volume.total_octets)?;
    positif("volume.libreOctets", m.volume.libre_octets)?;
    positif("volume.erreursBtrfs", m.volume.erreurs_btrfs)?;
    if let (Some(total), Some(libre)) = (m.volume.total_octets, m.volume.libre_octets)
        && libre > total
    {
        return Err("volume.libreOctets : au plus volume.totalOctets".into());
    }
    if let Some(e) = &m.onduleur.etat {
        texte("onduleur.etat", e)?;
    }
    borne("onduleur.batteriePct", m.onduleur.batterie_pct, 0.0, 100.0)?;
    positif("onduleur.autonomieS", m.onduleur.autonomie)?;
    Ok(m)
}

pub async fn recevoir(State(state): State<AppState>, corps: Bytes) -> Result<Response, Response> {
    let mesure = lire(&corps).map_err(|e| invalide(&e))?;
    sqlx::query("INSERT INTO mesures (mesure) VALUES ($1)")
        .bind(sqlx::types::Json(&mesure))
        .execute(state.pool())
        .await
        .map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn derniere(State(state): State<AppState>) -> Result<Response, Response> {
    let ligne = sqlx::query(
        "SELECT recue_le, GREATEST(0, extract(epoch FROM now() - recue_le))::bigint, mesure
         FROM mesures ORDER BY recue_le DESC, id DESC LIMIT 1",
    )
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&match ligne {
        Some(l) => json!({
            "received_at": l.get::<DateTime<Utc>, _>(0),
            "age": l.get::<i64, _>(1),
            "measurement": l.get::<Value, _>(2),
        }),
        None => json!({"received_at": null, "age": null, "measurement": null}),
    }))
}

pub async fn historique(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let periode = q.get("period").map_or("24h", String::as_str);
    let (heures, pas) = match periode {
        "24h" => (24, 300),
        "30d" => (24 * CONSERVATION_JOURS, 7200),
        _ => return Err(invalide("period : 24h ou 30d")),
    };
    let lignes = sqlx::query(
        "WITH m AS (
           SELECT to_timestamp(floor(extract(epoch FROM recue_le) / $2) * $2) AS debut, mesure
           FROM mesures WHERE recue_le > now() - make_interval(hours => $1)
         ), t AS (
           SELECT debut, d->>'nom' AS nom, max((d->>'temperatureC')::float8) AS temperature
           FROM m, jsonb_array_elements(mesure->'disques') d GROUP BY 1, 2
         ), disques AS (
           SELECT debut, jsonb_object_agg(nom, temperature) AS temperatures FROM t GROUP BY 1
         )
         SELECT m.debut, max((mesure#>>'{pi,temperatureC}')::float8),
                min((mesure#>>'{volume,libreOctets}')::bigint), COALESCE(temperatures, '{}'::jsonb)
         FROM m LEFT JOIN disques USING (debut) GROUP BY m.debut, temperatures ORDER BY m.debut",
    )
    .bind(heures)
    .bind(pas)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let points: Vec<Value> = lignes
        .iter()
        .map(|l| {
            json!({
                "at": l.get::<DateTime<Utc>, _>(0),
                "pi": l.get::<Option<f64>, _>(1),
                "free": l.get::<Option<i64>, _>(2),
                "disks": l.get::<Value, _>(3),
            })
        })
        .collect();
    Ok(ok(
        &json!({"period": periode, "step": pas, "points": points}),
    ))
}

pub async fn purger(pool: &PgPool) -> Result<u64, sqlx::Error> {
    sqlx::query("DELETE FROM mesures WHERE recue_le < now() - make_interval(days => $1)")
        .bind(CONSERVATION_JOURS)
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lire(v: Value) -> Result<Mesure, String> {
        super::lire(&serde_json::to_vec(&v).unwrap())
    }

    fn mesure() -> Value {
        json!({
            "horodatage": "2026-12-27T06:43:00+01:00",
            "pi": {"temperatureC": 44.8, "bridage": "0x0", "chargeCpu": 0.35, "ramUtiliseePct": 21, "uptimeS": 86400},
            "disques": [{"nom": "sdb", "temperatureC": 36, "smartOk": true, "secteursReallouees": 0, "secteursEnAttente": 0}],
            "volume": {"totalOctets": 4_000_000_000_000_i64, "libreOctets": 3_870_000_000_000_i64, "erreursBtrfs": 0},
            "onduleur": {"etat": "OL", "batteriePct": 99, "autonomieS": 3880}
        })
    }

    #[test]
    fn mesure_du_contrat_relue_a_l_identique() {
        let relue = serde_json::to_value(lire(mesure()).unwrap()).unwrap();
        for (chemin, attendu) in [
            ("/horodatage", json!("2026-12-27T06:43:00+01:00")),
            ("/pi/uptimeS", json!(86400)),
            ("/pi/ramUtiliseePct", json!(21.0)),
            ("/disques/0/secteursReallouees", json!(0)),
            ("/onduleur/autonomieS", json!(3880)),
        ] {
            assert_eq!(relue.pointer(chemin), Some(&attendu), "{chemin}");
        }
    }

    #[test]
    fn null_accepte_mais_cle_absente_refusee() {
        for (section, cles) in [
            (
                "/pi",
                vec![
                    "temperatureC",
                    "bridage",
                    "chargeCpu",
                    "ramUtiliseePct",
                    "uptimeS",
                ],
            ),
            (
                "/disques/0",
                vec![
                    "temperatureC",
                    "smartOk",
                    "secteursReallouees",
                    "secteursEnAttente",
                ],
            ),
            (
                "/volume",
                vec!["totalOctets", "libreOctets", "erreursBtrfs"],
            ),
            ("/onduleur", vec!["etat", "batteriePct", "autonomieS"]),
        ] {
            for cle in cles {
                let mut m = mesure();
                m.pointer_mut(section).unwrap()[cle] = Value::Null;
                assert!(lire(m.clone()).is_ok(), "{section}/{cle} null");
                m.pointer_mut(section)
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove(cle);
                assert!(lire(m).unwrap_err().contains(cle), "{section}/{cle} absent");
            }
        }
    }

    #[test]
    fn valeurs_invalides_refusees() {
        for (chemin, valeur) in [
            ("/horodatage", json!("hier")),
            ("/horodatage", Value::Null),
            ("/pi/temperatureC", json!("44")),
            ("/pi/temperatureC", json!(900)),
            ("/pi/bridage", json!("non")),
            ("/pi/bridage", json!("0x")),
            ("/pi/ramUtiliseePct", json!(101)),
            ("/pi/uptimeS", json!(-1)),
            ("/disques", json!({})),
            ("/disques/0/nom", json!("")),
            ("/disques/0/secteursEnAttente", json!(-1)),
            ("/volume/libreOctets", json!(5_000_000_000_000_i64)),
            ("/onduleur/batteriePct", json!(-1)),
            ("/onduleur/etat", json!("")),
        ] {
            let mut m = mesure();
            *m.pointer_mut(chemin).unwrap() = valeur;
            assert!(lire(m).is_err(), "{chemin}");
        }
        let mut m = mesure();
        let disque = m["disques"][0].clone();
        m["disques"].as_array_mut().unwrap().push(disque);
        assert!(lire(m).unwrap_err().contains("double"));
    }
}
