use chrono::{DateTime, Duration, Utc};

use crate::{
    geo::{Trace, distance_m},
    valhalla::Itineraire,
};

const RESTE_MIN_S: f64 = 600.0;

#[derive(Clone, Debug)]
pub struct Chrono {
    pub trace: Trace,
    pub temps: Vec<f64>,
}

fn interpoler(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let i = xs.partition_point(|v| *v < x);
    if i == 0 {
        return ys[0];
    }
    if i >= xs.len() {
        return ys[ys.len() - 1];
    }
    let (x0, x1) = (xs[i - 1], xs[i]);
    if x1 <= x0 {
        return ys[i];
    }
    ys[i - 1] + (ys[i] - ys[i - 1]) * (x - x0) / (x1 - x0)
}

impl Chrono {
    pub fn conduite_a(&self, m: f64) -> f64 {
        interpoler(&self.trace.cumul_m, &self.temps, m)
    }

    pub fn position_pour(&self, t: f64) -> f64 {
        interpoler(&self.temps, &self.trace.cumul_m, t)
    }

    pub fn total_s(&self) -> f64 {
        self.temps.last().copied().unwrap_or(0.0)
    }
}

pub fn chronologie(it: &Itineraire) -> Chrono {
    let trace = Trace::new(it.points.clone());
    let n = trace.points.len();
    let mut delta = vec![0.0; n];
    for m in &it.manoeuvres {
        let (debut, fin) = (
            m.debut.min(n.saturating_sub(1)),
            m.fin.min(n.saturating_sub(1)),
        );
        let longueur = trace.cumul_m[fin] - trace.cumul_m[debut];
        if fin > debut && longueur > 0.0 {
            for (i, d) in delta.iter_mut().enumerate().take(fin + 1).skip(debut + 1) {
                *d += m.temps_s * (trace.cumul_m[i] - trace.cumul_m[i - 1]) / longueur;
            }
        } else if fin > debut {
            delta[fin] += m.temps_s;
        } else if n > 1 {
            delta[fin.max(1)] += m.temps_s;
        }
    }
    if it.manoeuvres.is_empty() && n > 1 {
        let total: f64 = it.legs.iter().map(|l| l.temps_s).sum();
        let longueur = trace.longueur_m();
        if longueur > 0.0 {
            for (d, w) in delta.iter_mut().skip(1).zip(trace.points.windows(2)) {
                *d = total * distance_m(w[0], w[1]) / longueur;
            }
        }
    }
    let mut temps = Vec::with_capacity(n);
    let mut cumul = 0.0;
    for d in delta {
        cumul += d;
        temps.push(cumul);
    }
    Chrono { trace, temps }
}

#[derive(Clone, Copy, Debug)]
pub struct Pauses {
    pub actives: bool,
    pub toutes_s: f64,
    pub duree_s: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halte {
    pub m: f64,
    pub debut_s: f64,
    pub fin_s: f64,
    pub pause: bool,
}

#[derive(Clone, Debug)]
pub struct Deroule {
    pub depart: DateTime<Utc>,
    pub chrono: Chrono,
    pub fin_m: f64,
    pub haltes: Vec<Halte>,
}

pub fn derouler(
    chrono: &Chrono,
    depart: DateTime<Utc>,
    arrets: &[(f64, u32)],
    pauses: &Pauses,
    fin_m: f64,
) -> Deroule {
    let t_fin = chrono.conduite_a(fin_m);
    let mut arrets: Vec<(f64, u32)> = arrets
        .iter()
        .copied()
        .filter(|a| a.0 <= fin_m + 1e-6)
        .collect();
    arrets.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut extra, mut remise, mut i) = (0.0, 0.0, 0usize);
    let mut haltes = Vec::new();
    loop {
        let arret = arrets
            .get(i)
            .map(|&(m, d)| (m, chrono.conduite_a(m), f64::from(d)));
        let limite = arret.map_or(t_fin, |a| a.1);
        if pauses.actives && pauses.toutes_s > 0.0 {
            let tp = remise + pauses.toutes_s;
            if tp < limite && t_fin - tp >= RESTE_MIN_S {
                let debut = tp + extra;
                haltes.push(Halte {
                    m: chrono.position_pour(tp),
                    debut_s: debut,
                    fin_s: debut + pauses.duree_s,
                    pause: true,
                });
                extra += pauses.duree_s;
                remise = tp;
                continue;
            }
        }
        let Some((m, t, d)) = arret else { break };
        let arrivee = t + extra;
        haltes.push(Halte {
            m,
            debut_s: arrivee,
            fin_s: arrivee + d,
            pause: false,
        });
        extra += d;
        if d >= pauses.duree_s {
            remise = t;
        }
        i += 1;
    }
    Deroule {
        depart,
        chrono: chrono.clone(),
        fin_m,
        haltes,
    }
}

pub fn instant(depart: DateTime<Utc>, s: f64) -> DateTime<Utc> {
    depart + Duration::milliseconds((s * 1000.0).round() as i64)
}

impl Deroule {
    pub fn horloge_a(&self, m: f64) -> f64 {
        let attente: f64 = self
            .haltes
            .iter()
            .filter(|h| h.m < m - 1e-6)
            .map(|h| h.fin_s - h.debut_s)
            .sum();
        self.chrono.conduite_a(m) + attente
    }

    pub fn heure_a(&self, m: f64) -> DateTime<Utc> {
        instant(self.depart, self.horloge_a(m))
    }

    pub fn conduite_a(&self, m: f64) -> f64 {
        self.chrono.conduite_a(m)
    }

    pub fn duree_totale_s(&self) -> f64 {
        self.horloge_a(self.fin_m)
    }

    pub fn pauses(&self) -> impl Iterator<Item = &Halte> {
        self.haltes.iter().filter(|h| h.pause)
    }

    pub fn position_a_l_horloge(&self, s: f64) -> Option<f64> {
        let (mut m0, mut c0) = (0.0, 0.0);
        let bornes = self
            .haltes
            .iter()
            .map(|h| (h.m, h.fin_s))
            .chain([(self.fin_m, f64::INFINITY)]);
        for (m1, apres) in bornes {
            if s <= c0 {
                return Some(m0);
            }
            let t0 = self.chrono.conduite_a(m0);
            let c1 = c0 + self.chrono.conduite_a(m1) - t0;
            if s <= c1 {
                return Some(self.chrono.position_pour(t0 + s - c0).clamp(m0, m1));
            }
            (m0, c0) = (m1, apres);
        }
        None
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        geo::Point,
        valhalla::{Leg, Manoeuvre},
    };

    pub fn ligne_droite(km: usize) -> Itineraire {
        let degre = 111.195;
        let points: Vec<Point> = (0..=km / 10)
            .map(|i| Point::new(42.0 + (i * 10) as f64 / degre, 3.0))
            .collect();
        let manoeuvres = (0..km / 10)
            .map(|i| Manoeuvre {
                temps_s: 360.0,
                longueur_m: 10_000.0,
                debut: i,
                fin: i + 1,
                peage: false,
                rues: Vec::new(),
                consigne: Default::default(),
            })
            .collect();
        Itineraire {
            legs: vec![Leg {
                distance_m: km as f64 * 1000.0,
                temps_s: km as f64 * 36.0,
                fin: points.len() - 1,
            }],
            points,
            manoeuvres,
            a_peage: false,
        }
    }

    pub fn depart() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2027-07-14T06:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    pub const PAUSES: Pauses = Pauses {
        actives: true,
        toutes_s: 7200.0,
        duree_s: 1200.0,
    };

    #[test]
    fn temps_reparti_et_pauses() {
        let c = chronologie(&ligne_droite(500));
        assert!((c.total_s() - 18_000.0).abs() < 1e-6);
        let l = c.trace.longueur_m();
        assert!((l - 500_000.0).abs() < 50.0, "{l}");
        assert!((c.conduite_a(l / 2.0) - 9_000.0).abs() < 1.0);
        let d = derouler(&c, depart(), &[(100_000.0, 1800)], &PAUSES, l);
        let pauses: Vec<_> = d.pauses().collect();
        assert_eq!(d.haltes.len(), 2);
        assert_eq!(pauses.len(), 1);
        assert!((pauses[0].m - 300_000.0).abs() < 100.0);
        assert!((pauses[0].debut_s - (10_800.0 + 1_800.0)).abs() < 1.0);
        assert!((d.duree_totale_s() - (18_000.0 + 1_800.0 + 1_200.0)).abs() < 1.0);
        assert!((d.horloge_a(100_000.0) - 3_600.0).abs() < 1.0);
        assert!((d.horloge_a(100_001.0) - 5_400.0).abs() < 2.0);
        let sans = derouler(
            &c,
            depart(),
            &[],
            &Pauses {
                actives: false,
                ..PAUSES
            },
            l,
        );
        assert!(sans.haltes.is_empty());
        let court = derouler(&c, depart(), &[], &PAUSES, 205_000.0);
        assert_eq!(court.pauses().count(), 0);
        assert_eq!(
            d.position_a_l_horloge(3_000.0)
                .map(|m| (m / 1000.0).round()),
            Some(83.0)
        );
        assert_eq!(
            d.position_a_l_horloge(4_000.0).map(|m| m.round()),
            Some(100_000.0)
        );
        assert_eq!(d.position_a_l_horloge(1e9), None);
    }
}
