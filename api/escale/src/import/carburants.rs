use std::collections::HashSet;

use chrono::{DateTime, NaiveDateTime, Utc};
use serde_json::{Map, Value};
use sqlx::PgPool;

use super::{LOT, csv, lieux::borner};
use crate::{
    carburant::CARBURANTS,
    geo::{Point, en_france},
    heure,
};

#[derive(Debug, PartialEq)]
pub struct Ligne {
    pub id: i64,
    pub adresse: String,
    pub ville: String,
    pub cp: String,
    pub point: Point,
    pub prix: [Option<i32>; 6],
    pub maj: Option<String>,
    pub majs: Value,
}

fn reel(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => csv::nombre(s),
        _ => None,
    }
}

fn texte(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn millimes(v: &Value) -> Option<i32> {
    let x = reel(v)?;
    let m = if x < 10.0 { x * 1000.0 } else { x };
    (100.0..=9999.0).contains(&m).then(|| m.round() as i32)
}

pub fn instant(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.with_timezone(&Utc));
    }
    [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S%.f",
    ]
    .iter()
    .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
    .map(|n| {
        let minutes = n
            .time()
            .signed_duration_since(chrono::NaiveTime::MIN)
            .num_minutes() as u32;
        heure::instant_local(n.date(), minutes)
    })
}

fn position(o: &serde_json::Map<String, Value>) -> Option<Point> {
    let geom = o.get("geom").unwrap_or(&Value::Null);
    if let (Some(lat), Some(lon)) = (reel(&geom["lat"]), reel(&geom["lon"])) {
        return Some(Point::new(lat, lon));
    }
    let (lat, lon) = (reel(o.get("latitude")?)?, reel(o.get("longitude")?)?);
    if lat.abs() > 90.0 || lon.abs() > 180.0 {
        Some(Point::new(lat / 100_000.0, lon / 100_000.0))
    } else {
        Some(Point::new(lat, lon))
    }
}

pub fn lire(octets: &[u8]) -> Result<Vec<Ligne>, String> {
    let v: Value = serde_json::from_slice(octets)
        .map_err(|e| format!("JSON des carburants illisible : {e}"))?;
    let liste = match &v {
        Value::Array(l) => l,
        Value::Object(o) => o
            .get("results")
            .and_then(Value::as_array)
            .ok_or("JSON des carburants : tableau attendu")?,
        _ => return Err("JSON des carburants : tableau attendu".into()),
    };
    let mut vus = HashSet::new();
    let mut sortie = Vec::new();
    for o in liste.iter().filter_map(Value::as_object) {
        let Some(id) = o.get("id").and_then(|v| match v {
            Value::Number(n) => n.as_i64(),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        }) else {
            continue;
        };
        let Some(point) = position(o).filter(|p| en_france(*p)) else {
            continue;
        };
        let mut prix = [None; 6];
        let mut maj: Option<DateTime<Utc>> = None;
        let mut majs = Map::new();
        for (i, c) in CARBURANTS.iter().enumerate() {
            prix[i] = o.get(&format!("{c}_prix")).and_then(millimes);
            if prix[i].is_some()
                && let Some(t) = o
                    .get(&format!("{c}_maj"))
                    .and_then(Value::as_str)
                    .and_then(instant)
            {
                maj = Some(maj.map_or(t, |m| m.max(t)));
                majs.insert(c.to_string(), heure::rfc3339(t).into());
            }
        }
        if prix.iter().all(Option::is_none) || !vus.insert(id) {
            continue;
        }
        let champ = |k: &str| o.get(k).map(texte).unwrap_or_default();
        sortie.push(Ligne {
            id,
            adresse: champ("adresse"),
            ville: champ("ville"),
            cp: champ("cp"),
            point,
            prix,
            maj: maj.map(heure::rfc3339),
            majs: majs.into(),
        });
    }
    if sortie.is_empty() {
        return Err("aucune station valide".into());
    }
    Ok(sortie)
}

pub async fn enregistrer(pool: &PgPool, lignes: Vec<Ligne>) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM voyage_stations")
        .execute(&mut *tx)
        .await?;
    for lot in lignes.chunks(LOT) {
        let colonne = |i: usize| lot.iter().map(|l| l.prix[i]).collect::<Vec<_>>();
        sqlx::query(
            "INSERT INTO voyage_stations (id, adresse, ville, cp, lat, lon, gazole, sp95, sp98, e10, e85, gplc, prix_maj_at, majs)
             SELECT id, adresse, ville, cp, lat, lon, gazole, sp95, sp98, e10, e85, gplc, maj::timestamptz, majs
             FROM UNNEST($1::bigint[], $2::text[], $3::text[], $4::text[], $5::float8[], $6::float8[],
                         $7::int[], $8::int[], $9::int[], $10::int[], $11::int[], $12::int[], $13::text[], $14::jsonb[])
                  AS t(id, adresse, ville, cp, lat, lon, gazole, sp95, sp98, e10, e85, gplc, maj, majs)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(lot.iter().map(|l| l.id).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.adresse.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.ville.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.cp.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.point.lat).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.point.lon).collect::<Vec<_>>())
        .bind(colonne(0))
        .bind(colonne(1))
        .bind(colonne(2))
        .bind(colonne(3))
        .bind(colonne(4))
        .bind(colonne(5))
        .bind(lot.iter().map(|l| l.maj.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.majs.clone()).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(lignes.len())
}

pub fn lire_enseignes(octets: &[u8]) -> Result<Vec<(i64, String)>, String> {
    let t = csv::lire(octets)?;
    let colonne = |nom: &str| {
        t.colonne(&[nom])
            .ok_or_else(|| format!("colonne {nom} absente du fichier des enseignes"))
    };
    let (id, nom) = (colonne("id_station_officiel")?, colonne("nom_normalise")?);
    let mut vues = HashSet::new();
    let sortie: Vec<(i64, String)> = t
        .lignes
        .iter()
        .filter_map(|l| {
            let nom = borner(csv::champ(l, Some(nom)));
            let id = csv::champ(l, Some(id)).parse().ok()?;
            (!nom.is_empty() && vues.insert(id)).then_some((id, nom))
        })
        .collect();
    if sortie.is_empty() {
        return Err("aucune enseigne valide".into());
    }
    Ok(sortie)
}

pub async fn enregistrer_enseignes(
    pool: &PgPool,
    enseignes: Vec<(i64, String)>,
) -> Result<usize, sqlx::Error> {
    let n = enseignes.len();
    let (ids, noms): (Vec<i64>, Vec<String>) = enseignes.into_iter().unzip();
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM station_enseignes")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO station_enseignes (id, nom) SELECT * FROM UNNEST($1::bigint[], $2::text[])",
    )
    .bind(ids)
    .bind(noms)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn deux_formes_de_position_et_de_prix() {
        let flux = br#"[
            {"id": 21000001, "latitude": "4732000", "longitude": "504000", "cp": "21000", "adresse": "1 rue A", "ville": "Dijon",
             "gazole_prix": 1.789, "gazole_maj": "2026-12-01T08:00:00+01:00", "e10_prix": "1,859", "e10_maj": "2026-12-02 10:00:00"},
            {"id": "21000002", "geom": {"lat": 47.1, "lon": 4.9}, "sp98_prix": 1899},
            {"id": 3, "geom": {"lat": 40.4, "lon": -3.7}, "gazole_prix": 1.5},
            {"id": 4, "geom": {"lat": 47.1, "lon": 4.9}},
            {"id": 21000001, "geom": {"lat": 47.1, "lon": 4.9}, "gazole_prix": 1.0},
            {"geom": {"lat": 47.1, "lon": 4.9}, "gazole_prix": 1.0}
        ]"#;
        let l = lire(flux).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].point, Point::new(47.32, 5.04));
        assert_eq!((l[0].prix[0], l[0].prix[3]), (Some(1789), Some(1859)));
        assert_eq!(l[0].maj.as_deref(), Some("2026-12-02T09:00:00Z"));
        assert_eq!(
            l[0].majs,
            json!({"gazole": "2026-12-01T07:00:00Z", "e10": "2026-12-02T09:00:00Z"})
        );
        assert_eq!(
            (l[1].id, l[1].prix[2], l[1].maj.as_deref()),
            (21000002, Some(1899), None)
        );
        assert_eq!(l[1].majs, json!({}));
        assert!(lire(br#"{"results": []}"#).is_err());
        assert!(lire(b"pas du json").is_err());
    }

    #[test]
    fn enseignes_par_identifiant_officiel() {
        let fichier = "id_station_officiel,nom_normalise,adresse\n1,\"Carrefour  Market\",\"1 rue, A\"\n2,,2 rue\n1,Esso,\nx,Avia,\n";
        assert_eq!(
            lire_enseignes(fichier.as_bytes()).unwrap(),
            [(1, "Carrefour Market".to_string())]
        );
        assert!(lire_enseignes(b"id_station_officiel,nom_normalise\n").is_err());
        assert!(lire_enseignes(b"id,nom\n1,Esso\n").is_err());
    }
}
