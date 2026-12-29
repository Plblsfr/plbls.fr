use std::time::Duration;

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

impl Reglages {
    pub fn depuis(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let texte = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .ok_or_else(|| format!("{k} manquant"))
        };
        let nombre = |k: &str| commun::env::entier_requis::<u64>(&get, k);
        let peage_cents_km: u32 = commun::env::nombre(&get, "ESCALE_PEAGE_CENTS_KM")?;
        if peage_cents_km > 1000 {
            return Err(format!(
                "ESCALE_PEAGE_CENTS_KM invalide : {peage_cents_km} (1000 au plus)"
            ));
        }
        Ok(Self {
            valhalla_url: texte("ESCALE_VALHALLA_URL")?,
            valhalla_tuiles: texte("ESCALE_VALHALLA_TUILES")?,
            carburants_url: texte("ESCALE_CARBURANTS_URL")?,
            carburants_periode: Duration::from_secs(nombre("ESCALE_CARBURANTS_MINUTES")? * 60),
            datatourisme_url: texte("ESCALE_DATATOURISME_URL")?,
            datatourisme_periode: Duration::from_secs(nombre("ESCALE_DATATOURISME_HEURES")? * 3600),
            peages_tarifs_url: texte("ESCALE_PEAGES_TARIFS_URL")?,
            peages_gares_url: texte("ESCALE_PEAGES_GARES_URL")?,
            peages_periode: Duration::from_secs(nombre("ESCALE_PEAGES_HEURES")? * 3600),
            peage_cents_km,
            bison_fute_url: texte("ESCALE_BISON_FUTE_URL")?,
            radars_url: texte("ESCALE_RADARS_URL")?,
            fiches_url: texte("ESCALE_RADARS_FICHES_URL")?,
            geocodage_url: format!("{}/geocodage", texte("GEOPF_URL")?.trim_end_matches('/')),
            bornes_url: texte("ESCALE_BORNES_URL")?,
            parkings_url: texte("ESCALE_PARKINGS_URL")?,
            enseignes_url: texte("ESCALE_ENSEIGNES_URL")?,
            meteo_url: texte("ESCALE_METEO_URL")?,
            photon_url: texte("ESCALE_PHOTON_URL")?,
            trafic_url: texte("ESCALE_TRAFIC_URL")?,
            reperes_url: texte("ESCALE_REPERES_URL")?,
            prives: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_par_defaut_et_vides() {
        let r =
            Reglages::depuis(|k| commun::env::reglage_du_depot(k).or(Some(String::new()))).unwrap();
        assert_eq!((r.valhalla_url.as_str(), r.photon_url.as_str()), ("", ""));
        assert_eq!(r.carburants_periode, Duration::from_secs(3600));
        assert_eq!((r.datatourisme_url.as_str(), r.peage_cents_km), ("", 9));
        let r = Reglages::depuis(|k| match k {
            "ESCALE_VALHALLA_URL" | "ESCALE_CARBURANTS_URL" => Some(String::new()),
            "ESCALE_PEAGES_HEURES" => Some("24".into()),
            "ESCALE_PEAGE_CENTS_KM" => Some("12".into()),
            _ => commun::env::reglage_du_depot(k).or(Some(String::new())),
        })
        .unwrap();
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
