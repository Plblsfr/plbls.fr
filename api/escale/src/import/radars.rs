use std::collections::HashMap;

use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::{LOT, csv};
use crate::{
    geo::{Point, Trace, cap, decaler, distance_m, en_france, encoder_polyline6, simplifier},
    valhalla::{Arete, Client, ErreurRoutage, Manoeuvre},
};

const RAYONS_M: [u32; 2] = [60, 150];
const PLACE_SURE_M: f64 = 30.0;
const DECIMALES_SURES: usize = 4;
const DEVIATIONS: [f64; 5] = [0.0, 25.0, -25.0, 50.0, -50.0];
const TOURNER: std::ops::RangeInclusive<u64> = 9..=21;
const ENTRER: [u64; 3] = [25, 37, 38];
const ROND_POINT: u64 = 26;
const SORTIR_ROND_POINT: u64 = 27;
const TOURELLES: [&str; 2] = ["ETT", "ETU"];
const COUVERTURE_M: f64 = 30.0;
const SENS: &str = include_str!("sens_radars.csv");
const MEME_SENS: f64 = 60.0;
const SENS_OPPOSE: f64 = 120.0;
const MEME_CHAUSSEE_M: f64 = 1.0;
pub const MEME_PLACE_M: f64 = 5.0;
const PART_MIN: f64 = 0.75;

#[derive(Debug, PartialEq)]
pub struct Radar {
    pub numero: String,
    pub point: Point,
    pub precis: bool,
    pub tourelle: bool,
    pub vitesse: Option<u32>,
}

#[derive(Debug, PartialEq)]
pub struct Zone {
    pub id: String,
    pub longueur_m: i32,
    pub cap: Option<i16>,
    pub points: Vec<Point>,
}

pub fn derniere_liste(jeu: &[u8]) -> Result<String, String> {
    let jeu: serde_json::Value =
        serde_json::from_slice(jeu).map_err(|e| format!("jeu de données illisible : {e}"))?;
    jeu["resources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "main" && r["format"] == "csv")
        .filter_map(|r| Some((r["created_at"].as_str()?, r["url"].as_str()?)))
        .max()
        .map(|(_, url)| url.to_string())
        .ok_or_else(|| "aucun CSV dans le jeu de données des radars".into())
}

pub async fn verifier_nombre(pool: &PgPool, radars: usize) -> Result<(), String> {
    let zones: i64 = sqlx::query_scalar("SELECT count(*) FROM alerte_zones")
        .fetch_one(pool)
        .await
        .map_err(|e| format!("base : {e}"))?;
    if (radars as f64) < zones as f64 * PART_MIN {
        return Err(format!(
            "{radars} radars dans la nouvelle liste pour {zones} zones en place"
        ));
    }
    Ok(())
}

pub fn lire(octets: &[u8]) -> Result<Vec<Radar>, String> {
    let texte = std::str::from_utf8(octets).map_or_else(
        |_| octets.iter().map(|b| char::from(*b)).collect(),
        str::to_string,
    );
    let t = csv::lire(texte.as_bytes())?;
    let colonne = |nom: &str| {
        t.colonne(&[nom])
            .ok_or_else(|| format!("colonne {nom} absente du fichier des radars"))
    };
    let (numero, genre, lat, lon, vitesse) = (
        colonne("Numéro de radar")?,
        colonne("Type de radar")?,
        colonne("Latitude")?,
        colonne("Longitude")?,
        colonne("VMA")?,
    );
    let mut sortie: Vec<Radar> = t
        .lignes
        .iter()
        .filter_map(|l| {
            let nombre = |i| csv::nombre(csv::champ(l, Some(i)));
            let decimales = |i| {
                let texte = csv::champ(l, Some(i));
                texte
                    .split_once(['.', ','])
                    .map_or(0, |(_, d)| d.trim().len())
            };
            let point = Point::new(nombre(lat)?, nombre(lon)?);
            en_france(point).then(|| Radar {
                numero: csv::champ(l, Some(numero)).to_string(),
                point,
                precis: decimales(lat).min(decimales(lon)) >= DECIMALES_SURES,
                tourelle: TOURELLES.contains(&csv::champ(l, Some(genre))),
                vitesse: nombre(vitesse).map(|v| v as u32),
            })
        })
        .filter(|r| !r.numero.is_empty())
        .collect();
    sortie.sort_by(|a, b| a.numero.cmp(&b.numero));
    sortie.dedup_by(|a, b| a.numero == b.numero);
    if sortie.is_empty() {
        return Err("aucun radar valide".into());
    }
    Ok(sortie)
}

pub fn empreinte(secret: &str, usage: &str, numero: &str) -> [u8; 32] {
    Sha256::digest(format!("{secret}\n{usage}\n{numero}")).into()
}

pub fn part_avant(secret: &str, numero: &str) -> f64 {
    let e = empreinte(secret, "decalage", numero);
    let u = f64::from(u32::from_be_bytes([e[0], e[1], e[2], e[3]])) / f64::from(u32::MAX);
    if e[4] & 1 == 0 {
        0.15 + 0.25 * u
    } else {
        0.60 + 0.25 * u
    }
}

fn sens_publies() -> HashMap<&'static str, (f64, Point)> {
    SENS.lines()
        .filter_map(|l| {
            let mut c = l.split(';');
            let numero = c.next()?;
            let mut nombre = || c.next()?.parse().ok();
            Some((numero, (nombre()?, Point::new(nombre()?, nombre()?))))
        })
        .collect()
}

fn sens_publie(publies: &HashMap<&str, (f64, Point)>, r: &Radar) -> Option<f64> {
    publies
        .get(r.numero.as_str())
        .filter(|(_, place)| r.precis && !r.tourelle && distance_m(*place, r.point) <= MEME_PLACE_M)
        .map(|(cap, _)| *cap)
}

pub fn ecart_de_cap(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

pub fn dans_le_sens(aretes: &[Arete], choisie: &Arete, radar: Point, sens: f64) -> Option<Arete> {
    let voisines = |borne: std::ops::RangeInclusive<f64>| {
        aretes
            .iter()
            .filter(|a| a.classe == choisie.classe && a.bretelle == choisie.bretelle)
            .filter(move |a| borne.contains(&ecart_de_cap(a.cap, sens)))
            .min_by(|a, b| a.ecart_m.total_cmp(&b.ecart_m))
    };
    let bonne = voisines(0.0..=MEME_SENS)?;
    if bonne.ecart_m > choisie.ecart_m || choisie.ecart_m > PLACE_SURE_M {
        return None;
    }
    let double_sens = voisines(SENS_OPPOSE..=180.0)
        .is_some_and(|a| (a.ecart_m - bonne.ecart_m).abs() <= MEME_CHAUSSEE_M);
    let a_droite = (cap(bonne.point, radar) - bonne.cap).rem_euclid(360.0) < 180.0;
    (!double_sens || a_droite).then(|| bonne.clone())
}

pub fn choisir(aretes: &[Arete]) -> Option<Arete> {
    let cout = |a: &Arete| {
        let classe = match a.classe.as_str() {
            "motorway" | "trunk" | "primary" => 0.0,
            "secondary" => 5.0,
            "tertiary" => 10.0,
            _ => 20.0,
        };
        a.ecart_m + classe + if a.bretelle { 25.0 } else { 0.0 }
    };
    aretes
        .iter()
        .min_by(|a, b| cout(a).total_cmp(&cout(b)))
        .cloned()
}

pub fn longueur(vitesse: Option<u32>, route: &Arete) -> f64 {
    let v = vitesse.unwrap_or(route.vitesse);
    if route.classe == "motorway" && !route.bretelle || v >= 110 {
        4000.0
    } else if v <= 50 {
        300.0
    } else {
        2000.0
    }
}

fn meme_route(trace: &Trace, manoeuvres: &[Manoeuvre], m: f64) -> (f64, f64) {
    let routes: Vec<&Manoeuvre> = manoeuvres
        .iter()
        .filter(|x| x.consigne.genre != ROND_POINT && x.fin > x.debut)
        .collect();
    let Some(ici) = routes.iter().position(|x| trace.cumul_m[x.fin] >= m) else {
        return (0.0, trace.longueur_m());
    };
    let nomme = |x: &Manoeuvre| x.rues.iter().any(|r| routes[ici].rues.contains(r));
    let change = |x: &Manoeuvre| {
        let genre = x.consigne.genre;
        TOURNER.contains(&genre) || ENTRER.contains(&genre) || genre == SORTIR_ROND_POINT
    };
    let (mut debut, mut fin) = (ici, ici);
    while debut > 0 && (nomme(routes[debut - 1]) || !change(routes[debut])) {
        debut -= 1;
    }
    while fin + 1 < routes.len() && (nomme(routes[fin + 1]) || !change(routes[fin + 1])) {
        fin += 1;
    }
    (
        trace.cumul_m[routes[debut].debut].min(m),
        trace.cumul_m[routes[fin].fin].max(m),
    )
}

pub fn segment(
    points: Vec<Point>,
    radar: Point,
    longueur_m: f64,
    part: f64,
    route: (f64, f64),
) -> Vec<Point> {
    let trace = Trace::new(points);
    let (m, _) = trace.projeter(radar);
    let (premier, dernier) = (route.0, route.1 - longueur_m);
    let debut = (m - part * longueur_m)
        .clamp(premier.min(dernier), premier.max(dernier))
        .max(0.0);
    let morceau = trace.couper(debut, debut + longueur_m);
    let extremes = (morceau.first().copied(), morceau.last().copied());
    let sans_repere: Vec<Point> = morceau
        .into_iter()
        .enumerate()
        .filter(|(i, p)| *i == 0 || (trace.projeter(*p).0 - m).abs() > 5.0)
        .map(|(_, p)| p)
        .collect();
    let mut sortie = simplifier(&sans_repere, 3.0);
    if let (Some(_), Some(fin)) = extremes
        && sortie.last() != Some(&fin)
    {
        sortie.push(fin);
    }
    for p in &mut sortie {
        *p = Point::new((p.lat * 1e5).round() / 1e5, (p.lon * 1e5).round() / 1e5);
    }
    sortie
}

async fn tracer(
    valhalla: &Client,
    route: &Arete,
    longueur_m: f64,
) -> Result<Option<(Vec<Point>, (f64, f64))>, ErreurRoutage> {
    let portee = longueur_m * 1.2 + 100.0;
    let utile = longueur_m * 0.85;
    let mut meilleur: Option<(f64, Vec<Point>, (f64, f64))> = None;
    for d in DEVIATIONS {
        let avant = decaler(route.point, route.cap + 180.0 + d, portee);
        let apres = decaler(route.point, route.cap + d, portee);
        let it = match valhalla.passage(avant, route.point, route.cap, apres).await {
            Ok(it) => it,
            Err(ErreurRoutage::SansItineraire) => continue,
            Err(e) => return Err(e),
        };
        let trace = Trace::new(it.points);
        let (m, ecart) = trace.projeter(route.point);
        let marge = m.min(trace.longueur_m() - m);
        if ecart > 20.0 || marge < utile {
            continue;
        }
        let bornes = meme_route(&trace, &it.manoeuvres, m);
        let suivie = bornes.1.min(m + utile) - bornes.0.max(m - utile);
        if meilleur.as_ref().is_none_or(|(s, _, _)| suivie > *s) {
            meilleur = Some((suivie, trace.points, bornes));
        }
        if suivie >= 2.0 * utile {
            break;
        }
    }
    Ok(meilleur.map(|(_, points, bornes)| (points, bornes)))
}

fn deja_couvert(zones: &[(Trace, f64, Option<f64>)], p: Point, sens: Option<f64>) -> bool {
    zones.iter().any(|(t, l, cap)| {
        cap.is_none_or(|c| sens.is_some_and(|s| ecart_de_cap(c, s) <= MEME_SENS))
            && t.points
                .first()
                .is_some_and(|d| distance_m(*d, p) <= l + 100.0)
            && {
                let (m, ecart) = t.projeter(p);
                let part = m / l;
                ecart <= COUVERTURE_M
                    && ((0.1..=0.42).contains(&part) || (0.58..=0.9).contains(&part))
            }
    })
}

pub async fn zones(
    valhalla: &Client,
    secret: &str,
    radars: &[Radar],
    carte: &HashMap<String, f64>,
) -> Result<Vec<Zone>, String> {
    let injoignable = |_| "Valhalla injoignable".to_string();
    let mut sortie = Vec::new();
    let publies = sens_publies();
    let mut traces: Vec<(Trace, f64, Option<f64>)> = Vec::new();
    let mut sans_route = 0usize;
    for r in radars {
        if deja_couvert(&traces, r.point, None) {
            continue;
        }
        let mut aretes = Vec::new();
        for rayon in RAYONS_M {
            aretes = match valhalla.aretes(r.point, rayon).await {
                Err(ErreurRoutage::SansItineraire) => Vec::new(),
                a => a.map_err(injoignable)?,
            };
            aretes.retain(|a| a.ecart_m <= f64::from(rayon));
            if !aretes.is_empty() {
                break;
            }
        }
        let Some(choisie) = choisir(&aretes) else {
            sans_route += 1;
            continue;
        };
        let sens = carte
            .get(&r.numero)
            .copied()
            .or_else(|| sens_publie(&publies, r))
            .and_then(|s| dans_le_sens(&aretes, &choisie, r.point, s));
        let mut cap_zone = sens.as_ref().map(|a| a.cap);
        if cap_zone.is_some() && deja_couvert(&traces, r.point, cap_zone) {
            continue;
        }
        let route = sens.unwrap_or(choisie);
        let l = longueur(r.vitesse, &route);
        let Some((points, bornes)) = tracer(valhalla, &route, l).await.map_err(injoignable)? else {
            sans_route += 1;
            continue;
        };
        let points = segment(
            points,
            route.point,
            l,
            part_avant(secret, &r.numero),
            bornes,
        );
        if let (Some(debut), Some(fin)) = (points.first(), points.last()) {
            cap_zone = cap_zone.filter(|c| ecart_de_cap(cap(*debut, *fin), *c) <= MEME_SENS);
        }
        traces.push((Trace::new(points.clone()), l, cap_zone));
        let id = empreinte(secret, "identifiant", &r.numero);
        sortie.push(Zone {
            id: id[..8].iter().map(|o| format!("{o:02x}")).collect(),
            longueur_m: l as i32,
            cap: cap_zone.map(|c| c.round() as i16 % 360),
            points,
        });
    }
    if sans_route > 0 {
        tracing::warn!("escale : {sans_route} zones de danger sans route trouvée");
    }
    if sans_route * 2 > radars.len() {
        return Err("plus de la moitié des zones sans route".into());
    }
    sortie.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(sortie)
}

pub async fn secret(pool: &PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT valeur FROM alerte_secret")
        .fetch_one(pool)
        .await
}

pub async fn enregistrer(pool: &PgPool, zones: Vec<Zone>) -> Result<usize, sqlx::Error> {
    let boites: Vec<(Point, Point)> = zones
        .iter()
        .map(|z| Trace::new(z.points.clone()).bbox(0.0))
        .collect();
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM alerte_zones")
        .execute(&mut *tx)
        .await?;
    for (lot, boites) in zones.chunks(LOT).zip(boites.chunks(LOT)) {
        sqlx::query(
            "INSERT INTO alerte_zones (id, longueur_m, cap, geometrie, lat_min, lon_min, lat_max, lon_max)
             SELECT * FROM UNNEST($1::text[], $2::int[], $3::smallint[], $4::text[], $5::float8[], $6::float8[], $7::float8[], $8::float8[])",
        )
        .bind(lot.iter().map(|z| z.id.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|z| z.longueur_m).collect::<Vec<_>>())
        .bind(lot.iter().map(|z| z.cap).collect::<Vec<_>>())
        .bind(lot.iter().map(|z| encoder_polyline6(&z.points)).collect::<Vec<_>>())
        .bind(boites.iter().map(|b| b.0.lat).collect::<Vec<_>>())
        .bind(boites.iter().map(|b| b.0.lon).collect::<Vec<_>>())
        .bind(boites.iter().map(|b| b.1.lat).collect::<Vec<_>>())
        .bind(boites.iter().map(|b| b.1.lon).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(zones.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arete(classe: &str, ecart_m: f64, bretelle: bool, vitesse: u32) -> Arete {
        Arete {
            point: Point::new(46.0, 3.0),
            cap: 0.0,
            ecart_m,
            classe: classe.into(),
            bretelle,
            vitesse,
        }
    }

    #[test]
    fn fichier_en_latin_1() {
        let flux =
            b"Num\xe9ro de radar;Type de radar;Date de mise en service;VMA ;Latitude; Longitude\n\
            12008;ETD;31/10/2011 00:00;80;+46.413340;+4.436502\n\
            12001;ETFR;31/10/2011 00:00;NA;+45.361;+4.2526\n\
            97401;ETF;31/10/2011 00:00;50;-21.1;+55.5\n";
        let l = lire(flux).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].numero.as_str(), l[0].vitesse), ("12001", None));
        assert_eq!((l[1].point.lon, l[1].vitesse), (4.436502, Some(80)));
        assert_eq!((l[0].precis, l[1].precis), (false, true));
        assert!(!l[0].tourelle);
        let tourelle = b"Num\xe9ro de radar;Type de radar;VMA;Latitude;Longitude\n51060;ETT;80;47.540291;1.281467\n";
        assert!(lire(tourelle).unwrap()[0].tourelle);
        assert!(lire(b"autre;chose\n1;2\n").is_err());
    }

    #[test]
    fn fichier_en_utf_8_colonnes_deplacees() {
        let flux = "Numéro de radar ;Type de radar ;Date de mise-en-service;Latitude;Longitude;VMA\n\
            00101;ETF;2003-11-05;49,95842;2,85479;130\n";
        let l = lire(flux.as_bytes()).unwrap();
        assert_eq!((l[0].point.lat, l[0].vitesse), (49.95842, Some(130)));
        assert!(l[0].precis);
    }

    #[test]
    fn derniere_liste_du_jeu() {
        let jeu = br#"{"resources":[
            {"type":"main","format":"csv","created_at":"2025-12-30T13:42:47","url":"https://x/2025.csv"},
            {"type":"documentation","format":"csv","created_at":"2027-01-02T00:00:00","url":"https://x/notice.csv"},
            {"type":"main","format":"pdf","created_at":"2027-01-02T00:00:00","url":"https://x/notice.pdf"},
            {"type":"main","format":"csv","created_at":"2026-12-29T09:00:00","url":"https://x/2026.csv"},
            {"type":"main","format":"csv","created_at":"2024-10-18T12:45:52","url":"https://x/2024.csv"}]}"#;
        assert_eq!(derniere_liste(jeu).unwrap(), "https://x/2026.csv");
        assert!(derniere_liste(br#"{"resources":[]}"#).is_err());
        assert!(derniere_liste(b"<html>").is_err());
    }

    #[test]
    fn un_radar_deplace_perd_le_sens_publie() {
        let place = Point::new(47.08204, 2.38935);
        let publies = HashMap::from([("FE118000", (90.0, place))]);
        let radar = |numero: &str, point, precis| Radar {
            numero: numero.into(),
            point,
            precis,
            tourelle: false,
            vitesse: None,
        };
        let sens = |r: Radar| sens_publie(&publies, &r);
        assert_eq!(sens(radar("FE118000", place, true)), Some(90.0));
        assert_eq!(sens(radar("FE118000", place, false)), None);
        assert_eq!(
            sens(radar("FE118000", Point::new(47.08232, 2.38926), true)),
            None
        );
        assert_eq!(sens(radar("FE118999", place, true)), None);
        let tourelle = Radar {
            tourelle: true,
            ..radar("FE118000", place, true)
        };
        assert_eq!(sens(tourelle), None);
    }

    #[test]
    fn route_et_longueur_reglementaire() {
        let r = choisir(&[
            arete("residential", 4.0, false, 50),
            arete("motorway", 8.0, true, 90),
            arete("motorway", 12.0, false, 130),
        ])
        .unwrap();
        assert!(!r.bretelle);
        assert_eq!(longueur(Some(90), &r), 4000.0);
        assert_eq!(longueur(Some(50), &arete("primary", 1.0, false, 80)), 300.0);
        assert_eq!(longueur(None, &arete("primary", 1.0, false, 50)), 300.0);
        assert_eq!(
            longueur(Some(80), &arete("primary", 1.0, false, 50)),
            2000.0
        );
        assert!(choisir(&[]).is_none());
    }

    #[test]
    fn sens_retenu_seulement_si_la_place_du_radar_le_confirme() {
        let vers = |cap: f64, cote: f64, ecart_m: f64| Arete {
            cap,
            point: decaler(Point::new(46.0, 3.0), 90.0, cote * ecart_m),
            ..arete("primary", ecart_m, false, 80)
        };
        let radar = Point::new(46.0, 3.0);
        let sens = |aretes: &[Arete], publie: f64| {
            dans_le_sens(aretes, &choisir(aretes).unwrap(), radar, publie).map(|a| a.cap)
        };
        let route = [vers(0.0, -1.0, 5.0), vers(180.0, -1.0, 5.0)];
        assert_eq!(sens(&route, 20.0), Some(0.0));
        assert_eq!(sens(&route, 200.0), None);
        assert_eq!(sens(&route, 90.0), None);
        let chaussees = [vers(0.0, -1.0, 6.0), vers(180.0, -1.0, 20.0)];
        assert_eq!(sens(&chaussees, 10.0), Some(0.0));
        assert_eq!(sens(&chaussees, 190.0), None);
        let entre_deux = [vers(0.0, -1.0, 8.0), vers(180.0, 1.0, 6.0)];
        assert_eq!(sens(&entre_deux, 10.0), None);
        assert_eq!(sens(&[vers(0.0, -1.0, 61.0)], 10.0), None);
    }

    #[test]
    fn un_radar_du_sens_oppose_garde_sa_zone() {
        let p = Point::new(46.0, 3.0);
        let zone = |cap| {
            let trace = vec![decaler(p, 180.0, 500.0), decaler(p, 0.0, 1500.0)];
            vec![(Trace::new(trace), 2000.0, cap)]
        };
        assert!(deja_couvert(&zone(None), p, Some(180.0)));
        assert!(deja_couvert(&zone(Some(0.0)), p, Some(10.0)));
        assert!(!deja_couvert(&zone(Some(0.0)), p, Some(180.0)));
        assert!(!deja_couvert(&zone(Some(0.0)), p, None));
    }

    #[test]
    fn sens_publies_lisibles() {
        let sens = sens_publies();
        assert_eq!(sens.len(), SENS.lines().count());
        assert!(sens.len() > 800 && sens.values().all(|(c, _)| (0.0..360.0).contains(c)));
    }

    #[test]
    fn decalage_stable_et_jamais_central() {
        let parts: Vec<f64> = (0..2000).map(|n| part_avant("s", &n.to_string())).collect();
        assert!(
            parts
                .iter()
                .all(|p| (0.15..=0.40).contains(p) || (0.60..=0.85).contains(p))
        );
        let apres = parts.iter().filter(|p| **p > 0.5).count();
        assert!((800..1200).contains(&apres));
        assert_eq!(part_avant("s", "12001"), part_avant("s", "12001"));
        assert_ne!(part_avant("s", "12001"), part_avant("autre", "12001"));
    }

    #[test]
    fn segment_sans_trace_du_radar() {
        let radar = Point::new(46.0, 3.0001);
        let points = vec![
            Point::new(45.95, 3.0),
            Point::new(45.99, 3.0),
            radar,
            Point::new(46.01, 3.0),
            Point::new(46.05, 3.0),
        ];
        let s = segment(points, radar, 2000.0, 0.2, (0.0, f64::INFINITY));
        assert!(s.iter().all(|p| distance_m(*p, radar) > 100.0));
        let l = Trace::new(s).longueur_m();
        assert!((l - 2000.0).abs() < 5.0, "{l}");
    }

    #[test]
    fn la_zone_reste_sur_la_route_du_radar() {
        let axe = |m: f64| decaler(Point::new(46.0, 3.0), 0.0, m);
        let points: Vec<Point> = (0..=50).map(|i| axe(f64::from(i) * 100.0)).collect();
        let manoeuvre = |genre, debut, fin, rue: &str| Manoeuvre {
            temps_s: 0.0,
            longueur_m: 0.0,
            debut,
            fin,
            peage: false,
            rues: vec![rue.into()],
            consigne: crate::valhalla::Consigne {
                genre,
                ..Default::default()
            },
        };
        let trace = Trace::new(points.clone());
        let bornes = |liste: &[Manoeuvre]| {
            let (debut, fin) = meme_route(&trace, liste, 2500.0);
            (debut.round(), fin.round())
        };
        let coupee = [
            manoeuvre(1, 0, 20, "D 74"),
            manoeuvre(26, 20, 21, ""),
            manoeuvre(27, 21, 40, "N 12"),
            manoeuvre(10, 40, 50, "D 791"),
        ];
        assert_eq!(bornes(&coupee), (2100.0, 4000.0));
        let gardee = [
            manoeuvre(1, 0, 20, "N 12"),
            manoeuvre(26, 20, 21, ""),
            manoeuvre(27, 21, 40, "N 12"),
            manoeuvre(8, 40, 50, "D 791"),
        ];
        assert_eq!(bornes(&gardee), (0.0, 5000.0));
        let extremes = |route| {
            let s = segment(points.clone(), axe(2510.0), 1000.0, 0.8, route);
            let m = |p: &Point| trace.projeter(*p).0.round();
            (m(s.first().unwrap()), m(s.last().unwrap()))
        };
        assert_eq!(extremes((0.0, 5000.0)), (1710.0, 2710.0));
        assert_eq!(extremes((2100.0, 4000.0)), (2100.0, 3100.0));
        assert_eq!(extremes((2100.0, 2600.0)), (1710.0, 2710.0));
    }
}
