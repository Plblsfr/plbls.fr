use commun::config::nettoie;

use crate::reglages::Reglages;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_url: String,
    pub cookie: String,
    pub calculs_minute: usize,
    pub recherches_minute: usize,
    pub requetes_minute: usize,
    pub tuiles_minute: usize,
    pub voyages_max: i64,
    pub aegis: Option<(String, String)>,
    pub aegis_virage: Option<(String, String)>,
    pub invitation_virage: Option<String>,
    pub estompe: Option<(String, String)>,
    pub origines: Vec<String>,
    pub reglages: Reglages,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "escale")?;
        let port = match env("ESCALE_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("ESCALE_PORT invalide : {v}"))?,
        };
        commun::env::url_requise(&brut, "GEOPF_URL")?;
        Ok(Self {
            port,
            database_url,
            gateway_url: commun::env::url_gateway(&brut)?,
            cookie: commun::env::requise(&brut, "GATEWAY_COOKIE")?,
            calculs_minute: commun::env::entier_requis(&brut, "ESCALE_CALCULS_MINUTE")?,
            recherches_minute: commun::env::entier_requis(&brut, "ESCALE_RECHERCHES_MINUTE")?,
            requetes_minute: commun::env::entier_requis(&brut, "ESCALE_REQUETES_MINUTE")?,
            tuiles_minute: commun::env::entier_requis(&brut, "ESCALE_TUILES_MINUTE")?,
            voyages_max: commun::env::entier_requis(&brut, "ESCALE_VOYAGES_MAX")?,
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_ESCALE")),
            aegis_virage: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_VIRAGE")),
            invitation_virage: env("VIRAGE_INVITATION_URL").filter(|u| u.starts_with("https://")),
            estompe: env("ESCALE_ESTOMPE_URL")
                .map(sans_slash)
                .zip(env("ESCALE_ESTOMPE_TOKEN")),
            origines: commun::env::origines(&brut, "ESCALE_ALLOWED_ORIGINS"),
            reglages: Reglages::depuis(|k| brut(k).map(|v| nettoie(&v))),
        })
    }

    pub fn pour_tests(database_url: &str) -> Self {
        let mut c = Self::from_env(|k| match k {
            "DATABASE_URL" => Some("postgres://test".to_string()),
            "GATEWAY_URL" => Some("http://gateway.test".to_string()),
            "GATEWAY_COOKIE" => Some("__Secure-plbls_sid".to_string()),
            "GEOPF_URL" => Some("http://geopf.test".to_string()),
            _ => commun::env::reglage_du_depot(k),
        })
        .expect("configuration de test");
        c.database_url = database_url.to_string();
        c.reglages.trafic_url = String::new();
        c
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
                .or_else(|| match k {
                    "GATEWAY_URL" => Some("https://gw".to_string()),
                    "GATEWAY_COOKIE" => Some("sid".to_string()),
                    "GEOPF_URL" => Some("http://geopf.test".to_string()),
                    _ => commun::env::reglage_du_depot(k),
                })
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/escale");
        assert_eq!(c.gateway_url, "https://gw");
        assert!(c.aegis.is_none() && c.aegis_virage.is_none() && c.estompe.is_none());
        assert!(c.origines.is_empty());
        assert_eq!(c.reglages.valhalla_url, "");
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://postgres-main:5432"),
            ("DATABASE_USER", "plbls"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_ESCALE", "\"tok\""),
            ("AEGIS_TOKEN_GRIFFON", "autre"),
            ("AEGIS_TOKEN_VIRAGE", "gps"),
            ("VIRAGE_INVITATION_URL", "https://play.google.com/x"),
            ("ESCALE_ESTOMPE_URL", "http://estompe-api:8080/"),
            ("ESCALE_ESTOMPE_TOKEN", "jeton"),
            ("ESCALE_PORT", "9000"),
            (
                "ESCALE_ALLOWED_ORIGINS",
                "https://a.fr/, https://tauri.localhost,",
            ),
            ("ESCALE_VALHALLA_URL", "http://valhalla:8002"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(c.database_url, "postgres://plbls@postgres-main:5432/escale");
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(
            c.aegis_virage,
            Some(("http://aegis:8080".into(), "gps".into()))
        );
        assert_eq!(
            c.invitation_virage.as_deref(),
            Some("https://play.google.com/x")
        );
        let refusee = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("VIRAGE_INVITATION_URL", "javascript:alert(1)"),
        ]);
        assert!(refusee.unwrap().invitation_virage.is_none());
        assert_eq!(
            c.estompe,
            Some(("http://estompe-api:8080".into(), "jeton".into()))
        );
        assert_eq!(c.origines, vec!["https://a.fr", "https://tauri.localhost"]);
        assert_eq!(c.reglages.valhalla_url, "http://valhalla:8002");
        assert!(charge(&[("DATABASE_URL", "postgres://x"), ("ESCALE_PORT", "x")]).is_err());
    }
}
