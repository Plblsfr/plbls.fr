use std::path::PathBuf;

use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_public: String,
    pub gateway_url: String,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub web: PathBuf,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "vigie")?;
        let gateway_public = sans_slash(
            env("GATEWAY_URL").unwrap_or_else(|| "https://api.plbls.fr/security".into()),
        );
        let port = match env("VIGIE_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("VIGIE_PORT invalide : {v}"))?,
        };
        Ok(Self {
            port,
            database_url,
            gateway_url: env("GATEWAY_INTERNE_URL")
                .map_or_else(|| gateway_public.clone(), sans_slash),
            gateway_public,
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_VIGIE")),
            origines: env("VIGIE_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_string())
                .filter(|o| !o.is_empty())
                .collect(),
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
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/vigie");
        assert_eq!(c.gateway_public, "https://api.plbls.fr/security");
        assert_eq!(c.gateway_url, c.gateway_public);
        assert!(c.aegis.is_none());
        assert!(c.origines.is_empty());
        assert_eq!(c.web, PathBuf::from("/app/web"));
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("GATEWAY_URL", "https://g.fr/security/"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_VIGIE", "\"tok\""),
            ("VIGIE_PORT", "9000"),
            ("VIGIE_ALLOWED_ORIGINS", "https://a.fr/, https://b.fr,"),
            ("VIGIE_WEB_DIR", "/srv/web"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(c.gateway_public, "https://g.fr/security");
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(c.origines, ["https://a.fr", "https://b.fr"]);
        assert_eq!(c.web, PathBuf::from("/srv/web"));
        assert!(
            charge(&[("DATABASE_URL", "postgres://x"), ("VIGIE_PORT", "x")])
                .unwrap_err()
                .contains("VIGIE_PORT")
        );
    }
}
