use std::{net::SocketAddr, path::PathBuf, time::Duration};

use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub adresse: SocketAddr,
    pub base: PathBuf,
    pub docker: String,
    pub gateway_url: String,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub periode_reconciliation: Duration,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let adresse = match env("QUAI_ADDR") {
            None => SocketAddr::from(([127, 0, 0, 1], 7420)),
            Some(v) => v
                .parse()
                .map_err(|_| format!("QUAI_ADDR invalide (hôte:port attendu) : {v}"))?,
        };
        let base = env("QUAI_DB").unwrap_or_else(|| "/var/lib/quai/quai.db".into());
        if !base.starts_with('/') {
            return Err(format!("QUAI_DB : chemin absolu attendu ({base})"));
        }
        let docker = env("QUAI_DOCKER_SOCKET").unwrap_or_else(|| "/var/run/docker.sock".into());
        let periode: u64 = match env("QUAI_RECONCILIATION_SECONDES") {
            None => 60,
            Some(v) => v.parse().ok().filter(|n| *n >= 5).ok_or_else(|| {
                format!("QUAI_RECONCILIATION_SECONDES invalide (5 au moins) : {v}")
            })?,
        };
        let gateway = env("QUAI_GATEWAY_URL")
            .or_else(|| env("GATEWAY_URL"))
            .unwrap_or_else(|| "https://security.plbls.fr".into());
        Ok(Self {
            adresse,
            base: PathBuf::from(base),
            docker,
            gateway_url: sans_slash(gateway),
            aegis: env("QUAI_AEGIS_URL")
                .or_else(|| env("AEGIS_URL"))
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_QUAI")),
            origines: env("QUAI_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            periode_reconciliation: Duration::from_secs(periode),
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
        let c = charge(&[]).unwrap();
        assert_eq!(c.adresse.to_string(), "127.0.0.1:7420");
        assert_eq!(c.base, PathBuf::from("/var/lib/quai/quai.db"));
        assert_eq!(c.docker, "/var/run/docker.sock");
        assert_eq!(c.gateway_url, "https://security.plbls.fr");
        assert!(c.aegis.is_none() && c.origines.is_empty());
        assert_eq!(c.periode_reconciliation, Duration::from_secs(60));
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("QUAI_ADDR", "0.0.0.0:9000"),
            ("QUAI_DB", "/tmp/q.db"),
            ("QUAI_DOCKER_SOCKET", "/run/docker.sock"),
            ("GATEWAY_URL", "https://g/"),
            ("QUAI_GATEWAY_URL", "https://security.plbls.fr/"),
            ("AEGIS_URL", "http://aegis:8080"),
            ("QUAI_AEGIS_URL", "http://127.0.0.1:8091/"),
            ("AEGIS_TOKEN_QUAI", "\"tok\""),
            ("AEGIS_TOKEN_REGIE", "autre"),
            (
                "QUAI_ALLOWED_ORIGINS",
                "https://estompe.plbls.fr/, https://tauri.localhost,",
            ),
            ("QUAI_RECONCILIATION_SECONDES", "30"),
        ])
        .unwrap();
        assert_eq!(c.adresse.to_string(), "0.0.0.0:9000");
        assert_eq!(c.base, PathBuf::from("/tmp/q.db"));
        assert_eq!(c.docker, "/run/docker.sock");
        assert_eq!(c.gateway_url, "https://security.plbls.fr");
        assert_eq!(
            c.aegis,
            Some(("http://127.0.0.1:8091".into(), "tok".into()))
        );
        assert_eq!(
            c.origines,
            vec!["https://estompe.plbls.fr", "https://tauri.localhost"]
        );
        assert_eq!(c.periode_reconciliation, Duration::from_secs(30));
        let c = charge(&[
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_QUAI", "t"),
        ])
        .unwrap();
        assert_eq!(c.aegis.unwrap().0, "http://aegis:8080");
    }

    #[test]
    fn erreurs() {
        for faux in [
            ("QUAI_ADDR", "7420"),
            ("QUAI_DB", "relatif.db"),
            ("QUAI_RECONCILIATION_SECONDES", "1"),
            ("QUAI_RECONCILIATION_SECONDES", "x"),
        ] {
            assert!(charge(&[faux]).unwrap_err().contains(faux.0), "{faux:?}");
        }
    }
}
