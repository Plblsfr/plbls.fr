use std::path::PathBuf;

use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub fuseau: String,
    pub echecs_max: i32,
    pub jours: i32,
    pub jeton_taniere: String,
    pub web: PathBuf,
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "vigie")?;
        let port = match env("VIGIE_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("VIGIE_PORT invalide : {v}"))?,
        };
        Ok(Self {
            port,
            database_url,
            fuseau: commun::env::requise(&brut, "FUSEAU")?,
            echecs_max: commun::env::entier_requis(&brut, "VIGIE_ECHECS_MAX")?,
            jours: commun::env::entier_requis(&brut, "VIGIE_JOURS")?,
            jeton_taniere: env("TANIERE_TOKEN").unwrap_or_default(),
            web: PathBuf::from(env("VIGIE_WEB_DIR").unwrap_or_else(|| "/app/web".into())),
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
                .or_else(|| (k != "FUSEAU").then(|| commun::env::reglage_du_depot(k))?)
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        assert_eq!(
            charge(&[("DATABASE_URL", "postgres://x")]).unwrap_err(),
            "FUSEAU manquant"
        );
        let c = charge(&[("DATABASE_URL", "postgres://x"), ("FUSEAU", "Europe/Paris")]).unwrap();
        assert_eq!(c.fuseau, "Europe/Paris");
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/vigie");
        assert!(c.jeton_taniere.is_empty());
        assert_eq!(c.web, PathBuf::from("/app/web"));
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("FUSEAU", "Europe/Paris"),
            ("TANIERE_TOKEN", "\"tok\""),
            ("VIGIE_PORT", "9000"),
            ("VIGIE_WEB_DIR", "/srv/web"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(c.jeton_taniere, "tok");
        assert_eq!(c.web, PathBuf::from("/srv/web"));
        assert!(
            charge(&[("DATABASE_URL", "postgres://x"), ("VIGIE_PORT", "x")])
                .unwrap_err()
                .contains("VIGIE_PORT")
        );
    }
}
