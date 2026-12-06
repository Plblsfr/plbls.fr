use crate::{
    chronologie::{Chrono, Deroule},
    geo::Point,
    heure::{date_locale, instant_local},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raison {
    HeureLimite,
    DureeConduite,
    Distance,
    PointManuel,
    AucuneLimite,
}

impl Raison {
    pub fn code(self) -> &'static str {
        match self {
            Raison::HeureLimite => "heure_limite",
            Raison::DureeConduite => "duree_conduite",
            Raison::Distance => "distance",
            Raison::PointManuel => "point_manuel",
            Raison::AucuneLimite => "aucune_limite",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Regles {
    pub heure_limite_min: Option<u32>,
    pub conduite_max_s: Option<u32>,
    pub distance_max_m: Option<f64>,
    pub point: Option<Point>,
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub m: f64,
    pub raison: Raison,
}

pub fn placer(d: &Deroule, c: &Chrono, r: &Regles) -> Placement {
    let fin = d.fin_m;
    let mut candidats: Vec<(f64, Raison)> = Vec::new();
    if let Some(minutes) = r.heure_limite_min {
        let limite = instant_local(date_locale(d.depart), minutes);
        let s = (limite - d.depart).num_milliseconds() as f64 / 1000.0;
        let m = if s <= 0.0 {
            Some(0.0)
        } else {
            d.position_a_l_horloge(s)
        };
        if let Some(m) = m {
            candidats.push((m, Raison::HeureLimite));
        }
    }
    if let Some(s) = r.conduite_max_s.map(f64::from)
        && s <= c.conduite_a(fin)
    {
        candidats.push((c.position_pour(s), Raison::DureeConduite));
    }
    if let Some(m) = r.distance_max_m.filter(|m| *m <= fin) {
        candidats.push((m, Raison::Distance));
    }
    if let Some(p) = r.point {
        candidats.push((c.trace.projeter(p).0.min(fin), Raison::PointManuel));
    }
    let (m, raison) = candidats
        .into_iter()
        .fold((fin, Raison::AucuneLimite), |meilleur, x| {
            if x.0 < meilleur.0 - 1e-6
                || (meilleur.1 == Raison::AucuneLimite && x.0 <= meilleur.0 + 1e-6)
            {
                x
            } else {
                meilleur
            }
        });
    Placement { m, raison }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chronologie::{
        chronologie, derouler,
        tests::{PAUSES, depart, ligne_droite},
    };

    fn essai_avec_heure(r: Regles) -> (Placement, String) {
        let c = chronologie(&ligne_droite(1000));
        let d = derouler(&c, depart(), &[], &PAUSES, c.trace.longueur_m());
        let p = placer(&d, &c, &r);
        (p, crate::heure::rfc3339(d.heure_a(p.m)))
    }

    fn essai(r: Regles) -> Placement {
        essai_avec_heure(r).0
    }

    fn km(p: &Placement) -> f64 {
        (p.m / 1000.0).round()
    }

    #[test]
    fn heure_limite() {
        let (p, heure) = essai_avec_heure(Regles {
            heure_limite_min: Some(14 * 60),
            ..Default::default()
        });
        assert_eq!(p.raison, Raison::HeureLimite);
        assert_eq!(km(&p), 533.0);
        assert_eq!(heure, "2027-07-14T12:00:00Z");
    }

    #[test]
    fn heure_limite_pendant_une_pause() {
        let p = essai(Regles {
            heure_limite_min: Some(10 * 60 + 10),
            ..Default::default()
        });
        assert_eq!(p.raison, Raison::HeureLimite);
        assert_eq!(km(&p), 200.0);
    }

    #[test]
    fn heure_limite_deja_passee() {
        let p = essai(Regles {
            heure_limite_min: Some(7 * 60),
            ..Default::default()
        });
        assert_eq!((p.raison, km(&p)), (Raison::HeureLimite, 0.0));
    }

    #[test]
    fn conduite_maximale() {
        let p = essai(Regles {
            conduite_max_s: Some(6 * 3600),
            ..Default::default()
        });
        assert_eq!((p.raison, km(&p)), (Raison::DureeConduite, 600.0));
    }

    #[test]
    fn distance_maximale() {
        let p = essai(Regles {
            distance_max_m: Some(700_000.0),
            ..Default::default()
        });
        assert_eq!((p.raison, km(&p)), (Raison::Distance, 700.0));
    }

    #[test]
    fn point_manuel() {
        let p = essai(Regles {
            point: Some(Point::new(42.0 + 300.0 / 111.195, 3.01)),
            ..Default::default()
        });
        assert_eq!((p.raison, km(&p)), (Raison::PointManuel, 300.0));
    }

    #[test]
    fn la_premiere_limite_gagne() {
        let toutes = Regles {
            heure_limite_min: Some(14 * 60),
            conduite_max_s: Some(6 * 3600),
            distance_max_m: Some(700_000.0),
            point: Some(Point::new(42.0 + 800.0 / 111.195, 3.0)),
        };
        assert_eq!(essai(toutes).raison, Raison::HeureLimite);
        let p = essai(Regles {
            conduite_max_s: Some(4 * 3600),
            ..toutes
        });
        assert_eq!((p.raison, km(&p)), (Raison::DureeConduite, 400.0));
        let p = essai(Regles {
            point: Some(Point::new(42.0 + 150.0 / 111.195, 3.0)),
            ..toutes
        });
        assert_eq!((p.raison, km(&p)), (Raison::PointManuel, 150.0));
    }

    #[test]
    fn aucune_limite() {
        let p = essai(Regles {
            conduite_max_s: Some(12 * 3600),
            distance_max_m: Some(1_500_000.0),
            ..Default::default()
        });
        assert_eq!((p.raison, km(&p)), (Raison::AucuneLimite, 1000.0));
    }
}
