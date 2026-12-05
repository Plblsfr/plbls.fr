use std::time::Duration;

pub const VALHALLA_DEFAUT: &str = "http://valhalla:8002";
pub const CARBURANTS_DEFAUT: &str = "https://data.economie.gouv.fr/api/explore/v2.1/catalog/datasets/prix-des-carburants-en-france-flux-instantane-v2/exports/json";

#[derive(Clone, Debug)]
pub struct Reglages {
    pub valhalla_url: String,
    pub carburants_url: String,
    pub carburants_periode: Duration,
    pub datatourisme_url: String,
    pub datatourisme_periode: Duration,
    pub peages_tarifs_url: String,
    pub peages_gares_url: String,
    pub peages_periode: Duration,
    pub peage_cents_km: u32,
    pub prives: bool,
}

impl Default for Reglages {
    fn default() -> Self {
        Self::depuis(|_| None)
    }
}

impl Reglages {
    pub fn depuis(get: impl Fn(&str) -> Option<String>) -> Self {
        let texte = |k: &str, defaut: &str| {
            get(k)
                .unwrap_or_else(|| defaut.to_string())
                .trim()
                .to_string()
        };
        let nombre = |k: &str, defaut: u64| {
            get(k)
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|n| *n > 0)
                .unwrap_or(defaut)
        };
        Self {
            valhalla_url: texte("VOYAGES_VALHALLA_URL", VALHALLA_DEFAUT),
            carburants_url: texte("VOYAGES_CARBURANTS_URL", CARBURANTS_DEFAUT),
            carburants_periode: Duration::from_secs(nombre("VOYAGES_CARBURANTS_MINUTES", 60) * 60),
            datatourisme_url: texte("VOYAGES_DATATOURISME_URL", ""),
            datatourisme_periode: Duration::from_secs(
                nombre("VOYAGES_DATATOURISME_HEURES", 168) * 3600,
            ),
            peages_tarifs_url: texte("VOYAGES_PEAGES_TARIFS_URL", ""),
            peages_gares_url: texte("VOYAGES_PEAGES_GARES_URL", ""),
            peages_periode: Duration::from_secs(nombre("VOYAGES_PEAGES_HEURES", 720) * 3600),
            peage_cents_km: get("VOYAGES_PEAGE_CENTS_KM")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .filter(|n| *n <= 1000)
                .unwrap_or(9),
            prives: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_par_defaut_et_vides() {
        let r = Reglages::default();
        assert_eq!(r.valhalla_url, VALHALLA_DEFAUT);
        assert_eq!(r.carburants_periode, Duration::from_secs(3600));
        assert_eq!((r.datatourisme_url.as_str(), r.peage_cents_km), ("", 9));
        let r = Reglages::depuis(|k| match k {
            "VOYAGES_VALHALLA_URL" | "VOYAGES_CARBURANTS_URL" => Some(String::new()),
            "VOYAGES_PEAGES_HEURES" => Some("24".into()),
            "VOYAGES_PEAGE_CENTS_KM" => Some("12".into()),
            _ => None,
        });
        assert_eq!(
            (r.valhalla_url.as_str(), r.carburants_url.as_str()),
            ("", "")
        );
        assert_eq!(
            (r.peages_periode, r.peage_cents_km),
            (Duration::from_secs(86_400), 12)
        );
    }
}
