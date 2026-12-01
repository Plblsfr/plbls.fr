use axum::response::Response;
use serde::Serialize;
use serde_json::json;

use crate::{garde::Personne, http::ok};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Depense,
    Revenus,
    Epargne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Categorie {
    #[serde(rename = "key")]
    pub cle: &'static str,
    #[serde(rename = "name")]
    pub nom: &'static str,
    #[serde(rename = "kind")]
    pub genre: Genre,
    #[serde(rename = "position")]
    pub rang: u8,
}

const fn c(cle: &'static str, nom: &'static str, genre: Genre, rang: u8) -> Categorie {
    Categorie {
        cle,
        nom,
        genre,
        rang,
    }
}

pub const CATEGORIES: [Categorie; 12] = [
    c("logement", "Logement", Genre::Depense, 0),
    c("courses", "Courses", Genre::Depense, 1),
    c("restaurants", "Restaurants", Genre::Depense, 2),
    c("transport", "Transport", Genre::Depense, 3),
    c("sante", "Santé", Genre::Depense, 4),
    c("abonnements", "Abonnements et télécom", Genre::Depense, 5),
    c("loisirs", "Loisirs", Genre::Depense, 6),
    c("shopping", "Shopping", Genre::Depense, 7),
    c("impots_banque", "Impôts et banque", Genre::Depense, 8),
    c("divers", "Divers", Genre::Depense, 9),
    c("revenus", "Revenus", Genre::Revenus, 10),
    c("epargne", "Épargne", Genre::Epargne, 11),
];

pub fn categorie(cle: &str) -> Option<&'static Categorie> {
    CATEGORIES.iter().find(|c| c.cle == cle)
}

pub fn valide(cle: &str) -> bool {
    categorie(cle).is_some()
}

pub fn est_depense(cle: &str) -> bool {
    categorie(cle).is_some_and(|c| c.genre == Genre::Depense)
}

pub async fn lister(_: Personne) -> Response {
    ok(&json!({ "categories": CATEGORIES }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liste_fixe_et_ordonnee() {
        assert_eq!(
            CATEGORIES
                .iter()
                .filter(|c| c.genre == Genre::Depense)
                .count(),
            10
        );
        for (i, c) in CATEGORIES.iter().enumerate() {
            assert_eq!(usize::from(c.rang), i, "{}", c.cle);
            assert_eq!(categorie(c.cle), Some(c));
        }
        assert!(valide("impots_banque"));
        assert!(!valide("Logement"));
        assert!(!valide(""));
        assert!(est_depense("courses"));
        assert!(!est_depense("epargne"));
        assert!(!est_depense("revenus"));
    }

    #[test]
    fn migration_accepte_exactement_ces_cles() {
        let migration = include_str!("../migrations/0004_v2.sql");
        let liste = CATEGORIES
            .iter()
            .map(|c| format!("'{}'", c.cle))
            .collect::<Vec<_>>()
            .join(", ");
        let attendue = format!("IN ({liste}))");
        let sql = migration.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(sql.matches(&attendue).count(), 3, "{attendue}");
    }
}
