use serde_json::{Value, json};

use crate::{
    geo::{Point, distance_m},
    valhalla::SegmentPeage,
};

const RAYON_GARE_M: f64 = 3000.0;
const COEFFICIENTS: [f64; 5] = [1.0, 1.5, 2.3, 3.1, 0.6];
const MOTS_VIDES: [&str; 14] = [
    "peage", "gare", "barriere", "de", "du", "des", "d", "la", "le", "les", "l", "sortie",
    "entree", "aire",
];

pub fn replier(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'î' | 'ï' | 'Î' | 'Ï' => 'i',
        'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
        'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ÿ' => 'y',
        'œ' | 'Œ' => 'o',
        c => c.to_ascii_lowercase(),
    }
}

pub fn simplifier_texte(s: &str) -> String {
    let brut: String = s
        .chars()
        .map(replier)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    brut.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn cle_nom(s: &str) -> String {
    simplifier_texte(s)
        .split(' ')
        .filter(|m| !m.is_empty() && !MOTS_VIDES.contains(m))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug)]
pub struct Gare {
    pub nom: String,
    pub cle: String,
    pub point: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Statut {
    Exact,
    Estime,
    Aucun,
    Manuel,
}

impl Statut {
    pub fn code(&self) -> &'static str {
        match self {
            Statut::Exact => "exact",
            Statut::Estime => "estime",
            Statut::Aucun => "aucun",
            Statut::Manuel => "manuel",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Troncon {
    pub entree: Option<String>,
    pub sortie: Option<String>,
    pub km: f64,
    pub montant_cents: u32,
    pub exact: bool,
}

#[derive(Clone, Debug)]
pub struct Peage {
    pub montant_cents: u32,
    pub statut: Statut,
    pub km_peage: f64,
    pub troncons: Vec<Troncon>,
    pub calcule_cents: u32,
}

impl Peage {
    pub fn aucun() -> Self {
        Peage {
            montant_cents: 0,
            statut: Statut::Aucun,
            km_peage: 0.0,
            troncons: Vec::new(),
            calcule_cents: 0,
        }
    }

    pub fn avec_manuel(mut self, manuel: Option<u32>) -> Self {
        if let Some(m) = manuel {
            self.montant_cents = m;
            self.statut = Statut::Manuel;
        }
        self
    }

    pub fn json(&self) -> Value {
        json!({
            "montant_cents": self.montant_cents,
            "statut": self.statut.code(),
            "km_peage": (self.km_peage * 10.0).round() / 10.0,
            "troncons": self.troncons.iter().map(|t| json!({
                "entree": t.entree, "sortie": t.sortie, "km": (t.km * 10.0).round() / 10.0,
                "montant_cents": t.montant_cents, "statut": if t.exact { "exact" } else { "estime" },
            })).collect::<Vec<_>>(),
            "calcule_cents": self.calcule_cents,
        })
    }
}

pub fn coefficient(classe: u8) -> f64 {
    COEFFICIENTS[usize::from(classe.clamp(1, 5)) - 1]
}

fn gare_proche(gares: &[Gare], p: Point) -> Option<&Gare> {
    gares
        .iter()
        .map(|g| (g, distance_m(g.point, p)))
        .filter(|(_, d)| *d <= RAYON_GARE_M)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(g, _)| g)
}

pub fn peage_du_jour(
    segments: &[SegmentPeage],
    gares: &[Gare],
    tarifs: &dyn Fn(&str, &str, u8) -> Option<u32>,
    classe: u8,
    cents_km: u32,
) -> Peage {
    let mut troncons = Vec::new();
    for s in segments {
        let km = ((s.fin_m - s.debut_m) / 1000.0).max(0.0);
        let mut troncon = Troncon {
            entree: None,
            sortie: None,
            km,
            montant_cents: (km * f64::from(cents_km) * coefficient(classe)).round() as u32,
            exact: false,
        };
        if let (Some(a), Some(b)) = (s.noeuds.first(), s.noeuds.last())
            && s.noeuds.len() >= 2
        {
            let (e, f) = (gare_proche(gares, *a), gare_proche(gares, *b));
            troncon.entree = e.map(|g| g.nom.clone());
            troncon.sortie = f.map(|g| g.nom.clone());
            if let (Some(e), Some(f)) = (e, f)
                && e.cle != f.cle
                && let Some(prix) =
                    tarifs(&e.cle, &f.cle, classe).or_else(|| tarifs(&f.cle, &e.cle, classe))
            {
                troncon.montant_cents = prix;
                troncon.exact = true;
            }
        }
        if km > 0.0 || troncon.exact {
            troncons.push(troncon);
        }
    }
    let calcule: u32 = troncons.iter().map(|t| t.montant_cents).sum();
    let statut = if troncons.is_empty() {
        Statut::Aucun
    } else if troncons.iter().all(|t| t.exact) {
        Statut::Exact
    } else {
        Statut::Estime
    };
    Peage {
        montant_cents: calcule,
        statut,
        km_peage: troncons.iter().map(|t| t.km).sum(),
        troncons,
        calcule_cents: calcule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gare(nom: &str, lat: f64, lon: f64) -> Gare {
        Gare {
            nom: nom.into(),
            cle: cle_nom(nom),
            point: Point::new(lat, lon),
        }
    }

    #[test]
    fn noms_normalises() {
        assert_eq!(
            cle_nom("Barrière de péage de Saint-Arnoult"),
            "saint arnoult"
        );
        assert_eq!(cle_nom("BEAUNE (Gare d'entrée)"), "beaune");
        assert_eq!(cle_nom("Dijon-Crimolois"), "dijon crimolois");
        assert_eq!(simplifier_texte("Classe 1 (€)"), "classe 1");
    }

    #[test]
    fn exact_si_les_deux_gares_sont_dans_la_grille() {
        let gares = [
            gare("Péage de Beaune", 47.0, 4.85),
            gare("Gare de Nuits-Saint-Georges", 47.14, 4.95),
        ];
        let tarifs = |e: &str, s: &str, c: u8| {
            (e == "nuits saint georges" && s == "beaune" && c == 1).then_some(290)
        };
        let seg = SegmentPeage {
            debut_m: 0.0,
            fin_m: 20_000.0,
            noeuds: vec![Point::new(47.001, 4.851), Point::new(47.139, 4.949)],
        };
        let p = peage_du_jour(std::slice::from_ref(&seg), &gares, &tarifs, 1, 9);
        assert_eq!((p.statut.code(), p.montant_cents), ("exact", 290));
        assert_eq!(p.troncons[0].entree.as_deref(), Some("Péage de Beaune"));
        let inconnu = SegmentPeage {
            noeuds: vec![Point::new(45.0, 4.0), Point::new(45.1, 4.0)],
            ..seg.clone()
        };
        let p = peage_du_jour(&[seg.clone(), inconnu], &gares, &tarifs, 1, 9);
        assert_eq!((p.statut.code(), p.montant_cents), ("estime", 290 + 180));
        let p = peage_du_jour(&[seg], &gares, &tarifs, 2, 9);
        assert_eq!((p.statut.code(), p.montant_cents), ("estime", 270));
    }

    #[test]
    fn estime_au_km_sans_gare() {
        let seg = SegmentPeage {
            debut_m: 1_000.0,
            fin_m: 101_000.0,
            noeuds: Vec::new(),
        };
        let p = peage_du_jour(&[seg], &[], &|_, _, _| None, 1, 9);
        assert_eq!(
            (p.statut.code(), p.montant_cents, p.km_peage),
            ("estime", 900, 100.0)
        );
        let p = peage_du_jour(&[], &[], &|_, _, _| None, 1, 9);
        assert_eq!(p.statut, Statut::Aucun);
        let p = p.avec_manuel(Some(1234));
        assert_eq!(
            (p.statut.code(), p.montant_cents, p.calcule_cents),
            ("manuel", 1234, 0)
        );
    }
}
