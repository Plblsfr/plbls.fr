use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::geo::{Point, cap, distance_m};

const VALIDITE: Duration = Duration::from_secs(120);
const PEREMPTION: Duration = Duration::from_secs(900);
const REPONSE_MAX: usize = 32 << 20;
const CHAMPS: &str = "{incidents{type,geometry{type,coordinates},properties{id,iconCategory,magnitudeOfDelay,startTime,endTime,length,delay,roadNumbers,probabilityOfOccurrence}}}";

#[derive(Clone)]
struct Carreau {
    lu: Instant,
    incidents: Arc<Vec<Value>>,
}

pub struct Trafic {
    url: String,
    cle: String,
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

impl Trafic {
    pub fn new(url: &str, cle: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            cle: cle.to_string(),
            http: commun::http::client(Duration::from_secs(8)),
            carreaux: Mutex::default(),
        }
    }

    pub fn actif(&self) -> bool {
        !self.cle.is_empty() && !self.url.is_empty()
    }

    async fn telecharger(&self, (x, y): (i32, i32)) -> Result<Vec<Value>, String> {
        let bbox = format!("{x},{y},{},{}", x + 1, y + 1);
        let reponse = self
            .http
            .get(format!("{}/traffic/services/5/incidentDetails", self.url))
            .query(&[
                ("key", self.cle.as_str()),
                ("bbox", &bbox),
                ("fields", CHAMPS),
                ("language", "fr-FR"),
                ("timeValidityFilter", "present"),
            ])
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        if !reponse.status().is_success() {
            return Err(format!("statut {}", reponse.status().as_u16()));
        }
        let octets = crate::import::lire_borne(reponse, REPONSE_MAX)
            .await
            .ok_or("réponse interrompue ou trop lourde")?;
        let v: Value = serde_json::from_slice(&octets).map_err(|_| "JSON illisible")?;
        lire(&v).ok_or_else(|| "réponse inattendue".into())
    }

    pub async fn dans(&self, so: Point, ne: Point) -> (Etat, Vec<Arc<Vec<Value>>>) {
        if !self.actif() {
            return (Etat::Absent, Vec::new());
        }
        let mut etat = Etat::Frais;
        let mut sortie = Vec::new();
        let mut carreaux = self.carreaux.lock().await;
        carreaux.retain(|_, c| c.lu.elapsed() < PEREMPTION);
        for x in so.lon.floor() as i32..=ne.lon.floor() as i32 {
            for y in so.lat.floor() as i32..=ne.lat.floor() as i32 {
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
                        tracing::warn!("escale : trafic TomTom : {e}");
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
        }
        (etat, sortie)
    }
}
