use serde_json::{Value, json};

use crate::geo::{Point, Trace};

pub const COULOIR_M: f64 = 3000.0;
pub const FRAICHEUR_JOURS: i32 = 7;
pub const CARBURANTS: [&str; 6] = ["gazole", "sp95", "sp98", "e10", "e85", "gplc"];
pub const CARBURANT_DEFAUT: &str = "e10";
pub const CONSO_DEFAUT_L_100: f64 = 6.5;

#[derive(Clone, Debug)]
pub struct Station {
    pub id: i64,
    pub nom: String,
    pub adresse: String,
    pub ville: String,
    pub point: Point,
    pub prix_mil: u32,
    pub maj: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Plein {
    pub station: Option<Station>,
    pub m: f64,
}

impl Plein {
    pub fn json(&self, decalage_m: f64) -> Value {
        let km = ((self.m - decalage_m) / 100.0).round() / 10.0;
        match &self.station {
            Some(s) => json!({
                "station_id": s.id, "adresse": s.adresse, "ville": s.ville,
                "lat": s.point.lat, "lon": s.point.lon, "km": km, "prix_litre_mil": s.prix_mil,
            }),
            None => json!({
                "station_id": null, "adresse": "", "ville": "", "lat": null, "lon": null,
                "km": km, "prix_litre_mil": null,
            }),
        }
    }
}

pub fn prix_moyen(stations: &[Station], trace: &Trace) -> Option<(u32, usize)> {
    let dans: Vec<u32> = stations
        .iter()
        .filter(|s| trace.distance_au_trace(s.point) <= COULOIR_M)
        .map(|s| s.prix_mil)
        .collect();
    if dans.is_empty() {
        return None;
    }
    let somme: u64 = dans.iter().map(|p| u64::from(*p)).sum();
    Some((
        (somme as f64 / dans.len() as f64).round() as u32,
        dans.len(),
    ))
}

pub fn litres(distance_m: f64, conso_l_100: f64) -> f64 {
    distance_m / 1000.0 * conso_l_100 / 100.0
}

pub fn montant_cents(litres: f64, prix_mil: u32) -> u32 {
    (litres * f64::from(prix_mil) / 10.0).round() as u32
}

pub fn pleins(stations: &[Station], trace: &Trace, autonomie_m: f64) -> Vec<Plein> {
    let total = trace.longueur_m();
    let mut couloir: Vec<(f64, &Station)> = stations
        .iter()
        .filter_map(|s| {
            let (m, e) = trace.projeter(s.point);
            (e <= COULOIR_M).then_some((m, s))
        })
        .collect();
    couloir.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut sortie = Vec::new();
    let mut dernier = 0.0;
    while total - dernier > autonomie_m && autonomie_m > 0.0 && sortie.len() < 100 {
        let (bas, haut) = (dernier + 0.55 * autonomie_m, dernier + 0.8 * autonomie_m);
        let moins_chere = couloir
            .iter()
            .filter(|(m, _)| *m >= bas && *m <= haut)
            .min_by_key(|(_, s)| s.prix_mil);
        let derniere = couloir
            .iter()
            .rev()
            .find(|(m, _)| *m > dernier + 1.0 && *m <= haut);
        let plein = match moins_chere.or(derniere) {
            Some((m, s)) => Plein {
                station: Some((*s).clone()),
                m: *m,
            },
            None => Plein {
                station: None,
                m: haut,
            },
        };
        dernier = plein.m;
        sortie.push(plein);
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace() -> Trace {
        Trace::new(
            (0..=100)
                .map(|i| Point::new(44.0 + f64::from(i) * 10.0 / 111.195, 2.0))
                .collect(),
        )
    }

    fn station(id: i64, km: f64, ecart_lon: f64, prix: u32) -> Station {
        Station {
            id,
            nom: String::new(),
            adresse: String::new(),
            ville: String::new(),
            point: Point::new(44.0 + km / 111.195, 2.0 + ecart_lon),
            prix_mil: prix,
            maj: None,
        }
    }

    #[test]
    fn moyenne_du_couloir() {
        let t = trace();
        let stations = [
            station(1, 100.0, 0.01, 1800),
            station(2, 200.0, 0.02, 1700),
            station(3, 300.0, 0.2, 1000),
        ];
        assert_eq!(prix_moyen(&stations, &t), Some((1750, 2)));
        assert_eq!(prix_moyen(&stations[2..], &t), None);
        let l = litres(652_000.0, 6.0);
        assert!((l - 39.12).abs() < 1e-9);
        assert_eq!(montant_cents(l, 1789), 6999);
    }

    #[test]
    fn pleins_selon_l_autonomie() {
        let t = trace();
        let stations = [
            station(1, 300.0, 0.0, 1900),
            station(2, 400.0, 0.0, 1700),
            station(3, 450.0, 0.0, 1800),
            station(4, 700.0, 0.1, 1500),
        ];
        let p = pleins(&stations, &t, 620_000.0);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].station.as_ref().map(|s| s.id), Some(2));
        let p = pleins(&stations[..1], &t, 500_000.0);
        assert_eq!(
            p.iter()
                .map(|x| x.station.as_ref().map(|s| s.id))
                .collect::<Vec<_>>(),
            [Some(1), None]
        );
        assert!(pleins(&stations, &t, 1_200_000.0).is_empty());
    }
}
