use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::{
    geo::{Point, Trace, cap, distance_m},
    reglages::Reglages,
};

const VALIDITE: Duration = Duration::from_secs(120);
const PEREMPTION: Duration = Duration::from_secs(900);
const REPONSE_MAX: usize = 32 << 20;
const PORTEE_M: f64 = 200_000.0;
const COULOIR_M: f64 = 30.0;
const PAS_M: f64 = 100.0;
const FERMETURE_S: i64 = 3600;
const EXCLUSIONS_MAX: usize = 50;
const ABORDS_M: f64 = 500.0;
const CHAMPS: &str = "{incidents{type,geometry{type,coordinates},properties{id,iconCategory,magnitudeOfDelay,startTime,endTime,length,delay,roadNumbers,probabilityOfOccurrence}}}";

#[derive(Clone)]
struct Carreau {
    lu: Instant,
    incidents: Arc<Vec<Value>>,
}

pub struct Trafic {
    url: String,
    cle: String,
    here_url: String,
    here_cle: String,
    http: reqwest::Client,
    carreaux: Mutex<HashMap<(i32, i32), Carreau>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Etat {
    Absent,
    Ancien,
    Frais,
}

fn nature(categorie: u64) -> Option<(&'static str, &'static str)> {
    Some(match categorie {
        1 => ("accident", "Accident"),
        2 => ("meteo", "Brouillard"),
        3 => ("obstacle", "Danger sur la route"),
        4 => ("meteo", "Fortes pluies"),
        5 => ("meteo", "Verglas"),
        6 => ("bouchon", "Bouchon"),
        7 => ("voie_fermee", "Voie fermée"),
        8 => ("fermeture", "Route fermée"),
        9 => ("travaux", "Travaux"),
        10 => ("meteo", "Vent fort"),
        11 => ("obstacle", "Route inondée"),
        14 => ("vehicule", "Véhicule en panne"),
        _ => return None,
    })
}

fn sommet(v: &Value) -> Option<Point> {
    Some(Point::new(v[1].as_f64()?, v[0].as_f64()?))
}

pub fn lire(v: &Value) -> Option<Vec<Value>> {
    let liste = v.get("incidents")?.as_array()?;
    Some(
        liste
            .iter()
            .filter_map(|i| {
                let p = &i["properties"];
                let (genre, titre) = nature(p["iconCategory"].as_u64()?)?;
                if !matches!(
                    p["probabilityOfOccurrence"].as_str(),
                    None | Some("certain" | "probable")
                ) {
                    return None;
                }
                let geometrie = &i["geometry"];
                let sommets: Vec<Point> = match geometrie["type"].as_str()? {
                    "Point" => vec![sommet(&geometrie["coordinates"])?],
                    "LineString" => geometrie["coordinates"]
                        .as_array()?
                        .iter()
                        .filter_map(sommet)
                        .collect(),
                    _ => return None,
                };
                let debut = *sommets.first()?;
                let suite = sommets
                    .iter()
                    .find(|s| distance_m(debut, **s) > 50.0)
                    .or(sommets.last())
                    .filter(|s| **s != debut);
                Some(json!({
                    "type": "Feature",
                    "geometry": geometrie,
                    "properties": {
                        "id": format!("t-{}", p["id"].as_str()?),
                        "genre": genre,
                        "titre": titre,
                        "route": p["roadNumbers"][0].as_str().unwrap_or_default(),
                        "cap": suite.map(|s| cap(debut, *s).round() as i64 % 360),
                        "longueur_m": p["length"].as_f64().map(|l| l.round() as i64),
                        "retard_s": p["delay"].as_i64().filter(|d| *d > 0),
                        "debut_at": p["startTime"],
                        "fin_at": p["endTime"],
                        "source": "tomtom",
                    },
                }))
            })
            .collect(),
    )
}

fn nature_here(genre: &str, ferme: bool) -> Option<(&'static str, &'static str)> {
    Some(match genre {
        _ if ferme => ("fermeture", "Route fermée"),
        "accident" => ("accident", "Accident"),
        "congestion" => ("bouchon", "Bouchon"),
        "construction" => ("travaux", "Travaux"),
        "disabledVehicle" => ("vehicule", "Véhicule en panne"),
        "laneRestriction" => ("voie_fermee", "Voie fermée"),
        "roadClosure" => ("fermeture", "Route fermée"),
        "roadHazard" => ("obstacle", "Danger sur la route"),
        "weather" => ("meteo", "Météo dangereuse"),
        _ => return None,
    })
}

fn trace_here(liens: &Value) -> Option<Vec<Point>> {
    let mut sommets: Vec<Point> = Vec::new();
    for lien in liens.as_array()? {
        let points: Vec<Point> = lien["points"]
            .as_array()?
            .iter()
            .map(|p| Some(Point::new(p["lat"].as_f64()?, p["lng"].as_f64()?)))
            .collect::<Option<_>>()?;
        let debut = *points.first()?;
        match sommets.last() {
            Some(fin) if distance_m(*fin, debut) > COULOIR_M => break,
            Some(fin) if *fin == debut => sommets.extend(&points[1..]),
            _ => sommets.extend(&points),
        }
    }
    (sommets.len() > 1).then_some(sommets)
}

pub fn lire_here(v: &Value, maintenant: &str) -> Option<Vec<Value>> {
    let liste = v.get("results")?.as_array()?;
    Some(
        liste
            .iter()
            .filter_map(|i| {
                let d = &i["incidentDetails"];
                let restreint = d["vehicleRestrictions"]
                    .as_array()
                    .is_some_and(|r| !r.is_empty());
                let a_venir = d["startTime"].as_str().is_some_and(|t| t > maintenant);
                let fini = d["endTime"].as_str().is_some_and(|t| t < maintenant);
                if restreint || a_venir || fini {
                    return None;
                }
                let (genre, titre) = nature_here(d["type"].as_str()?, d["roadClosed"] == true)?;
                let sommets = trace_here(&i["location"]["shape"]["links"])?;
                let debut = sommets[0];
                let suite = sommets
                    .iter()
                    .find(|s| distance_m(debut, **s) > 50.0)
                    .or(sommets.last())
                    .filter(|s| **s != debut);
                Some(json!({
                    "type": "Feature",
                    "geometry": {
                        "type": "LineString",
                        "coordinates": sommets.iter().map(|p| [p.lon, p.lat]).collect::<Vec<_>>(),
                    },
                    "properties": {
                        "id": format!("h-{}", d["originalId"].as_str().or(d["id"].as_str())?),
                        "genre": genre,
                        "titre": titre,
                        "route": "",
                        "cap": suite.map(|s| cap(debut, *s).round() as i64 % 360),
                        "longueur_m": i["location"]["length"].as_f64().map(|l| l.round() as i64),
                        "retard_s": null,
                        "debut_at": d["startTime"],
                        "fin_at": d["endTime"],
                        "source": "here",
                    },
                }))
            })
            .collect(),
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gene {
    pub debut_m: f64,
    pub fin_m: f64,
    pub retard_s: i64,
    pub fermee: bool,
}

fn gene(incident: &Value, route: &Trace) -> Option<Gene> {
    let p = &incident["properties"];
    let fermee = p["genre"] == "fermeture";
    let retard_s = match p["retard_s"].as_i64() {
        _ if fermee => FERMETURE_S,
        Some(retard) => retard,
        None => return None,
    };
    let ligne = Trace::new(
        incident["geometry"]["coordinates"]
            .as_array()?
            .iter()
            .map(sommet)
            .collect::<Option<_>>()?,
    );
    let longueur = ligne.longueur_m();
    if longueur <= 0.0 {
        return None;
    }
    let pas = (longueur / PAS_M).round().clamp(2.0, 40.0) as usize;
    let lieux: Vec<f64> = (0..=pas)
        .map(|i| route.projeter(ligne.point_a(longueur * i as f64 / pas as f64)))
        .filter(|(_, ecart)| *ecart <= COULOIR_M)
        .map(|(m, _)| m)
        .collect();
    let (debut_m, fin_m) = (*lieux.first()?, *lieux.last()?);
    (fin_m - debut_m >= 0.4 * longueur).then_some(Gene {
        debut_m,
        fin_m,
        retard_s,
        fermee,
    })
}

pub fn exclusions(genes: &[Gene], route: &Trace) -> Vec<Point> {
    let mut genes: Vec<&Gene> = genes.iter().collect();
    genes.sort_by_key(|g| std::cmp::Reverse(g.retard_s));
    genes
        .iter()
        .flat_map(|g| {
            let debut = g.debut_m.max(ABORDS_M);
            let fin = g.fin_m.min(route.longueur_m() - ABORDS_M);
            let pas = ((fin - debut) / 1000.0).ceil().max(1.0);
            (0..pas as usize)
                .map(move |i| debut + (fin - debut) * (i as f64 + 0.5) / pas)
                .filter(move |_| fin > debut)
        })
        .take(EXCLUSIONS_MAX)
        .map(|m| route.point_a(m))
        .collect()
}

impl Trafic {
    pub async fn genes(&self, route: &Trace) -> Vec<Gene> {
        let proche = Trace::new(route.couper(0.0, PORTEE_M));
        let carreaux: BTreeSet<(i32, i32)> = proche
            .points
            .iter()
            .map(|p| (p.lon.floor() as i32, p.lat.floor() as i32))
            .collect();
        let (so, ne) = proche.bbox(COULOIR_M);
        let (_, listes) = self.carreaux(carreaux).await;
        listes
            .iter()
            .flat_map(|l| l.iter())
            .filter(|i| i["geometry"]["type"] == "LineString")
            .filter(|i| {
                i["geometry"]["coordinates"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(sommet)
                    .any(|p| {
                        (so.lat..=ne.lat).contains(&p.lat) && (so.lon..=ne.lon).contains(&p.lon)
                    })
            })
            .map(|i| (i["properties"]["id"].as_str().unwrap_or_default(), i))
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .filter_map(|i| gene(i, &proche))
            .collect()
    }

    pub fn new(reglages: &Reglages) -> Self {
        Self {
            url: reglages.tomtom_url.trim_end_matches('/').to_string(),
            cle: reglages.tomtom_cle.clone(),
            here_url: reglages.here_url.trim_end_matches('/').to_string(),
            here_cle: reglages.here_cle.clone(),
            http: commun::http::client(Duration::from_secs(8)),
            carreaux: Mutex::default(),
        }
    }

    pub fn actif(&self) -> bool {
        self.tomtom() || self.here()
    }

    fn tomtom(&self) -> bool {
        !self.cle.is_empty() && !self.url.is_empty()
    }

    fn here(&self) -> bool {
        !self.here_cle.is_empty() && !self.here_url.is_empty()
    }

    async fn telecharger(&self, carreau: (i32, i32)) -> Result<Vec<Value>, String> {
        let erreur = if self.tomtom() {
            match self.lire_tomtom(carreau).await {
                Ok(liste) => return Ok(liste),
                Err(e) => format!("TomTom : {e}"),
            }
        } else {
            String::new()
        };
        if !self.here() {
            return Err(erreur);
        }
        if !erreur.is_empty() {
            tracing::warn!("escale : trafic {erreur}, relais par HERE");
        }
        self.lire_here(carreau)
            .await
            .map_err(|e| format!("HERE : {e}"))
    }

    async fn json(&self, requete: reqwest::RequestBuilder) -> Result<Value, String> {
        let reponse = requete
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        if !reponse.status().is_success() {
            return Err(format!("statut {}", reponse.status().as_u16()));
        }
        let octets = crate::import::lire_borne(reponse, REPONSE_MAX)
            .await
            .ok_or("réponse interrompue ou trop lourde")?;
        serde_json::from_slice(&octets).map_err(|_| "JSON illisible".into())
    }

    async fn lire_here(&self, (x, y): (i32, i32)) -> Result<Vec<Value>, String> {
        let zone = format!("bbox:{x},{y},{},{}", x + 1, y + 1);
        let v = self
            .json(
                self.http
                    .get(format!("{}/v7/incidents", self.here_url))
                    .query(&[
                        ("apiKey", self.here_cle.as_str()),
                        ("in", &zone),
                        ("locationReferencing", "shape"),
                    ]),
            )
            .await?;
        let maintenant = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        lire_here(&v, &maintenant).ok_or_else(|| "réponse inattendue".into())
    }

    async fn lire_tomtom(&self, (x, y): (i32, i32)) -> Result<Vec<Value>, String> {
        let bbox = format!("{x},{y},{},{}", x + 1, y + 1);
        let v = self
            .json(
                self.http
                    .get(format!("{}/traffic/services/5/incidentDetails", self.url))
                    .query(&[
                        ("key", self.cle.as_str()),
                        ("bbox", &bbox),
                        ("fields", CHAMPS),
                        ("language", "fr-FR"),
                        ("timeValidityFilter", "present"),
                    ]),
            )
            .await?;
        lire(&v).ok_or_else(|| "réponse inattendue".into())
    }

    pub async fn dans(&self, so: Point, ne: Point) -> (Etat, Vec<Arc<Vec<Value>>>) {
        let lignes = so.lat.floor() as i32..=ne.lat.floor() as i32;
        self.carreaux(
            (so.lon.floor() as i32..=ne.lon.floor() as i32)
                .flat_map(|x| lignes.clone().map(move |y| (x, y))),
        )
        .await
    }

    async fn carreaux(
        &self,
        voulus: impl IntoIterator<Item = (i32, i32)>,
    ) -> (Etat, Vec<Arc<Vec<Value>>>) {
        if !self.actif() {
            return (Etat::Absent, Vec::new());
        }
        let mut etat = Etat::Frais;
        let mut sortie = Vec::new();
        let mut carreaux = self.carreaux.lock().await;
        carreaux.retain(|_, c| c.lu.elapsed() < PEREMPTION);
        for (x, y) in voulus {
            let ancien = carreaux.get(&(x, y)).cloned();
            if let Some(c) = ancien.as_ref().filter(|c| c.lu.elapsed() < VALIDITE) {
                sortie.push(c.incidents.clone());
                continue;
            }
            match self.telecharger((x, y)).await {
                Ok(liste) => {
                    let incidents = Arc::new(liste);
                    sortie.push(incidents.clone());
                    carreaux.insert(
                        (x, y),
                        Carreau {
                            lu: Instant::now(),
                            incidents,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!("escale : trafic {e}");
                    match ancien {
                        Some(c) => {
                            sortie.push(c.incidents);
                            if etat == Etat::Frais {
                                etat = Etat::Ancien;
                            }
                        }
                        None => etat = Etat::Absent,
                    }
                }
            }
        }
        (etat, sortie)
    }
}
