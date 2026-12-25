use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use serde_json::Value;
use sqlx::PgPool;

use super::{
    lire_borne,
    radars::{MEME_PLACE_M, Radar, ecart_de_cap, empreinte},
};
use crate::{
    geo::{Point, cap, distance_m},
    peage::simplifier_texte,
    reglages::Reglages,
};

const PAUSE: Duration = Duration::from_secs(1);
const DELAI: Duration = Duration::from_secs(20);
const ECHECS_MAX: usize = 5;
const FICHE_MAX: usize = 1 << 20;
const ECART_CAP: f64 = 60.0;
const PROCHE_M: f64 = 2000.0;
const HOMONYMES: f64 = 1.5;

#[derive(Debug, PartialEq)]
struct Fiche {
    point: Point,
    direction: Option<(String, String)>,
}

fn lieu(texte: &str) -> String {
    simplifier_texte(texte)
        .split(' ')
        .map(|m| match m {
            "st" => "saint",
            "ste" => "sainte",
            m => m,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn lire_fiche(v: &Value) -> Option<Fiche> {
    let (lon, lat) = v["radargeolocalisation"]
        .as_str()?
        .trim()
        .strip_prefix("POINT")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?
        .split_once(' ')?;
    let texte = v["radardirection"].as_str().unwrap_or_default();
    let texte = lieu(texte.split('(').next().unwrap_or_default());
    let direction = texte
        .split_once(" vers ")
        .filter(|(_, b)| !b.contains(" vers "))
        .map(|(a, b)| (a.to_string(), b.to_string()));
    Some(Fiche {
        point: Point::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?),
        direction,
    })
}

fn cardinal(nom: &str) -> Option<f64> {
    match nom {
        "nord" => Some(0.0),
        "est" => Some(90.0),
        "sud" => Some(180.0),
        "ouest" => Some(270.0),
        _ => None,
    }
}

fn sens(radar: Point, departs: &[Point], arrivees: &[Point]) -> Option<f64> {
    let mut couples: Vec<(f64, Point, Point)> = departs
        .iter()
        .flat_map(|a| arrivees.iter().map(move |b| (*a, *b)))
        .map(|(a, b)| (distance_m(a, radar) + distance_m(radar, b), a, b))
        .collect();
    couples.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (cout, a, b) = *couples.first()?;
    let direction = cap(a, b);
    let coherent = [(a, radar), (radar, b)].iter().all(|(p, q)| {
        distance_m(*p, *q) < PROCHE_M || ecart_de_cap(cap(*p, *q), direction) <= ECART_CAP
    });
    let douteux = couples
        .iter()
        .any(|(c, p, q)| *c < cout * HOMONYMES && ecart_de_cap(cap(*p, *q), direction) > ECART_CAP);
    (distance_m(a, b) >= PROCHE_M && coherent && !douteux).then_some(direction)
}

struct Lecteur<'a> {
    client: &'a reqwest::Client,
    reglages: &'a Reglages,
    communes: HashMap<String, Vec<Point>>,
}

impl Lecteur<'_> {
    async fn json(
        &self,
        requete: reqwest::RequestBuilder,
        absents: &[u16],
    ) -> Result<Option<Value>, String> {
        let reponse = requete
            .timeout(DELAI)
            .send()
            .await
            .map_err(|e| commun::http::cause(&e))?;
        let statut = reponse.status();
        if absents.contains(&statut.as_u16()) {
            return Ok(None);
        }
        if !statut.is_success() {
            return Err(format!("statut {}", statut.as_u16()));
        }
        let octets = lire_borne(reponse, FICHE_MAX)
            .await
            .ok_or("réponse interrompue ou trop lourde")?;
        serde_json::from_slice(&octets)
            .map(Some)
            .map_err(|e| format!("réponse illisible : {e}"))
    }

    async fn chercher(&mut self, nom: &str) -> Result<Vec<Point>, String> {
        if let Some(points) = self.communes.get(nom) {
            return Ok(points.clone());
        }
        let requete = self
            .client
            .get(format!("{}/search", self.reglages.geocodage_url))
            .query(&[
                ("index", "address"),
                ("type", "municipality"),
                ("limit", "20"),
                ("q", nom),
            ]);
        let v = self.json(requete, &[400]).await?.unwrap_or_default();
        let points: Vec<Point> = v["features"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| {
                f["properties"]["name"]
                    .as_str()
                    .is_some_and(|n| lieu(n) == nom)
            })
            .filter_map(|f| {
                let c = &f["geometry"]["coordinates"];
                Some(Point::new(c[1].as_f64()?, c[0].as_f64()?))
            })
            .collect();
        self.communes.insert(nom.to_string(), points.clone());
        Ok(points)
    }

    async fn lire(&mut self, r: &Radar) -> Result<Option<Option<f64>>, String> {
        let requete = self
            .client
            .get(format!("{}/{}", self.reglages.fiches_url, r.numero))
            .query(&[("_format", "json")]);
        let Some(v) = self.json(requete, &[404, 410]).await? else {
            return Ok(None);
        };
        let fiche = lire_fiche(&v).ok_or("fiche de forme inconnue")?;
        if distance_m(fiche.point, r.point) > MEME_PLACE_M {
            return Ok(None);
        }
        let Some((de, vers)) = fiche.direction else {
            return Ok(Some(None));
        };
        if let (Some(a), Some(b)) = (cardinal(&de), cardinal(&vers)) {
            return Ok(Some((ecart_de_cap(a, b) == 180.0).then_some(b)));
        }
        let (departs, arrivees) = (self.chercher(&de).await?, self.chercher(&vers).await?);
        Ok(Some(sens(r.point, &departs, &arrivees)))
    }
}

pub async fn completer(
    client: &reqwest::Client,
    reglages: &Reglages,
    pool: &PgPool,
    secret: &str,
    radars: &[Radar],
) -> Result<HashMap<String, f64>, sqlx::Error> {
    let cle = |r: &Radar| {
        let place = format!("{} {} {}", r.numero, r.point.lat, r.point.lon);
        empreinte(secret, "sens", &place)
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect::<String>()
    };
    let voulus: Vec<(String, &Radar)> = radars
        .iter()
        .filter(|r| r.precis && !r.tourelle)
        .filter(|r| r.numero.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|r| (cle(r), r))
        .collect();
    let connus: HashSet<String> = sqlx::query_scalar("SELECT cle FROM radar_sens")
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect();
    let mut lecteur = Lecteur {
        client,
        reglages,
        communes: HashMap::new(),
    };
    let mut echecs = 0usize;
    let manquants = voulus.iter().filter(|(c, _)| !connus.contains(c));
    for (i, (cle, r)) in manquants.enumerate() {
        if reglages.fiches_url.is_empty() {
            break;
        }
        if i > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        match lecteur.lire(r).await {
            Ok(None) => echecs = 0,
            Ok(Some(cap)) => {
                echecs = 0;
                sqlx::query("INSERT INTO radar_sens (cle, cap) VALUES ($1, $2) ON CONFLICT (cle) DO NOTHING")
                    .bind(cle)
                    .bind(cap)
                    .execute(pool)
                    .await?;
            }
            Err(e) => {
                echecs += 1;
                if echecs >= ECHECS_MAX {
                    tracing::warn!("escale : lecture du sens des radars arrêtée : {e}");
                    break;
                }
            }
        }
    }
    let caps: HashMap<String, f64> =
        sqlx::query_as("SELECT cle, cap FROM radar_sens WHERE cap IS NOT NULL")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
    Ok(voulus
        .into_iter()
        .filter_map(|(cle, r)| Some((r.numero.clone(), *caps.get(&cle)?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fiches_de_la_carte() {
        let fiche = |direction: &str| {
            lire_fiche(&json!({"radardirection": direction, "radargeolocalisation": "POINT (1.281467 47.540291)"}))
                .unwrap()
        };
        let sens = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        let f = fiche("TOURS vers BLOIS");
        assert_eq!(f.point, Point::new(47.540291, 1.281467));
        assert_eq!(f.direction, sens("tours", "blois"));
        assert_eq!(
            fiche("St Nazaire vers St Brevin les Pins  (Nord / Sud)").direction,
            sens("saint nazaire", "saint brevin les pins")
        );
        assert_eq!(fiche("Deux sens").direction, None);
        assert_eq!(fiche("").direction, None);
        assert_eq!(lire_fiche(&json!({"radardirection": "A vers B"})), None);
    }

    #[test]
    fn sens_entre_deux_communes() {
        let (tours, blois) = (Point::new(47.394, 0.685), Point::new(47.586, 1.336));
        let radar = Point::new(47.540291, 1.281467);
        let direction = sens(radar, &[tours], &[blois]).unwrap();
        assert!((60.0..75.0).contains(&direction), "{direction}");
        assert_eq!(sens(radar, &[tours], &[]), None);
        let loin = Point::new(43.6, 1.44);
        assert_eq!(sens(loin, &[tours], &[blois]), None);
        let homonyme = Point::new(47.45, 1.9);
        assert_eq!(sens(radar, &[tours, homonyme], &[blois]), None);
    }
}
