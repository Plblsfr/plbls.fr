use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::{
    categories::{CATEGORIES, Genre, categorie},
    periodes::Periode,
};

pub const A_CONFIRMER: &str = "a_confirmer";
pub const BASE: i64 = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mouvement {
    pub date: NaiveDate,
    pub credit: bool,
    pub categorie: Option<String>,
    pub montant: i64,
    pub nombre: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ligne {
    pub cle: &'static str,
    pub montant: i64,
    pub operations: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bilan {
    pub categories: Vec<Ligne>,
    pub a_confirmer: Ligne,
    pub revenus: i64,
    pub epargne: i64,
}

impl Default for Bilan {
    fn default() -> Self {
        Bilan {
            categories: CATEGORIES
                .iter()
                .filter(|c| c.genre == Genre::Depense)
                .map(|c| Ligne {
                    cle: c.cle,
                    montant: 0,
                    operations: 0,
                })
                .collect(),
            a_confirmer: Ligne {
                cle: A_CONFIRMER,
                montant: 0,
                operations: 0,
            },
            revenus: 0,
            epargne: 0,
        }
    }
}

impl Bilan {
    pub fn total(&self) -> i64 {
        self.categories.iter().map(|l| l.montant).sum::<i64>() + self.a_confirmer.montant
    }

    fn ajouter(&mut self, m: &Mouvement) {
        let signe = if m.credit { -1 } else { 1 };
        let Some(cle) = m.categorie.as_deref() else {
            if !m.credit {
                self.a_confirmer.montant += m.montant;
                self.a_confirmer.operations += m.nombre;
            }
            return;
        };
        let Some(c) = categorie(cle) else { return };
        match c.genre {
            Genre::Revenus => self.revenus -= signe * m.montant,
            Genre::Epargne => self.epargne += signe * m.montant,
            Genre::Depense => {
                if let Some(l) = self.categories.iter_mut().find(|l| l.cle == c.cle) {
                    l.montant += signe * m.montant;
                    l.operations += m.nombre;
                }
            }
        }
    }

    pub fn repartition(&self) -> Repartition {
        let mut lignes: Vec<Ligne> = self
            .categories
            .iter()
            .copied()
            .filter(|l| l.operations > 0)
            .collect();
        lignes.sort_by(|a, b| {
            b.montant
                .cmp(&a.montant)
                .then(rang(a.cle).cmp(&rang(b.cle)))
        });
        let mut montants: Vec<i64> = lignes.iter().map(|l| l.montant).collect();
        montants.push(self.a_confirmer.montant);
        let mut parts = parts(&montants, self.total());
        let part_a_confirmer = parts.pop().flatten();
        Repartition {
            lignes: lignes.into_iter().zip(parts).collect(),
            a_confirmer: (self.a_confirmer, part_a_confirmer),
        }
    }
}

fn rang(cle: &str) -> u8 {
    categorie(cle).map_or(u8::MAX, |c| c.rang)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repartition {
    pub lignes: Vec<(Ligne, Option<i64>)>,
    pub a_confirmer: (Ligne, Option<i64>),
}

impl Repartition {
    pub fn json(&self) -> (Value, Value) {
        let ligne = |(l, part): &(Ligne, Option<i64>)| {
            json!({
                "key": l.cle,
                "name": categorie(l.cle).map_or("À confirmer", |c| c.nom),
                "amount": l.montant,
                "share_bp": part,
                "operations": l.operations,
            })
        };
        (
            Value::Array(self.lignes.iter().map(ligne).collect()),
            ligne(&self.a_confirmer),
        )
    }
}

pub fn bilan<'a>(mouvements: impl IntoIterator<Item = &'a Mouvement>) -> Bilan {
    let mut b = Bilan::default();
    for m in mouvements {
        b.ajouter(m);
    }
    b
}

pub fn bilans(periodes: &[Periode], mouvements: &[Mouvement]) -> Vec<Bilan> {
    periodes
        .iter()
        .map(|p| bilan(mouvements.iter().filter(|m| p.contient(m.date))))
        .collect()
}

pub fn parts(montants: &[i64], total: i64) -> Vec<Option<i64>> {
    if total <= 0 {
        return vec![None; montants.len()];
    }
    let (t, base) = (i128::from(total), i128::from(BASE));
    let mut entieres: Vec<i128> = Vec::with_capacity(montants.len());
    let mut restes: Vec<(i128, usize)> = Vec::with_capacity(montants.len());
    for (i, &m) in montants.iter().enumerate() {
        let n = i128::from(m) * base;
        entieres.push(n.div_euclid(t));
        restes.push((n.rem_euclid(t), i));
    }
    let manque = base - entieres.iter().sum::<i128>();
    restes.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i) in restes.iter().take(usize::try_from(manque).unwrap_or(0)) {
        entieres[i] += 1;
    }
    entieres
        .into_iter()
        .map(|p| i64::try_from(p).ok())
        .collect()
}

pub fn moyenne(totaux: &[i64]) -> Option<i64> {
    let n = i64::try_from(totaux.len()).ok().filter(|n| *n > 0)?;
    let somme: i64 = totaux.iter().sum();
    Some((2 * somme + n).div_euclid(2 * n))
}

pub fn ecart(actuel: i64, reference: i64) -> (i64, Option<i64>) {
    let difference = actuel - reference;
    let rapport = (reference > 0).then(|| {
        let n = i128::from(difference) * i128::from(BASE);
        let r = i128::from(reference);
        i64::try_from((2 * n + r).div_euclid(2 * r)).unwrap_or(0)
    });
    (difference, rapport)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(texte: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texte, "%Y-%m-%d").unwrap()
    }

    fn m(date: &str, credit: bool, categorie: Option<&str>, montant: i64) -> Mouvement {
        Mouvement {
            date: d(date),
            credit,
            categorie: categorie.map(str::to_string),
            montant,
            nombre: 1,
        }
    }

    fn ligne(b: &Bilan, cle: &str) -> i64 {
        b.categories.iter().find(|l| l.cle == cle).unwrap().montant
    }

    #[test]
    fn depenses_remboursements_et_hors_depenses() {
        let v = [
            m("2025-03-02", false, Some("courses"), 12_000),
            m("2025-03-03", true, Some("courses"), 2_000),
            m("2025-03-04", false, Some("logement"), 80_000),
            m("2025-03-05", false, None, 4_500),
            m("2025-03-05", true, None, 9_999),
            m("2025-03-06", true, Some("revenus"), 210_000),
            m("2025-03-07", false, Some("revenus"), 10_000),
            m("2025-03-08", false, Some("epargne"), 30_000),
            m("2025-03-09", true, Some("epargne"), 5_000),
            m("2025-03-10", true, Some("sante"), 3_000),
            m("2025-03-11", false, Some("inconnue"), 7_777),
        ];
        let b = bilan(&v);
        assert_eq!(ligne(&b, "courses"), 10_000);
        assert_eq!(ligne(&b, "logement"), 80_000);
        assert_eq!(ligne(&b, "sante"), -3_000);
        assert_eq!(b.a_confirmer.montant, 4_500);
        assert_eq!(b.a_confirmer.operations, 1);
        assert_eq!(b.revenus, 200_000);
        assert_eq!(b.epargne, 25_000);
        assert_eq!(b.total(), 10_000 + 80_000 - 3_000 + 4_500);
        let somme: i64 =
            b.categories.iter().map(|l| l.montant).sum::<i64>() + b.a_confirmer.montant;
        assert_eq!(somme, b.total());
        let r = b.repartition();
        let cles: Vec<&str> = r.lignes.iter().map(|(l, _)| l.cle).collect();
        assert_eq!(cles, ["logement", "courses", "sante"]);
        let somme_parts: i64 =
            r.lignes.iter().filter_map(|(_, p)| *p).sum::<i64>() + r.a_confirmer.1.unwrap();
        assert_eq!(somme_parts, BASE);
        let (lignes, a_confirmer) = r.json();
        assert_eq!(lignes[0]["name"], "Logement");
        assert_eq!(lignes[2]["amount"], -3_000);
        assert_eq!(a_confirmer["key"], "a_confirmer");
        assert_eq!(a_confirmer["name"], "À confirmer");
    }

    #[test]
    fn parts_en_points_de_base_de_somme_exacte() {
        assert_eq!(parts(&[1, 1, 1], 3), [Some(3334), Some(3333), Some(3333)]);
        assert_eq!(parts(&[500, 500], 1000), [Some(5000), Some(5000)]);
        assert_eq!(parts(&[1200, -200], 1000), [Some(12_000), Some(-2_000)]);
        assert_eq!(parts(&[100, -100], 0), [None, None]);
        assert_eq!(parts(&[], 0), []);
        for montants in [
            vec![3, 7, 11, 13],
            vec![1, 2, 999_997],
            vec![17, 17, 17, -5],
        ] {
            let total = montants.iter().sum();
            let s: i64 = parts(&montants, total).into_iter().flatten().sum();
            assert_eq!(s, BASE, "{montants:?}");
        }
    }

    #[test]
    fn bilan_vide_et_ligne_a_zero() {
        let b = bilan(&[]);
        assert_eq!(b.total(), 0);
        assert_eq!(b.categories.len(), 10);
        let r = b.repartition();
        assert!(r.lignes.is_empty());
        assert_eq!(r.a_confirmer.1, None);
        let annule = [
            m("2025-03-02", false, Some("shopping"), 5_000),
            m("2025-03-09", true, Some("shopping"), 5_000),
            m("2025-03-09", false, Some("divers"), 1_000),
        ];
        let r = bilan(&annule).repartition();
        assert_eq!(
            r.lignes,
            [
                (
                    Ligne {
                        cle: "divers",
                        montant: 1_000,
                        operations: 1
                    },
                    Some(BASE)
                ),
                (
                    Ligne {
                        cle: "shopping",
                        montant: 0,
                        operations: 2
                    },
                    Some(0)
                ),
            ]
        );
    }

    #[test]
    fn historique_par_periode() {
        let p = |a: &str, b: &str| Periode {
            debut: d(a),
            fin: d(b),
        };
        let periodes = [p("2025-01-01", "2025-01-31"), p("2025-02-01", "2025-02-28")];
        let v = [
            m("2024-12-31", false, Some("courses"), 999),
            m("2025-01-31", false, Some("courses"), 1_000),
            m("2025-02-01", false, Some("courses"), 2_000),
            m("2025-02-28", false, None, 300),
            m("2025-03-01", false, Some("courses"), 999),
        ];
        let b = bilans(&periodes, &v);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].total(), 1_000);
        assert_eq!(b[1].total(), 2_300);
        assert_eq!(b[1].a_confirmer.montant, 300);
        let total: i64 = b.iter().map(Bilan::total).sum();
        assert_eq!(total, 3_300);
    }

    #[test]
    fn moyenne_et_ecart_arrondis() {
        assert_eq!(moyenne(&[]), None);
        assert_eq!(moyenne(&[100, 200, 301]), Some(200));
        assert_eq!(moyenne(&[1, 2]), Some(2));
        assert_eq!(moyenne(&[-1, -2]), Some(-1));
        assert_eq!(ecart(1_500, 1_000), (500, Some(5_000)));
        assert_eq!(ecart(1_000, 3_000), (-2_000, Some(-6_667)));
        assert_eq!(ecart(1_000, 0), (1_000, None));
        assert_eq!(ecart(1_000, -50), (1_050, None));
    }
}
