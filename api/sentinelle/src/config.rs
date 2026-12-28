use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_url: String,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub jeton_journaux: String,
    pub jeton_analyse: String,
    pub estompe_url: String,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(
            |k| match k {
                "DATABASE_USER" | "DATABASE_PASSWORD" => brut(&format!("SENTINELLE_{k}")),
                _ => brut(k),
            },
            "sentinelle",
        )?;
        let gateway_public = sans_slash(
            env("GATEWAY_URL").unwrap_or_else(|| "https://api.plbls.fr/security".into()),
        );
        let port = match env("SENTINELLE_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("SENTINELLE_PORT invalide : {v}"))?,
        };
        Ok(Self {
            port,
            database_url,
            gateway_url: env("GATEWAY_INTERNE_URL").map_or(gateway_public, sans_slash),
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_SENTINELLE")),
            origines: env("SENTINELLE_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            jeton_journaux: env("SENTINELLE_TOKEN").unwrap_or_default(),
            jeton_analyse: env("SENTINELLE_ANALYSE_TOKEN").unwrap_or_default(),
            estompe_url: env("SENTINELLE_ESTOMPE_URL")
                .map(sans_slash)
                .unwrap_or_default(),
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
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/sentinelle");
        assert_eq!(c.gateway_url, "https://api.plbls.fr/security");
        assert!(c.aegis.is_none());
        assert!(c.origines.is_empty());
        assert!(c.jeton_journaux.is_empty());
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("DATABASE_USER", "plbls"),
            ("DATABASE_PASSWORD", "commun"),
            ("SENTINELLE_DATABASE_USER", "sentinelle"),
            ("SENTINELLE_DATABASE_PASSWORD", "seul"),
            ("GATEWAY_URL", "https://g.fr/security/"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_SENTINELLE", "\"tok\""),
            ("SENTINELLE_PORT", "9000"),
            ("SENTINELLE_ALLOWED_ORIGINS", "https://a.fr/, https://b.fr,"),
            ("SENTINELLE_TOKEN", "j"),
        ])
        .unwrap();
        assert_eq!(c.database_url, "postgres://sentinelle:seul@x/sentinelle");
        assert_eq!(c.port, 9000);
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(c.origines, ["https://a.fr", "https://b.fr"]);
        assert_eq!(c.jeton_journaux, "j");
        assert!(
            charge(&[("DATABASE_URL", "postgres://x"), ("SENTINELLE_PORT", "x")])
                .unwrap_err()
                .contains("SENTINELLE_PORT")
        );
    }
}
