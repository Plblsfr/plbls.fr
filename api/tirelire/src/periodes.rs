use std::collections::BTreeMap;

use chrono::{Datelike, Days, Months, NaiveDate};
use serde_json::{Value, json};

pub const JOUR_MAX: u32 = 28;
pub const ECART_MIN_PAIE: i64 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reglage {
    Calendaire,
    Jour(u32),
    Paie,
}

impl Reglage {
    pub fn lire(mode: &str, jour: Option<i64>) -> Result<Reglage, &'static str> {
        match (mode, jour) {
            ("calendaire", None) => Ok(Reglage::Calendaire),
            ("paie", None) => Ok(Reglage::Paie),
            ("jour", Some(n)) if (1..=i64::from(JOUR_MAX)).contains(&n) => {
                Ok(Reglage::Jour(u32::try_from(n).unwrap_or(1)))
            }
            ("jour", Some(_)) => Err("start_day : entier de 1 à 28"),
            ("jour", None) => Err("start_day requis pour le mode jour"),
            ("calendaire" | "paie", Some(_)) => Err("start_day ne sert qu'au mode jour"),
            _ => Err("period : calendaire, jour ou paie"),
        }
    }

    pub fn mode(self) -> &'static str {
        match self {
            Reglage::Calendaire => "calendaire",
            Reglage::Jour(_) => "jour",
            Reglage::Paie => "paie",
        }
    }

    pub fn jour(self) -> Option<u32> {
        match self {
            Reglage::Jour(n) => Some(n),
            _ => None,
        }
    }

    pub fn json(self) -> Value {
        json!({ "period": self.mode(), "start_day": self.jour() })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Periode {
    pub debut: NaiveDate,
    pub fin: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Etat {
    pub en_cours: bool,
    pub complete: bool,
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

fn nom_du_mois(d: NaiveDate) -> &'static str {
    MOIS[d.month0() as usize]
}

impl Periode {
    pub fn contient(&self, d: NaiveDate) -> bool {
        self.debut <= d && d <= self.fin
    }

    pub fn id(&self) -> String {
        self.debut.format("%Y-%m-%d").to_string()
    }

    pub fn libelle(&self) -> String {
        let (d, f) = (self.debut, self.fin);
        if d.day() == 1 && f == dernier_jour(d) {
            return format!("{} {}", nom_du_mois(d), d.year());
        }
        if d.year() == f.year() {
            format!(
                "{} {} – {} {} {}",
                d.day(),
                nom_du_mois(d),
                f.day(),
                nom_du_mois(f),
                f.year()
            )
        } else {
            format!(
                "{} {} {} – {} {} {}",
                d.day(),
                nom_du_mois(d),
                d.year(),
                f.day(),
                nom_du_mois(f),
                f.year()
            )
        }
    }

    pub fn json(&self, etat: Etat) -> Value {
        json!({
            "id": self.id(),
            "start": self.debut,
            "end": self.fin,
            "label": self.libelle(),
            "current": etat.en_cours,
            "complete": etat.complete,
        })
    }
}

pub fn premier(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn dernier_jour(d: NaiveDate) -> NaiveDate {
    premier(d)
        .checked_add_months(Months::new(1))
        .and_then(|m| m.pred_opt())
        .unwrap_or(d)
}

pub fn jour_du_mois(mois: NaiveDate, jour: u32) -> NaiveDate {
    let fin = dernier_jour(mois);
    fin.with_day(jour.clamp(1, fin.day())).unwrap_or(fin)
}

pub fn jours_de_paie(paies: &[(NaiveDate, i64)]) -> BTreeMap<NaiveDate, NaiveDate> {
    let mut plus_gros: BTreeMap<NaiveDate, (i64, NaiveDate)> = BTreeMap::new();
    for &(date, montant) in paies {
        let e = plus_gros.entry(premier(date)).or_insert((montant, date));
        if montant > e.0 || (montant == e.0 && date < e.1) {
            *e = (montant, date);
        }
    }
    plus_gros.into_iter().map(|(m, (_, d))| (m, d)).collect()
}

fn mois_de(de: NaiveDate, a: NaiveDate) -> Vec<NaiveDate> {
    let mut m = premier(de) - Months::new(1);
    let fin = premier(a) + Months::new(2);
    let mut v = Vec::new();
    while m <= fin {
        v.push(m);
        m = m + Months::new(1);
    }
    v
}

fn debuts_de_paie(mois: &[NaiveDate], paies: &[(NaiveDate, i64)]) -> Vec<NaiveDate> {
    let detectes = jours_de_paie(paies);
    if detectes.is_empty() {
        return mois.to_vec();
    }
    let mut gardes: Vec<(NaiveDate, bool)> = Vec::new();
    for &m in mois {
        let candidat = match detectes.get(&m) {
            Some(&d) => (d, true),
            None => {
                let voisin = detectes
                    .range(..m)
                    .next_back()
                    .or_else(|| detectes.range(m..).next())
                    .map_or(1, |(_, d)| d.day());
                (jour_du_mois(m, voisin), false)
            }
        };
        match gardes.last_mut() {
            Some(dernier) if (candidat.0 - dernier.0).num_days() < ECART_MIN_PAIE => {
                if candidat.1 && !dernier.1 {
                    *dernier = candidat;
                }
            }
            _ => gardes.push(candidat),
        }
    }
    gardes.into_iter().map(|(d, _)| d).collect()
}

pub fn decouper(
    reglage: Reglage,
    paies: &[(NaiveDate, i64)],
    de: NaiveDate,
    a: NaiveDate,
) -> Vec<Periode> {
    if a < de {
        return Vec::new();
    }
    let mois = mois_de(de, a);
    let debuts = match reglage {
        Reglage::Calendaire => mois,
        Reglage::Jour(n) => mois.iter().map(|&m| jour_du_mois(m, n)).collect(),
        Reglage::Paie => debuts_de_paie(&mois, paies),
    };
    debuts
        .windows(2)
        .filter_map(|p| {
            Some(Periode {
                debut: p[0],
                fin: p[1].checked_sub_days(Days::new(1))?,
            })
        })
        .filter(|p| p.fin >= de && p.debut <= a)
        .collect()
}

pub fn couverte(releves: &[(NaiveDate, NaiveDate)], p: Periode) -> bool {
    let mut intervalles: Vec<(NaiveDate, NaiveDate)> = releves
        .iter()
        .filter_map(|&(debut, arrete)| Some((debut.succ_opt()?, arrete)))
        .filter(|(d, f)| d <= f)
        .collect();
    intervalles.sort();
    let mut curseur = p.debut;
    for (d, f) in intervalles {
        if d > curseur {
            return false;
        }
        if f >= curseur {
            if f >= p.fin {
                return true;
            }
            curseur = f + Days::new(1);
        }
    }
    false
}

pub fn etat(p: Periode, releves: &[(NaiveDate, NaiveDate)], arrete: NaiveDate) -> Etat {
    let en_cours = p.fin > arrete;
    Etat {
        en_cours,
        complete: !en_cours && couverte(releves, p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(texte: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texte, "%Y-%m-%d").unwrap()
    }

    fn bornes(v: &[Periode]) -> Vec<(String, String)> {
        v.iter()
            .map(|p| (p.debut.to_string(), p.fin.to_string()))
            .collect()
    }

    fn paires(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    fn continues(v: &[Periode]) {
        for p in v.windows(2) {
            assert_eq!(p[0].fin.succ_opt().unwrap(), p[1].debut, "{p:?}");
        }
        for p in v {
            assert!(p.debut <= p.fin, "{p:?}");
        }
    }

    #[test]
    fn reglage_valide() {
        assert_eq!(Reglage::lire("calendaire", None), Ok(Reglage::Calendaire));
        assert_eq!(Reglage::lire("paie", None), Ok(Reglage::Paie));
        assert_eq!(Reglage::lire("jour", Some(1)), Ok(Reglage::Jour(1)));
        assert_eq!(Reglage::lire("jour", Some(28)), Ok(Reglage::Jour(28)));
        for (mode, jour) in [
            ("jour", Some(0)),
            ("jour", Some(29)),
            ("jour", Some(-3)),
            ("jour", None),
            ("calendaire", Some(5)),
            ("paie", Some(5)),
            ("mensuel", None),
            ("", None),
        ] {
            assert!(Reglage::lire(mode, jour).is_err(), "{mode} {jour:?}");
        }
        assert_eq!(
            Reglage::Jour(7).json(),
            json!({"period": "jour", "start_day": 7})
        );
        assert_eq!(
            Reglage::Calendaire.json(),
            json!({"period": "calendaire", "start_day": null})
        );
    }

    #[test]
    fn calendaire_couvre_les_bords_et_fevrier() {
        let v = decouper(Reglage::Calendaire, &[], d("2024-01-31"), d("2024-03-01"));
        assert_eq!(
            bornes(&v),
            paires(&[
                ("2024-01-01", "2024-01-31"),
                ("2024-02-01", "2024-02-29"),
                ("2024-03-01", "2024-03-31"),
            ])
        );
        let v = decouper(Reglage::Calendaire, &[], d("2025-02-14"), d("2025-02-14"));
        assert_eq!(bornes(&v), paires(&[("2025-02-01", "2025-02-28")]));
        assert_eq!(v[0].libelle(), "février 2025");
        assert_eq!(v[0].id(), "2025-02-01");
        let v = decouper(Reglage::Calendaire, &[], d("2025-12-31"), d("2026-01-01"));
        assert_eq!(
            bornes(&v),
            paires(&[("2025-12-01", "2025-12-31"), ("2026-01-01", "2026-01-31")])
        );
        assert!(decouper(Reglage::Calendaire, &[], d("2025-02-02"), d("2025-02-01")).is_empty());
    }

    #[test]
    fn jour_du_mois_y_compris_le_28_et_les_bords() {
        let v = decouper(Reglage::Jour(5), &[], d("2025-02-07"), d("2025-03-07"));
        assert_eq!(
            bornes(&v),
            paires(&[("2025-02-05", "2025-03-04"), ("2025-03-05", "2025-04-04")])
        );
        assert_eq!(v[0].libelle(), "5 février – 4 mars 2025");
        let v = decouper(Reglage::Jour(28), &[], d("2024-01-28"), d("2024-03-27"));
        assert_eq!(
            bornes(&v),
            paires(&[("2024-01-28", "2024-02-27"), ("2024-02-28", "2024-03-27"),])
        );
        let v = decouper(Reglage::Jour(28), &[], d("2024-01-27"), d("2024-01-28"));
        assert_eq!(
            bornes(&v),
            paires(&[("2023-12-28", "2024-01-27"), ("2024-01-28", "2024-02-27")])
        );
        assert_eq!(v[0].libelle(), "28 décembre 2023 – 27 janvier 2024");
        let v = decouper(Reglage::Jour(1), &[], d("2025-03-01"), d("2025-03-31"));
        assert_eq!(bornes(&v), paires(&[("2025-03-01", "2025-03-31")]));
        assert_eq!(v[0].libelle(), "mars 2025");
    }

    #[test]
    fn paie_au_plus_gros_revenu_du_mois() {
        let paies = [
            (d("2025-01-28"), 210_000),
            (d("2025-01-10"), 15_000),
            (d("2025-02-27"), 210_000),
            (d("2025-03-31"), 212_000),
            (d("2025-03-05"), 20_000),
            (d("2025-04-25"), 205_000),
        ];
        let v = decouper(Reglage::Paie, &paies, d("2025-02-01"), d("2025-04-30"));
        continues(&v);
        assert_eq!(
            bornes(&v),
            paires(&[
                ("2025-01-28", "2025-02-26"),
                ("2025-02-27", "2025-03-30"),
                ("2025-03-31", "2025-04-24"),
                ("2025-04-25", "2025-05-24"),
            ])
        );
        assert_eq!(v[2].libelle(), "31 mars – 24 avril 2025");
        let egalite = [(d("2025-05-20"), 100), (d("2025-05-02"), 100)];
        assert_eq!(
            jours_de_paie(&egalite).get(&d("2025-05-01")),
            Some(&d("2025-05-02"))
        );
    }

    #[test]
    fn paie_mois_sans_revenu_garde_la_continuite() {
        let paies = [
            (d("2025-01-28"), 200_000),
            (d("2025-03-28"), 200_000),
            (d("2025-04-28"), 200_000),
        ];
        let v = decouper(Reglage::Paie, &paies, d("2024-12-15"), d("2025-05-10"));
        continues(&v);
        assert_eq!(
            bornes(&v),
            paires(&[
                ("2024-11-28", "2024-12-27"),
                ("2024-12-28", "2025-01-27"),
                ("2025-01-28", "2025-02-27"),
                ("2025-02-28", "2025-03-27"),
                ("2025-03-28", "2025-04-27"),
                ("2025-04-28", "2025-05-27"),
            ])
        );
        let decale = [(d("2025-01-31"), 200_000), (d("2025-03-02"), 200_000)];
        let v = decouper(Reglage::Paie, &decale, d("2025-02-01"), d("2025-03-10"));
        continues(&v);
        assert_eq!(
            bornes(&v),
            paires(&[("2025-01-31", "2025-03-01"), ("2025-03-02", "2025-04-01")])
        );
    }

    #[test]
    fn paie_sans_aucun_revenu_est_calendaire() {
        assert_eq!(
            decouper(Reglage::Paie, &[], d("2025-02-07"), d("2025-03-07")),
            decouper(Reglage::Calendaire, &[], d("2025-02-07"), d("2025-03-07"))
        );
    }

    #[test]
    fn couverture_et_etat() {
        let releves = [
            (d("2025-01-07"), d("2025-02-07")),
            (d("2025-02-07"), d("2025-03-07")),
            (d("2025-04-07"), d("2025-05-07")),
        ];
        let p = |a: &str, b: &str| Periode {
            debut: d(a),
            fin: d(b),
        };
        assert!(couverte(&releves, p("2025-01-08", "2025-03-07")));
        assert!(couverte(&releves, p("2025-02-01", "2025-02-28")));
        assert!(!couverte(&releves, p("2025-01-07", "2025-01-31")));
        assert!(!couverte(&releves, p("2025-03-01", "2025-03-31")));
        assert!(couverte(&releves, p("2025-04-08", "2025-04-30")));
        assert!(!couverte(&[], p("2025-04-08", "2025-04-30")));
        let arrete = d("2025-05-07");
        assert_eq!(
            etat(p("2025-04-08", "2025-04-30"), &releves, arrete),
            Etat {
                en_cours: false,
                complete: true
            }
        );
        assert_eq!(
            etat(p("2025-05-01", "2025-05-31"), &releves, arrete),
            Etat {
                en_cours: true,
                complete: false
            }
        );
        assert_eq!(
            etat(p("2025-03-01", "2025-03-31"), &releves, arrete),
            Etat {
                en_cours: false,
                complete: false
            }
        );
        assert!(!etat(p("2025-05-01", "2025-05-07"), &releves, arrete).en_cours);
    }
}
