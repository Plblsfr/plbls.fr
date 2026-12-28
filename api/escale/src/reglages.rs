use std::time::Duration;

pub const VALHALLA_DEFAUT: &str = "http://valhalla:8002";
pub const CARBURANTS_DEFAUT: &str = "https://data.economie.gouv.fr/api/explore/v2.1/catalog/datasets/prix-des-carburants-en-france-flux-instantane-v2/exports/json";
pub const BISON_FUTE_DEFAUT: &str = "https://tipi.bison-fute.gouv.fr/bison-fute-ouvert/publicationsDIR/Evenementiel-DIR/grt/RRN/content.xml";
pub const RADARS_DEFAUT: &str = "https://www.data.gouv.fr/api/1/datasets/6712583387af110196942793/";
pub const FICHES_DEFAUT: &str = "https://radars.securite-routiere.gouv.fr/radars";
pub const GEOCODAGE_DEFAUT: &str = "https://data.geopf.fr/geocodage";
pub const BORNES_DEFAUT: &str =
    "https://www.data.gouv.fr/api/1/datasets/r/eb76d20a-8501-400e-b336-d85724de5435";
pub const PARKINGS_DEFAUT: &str =
    "https://www.data.gouv.fr/api/1/datasets/r/e32f7675-913b-4e01-b8c8-0a29733e4407";
pub const ENSEIGNES_DEFAUT: &str =
    "https://www.data.gouv.fr/api/1/datasets/r/0207ded0-2d19-47af-b1a6-62915ec1b721";
pub const METEO_DEFAUT: &str = "https://api.open-meteo.com";
pub const PHOTON_DEFAUT: &str = "http://photon:2322";
pub const VALHALLA_TUILES_DEFAUT: &str = "/valhalla/valhalla_tiles.tar";
pub const TRAFIC_DEFAUT: &str =
    "https://tipi.bison-fute.gouv.fr/bison-fute-ouvert/publicationsDIR/";
pub const REPERES_DEFAUT: &str =
    "https://www.data.gouv.fr/api/1/datasets/r/850d8a70-4607-4247-91ad-b24e6f315c8a";

#[derive(Clone, Debug)]
pub struct Reglages {
    pub valhalla_url: String,
    pub valhalla_tuiles: String,
    pub carburants_url: String,
    pub carburants_periode: Duration,
    pub datatourisme_url: String,
    pub datatourisme_periode: Duration,
    pub peages_tarifs_url: String,
    pub peages_gares_url: String,
    pub peages_periode: Duration,
    pub peage_cents_km: u32,
    pub bison_fute_url: String,
    pub radars_url: String,
    pub fiches_url: String,
    pub geocodage_url: String,
    pub bornes_url: String,
    pub parkings_url: String,
    pub enseignes_url: String,
    pub meteo_url: String,
    pub photon_url: String,
    pub trafic_url: String,
    pub reperes_url: String,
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
            valhalla_url: texte("ESCALE_VALHALLA_URL", VALHALLA_DEFAUT),
            valhalla_tuiles: texte("ESCALE_VALHALLA_TUILES", VALHALLA_TUILES_DEFAUT),
            carburants_url: texte("ESCALE_CARBURANTS_URL", CARBURANTS_DEFAUT),
            carburants_periode: Duration::from_secs(nombre("ESCALE_CARBURANTS_MINUTES", 60) * 60),
            datatourisme_url: texte("ESCALE_DATATOURISME_URL", ""),
            datatourisme_periode: Duration::from_secs(
                nombre("ESCALE_DATATOURISME_HEURES", 168) * 3600,
            ),
            peages_tarifs_url: texte("ESCALE_PEAGES_TARIFS_URL", ""),
            peages_gares_url: texte("ESCALE_PEAGES_GARES_URL", ""),
            peages_periode: Duration::from_secs(nombre("ESCALE_PEAGES_HEURES", 720) * 3600),
            peage_cents_km: get("ESCALE_PEAGE_CENTS_KM")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .filter(|n| *n <= 1000)
                .unwrap_or(9),
            bison_fute_url: texte("ESCALE_BISON_FUTE_URL", BISON_FUTE_DEFAUT),
            radars_url: texte("ESCALE_RADARS_URL", RADARS_DEFAUT),
            fiches_url: texte("ESCALE_RADARS_FICHES_URL", FICHES_DEFAUT),
            geocodage_url: texte("ESCALE_GEOCODAGE_URL", GEOCODAGE_DEFAUT),
            bornes_url: texte("ESCALE_BORNES_URL", BORNES_DEFAUT),
            parkings_url: texte("ESCALE_PARKINGS_URL", PARKINGS_DEFAUT),
            enseignes_url: texte("ESCALE_ENSEIGNES_URL", ENSEIGNES_DEFAUT),
            meteo_url: texte("ESCALE_METEO_URL", METEO_DEFAUT),
            photon_url: texte("ESCALE_PHOTON_URL", PHOTON_DEFAUT),
            trafic_url: texte("ESCALE_TRAFIC_URL", TRAFIC_DEFAUT),
            reperes_url: texte("ESCALE_REPERES_URL", REPERES_DEFAUT),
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
            "ESCALE_VALHALLA_URL" | "ESCALE_CARBURANTS_URL" => Some(String::new()),
            "ESCALE_PEAGES_HEURES" => Some("24".into()),
            "ESCALE_PEAGE_CENTS_KM" => Some("12".into()),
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
