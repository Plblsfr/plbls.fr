use std::path::PathBuf;

use commun::config::nettoie;

use crate::chiffrement::Cle;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_url: String,
    pub cookie: String,
    pub fichier_max: usize,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub fichiers: PathBuf,
    pub corbeille_jours: i32,
    pub cle: Cle,
}

fn nombre<T: std::str::FromStr>(nom: &str, valeur: Option<String>, defaut: T) -> Result<T, String> {
    match valeur {
        None => Ok(defaut),
        Some(v) => v.parse().map_err(|_| format!("{nom} invalide : {v}")),
    }
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "griffon")?;
        let corbeille_jours = nombre(
            "GRIFFON_CORBEILLE_JOURS",
            env("GRIFFON_CORBEILLE_JOURS"),
            30,
        )?;
        if !(1..=3650).contains(&corbeille_jours) {
            return Err(format!(
                "GRIFFON_CORBEILLE_JOURS invalide : {corbeille_jours} (1 à 3650)"
            ));
        }
        let cle = Cle::depuis_base64(
            &env("GRIFFON_CHIFFREMENT_CLE")
                .ok_or("GRIFFON_CHIFFREMENT_CLE est obligatoire (openssl rand -base64 32)")?,
        )?;
        Ok(Self {
            port: nombre("GRIFFON_PORT", env("GRIFFON_PORT"), 8080)?,
            database_url,
            gateway_url: commun::env::url_gateway(&brut)?,
            cookie: commun::env::requise(&brut, "GATEWAY_COOKIE")?,
            fichier_max: commun::env::entier_requis::<usize>(&brut, "GRIFFON_FICHIER_MAX_MO")?
                << 20,
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_GRIFFON")),
            origines: commun::env::origines(&brut, "GRIFFON_ALLOWED_ORIGINS"),
            fichiers: PathBuf::from(
                env("GRIFFON_FICHIERS_DIR").unwrap_or_else(|| "/data/fichiers".into()),
            ),
            corbeille_jours,
            cle,
        })
    }

    pub fn pour_tests(database_url: &str, fichiers: &std::path::Path) -> Self {
        let mut c = Self::from_env(|k| match k {
            "DATABASE_URL" => Some("postgres://test".to_string()),
            "GATEWAY_URL" => Some("http://gateway.test".to_string()),
            "GATEWAY_COOKIE" => Some("__Secure-plbls_sid".to_string()),
            "GRIFFON_FICHIER_MAX_MO" => Some("10".to_string()),
            "GRIFFON_CHIFFREMENT_CLE" => {
                Some("CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=".to_string())
            }
            _ => commun::env::reglage_du_depot(k),
        })
        .expect("configuration de test");
        c.database_url = database_url.to_string();
        c.fichiers = fichiers.to_path_buf();
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLE: &str = "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=";

    fn charge(paires: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(|k| {
            paires
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
                .or_else(|| match k {
                    "GATEWAY_URL" => Some("https://gw".to_string()),
                    "GATEWAY_COOKIE" => Some("sid".to_string()),
                    "GRIFFON_FICHIER_MAX_MO" => Some("10".to_string()),
                    _ => commun::env::reglage_du_depot(k),
                })
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        assert!(
            charge(&[("DATABASE_URL", "postgres://x")])
                .unwrap_err()
                .contains("GRIFFON_CHIFFREMENT_CLE")
        );
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("GRIFFON_CHIFFREMENT_CLE", CLE),
        ])
        .unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/griffon");
        assert_eq!(c.gateway_url, "https://gw");
        assert!(c.aegis.is_none());
        assert!(c.origines.is_empty());
        assert_eq!(c.fichiers, PathBuf::from("/data/fichiers"));
        assert_eq!(c.corbeille_jours, 30);
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://postgres-main:5432"),
            ("GRIFFON_CHIFFREMENT_CLE", CLE),
            ("DATABASE_USER", "plbls"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_GRIFFON", "\"tok\""),
            ("AEGIS_TOKEN_TIRELIRE", "autre"),
            ("GRIFFON_PORT", "9000"),
            (
                "GRIFFON_ALLOWED_ORIGINS",
                "https://a.fr/, https://tauri.localhost,",
            ),
            ("GRIFFON_FICHIERS_DIR", "/srv/griffon"),
            ("GRIFFON_CORBEILLE_JOURS", "7"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(
            c.database_url,
            "postgres://plbls@postgres-main:5432/griffon"
        );
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(c.origines, vec!["https://a.fr", "https://tauri.localhost"]);
        assert_eq!(c.fichiers, PathBuf::from("/srv/griffon"));
        assert_eq!(c.corbeille_jours, 7);
    }

    #[test]
    fn erreurs() {
        let base = ("DATABASE_URL", "postgres://x");
        let cle = ("GRIFFON_CHIFFREMENT_CLE", CLE);
        assert!(
            charge(&[base, cle, ("GRIFFON_PORT", "x")])
                .unwrap_err()
                .contains("GRIFFON_PORT")
        );
        assert!(
            charge(&[base, cle, ("GRIFFON_CORBEILLE_JOURS", "0")])
                .unwrap_err()
                .contains("CORBEILLE")
        );
        assert!(charge(&[("DATABASE_URL", "postgres-main"), cle]).is_err());
        assert!(
            charge(&[base, ("GRIFFON_CHIFFREMENT_CLE", "Y291cnQ=")])
                .unwrap_err()
                .contains("32 octets")
        );
    }
}
