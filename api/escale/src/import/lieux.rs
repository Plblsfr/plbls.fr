use std::{collections::HashMap, io::BufRead};

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{LOT, csv};
use crate::geo::{Point, en_france};

#[derive(Debug, PartialEq)]
pub struct Lieu {
    pub id: String,
    pub nom: String,
    pub adresse: String,
    pub point: Point,
    pub details: Value,
}

#[derive(Default)]
struct Station {
    nom: String,
    adresse: String,
    point: Option<Point>,
    prises: u32,
    puissance: f64,
    types: [bool; 4],
    gratuit: bool,
}

const TYPES: [&str; 4] = ["type_2", "ccs", "chademo", "ef"];

fn vrai(s: &str) -> bool {
    s == "1" || s.eq_ignore_ascii_case("true")
}

pub fn borner(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}

pub fn lire_bornes(r: impl BufRead) -> Result<Vec<Lieu>, String> {
    let csv::Flux {
        entetes,
        mut lecteur,
    } = csv::flux(r)?;
    let colonne = |nom: &str| {
        csv::position(&entetes, &[nom])
            .ok_or_else(|| format!("colonne {nom} absente du fichier des bornes"))
    };
    let (lat, lon) = (
        colonne("consolidated_latitude")?,
        colonne("consolidated_longitude")?,
    );
    let (nom, enseigne, adresse) = (
        colonne("nom_station")?,
        colonne("nom_enseigne")?,
        colonne("adresse_station")?,
    );
    let (pdc, puissance, gratuit) = (
        colonne("id_pdc_itinerance")?,
        colonne("puissance_nominale")?,
        colonne("gratuit")?,
    );
    let (acces, deux_roues) = (colonne("condition_acces")?, colonne("station_deux_roues")?);
    let types = [
        colonne("prise_type_2")?,
        colonne("prise_type_combo_ccs")?,
        colonne("prise_type_chademo")?,
        colonne("prise_type_ef")?,
    ];
    let mut vus = std::collections::HashSet::new();
    let mut stations: HashMap<(i64, i64), Station> = HashMap::new();
    let mut ligne = ::csv::StringRecord::new();
    loop {
        match lecteur.read_record(&mut ligne) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) if e.is_io_error() => return Err(format!("lecture CSV : {e}")),
            Err(_) => continue,
        }
        let champ = |i: usize| csv::champ(&ligne, Some(i));
        let Some(point) = csv::nombre(champ(lat))
            .zip(csv::nombre(champ(lon)))
            .map(|(la, lo)| Point::new(la, lo))
            .filter(|p| en_france(*p))
        else {
            continue;
        };
        if !champ(acces).ends_with("libre")
            || vrai(champ(deux_roues))
            || !vus.insert(champ(pdc).to_string())
        {
            continue;
        }
        let cle = (
            (point.lat * 1e4).round() as i64,
            (point.lon * 1e4).round() as i64,
        );
        let s = stations.entry(cle).or_default();
        if s.point.is_none() {
            s.point = Some(point);
            s.nom = borner(match champ(enseigne) {
                "" => champ(nom),
                e => e,
            });
            s.adresse = borner(champ(adresse));
        }
        let kw = csv::nombre(champ(puissance)).unwrap_or(0.0);
        s.prises += 1;
        s.puissance = s.puissance.max(if kw > 1000.0 { kw / 1000.0 } else { kw });
        s.gratuit |= vrai(champ(gratuit));
        for (present, i) in s.types.iter_mut().zip(types) {
            *present |= vrai(champ(i));
        }
    }
    if stations.is_empty() {
        return Err("aucune borne valide".into());
    }
    Ok(stations
        .into_iter()
        .filter_map(|((a, b), s)| {
            let types: Vec<&str> = TYPES
                .into_iter()
                .zip(s.types)
                .filter_map(|(t, present)| present.then_some(t))
                .collect();
            Some(Lieu {
                id: format!("{a}_{b}"),
                nom: s.nom,
                adresse: s.adresse,
                point: s.point?,
                details: json!({"prises": s.prises, "puissance_kw": s.puissance.round() as u32,
                    "types": types, "gratuit": s.gratuit}),
            })
        })
        .collect())
}

pub fn lire_parkings(octets: &[u8]) -> Result<Vec<Lieu>, String> {
    let t = csv::lire(octets)?;
    let colonne = |nom: &str| {
        t.colonne(&[nom])
            .ok_or_else(|| format!("colonne {nom} absente du fichier des parkings"))
    };
    let (id, nom, adresse) = (colonne("id")?, colonne("nom")?, colonne("adresse")?);
    let (lat, lon, usagers) = (
        colonne("Ylat")?,
        colonne("Xlong")?,
        colonne("type_usagers")?,
    );
    let (places, hauteur, gratuit, tarif) = (
        colonne("nb_places")?,
        colonne("hauteur_max")?,
        colonne("gratuit")?,
        colonne("tarif_1h")?,
    );
    let mut vus = std::collections::HashSet::new();
    let sortie: Vec<Lieu> = t
        .lignes
        .iter()
        .filter_map(|l| {
            let champ = |i| csv::champ(l, Some(i));
            let point = Point::new(csv::nombre(champ(lat))?, csv::nombre(champ(lon))?);
            let ouvert = champ(usagers) == "tous" && en_france(point);
            (ouvert && vus.insert(champ(id).to_string())).then(|| Lieu {
                id: champ(id).to_string(),
                nom: borner(champ(nom)),
                adresse: borner(champ(adresse)),
                point,
                details: json!({
                    "places": csv::nombre(champ(places)).filter(|n| *n > 0.0).map(|n| n as u32),
                    "hauteur_cm": csv::nombre(champ(hauteur)).filter(|h| (100.0..=600.0).contains(h)).map(|h| h as u32),
                    "gratuit": vrai(champ(gratuit)),
                    "tarif_1h_cents": csv::nombre(champ(tarif)).map(|t| (t * 100.0).round() as u32),
                }),
            })
        })
        .collect();
    if sortie.is_empty() {
        return Err("aucun parking valide".into());
    }
    Ok(sortie)
}

pub async fn enregistrer(
    pool: &PgPool,
    genre: &str,
    lieux: Vec<Lieu>,
) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM lieux_proches WHERE genre=$1")
        .bind(genre)
        .execute(&mut *tx)
        .await?;
    for lot in lieux.chunks(LOT) {
        sqlx::query(
            "INSERT INTO lieux_proches (genre, id, nom, adresse, lat, lon, details)
             SELECT $1, * FROM UNNEST($2::text[], $3::text[], $4::text[], $5::float8[], $6::float8[], $7::jsonb[])",
        )
        .bind(genre)
        .bind(lot.iter().map(|l| l.id.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.nom.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.adresse.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.point.lat).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.point.lon).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.details.clone()).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(lieux.len())
}
