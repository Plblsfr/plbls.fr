use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};

use futures_util::future::join_all;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::geo::{Point, Trace, cap, distance_m};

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
        let mut perimes = Vec::new();
        for lieu in voulus {
            match carreaux.get(&lieu).filter(|c| c.lu.elapsed() < VALIDITE) {
                Some(c) => sortie.push(c.incidents.clone()),
                None => perimes.push(lieu),
            }
        }
        let lus = join_all(perimes.iter().map(|lieu| self.telecharger(*lieu))).await;
        for (lieu, lu) in perimes.into_iter().zip(lus) {
            let ancien = carreaux.get(&lieu).cloned();
            match lu {
                Ok(liste) => {
                    let incidents = Arc::new(liste);
                    sortie.push(incidents.clone());
                    carreaux.insert(
                        lieu,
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
        (etat, sortie)
    }
}
