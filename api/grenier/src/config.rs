use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub conservation_jours: i32,
    pub jeton_taniere: String,
    pub jeton_nas: String,
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "grenier")?;
        let port = match env("GRENIER_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("GRENIER_PORT invalide : {v}"))?,
        };
        Ok(Self {
            port,
            database_url,
            conservation_jours: commun::env::entier_requis(&brut, "GRENIER_CONSERVATION_JOURS")?,
            jeton_taniere: env("TANIERE_TOKEN").unwrap_or_default(),
            jeton_nas: env("GRENIER_NAS_TOKEN").unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charge(paires: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(|k| {
            paires
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
                .or_else(|| commun::env::reglage_du_depot(k))
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/grenier");
        assert!(c.jeton_taniere.is_empty());
        assert!(c.jeton_nas.is_empty());
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("TANIERE_TOKEN", "\"tok\""),
            ("GRENIER_PORT", "9000"),
            ("GRENIER_NAS_TOKEN", "nas"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(c.jeton_taniere, "tok");
        assert_eq!(c.jeton_nas, "nas");
        assert!(
            charge(&[("DATABASE_URL", "postgres://x"), ("GRENIER_PORT", "x")])
                .unwrap_err()
                .contains("GRENIER_PORT")
        );
    }
}
