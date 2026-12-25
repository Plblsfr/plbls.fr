use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use futures_util::future::join_all;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::geo::{Point, Trace, cap, distance_m};

const VALIDITE: Duration = Duration::from_secs(120);
const PEREMPTION: Duration = Duration::from_secs(900);
const REPOS_APRES_ECHEC: Duration = Duration::from_secs(60);
const REPONSE_MAX: usize = 32 << 20;
const PORTEE_M: f64 = 200_000.0;
const COULOIR_M: f64 = 30.0;
const COULOIR_POINT_M: f64 = 15.0;
const COMMUN_M: f64 = 150.0;
const PAS_M: f64 = 100.0;
const FERMETURE_S: i64 = 3600;
const EXCLUSIONS_MAX: usize = 50;
const ABORDS_M: f64 = 500.0;
const CHAMPS: &str = "{incidents{type,geometry{type,coordinates},properties{id,iconCategory,magnitudeOfDelay,startTime,endTime,length,delay,roadNumbers,probabilityOfOccurrence}}}";

#[derive(Default)]
struct Carreau {
    lu: Option<(Instant, Arc<Vec<Value>>)>,
    echec: Option<Instant>,
    en_cours: Option<watch::Receiver<()>>,
}

impl Carreau {
    fn age(&self) -> Duration {
        self.lu
            .as_ref()
            .map_or(Duration::MAX, |(quand, _)| quand.elapsed())
    }

    fn en_echec(&self) -> bool {
        self.echec.is_some_and(|e| e.elapsed() < REPOS_APRES_ECHEC)
    }

    fn telechargement(&self) -> Option<watch::Receiver<()>> {
        self.en_cours
            .clone()
            .filter(|fin| fin.has_changed().is_ok())
    }
}

#[derive(Clone)]
pub struct Trafic {
    url: String,
    cle: String,
    http: reqwest::Client,
    carreaux: Arc<Mutex<HashMap<(i32, i32), Carreau>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Etat {
    Absent,
    Ancien,
    Frais,
}

impl Etat {
    pub fn code(self) -> &'static str {
        match self {
            Etat::Frais => "fraiche",
            Etat::Ancien => "ancienne",
            Etat::Absent => "absente",
        }
    }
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

fn partie_commune(
    ligne: &Trace,
    route: &Trace,
    deux_sens: bool,
    commun_m: f64,
) -> Option<(f64, f64)> {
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
    let (mut debut_m, mut fin_m) = (*lieux.first()?, *lieux.last()?);
    if deux_sens && fin_m < debut_m {
        (debut_m, fin_m) = (fin_m, debut_m);
    }
    (fin_m - debut_m >= commun_m.min(0.4 * longueur)).then_some((debut_m, fin_m))
}

fn abords(route: &Trace, (so, ne): (Point, Point)) -> Option<Trace> {
    let touche = |s: &[Point]| {
        s[0].lat.max(s[1].lat) >= so.lat
            && s[0].lat.min(s[1].lat) <= ne.lat
            && s[0].lon.max(s[1].lon) >= so.lon
            && s[0].lon.min(s[1].lon) <= ne.lon
    };
    let debut = route.points.windows(2).position(touche)?;
    let fin = route.points.windows(2).rposition(touche)?;
    Some(Trace::new(route.points[debut..=fin + 1].to_vec()))
}

pub fn traverse(zone: &Trace, cap: Option<i16>, route: &Trace) -> bool {
    abords(route, zone.bbox(COULOIR_M))
        .is_some_and(|r| partie_commune(zone, &r, cap.is_none(), COMMUN_M).is_some())
}

fn gene(incident: &Value, route: &Trace) -> Option<Gene> {
    let p = &incident["properties"];
    let fermee = p["genre"] == "fermeture";
    let retard_s = match p["retard_s"].as_i64() {
        _ if fermee => FERMETURE_S,
        Some(retard) => retard,
        None => return None,
    };
    if incident["geometry"]["type"] == "Point" {
        let (m, ecart) = route.projeter(sommet(&incident["geometry"]["coordinates"])?);
        let sens = cap(route.point_a(m - 10.0), route.point_a(m + 10.0));
        let oppose = p["cap"]
            .as_f64()
            .is_some_and(|c| (c - sens).to_radians().cos() < 0.0);
        return (fermee && !oppose && ecart <= COULOIR_POINT_M).then_some(Gene {
            debut_m: m - 1.0,
            fin_m: m + 1.0,
            retard_s,
            fermee,
        });
    }
    let ligne = Trace::new(
        incident["geometry"]["coordinates"]
            .as_array()?
            .iter()
            .map(sommet)
            .collect::<Option<_>>()?,
    );
    let commun_m = if fermee { COMMUN_M } else { f64::INFINITY };
    let deux_sens = fermee && p["cap"].is_null();
    partie_commune(&ligne, route, deux_sens, commun_m).map(|(debut_m, fin_m)| Gene {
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
    pub async fn genes(
        &self,
        route: &Trace,
        fermetures: &[Value],
        patience: &mut Duration,
    ) -> (Etat, Vec<Gene>) {
        let proche = Trace::new(route.couper(0.0, PORTEE_M));
        let carreaux: BTreeSet<(i32, i32)> = proche
            .points
            .iter()
            .map(|p| (p.lon.floor() as i32, p.lat.floor() as i32))
            .collect();
        let (so, ne) = proche.bbox(COULOIR_M);
        let (etat, listes) = self.carreaux(carreaux, Some(patience)).await;
        let genes = listes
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
            .chain(fermetures.iter().filter_map(|f| gene(f, route)))
            .collect();
        (etat, genes)
    }

    pub fn new(url: &str, cle: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            cle: cle.to_string(),
            http: commun::http::client(Duration::from_secs(8)),
            carreaux: Arc::default(),
        }
    }

    pub fn json(&self, etat: Etat, longueur_m: f64) -> Value {
        let verifie_m = match etat {
            Etat::Absent => 0.0,
            _ => longueur_m.min(PORTEE_M),
        };
        json!({"etat": etat.code(), "active": self.actif(), "verifie_m": verifie_m.round() as i64})
    }

    fn verrou(&self) -> MutexGuard<'_, HashMap<(i32, i32), Carreau>> {
        self.carreaux.lock().unwrap_or_else(|e| e.into_inner())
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
                .flat_map(|x| lignes.clone().map(move |y| (x, y)))
                .collect(),
            None,
        )
        .await
    }

    async fn rafraichir(&self, lieu: (i32, i32)) {
        let lu = self.telecharger(lieu).await;
        let mut carreaux = self.verrou();
        let carreau = carreaux.entry(lieu).or_default();
        match lu {
            Ok(liste) => {
                carreau.lu = Some((Instant::now(), Arc::new(liste)));
                carreau.echec = None;
            }
            Err(e) => {
                tracing::warn!("escale : trafic TomTom : {e}");
                carreau.echec = Some(Instant::now());
            }
        }
    }

    fn demander(&self, voulus: &BTreeSet<(i32, i32)>) -> Vec<watch::Receiver<()>> {
        let mut carreaux = self.verrou();
        carreaux
            .retain(|_, c| c.age() < PEREMPTION || c.en_echec() || c.telechargement().is_some());
        let mut attentes = Vec::new();
        for lieu in voulus {
            let carreau = carreaux.entry(*lieu).or_default();
            if carreau.age() < VALIDITE || carreau.en_echec() {
                continue;
            }
            attentes.push(carreau.telechargement().unwrap_or_else(|| {
                let (fin, attente) = watch::channel(());
                let (trafic, lieu) = (self.clone(), *lieu);
                tokio::spawn(async move {
                    trafic.rafraichir(lieu).await;
                    drop(fin);
                });
                carreau.en_cours = Some(attente.clone());
                attente
            }));
        }
        attentes
    }

    async fn carreaux(
        &self,
        voulus: BTreeSet<(i32, i32)>,
        patience: Option<&mut Duration>,
    ) -> (Etat, Vec<Arc<Vec<Value>>>) {
        if !self.actif() {
            return (Etat::Absent, Vec::new());
        }
        let attentes = self.demander(&voulus);
        let tous = join_all(attentes.into_iter().map(|mut fin| async move {
            fin.changed().await.ok();
        }));
        if let Some(patience) = patience {
            let debut = Instant::now();
            tokio::time::timeout(*patience, tous).await.ok();
            *patience = patience.saturating_sub(debut.elapsed());
        } else {
            tous.await;
        }
        let carreaux = self.verrou();
        let mut etat = Etat::Frais;
        let mut sortie = Vec::new();
        for lieu in &voulus {
            let lu = carreaux
                .get(lieu)
                .and_then(|c| c.lu.as_ref())
                .filter(|(quand, _)| quand.elapsed() < PEREMPTION);
            etat = etat.min(match lu {
                Some((quand, _)) if quand.elapsed() < VALIDITE => Etat::Frais,
                Some(_) => Etat::Ancien,
                None => Etat::Absent,
            });
            sortie.extend(lu.map(|(_, incidents)| incidents.clone()));
        }
        (etat, sortie)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::{Router, http::StatusCode};

    use super::*;

    async fn serveur(attente: Duration, statut: StatusCode) -> (Trafic, Arc<AtomicUsize>) {
        let appels = Arc::new(AtomicUsize::new(0));
        let compteur = appels.clone();
        let app = Router::new().fallback(move || {
            compteur.fetch_add(1, Ordering::SeqCst);
            async move {
                tokio::time::sleep(attente).await;
                (statut, r#"{"incidents": []}"#)
            }
        });
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", ecoute.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(ecoute, app).await.ok() });
        (Trafic::new(&url, "cle"), appels)
    }

    fn route() -> Trace {
        Trace::new(
            (0..=200)
                .map(|i| Point::new(46.1 + f64::from(i) * 0.001, 3.5))
                .collect(),
        )
    }

    #[tokio::test]
    async fn tomtom_lent_n_attend_pas_et_finit_en_cache() {
        let (trafic, appels) = serveur(Duration::from_millis(400), StatusCode::OK).await;
        let mut patience = Duration::from_millis(50);
        let debut = Instant::now();
        for _ in 0..3 {
            let (etat, _) = trafic.genes(&route(), &[], &mut patience).await;
            assert_eq!(etat, Etat::Absent);
        }
        assert!(debut.elapsed() < Duration::from_millis(300));
        assert_eq!(patience, Duration::ZERO);
        let p = Point::new(46.1, 3.5);
        assert_eq!(trafic.dans(p, p).await.0, Etat::Frais);
        assert_eq!(
            trafic.genes(&route(), &[], &mut patience).await.0,
            Etat::Frais
        );
        assert_eq!(appels.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn echec_retenu() {
        let (trafic, appels) = serveur(Duration::ZERO, StatusCode::INTERNAL_SERVER_ERROR).await;
        let p = Point::new(46.1, 3.5);
        for _ in 0..3 {
            assert_eq!(trafic.dans(p, p).await.0, Etat::Absent);
        }
        assert_eq!(appels.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn zones_traversees_dans_le_bon_sens() {
        let route = route();
        let zone = |cap, points: &[(f64, f64)]| {
            let points = points.iter().map(|(lat, lon)| Point::new(*lat, *lon));
            traverse(&Trace::new(points.collect()), cap, &route)
        };
        let (nord, sud) = ([(46.2, 3.5), (46.22, 3.5)], [(46.22, 3.5), (46.2, 3.5)]);
        assert!(zone(Some(0), &nord) && zone(None, &nord));
        assert!(!zone(Some(180), &sud) && zone(None, &sud));
        assert!(zone(None, &[(46.2, 3.5), (46.2027, 3.5)]));
        assert!(!zone(None, &[(46.2, 3.49), (46.2, 3.51)]));
        assert!(!zone(None, &[(46.2, 3.501), (46.22, 3.501)]));
        assert!(!zone(None, &[(47.2, 3.5), (47.22, 3.5)]));
    }

    #[test]
    fn fermetures_sur_le_trajet() {
        let route = route();
        let fermeture = |genre: &str, cap: Value, coordonnees: Value| {
            gene(
                &json!({"geometry": {"type": genre, "coordinates": coordonnees},
                    "properties": {"genre": "fermeture", "cap": cap}}),
                &route,
            )
        };
        let nord = json!([[3.5, 46.2], [3.5, 46.21]]);
        let sud = json!([[3.5, 46.21], [3.5, 46.2]]);
        assert!(fermeture("LineString", json!(0), nord).is_some_and(|g| g.fermee));
        assert!(fermeture("LineString", json!(180), sud.clone()).is_none());
        assert!(fermeture("LineString", Value::Null, sud).is_some());
        let bout = json!([[3.5, 46.297], [3.5, 46.4]]);
        assert!(fermeture("LineString", json!(0), bout).is_some());
        let dessus = json!([3.5001, 46.2]);
        assert!(fermeture("Point", json!(10), dessus.clone()).is_some());
        assert!(fermeture("Point", json!(180), dessus.clone()).is_none());
        assert!(fermeture("Point", json!(null), json!([3.5004, 46.2])).is_none());
        let g = fermeture("Point", Value::Null, dessus).unwrap();
        let exclus = exclusions(&[g], &route);
        assert!(exclus.len() == 1 && distance_m(exclus[0], Point::new(46.2, 3.5)) < 5.0);
    }
}
