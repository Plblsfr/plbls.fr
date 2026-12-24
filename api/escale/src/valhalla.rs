use std::time::Duration;

use serde_json::{Value, json};

use crate::geo::{Point, Trace, decoder_polyline6, distance_m, encoder_polyline6};

const REPONSE_MAX: usize = 32 << 20;
const MORCEAU_M: f64 = 100_000.0;
const MORCEAU_POINTS: usize = 8000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lieu {
    pub point: Point,
    pub arret: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub eviter_peages: bool,
    pub eviter_autoroutes: bool,
    pub eviter_ferries: bool,
    pub exclure_peages: bool,
    pub guidage: bool,
    pub cap: Option<u16>,
    pub exclusions: Vec<Point>,
}

#[derive(Clone, Debug)]
pub struct Manoeuvre {
    pub temps_s: f64,
    pub longueur_m: f64,
    pub debut: usize,
    pub fin: usize,
    pub peage: bool,
    pub rues: Vec<String>,
    pub consigne: Consigne,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Consigne {
    pub genre: u64,
    pub sortie: u64,
    pub numero: String,
    pub panneau: String,
    pub voies: Vec<(u64, u64)>,
    pub texte: String,
    pub alerte: String,
    pub avant: String,
    pub apres: String,
}

fn lire_consigne(m: &Value) -> Consigne {
    let texte = |cle: &str| m[cle].as_str().unwrap_or_default().to_string();
    let signe = |cle: &str, limite: usize, separateur: &str| {
        m["sign"][cle]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["text"].as_str())
            .take(limite)
            .collect::<Vec<_>>()
            .join(separateur)
    };
    Consigne {
        genre: m["type"].as_u64().unwrap_or(0),
        sortie: m["roundabout_exit_count"].as_u64().unwrap_or(0),
        numero: signe("exit_number_elements", usize::MAX, "/"),
        panneau: signe("exit_toward_elements", 2, ", "),
        voies: m["lanes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                (
                    v["directions"].as_u64().unwrap_or(0),
                    v["active"].as_u64().unwrap_or(0),
                )
            })
            .collect(),
        texte: texte("instruction"),
        alerte: texte("verbal_transition_alert_instruction"),
        avant: texte("verbal_pre_transition_instruction"),
        apres: texte("verbal_post_transition_instruction"),
    }
}

#[derive(Clone, Debug)]
pub struct Leg {
    pub distance_m: f64,
    pub temps_s: f64,
    pub fin: usize,
}

#[derive(Clone, Debug)]
pub struct Itineraire {
    pub points: Vec<Point>,
    pub manoeuvres: Vec<Manoeuvre>,
    pub legs: Vec<Leg>,
    pub a_peage: bool,
}

impl Itineraire {
    pub fn distance_m(&self) -> f64 {
        self.legs.iter().map(|l| l.distance_m).sum()
    }
}

#[derive(Debug, PartialEq)]
pub enum ErreurRoutage {
    NonConfigure,
    SansItineraire,
    Injoignable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentPeage {
    pub debut_m: f64,
    pub fin_m: f64,
    pub noeuds: Vec<Point>,
}

pub struct Client {
    url: String,
    http: reqwest::Client,
}

fn nombre(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn indice(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}

pub fn trivial(lieux: &[Lieu]) -> Option<Itineraire> {
    let premier = lieux.first()?;
    let total: f64 = lieux
        .windows(2)
        .map(|w| distance_m(w[0].point, w[1].point))
        .sum();
    (total < 20.0).then(|| Itineraire {
        points: vec![premier.point],
        manoeuvres: Vec::new(),
        legs: lieux
            .iter()
            .skip(1)
            .filter(|l| l.arret)
            .map(|_| Leg {
                distance_m: 0.0,
                temps_s: 0.0,
                fin: 0,
            })
            .collect(),
        a_peage: false,
    })
}

pub fn lire_itineraire(v: &Value) -> Option<Itineraire> {
    let legs = v.get("trip")?.get("legs")?.as_array()?;
    if legs.is_empty() {
        return None;
    }
    let mut it = Itineraire {
        points: Vec::new(),
        manoeuvres: Vec::new(),
        legs: Vec::new(),
        a_peage: v["trip"]["summary"]["has_toll"].as_bool().unwrap_or(false),
    };
    for leg in legs {
        let forme = decoder_polyline6(leg.get("shape")?.as_str()?)?;
        if forme.is_empty() {
            return None;
        }
        let decalage = it.points.len().saturating_sub(1);
        if it.points.is_empty() {
            it.points.extend(&forme);
        } else {
            it.points.extend(&forme[1..]);
        }
        let n = forme.len() - 1;
        let mut temps = 0.0;
        let mut longueur = 0.0;
        for m in leg["maneuvers"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let man = Manoeuvre {
                temps_s: nombre(&m["time"]),
                longueur_m: nombre(&m["length"]) * 1000.0,
                debut: decalage + indice(&m["begin_shape_index"]).min(n),
                fin: decalage + indice(&m["end_shape_index"]).min(n),
                peage: m["toll"].as_bool().unwrap_or(false),
                rues: m["street_names"]
                    .as_array()
                    .map(|l| {
                        l.iter()
                            .filter_map(|s| s.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                consigne: lire_consigne(m),
            };
            temps += man.temps_s;
            longueur += man.longueur_m;
            it.a_peage |= man.peage;
            it.manoeuvres.push(man);
        }
        let resume = &leg["summary"];
        it.a_peage |= resume["has_toll"].as_bool().unwrap_or(false);
        it.legs.push(Leg {
            distance_m: if resume["length"].is_null() {
                longueur
            } else {
                nombre(&resume["length"]) * 1000.0
            },
            temps_s: if it.manoeuvres.is_empty() {
                nombre(&resume["time"])
            } else {
                temps
            },
            fin: decalage + n,
        });
    }
    Some(it)
}

pub fn segments_par_manoeuvres(it: &Itineraire, trace: &Trace) -> Vec<SegmentPeage> {
    let mut sortie: Vec<SegmentPeage> = Vec::new();
    for m in it.manoeuvres.iter().filter(|m| m.peage) {
        let (d, f) = (
            trace.cumul_m.get(m.debut).copied().unwrap_or(0.0),
            trace.cumul_m.get(m.fin).copied().unwrap_or(0.0),
        );
        match sortie.last_mut() {
            Some(s) if (s.fin_m - d).abs() < 1.0 => s.fin_m = f,
            _ => sortie.push(SegmentPeage {
                debut_m: d,
                fin_m: f,
                noeuds: Vec::new(),
            }),
        }
    }
    sortie
}

fn est_gare(arete: &Value) -> bool {
    let t = arete["end_node"]["type"].as_str().unwrap_or_default();
    t.contains("toll")
}

pub fn lire_peages(v: &Value, entree: &[Point]) -> Option<Vec<SegmentPeage>> {
    let aretes = v.get("edges")?.as_array()?;
    let forme = v
        .get("shape")
        .and_then(Value::as_str)
        .and_then(decoder_polyline6)
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| entree.to_vec());
    let trace = Trace::new(entree.to_vec());
    let position = |i: &Value| -> Option<(f64, Point)> {
        let p = *forme.get(indice(i)).or(forme.last())?;
        Some((trace.projeter(p).0, p))
    };
    let mut sortie = Vec::new();
    let mut courant: Option<SegmentPeage> = None;
    let mut en_attente: Vec<Point> = Vec::new();
    for (k, a) in aretes.iter().enumerate() {
        let peage = a["toll"].as_bool().unwrap_or(false);
        let (debut, _) = position(&a["begin_shape_index"])?;
        let (fin, p_fin) = position(&a["end_shape_index"])?;
        if peage {
            let s = courant.get_or_insert_with(|| SegmentPeage {
                debut_m: debut,
                fin_m: debut,
                noeuds: std::mem::take(&mut en_attente),
            });
            s.fin_m = fin;
            if est_gare(a) {
                s.noeuds.push(p_fin);
            }
        } else {
            if let Some(s) = courant.take() {
                sortie.push(s);
            }
            en_attente.clear();
            let suivante_peage = aretes
                .get(k + 1)
                .is_some_and(|b| b["toll"].as_bool().unwrap_or(false));
            if est_gare(a) && suivante_peage {
                en_attente.push(p_fin);
            }
        }
    }
    sortie.extend(courant);
    Some(sortie)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limite {
    pub debut: usize,
    pub kmh: Option<u64>,
    pub double_sens: bool,
}

pub fn lire_limites(v: &Value, decalage: usize) -> Vec<Limite> {
    v["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| Limite {
            debut: decalage + indice(&a["begin_shape_index"]),
            kmh: a["speed_limit"].as_u64().filter(|l| (5..=130).contains(l)),
            double_sens: a["traversability"] == "both",
        })
        .collect()
}

fn morceaux(it: &Itineraire) -> Vec<(usize, usize)> {
    let trace = Trace::new(it.points.clone());
    let mut sortie = Vec::new();
    let mut debut = 0;
    for i in 1..it.points.len() {
        if i == it.points.len() - 1
            || i - debut >= MORCEAU_POINTS
            || trace.cumul_m[i] - trace.cumul_m[debut] >= MORCEAU_M
            || it.legs.iter().any(|l| l.fin == i)
        {
            sortie.push((debut, i));
            debut = i;
        }
    }
    sortie
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arete {
    pub point: Point,
    pub cap: f64,
    pub ecart_m: f64,
    pub classe: String,
    pub bretelle: bool,
    pub vitesse: u32,
}

pub fn lire_aretes(v: &Value) -> Vec<Arete> {
    v[0]["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let nature = &a["edge"]["classification"];
            let limite = a["edge_info"]["speed_limit"].as_u64().filter(|l| *l > 0);
            Some(Arete {
                point: Point::new(a["correlated_lat"].as_f64()?, a["correlated_lon"].as_f64()?),
                cap: a["heading"].as_f64()?,
                ecart_m: a["distance"].as_f64()?,
                classe: nature["classification"].as_str()?.to_string(),
                bretelle: nature["link"].as_bool().unwrap_or(false),
                vitesse: limite
                    .or(a["edge"]["speeds"]["default"].as_u64())
                    .unwrap_or(0) as u32,
            })
        })
        .collect()
}

impl Client {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            http: commun::http::client(Duration::from_secs(20)),
        }
    }

    pub fn configure(&self) -> bool {
        !self.url.is_empty()
    }

    async fn poster(&self, chemin: &str, corps: &Value) -> Result<Value, ErreurRoutage> {
        if self.url.is_empty() {
            return Err(ErreurRoutage::NonConfigure);
        }
        let reponse = self
            .http
            .post(format!("{}{chemin}", self.url))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(corps.to_string())
            .send()
            .await
            .map_err(|_| ErreurRoutage::Injoignable)?;
        let statut = reponse.status();
        let octets = crate::import::lire_borne(reponse, REPONSE_MAX)
            .await
            .ok_or(ErreurRoutage::Injoignable)?;
        let v: Value = serde_json::from_slice(&octets).unwrap_or(Value::Null);
        if statut.is_success() {
            return Ok(v);
        }
        if statut.as_u16() == 400 && !v["error_code"].is_null() {
            return Err(ErreurRoutage::SansItineraire);
        }
        Err(ErreurRoutage::Injoignable)
    }

    pub fn requete_itineraire(lieux: &[Lieu], o: &Options) -> Value {
        let preference = |eviter: bool, defaut: f64| if eviter { 0.0 } else { defaut };
        let mut positions = lieux
            .iter()
            .map(|l| {
                json!({
                    "lat": l.point.lat, "lon": l.point.lon,
                    "type": if l.arret { "break" } else { "through" },
                })
            })
            .collect::<Vec<_>>();
        if let (Some(cap), Some(depart)) = (o.cap, positions.first_mut()) {
            depart["heading"] = json!(cap);
        }
        let mut corps = json!({
            "locations": positions,
            "costing": "auto",
            "costing_options": {"auto": {
                "use_tolls": preference(o.eviter_peages || o.exclure_peages, 0.5),
                "exclude_tolls": o.eviter_peages || o.exclure_peages,
                "use_highways": preference(o.eviter_autoroutes, 1.0),
                "use_ferry": preference(o.eviter_ferries, 0.5),
            }},
            "units": "kilometers",
            "language": "fr-FR",
            "directions_type": if o.guidage { "instructions" } else { "maneuvers" },
            "turn_lanes": o.guidage,
        });
        if !o.exclusions.is_empty() {
            corps["exclude_locations"] = o
                .exclusions
                .iter()
                .map(|p| json!({"lat": p.lat, "lon": p.lon}))
                .collect();
        }
        corps
    }

    pub async fn itineraire(
        &self,
        lieux: &[Lieu],
        o: &Options,
    ) -> Result<Itineraire, ErreurRoutage> {
        if self.url.is_empty() {
            return Err(ErreurRoutage::NonConfigure);
        }
        if let Some(t) = trivial(lieux) {
            return Ok(t);
        }
        let v = self
            .poster("/route", &Self::requete_itineraire(lieux, o))
            .await?;
        lire_itineraire(&v).ok_or(ErreurRoutage::Injoignable)
    }

    pub async fn aretes(&self, p: Point, rayon_m: u32) -> Result<Vec<Arete>, ErreurRoutage> {
        let corps = json!({
            "locations": [{"lat": p.lat, "lon": p.lon, "radius": rayon_m,
                "search_filter": {"min_road_class": "residential"}}],
            "costing": "auto",
            "verbose": true,
        });
        Ok(lire_aretes(&self.poster("/locate", &corps).await?))
    }

    pub async fn passage(
        &self,
        avant: Point,
        milieu: Point,
        cap: f64,
        apres: Point,
    ) -> Result<Itineraire, ErreurRoutage> {
        let lieu = |point, arret| Lieu { point, arret };
        let mut corps = Self::requete_itineraire(
            &[lieu(avant, true), lieu(milieu, false), lieu(apres, true)],
            &Options::default(),
        );
        corps["locations"][1]["heading"] = json!(cap.round() as i64 % 360);
        let v = self.poster("/route", &corps).await?;
        lire_itineraire(&v).ok_or(ErreurRoutage::Injoignable)
    }

    pub async fn limites(&self, it: &Itineraire) -> Vec<Limite> {
        let mut sortie: Vec<Limite> = Vec::new();
        for (debut, fin) in morceaux(it) {
            let corps = json!({
                "encoded_polyline": encoder_polyline6(&it.points[debut..=fin]),
                "shape_match": "edge_walk",
                "costing": "auto",
                "filters": {
                    "attributes": ["edge.speed_limit", "edge.traversability", "edge.begin_shape_index", "edge.end_shape_index"],
                    "action": "include",
                },
            });
            let lues = match self.poster("/trace_attributes", &corps).await {
                Ok(v) => lire_limites(&v, debut),
                Err(_) => vec![Limite {
                    debut,
                    kmh: None,
                    double_sens: false,
                }],
            };
            for l in lues {
                if sortie.last().map(|p| (p.kmh, p.double_sens)) != Some((l.kmh, l.double_sens)) {
                    sortie.push(l);
                }
            }
        }
        sortie
    }

    pub async fn peages(&self, points: &[Point]) -> Result<Vec<SegmentPeage>, ErreurRoutage> {
        if points.len() < 2 {
            return Ok(Vec::new());
        }
        let corps = json!({
            "encoded_polyline": encoder_polyline6(points),
            "shape_match": "edge_walk",
            "costing": "auto",
            "filters": {
                "attributes": ["edge.toll", "edge.length", "edge.begin_shape_index", "edge.end_shape_index", "node.type"],
                "action": "include",
            },
        });
        let v = self.poster("/trace_attributes", &corps).await?;
        lire_peages(&v, points).ok_or(ErreurRoutage::Injoignable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(lat: f64, lon: f64) -> Point {
        Point::new(lat, lon)
    }

    #[test]
    fn legs_concatenes() {
        let a = vec![p(46.0, 3.0), p(46.0, 3.1), p(46.0, 3.2)];
        let b = vec![p(46.0, 3.2), p(46.0, 3.3)];
        let v = json!({"trip": {"summary": {"has_toll": false}, "legs": [
            {"shape": encoder_polyline6(&a), "summary": {"length": 15.4, "time": 600},
             "maneuvers": [{"time": 400, "length": 7.7, "begin_shape_index": 0, "end_shape_index": 1, "street_names": ["A6"]},
                           {"time": 200, "length": 7.7, "begin_shape_index": 1, "end_shape_index": 2, "toll": true,
                            "type": 26, "roundabout_exit_count": 2, "instruction": "Entrez dans le rond-point.",
                            "verbal_pre_transition_instruction": "Prenez la 2e sortie.",
                            "lanes": [{"directions": 2}, {"directions": 34, "valid": 32}, {"directions": 32, "active": 32}],
                            "sign": {"exit_number_elements": [{"text": "12"}, {"text": "12a"}],
                                     "exit_toward_elements": [{"text": "Lyon"}, {"text": "Moulins"}, {"text": "Nevers"}]}}]},
            {"shape": encoder_polyline6(&b), "summary": {"length": 7.7},
             "maneuvers": [{"time": 300, "length": 7.7, "begin_shape_index": 0, "end_shape_index": 1}]}
        ]}});
        let it = lire_itineraire(&v).unwrap();
        assert_eq!(it.points.len(), 4);
        assert_eq!(it.legs.len(), 2);
        assert_eq!((it.legs[0].fin, it.legs[1].fin), (2, 3));
        assert!((it.distance_m() - 23_100.0).abs() < 1e-6);
        assert_eq!((it.manoeuvres[2].debut, it.manoeuvres[2].fin), (2, 3));
        assert!(it.a_peage);
        assert_eq!(it.manoeuvres[0].rues, ["A6"]);
        assert_eq!(it.manoeuvres[0].consigne, Consigne::default());
        assert_eq!(
            it.manoeuvres[1].consigne,
            Consigne {
                genre: 26,
                sortie: 2,
                numero: "12/12a".into(),
                panneau: "Lyon, Moulins".into(),
                voies: vec![(2, 0), (34, 0), (32, 32)],
                texte: "Entrez dans le rond-point.".into(),
                avant: "Prenez la 2e sortie.".into(),
                ..Consigne::default()
            }
        );
        let segments = segments_par_manoeuvres(&it, &Trace::new(it.points.clone()));
        assert_eq!(segments.len(), 1);
        assert!(segments[0].noeuds.is_empty() && segments[0].debut_m > 7_000.0);
        assert!(lire_itineraire(&json!({"trip": {"legs": []}})).is_none());
        assert!(lire_itineraire(&json!({"trip": {"legs": [{"shape": "_"}]}})).is_none());
    }

    #[test]
    fn peages_par_aretes() {
        let points: Vec<Point> = (0..6).map(|i| p(46.0, 3.0 + f64::from(i) * 0.1)).collect();
        let v = json!({"edges": [
            {"toll": false, "begin_shape_index": 0, "end_shape_index": 1, "end_node": {"type": "toll_booth"}},
            {"toll": true, "begin_shape_index": 1, "end_shape_index": 2, "end_node": {"type": "street_intersection"}},
            {"toll": true, "begin_shape_index": 2, "end_shape_index": 3, "end_node": {"type": "toll_gantry"}},
            {"toll": false, "begin_shape_index": 3, "end_shape_index": 4},
            {"toll": true, "begin_shape_index": 4, "end_shape_index": 5}
        ]});
        let s = lire_peages(&v, &points).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].noeuds, vec![points[1], points[3]]);
        assert!(s[1].noeuds.is_empty());
        let t = Trace::new(points.clone());
        assert!(
            (s[0].debut_m - t.cumul_m[1]).abs() < 1.0 && (s[0].fin_m - t.cumul_m[3]).abs() < 1.0
        );
        assert!(lire_peages(&json!({}), &points).is_none());
    }

    #[test]
    fn requete_et_trivial() {
        let lieux = [
            Lieu {
                point: p(46.0, 3.0),
                arret: true,
            },
            Lieu {
                point: p(46.5, 3.0),
                arret: false,
            },
            Lieu {
                point: p(47.0, 3.0),
                arret: true,
            },
        ];
        let r = Client::requete_itineraire(
            &lieux,
            &Options {
                eviter_autoroutes: true,
                ..Default::default()
            },
        );
        assert_eq!(r["locations"][1]["type"], "through");
        assert_eq!(r["costing_options"]["auto"]["use_highways"], 0.0);
        assert_eq!(r["costing_options"]["auto"]["exclude_tolls"], false);
        let r = Client::requete_itineraire(
            &lieux,
            &Options {
                exclure_peages: true,
                ..Default::default()
            },
        );
        assert_eq!(r["costing_options"]["auto"]["exclude_tolls"], true);
        assert!(trivial(&lieux).is_none());
        let memes = [
            lieux[0],
            Lieu {
                point: p(46.00001, 3.0),
                arret: true,
            },
        ];
        assert_eq!(trivial(&memes).unwrap().legs.len(), 1);
    }
}
