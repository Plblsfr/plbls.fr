#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activite {
    Categorie(&'static str),
    Ambigue(Option<&'static str>),
}

pub const AMBIGUS: [(&str, Option<&str>, &str); 10] = [
    (
        "47.30Z",
        Some("transport"),
        "stations-service : carburant, mais aussi boutique et lavage",
    ),
    (
        "47.26Z",
        Some("divers"),
        "tabac-presse : tabac, presse, jeux, timbres",
    ),
    (
        "47.11F",
        Some("courses"),
        "hypermarchés : alimentation, mais aussi carburant, équipement, voyages",
    ),
    ("47.19A", Some("shopping"), "grands magasins"),
    ("47.19B", Some("shopping"), "bazars et commerces multiples"),
    (
        "47.91A",
        Some("shopping"),
        "vente à distance sur catalogue général",
    ),
    ("47.91B", Some("shopping"), "vente à distance spécialisée"),
    ("47.99A", None, "vente à domicile"),
    (
        "70.10Z",
        None,
        "sièges sociaux : l'activité réelle est celle des filiales",
    ),
    (
        "82.99Z",
        None,
        "services aux entreprises divers, dont intermédiaires de paiement",
    ),
];

pub const TABLE: &[(&str, &str)] = &[
    ("10.13B", "courses"),
    ("10.71", "courses"),
    ("10.72Z", "courses"),
    ("35.1", "logement"),
    ("35.2", "logement"),
    ("35.30Z", "logement"),
    ("36.00Z", "logement"),
    ("37.00Z", "logement"),
    ("38.11Z", "logement"),
    ("43", "logement"),
    ("45.11Z", "transport"),
    ("45.19Z", "transport"),
    ("45.20", "transport"),
    ("45.3", "transport"),
    ("45.40Z", "transport"),
    ("47.11", "courses"),
    ("47.2", "courses"),
    ("47.4", "shopping"),
    ("47.5", "shopping"),
    ("47.61Z", "loisirs"),
    ("47.62Z", "loisirs"),
    ("47.63Z", "loisirs"),
    ("47.64Z", "loisirs"),
    ("47.65Z", "loisirs"),
    ("47.71Z", "shopping"),
    ("47.72", "shopping"),
    ("47.73Z", "sante"),
    ("47.74Z", "sante"),
    ("47.75Z", "shopping"),
    ("47.76Z", "shopping"),
    ("47.77Z", "shopping"),
    ("47.78A", "sante"),
    ("47.78B", "shopping"),
    ("47.78C", "shopping"),
    ("47.79Z", "shopping"),
    ("47.81Z", "courses"),
    ("47.82Z", "shopping"),
    ("47.89Z", "shopping"),
    ("47.99B", "shopping"),
    ("49.10Z", "transport"),
    ("49.31Z", "transport"),
    ("49.32Z", "transport"),
    ("49.39", "transport"),
    ("50.10Z", "transport"),
    ("50.30Z", "transport"),
    ("51.10Z", "transport"),
    ("52.21Z", "transport"),
    ("52.22Z", "transport"),
    ("52.23Z", "transport"),
    ("53", "divers"),
    ("55", "loisirs"),
    ("56", "restaurants"),
    ("58.1", "loisirs"),
    ("58.21Z", "loisirs"),
    ("58.29", "abonnements"),
    ("59.14Z", "loisirs"),
    ("60.20", "abonnements"),
    ("61", "abonnements"),
    ("63.12Z", "abonnements"),
    ("64.11Z", "impots_banque"),
    ("64.19Z", "impots_banque"),
    ("64.92Z", "impots_banque"),
    ("65", "impots_banque"),
    ("66.12Z", "impots_banque"),
    ("66.19B", "impots_banque"),
    ("66.22Z", "impots_banque"),
    ("68.20", "logement"),
    ("68.31Z", "logement"),
    ("68.32A", "logement"),
    ("75.00Z", "sante"),
    ("77.11", "transport"),
    ("77.21Z", "loisirs"),
    ("79", "loisirs"),
    ("81.10Z", "logement"),
    ("84.11Z", "impots_banque"),
    ("85.51Z", "loisirs"),
    ("85.52Z", "loisirs"),
    ("85.53Z", "transport"),
    ("86", "sante"),
    ("90", "loisirs"),
    ("91", "loisirs"),
    ("92.00Z", "loisirs"),
    ("93", "loisirs"),
    ("96.02", "divers"),
    ("96.04Z", "loisirs"),
];

pub fn normaliser(code: &str) -> Option<String> {
    let brut: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let b = brut.as_bytes();
    let forme = b.len() == 5 && b[..4].iter().all(u8::is_ascii_digit) && b[4].is_ascii_uppercase();
    forme.then(|| format!("{}.{}", &brut[..2], &brut[2..]))
}

pub fn activite(code: &str) -> Activite {
    let Some(code) = normaliser(code) else {
        return Activite::Ambigue(None);
    };
    if let Some((_, suggestion, _)) = AMBIGUS.iter().find(|(c, _, _)| *c == code) {
        return Activite::Ambigue(*suggestion);
    }
    TABLE
        .iter()
        .filter(|(prefixe, _)| code.starts_with(prefixe))
        .max_by_key(|(prefixe, _)| prefixe.len())
        .map_or(Activite::Ambigue(None), |(_, c)| Activite::Categorie(c))
}

pub fn categorie(code: &str) -> Option<&'static str> {
    match activite(code) {
        Activite::Categorie(c) => Some(c),
        Activite::Ambigue(_) => None,
    }
}

pub fn suggestion(code: &str) -> Option<&'static str> {
    match activite(code) {
        Activite::Categorie(c) => Some(c),
        Activite::Ambigue(s) => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categories;

    #[test]
    fn codes_normalises() {
        assert_eq!(normaliser("47.11F").as_deref(), Some("47.11F"));
        assert_eq!(normaliser("4711f").as_deref(), Some("47.11F"));
        assert_eq!(normaliser(" 56.10A ").as_deref(), Some("56.10A"));
        for faux in ["", "47.1", "47.11", "4711FF", "AB.CDE", "47.11-"] {
            assert_eq!(normaliser(faux), None, "{faux}");
        }
    }

    #[test]
    fn codes_courants() {
        for (code, attendu) in [
            ("47.11D", "courses"),
            ("47.11B", "courses"),
            ("47.24Z", "courses"),
            ("10.71C", "courses"),
            ("56.10A", "restaurants"),
            ("56.10C", "restaurants"),
            ("56.30Z", "restaurants"),
            ("49.10Z", "transport"),
            ("52.21Z", "transport"),
            ("45.20A", "transport"),
            ("47.73Z", "sante"),
            ("86.21Z", "sante"),
            ("86.90E", "sante"),
            ("61.20Z", "abonnements"),
            ("59.14Z", "loisirs"),
            ("93.13Z", "loisirs"),
            ("55.10Z", "loisirs"),
            ("47.61Z", "loisirs"),
            ("47.71Z", "shopping"),
            ("47.52B", "shopping"),
            ("35.14Z", "logement"),
            ("36.00Z", "logement"),
            ("68.20A", "logement"),
            ("64.19Z", "impots_banque"),
            ("65.12Z", "impots_banque"),
        ] {
            assert_eq!(activite(code), Activite::Categorie(attendu), "{code}");
            assert_eq!(categorie(code), Some(attendu), "{code}");
        }
    }

    #[test]
    fn codes_ambigus_avec_ou_sans_suggestion() {
        assert_eq!(activite("47.30Z"), Activite::Ambigue(Some("transport")));
        assert_eq!(activite("4726Z"), Activite::Ambigue(Some("divers")));
        assert_eq!(activite("47.11F"), Activite::Ambigue(Some("courses")));
        assert_eq!(activite("70.10Z"), Activite::Ambigue(None));
        assert_eq!(categorie("47.30Z"), None);
        assert_eq!(suggestion("47.30Z"), Some("transport"));
        assert_eq!(suggestion("56.10A"), Some("restaurants"));
        assert_eq!(activite("46.39B"), Activite::Ambigue(None));
        assert_eq!(activite("01.11Z"), Activite::Ambigue(None));
        assert_eq!(activite("n/a"), Activite::Ambigue(None));
    }

    #[test]
    fn table_coherente() {
        for (prefixe, c) in TABLE {
            assert!(categories::valide(c), "{prefixe} {c}");
            assert!(!prefixe.is_empty() && prefixe.len() <= 6, "{prefixe}");
        }
        for (code, s, motif) in AMBIGUS {
            assert_eq!(normaliser(code).as_deref(), Some(code));
            assert!(s.is_none_or(categories::valide), "{code}");
            assert!(!motif.is_empty());
        }
        let mut vus = std::collections::HashSet::new();
        assert!(TABLE.iter().all(|(p, _)| vus.insert(*p)));
    }
}
