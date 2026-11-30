use std::collections::BTreeMap;

use chrono::{Months, NaiveDate};
use serde_json::{Value, json};

use crate::categories::categorie;

pub const TOLERANCE_MIN: i64 = 200;
pub const TOLERANCE_POURCENT: i64 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paiement {
    pub commercant: i64,
    pub nom: String,
    pub categorie: Option<String>,
    pub date: NaiveDate,
    pub montant: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    Mensuelle,
    Annuelle,
}

impl Cadence {
    fn bornes(self) -> (i64, i64) {
        match self {
            Cadence::Mensuelle => (25, 35),
            Cadence::Annuelle => (350, 380),
        }
    }

    fn ideale(self) -> i64 {
        match self {
            Cadence::Mensuelle => 30,
            Cadence::Annuelle => 365,
        }
    }

    fn minimum(self) -> usize {
        match self {
            Cadence::Mensuelle => 3,
            Cadence::Annuelle => 2,
        }
    }

    fn mois(self) -> u32 {
        match self {
            Cadence::Mensuelle => 1,
            Cadence::Annuelle => 12,
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Cadence::Mensuelle => "monthly",
            Cadence::Annuelle => "yearly",
        }
    }

    pub fn active(self, derniere: NaiveDate, arrete: NaiveDate) -> bool {
        (arrete - derniere).num_days() * 2 <= self.ideale() * 3
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abonnement {
    pub commercant: i64,
    pub nom: String,
    pub categorie: Option<String>,
    pub cadence: Cadence,
    pub montant: i64,
    pub occurrences: usize,
    pub premiere: NaiveDate,
    pub derniere: NaiveDate,
    pub prochaine: Option<NaiveDate>,
    pub mensuel: i64,
}

impl Abonnement {
    pub fn json(&self) -> Value {
        json!({
            "merchant_id": self.commercant,
            "name": self.nom,
            "category": self.categorie,
            "category_name": self.categorie.as_deref().and_then(categorie).map(|c| c.nom),
            "cadence": self.cadence.nom(),
            "amount": self.montant,
            "occurrences": self.occurrences,
            "first": self.premiere,
            "last": self.derniere,
            "next": self.prochaine,
            "monthly": self.mensuel,
        })
    }
}

pub fn proches(a: i64, b: i64) -> bool {
    let haut = a.max(b);
    (a - b).abs() <= TOLERANCE_MIN.max(haut * TOLERANCE_POURCENT / 100)
}

fn grappes(mut v: Vec<&Paiement>) -> Vec<Vec<&Paiement>> {
    v.sort_by_key(|p| (p.montant, p.date));
    let mut grappes: Vec<Vec<&Paiement>> = Vec::new();
    for p in v {
        match grappes.last_mut() {
            Some(g) if proches(g[0].montant, p.montant) => g.push(p),
            _ => grappes.push(vec![p]),
        }
    }
    for g in &mut grappes {
        g.sort_by_key(|p| p.date);
    }
    grappes
}

fn chaine<'a>(g: &[&'a Paiement], cadence: Cadence) -> Option<Vec<&'a Paiement>> {
    let (min, max) = cadence.bornes();
    for fin in (0..g.len()).rev() {
        let mut suite = vec![g[fin]];
        let mut courant = fin;
        while let Some(j) = (0..courant)
            .filter(|&j| (min..=max).contains(&(g[courant].date - g[j].date).num_days()))
            .min_by_key(|&j| ((g[courant].date - g[j].date).num_days() - cadence.ideale()).abs())
        {
            suite.push(g[j]);
            courant = j;
        }
        if suite.len() >= cadence.minimum() {
            suite.reverse();
            return Some(suite);
        }
    }
    None
}

pub fn montant_habituel(montants: &[i64]) -> i64 {
    let mut derniers: Vec<i64> = montants.iter().rev().take(3).copied().collect();
    derniers.sort_unstable();
    match derniers.len() {
        0 => 0,
        1 | 3 => derniers[derniers.len() / 2],
        _ => (derniers[0] + derniers[1] + 1).div_euclid(2),
    }
}

fn abonnement(suite: &[&Paiement], cadence: Cadence) -> Abonnement {
    let derniere = suite[suite.len() - 1];
    let montants: Vec<i64> = suite.iter().map(|p| p.montant).collect();
    let montant = montant_habituel(&montants);
    Abonnement {
        commercant: derniere.commercant,
        nom: derniere.nom.clone(),
        categorie: derniere.categorie.clone(),
        cadence,
        montant,
        occurrences: suite.len(),
        premiere: suite[0].date,
        derniere: derniere.date,
        prochaine: derniere
            .date
            .checked_add_months(Months::new(cadence.mois())),
        mensuel: match cadence {
            Cadence::Mensuelle => montant,
            Cadence::Annuelle => (montant + 6).div_euclid(12),
        },
    }
}

pub fn detecter(paiements: &[Paiement], arrete: NaiveDate) -> Vec<Abonnement> {
    let mut par_commercant: BTreeMap<i64, Vec<&Paiement>> = BTreeMap::new();
    for p in paiements.iter().filter(|p| p.date <= arrete) {
        par_commercant.entry(p.commercant).or_default().push(p);
    }
    let mut trouves: Vec<Abonnement> = par_commercant
        .into_values()
        .flat_map(grappes)
        .filter_map(|g| {
            [Cadence::Mensuelle, Cadence::Annuelle]
                .into_iter()
                .find_map(|c| Some((chaine(&g, c)?, c)))
        })
        .filter(|(suite, c)| c.active(suite[suite.len() - 1].date, arrete))
        .map(|(suite, c)| abonnement(&suite, c))
        .collect();
    trouves.sort_by(|a, b| {
        b.mensuel
            .cmp(&a.mensuel)
            .then_with(|| a.nom.cmp(&b.nom))
            .then(a.commercant.cmp(&b.commercant))
    });
    trouves
}

pub fn total_mensuel(abonnements: &[Abonnement]) -> i64 {
    abonnements.iter().map(|a| a.mensuel).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(texte: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texte, "%Y-%m-%d").unwrap()
    }

    fn p(commercant: i64, date: &str, montant: i64) -> Paiement {
        Paiement {
            commercant,
            nom: format!("Commerçant {commercant}"),
            categorie: Some("abonnements".into()),
            date: d(date),
            montant,
        }
    }

    #[test]
    fn tolerance_de_montant() {
        assert!(proches(1_000, 1_200));
        assert!(!proches(1_000, 1_201));
        assert!(proches(10_000, 11_000));
        assert!(!proches(10_000, 11_200));
        assert!(proches(11_000, 10_000));
    }

    #[test]
    fn mensuel_detecte_avec_un_montant_qui_varie_un_peu() {
        let v = [
            p(1, "2025-01-05", 1_999),
            p(1, "2025-02-04", 1_999),
            p(1, "2025-03-06", 2_099),
            p(1, "2025-04-05", 2_099),
        ];
        let a = detecter(&v, d("2025-04-30"));
        assert_eq!(a.len(), 1);
        let a = &a[0];
        assert_eq!(a.cadence, Cadence::Mensuelle);
        assert_eq!(a.occurrences, 4);
        assert_eq!(a.montant, 2_099);
        assert_eq!(a.mensuel, 2_099);
        assert_eq!(a.premiere, d("2025-01-05"));
        assert_eq!(a.derniere, d("2025-04-05"));
        assert_eq!(a.prochaine, Some(d("2025-05-05")));
        assert_eq!(a.json()["cadence"], "monthly");
        assert_eq!(a.json()["category_name"], "Abonnements et télécom");
    }

    #[test]
    fn deux_occurrences_mensuelles_ne_suffisent_pas() {
        let v = [p(1, "2025-03-05", 1_000), p(1, "2025-04-05", 1_000)];
        assert!(detecter(&v, d("2025-04-30")).is_empty());
    }

    #[test]
    fn annuel_detecte_et_ramene_au_mois() {
        let v = [p(2, "2024-02-10", 9_900), p(2, "2025-02-12", 10_500)];
        let a = detecter(&v, d("2025-06-30"));
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].cadence, Cadence::Annuelle);
        assert_eq!(a[0].montant, 10_200);
        assert_eq!(a[0].mensuel, 850);
        assert_eq!(a[0].prochaine, Some(d("2026-02-12")));
        assert_eq!(total_mensuel(&a), 850);
    }

    #[test]
    fn abonnement_arrete_ignore() {
        let v = [
            p(3, "2024-10-01", 1_500),
            p(3, "2024-11-01", 1_500),
            p(3, "2024-12-01", 1_500),
        ];
        assert_eq!(detecter(&v, d("2025-01-15")).len(), 1);
        assert!(detecter(&v, d("2025-01-16")).is_empty());
        let annuel = [p(4, "2023-01-10", 5_000), p(4, "2024-01-10", 5_000)];
        assert_eq!(detecter(&annuel, d("2025-07-10")).len(), 1);
        assert!(detecter(&annuel, d("2025-07-11")).is_empty());
    }

    #[test]
    fn bruit_ecarte() {
        let v = [
            p(5, "2025-01-03", 4_500),
            p(5, "2025-01-17", 8_200),
            p(5, "2025-02-21", 2_300),
            p(5, "2025-03-02", 6_100),
            p(6, "2025-01-10", 999),
            p(6, "2025-01-11", 999),
            p(6, "2025-01-12", 999),
            p(7, "2025-01-15", 1_299),
            p(7, "2025-02-14", 1_299),
            p(7, "2025-02-20", 1_250),
            p(7, "2025-03-16", 1_299),
            p(8, "2025-01-15", 1_000),
            p(9, "2025-02-15", 1_000),
            p(10, "2025-03-15", 1_000),
        ];
        let a = detecter(&v, d("2025-03-31"));
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].commercant, 7);
        assert_eq!(a[0].occurrences, 3);
        assert_eq!(a[0].montant, 1_299);
    }

    #[test]
    fn deux_abonnements_chez_le_meme_commercant() {
        let mut v = Vec::new();
        for date in ["2025-01-08", "2025-02-08", "2025-03-08"] {
            v.push(p(11, date, 299));
            v.push(p(11, date, 1_799));
        }
        let a = detecter(&v, d("2025-03-31"));
        assert_eq!(a.len(), 2);
        assert_eq!((a[0].montant, a[1].montant), (1_799, 299));
        assert_eq!(total_mensuel(&a), 2_098);
    }

    #[test]
    fn montant_habituel_median_des_trois_derniers() {
        assert_eq!(montant_habituel(&[]), 0);
        assert_eq!(montant_habituel(&[700]), 700);
        assert_eq!(montant_habituel(&[700, 801]), 751);
        assert_eq!(montant_habituel(&[100, 700, 900, 800]), 800);
        assert_eq!(montant_habituel(&[700, 5_000, 710]), 710);
    }
}
