use std::path::PathBuf;

use commun::config::nettoie;

use crate::chiffrement::Cle;

#[derive(Clone, Debug)]
pub struct S3 {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_url: String,
    pub cookie: String,
    pub fuseau: String,
    pub media_max_go: u64,
    pub abandon_jours: i32,
    pub video_hauteur: u32,
    pub apercu_pixels: u32,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub envois: PathBuf,
    pub corbeille_jours: i32,
    pub cle: Cle,
    pub s3: S3,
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
        let requis = |k: &str| env(k).ok_or_else(|| format!("{k} est obligatoire"));
        let database_url = commun::env::url_base(&brut, "pellicule")?;
        let corbeille_jours = nombre(
            "PELLICULE_CORBEILLE_JOURS",
            env("PELLICULE_CORBEILLE_JOURS"),
            30,
        )?;
        if !(1..=3650).contains(&corbeille_jours) {
            return Err(format!(
                "PELLICULE_CORBEILLE_JOURS invalide : {corbeille_jours} (1 à 3650)"
            ));
        }
        let cle = Cle::depuis_base64(
            &env("PELLICULE_CHIFFREMENT_CLE")
                .ok_or("PELLICULE_CHIFFREMENT_CLE est obligatoire (openssl rand -base64 32)")?,
        )?;
        let endpoint = sans_slash(requis("PELLICULE_S3_ENDPOINT")?);
        if !endpoint.starts_with("https://") && !endpoint.starts_with("http://") {
            return Err(format!("PELLICULE_S3_ENDPOINT invalide : {endpoint}"));
        }
        let s3 = S3 {
            endpoint,
            region: requis("PELLICULE_S3_REGION")?,
            bucket: requis("PELLICULE_S3_BUCKET")?,
            access_key: requis("PELLICULE_S3_ACCESS_KEY")?,
            secret_key: requis("PELLICULE_S3_SECRET_KEY")?,
        };
        Ok(Self {
            port: nombre("PELLICULE_PORT", env("PELLICULE_PORT"), 8080)?,
            database_url,
            gateway_url: commun::env::url_gateway(&brut)?,
            cookie: commun::env::requise(&brut, "GATEWAY_COOKIE")?,
            fuseau: commun::env::requise(&brut, "FUSEAU")?,
            media_max_go: commun::env::entier_requis(&brut, "PELLICULE_MEDIA_MAX_GO")?,
            abandon_jours: commun::env::entier_requis(&brut, "PELLICULE_ABANDON_JOURS")?,
            video_hauteur: commun::env::entier_requis(&brut, "PELLICULE_VIDEO_HAUTEUR")?,
            apercu_pixels: commun::env::entier_requis(&brut, "PELLICULE_APERCU_PIXELS")?,
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_PELLICULE")),
            origines: commun::env::origines(&brut, "PELLICULE_ALLOWED_ORIGINS"),
            envois: PathBuf::from(
                env("PELLICULE_ENVOIS_DIR").unwrap_or_else(|| "/data/envois".into()),
            ),
            corbeille_jours,
            cle,
            s3,
        })
    }

    pub fn pour_tests(database_url: &str, envois: &std::path::Path, s3: &str) -> Self {
        let mut c = Self::from_env(|k| {
            Some(
                match k {
                    "DATABASE_URL" => "postgres://test",
                    "GATEWAY_URL" => "http://gateway.test",
                    "GATEWAY_COOKIE" => "__Secure-plbls_sid",
                    "FUSEAU" => "Europe/Paris",
                    "PELLICULE_CHIFFREMENT_CLE" => "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=",
                    "PELLICULE_S3_ENDPOINT" => s3,
                    "PELLICULE_S3_REGION" => "gra",
                    "PELLICULE_S3_BUCKET" => "pellicule",
                    "PELLICULE_S3_ACCESS_KEY" => "ak",
                    "PELLICULE_S3_SECRET_KEY" => "sk",
                    _ => return commun::env::reglage_du_depot(k),
                }
                .to_string(),
            )
        })
        .expect("configuration de test");
        c.database_url = database_url.to_string();
        c.envois = envois.to_path_buf();
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLE: &str = "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=";
    const S3: [(&str, &str); 5] = [
        ("PELLICULE_S3_ENDPOINT", "https://s3.gra.io.cloud.ovh.net/"),
        ("PELLICULE_S3_REGION", "gra"),
        ("PELLICULE_S3_BUCKET", "pellicule"),
        ("PELLICULE_S3_ACCESS_KEY", "ak"),
        ("PELLICULE_S3_SECRET_KEY", "sk"),
    ];

    fn charge(paires: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(|k| {
            paires
                .iter()
                .rev()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
                .or_else(|| match k {
                    "GATEWAY_URL" => Some("https://gw".to_string()),
                    "GATEWAY_COOKIE" => Some("sid".to_string()),
                    "FUSEAU" => Some("Europe/Paris".to_string()),
                    _ => commun::env::reglage_du_depot(k),
                })
        })
    }

    fn complet(autres: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut v = vec![
            ("DATABASE_URL", "postgres://x"),
            ("PELLICULE_CHIFFREMENT_CLE", CLE),
        ];
        v.extend(S3);
        v.extend_from_slice(autres);
        v
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        assert!(
            charge(&[("DATABASE_URL", "postgres://x")])
                .unwrap_err()
                .contains("PELLICULE_CHIFFREMENT_CLE")
        );
        assert!(
            charge(&[
                ("DATABASE_URL", "postgres://x"),
                ("PELLICULE_CHIFFREMENT_CLE", CLE)
            ])
            .unwrap_err()
            .contains("PELLICULE_S3_ENDPOINT")
        );
        let c = charge(&complet(&[])).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/pellicule");
        assert_eq!(c.gateway_url, "https://gw");
        assert!(c.aegis.is_none());
        assert!(c.origines.is_empty());
        assert_eq!(c.envois, PathBuf::from("/data/envois"));
        assert_eq!(c.corbeille_jours, 30);
        assert_eq!(c.s3.endpoint, "https://s3.gra.io.cloud.ovh.net");
        assert_eq!(c.s3.bucket, "pellicule");
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&complet(&[
            ("DATABASE_USER", "plbls"),
            ("DATABASE_URL", "postgres://postgres-main:5432"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_PELLICULE", "\"tok\""),
            ("AEGIS_TOKEN_GRIFFON", "autre"),
            ("PELLICULE_PORT", "9000"),
            (
                "PELLICULE_ALLOWED_ORIGINS",
                "https://a.fr/, https://tauri.localhost,",
            ),
            ("PELLICULE_ENVOIS_DIR", "/srv/envois"),
            ("PELLICULE_CORBEILLE_JOURS", "7"),
        ]))
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(
            c.database_url,
            "postgres://plbls@postgres-main:5432/pellicule"
        );
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(c.origines, vec!["https://a.fr", "https://tauri.localhost"]);
        assert_eq!(c.envois, PathBuf::from("/srv/envois"));
        assert_eq!(c.corbeille_jours, 7);
    }

    #[test]
    fn erreurs() {
        assert!(
            charge(&complet(&[("PELLICULE_PORT", "x")]))
                .unwrap_err()
                .contains("PELLICULE_PORT")
        );
        assert!(
            charge(&complet(&[("PELLICULE_CORBEILLE_JOURS", "0")]))
                .unwrap_err()
                .contains("CORBEILLE")
        );
        assert!(
            charge(&complet(&[("PELLICULE_S3_ENDPOINT", "s3.ovh.net")]))
                .unwrap_err()
                .contains("PELLICULE_S3_ENDPOINT")
        );
        assert!(
            charge(&complet(&[("PELLICULE_S3_SECRET_KEY", "")]))
                .unwrap_err()
                .contains("PELLICULE_S3_SECRET_KEY")
        );
        assert!(
            charge(&complet(&[("PELLICULE_CHIFFREMENT_CLE", "Y291cnQ=")]))
                .unwrap_err()
                .contains("32 octets")
        );
    }
}
