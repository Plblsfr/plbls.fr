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
    pub cle_maitresse: PathBuf,
    pub dossier_secrets: PathBuf,
    pub socket_proxy: PathBuf,
    pub dossier_sauvegardes: PathBuf,
    pub verification_sauvegardes: String,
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
        let cle_maitresse = match env("CREDENTIALS_DIRECTORY") {
            Some(d) => format!("{}/master.key", d.trim_end_matches('/')),
            None => env("QUAI_MASTER_KEY_FILE").unwrap_or_else(|| "/etc/quai/master.key".into()),
        };
        let dossier_secrets = env("QUAI_SECRETS_DIR").unwrap_or_else(|| "/run/quai/secrets".into());
        let socket_proxy = env("QUAI_PROXY_CONTROL_SOCKET")
            .unwrap_or_else(|| crate::proxy::config::SOCKET_CONTROLE.into());
        let dossier_sauvegardes =
            env("QUAI_BACKUP_DIR").unwrap_or_else(|| "/var/lib/quai/sauvegardes".into());
        let verification = env("QUAI_BACKUP_VERIFY_SCHEDULE").unwrap_or_else(|| "0 5 * * 0".into());
        let verification = crate::sauvegarde::planification::Planification::lire(&verification)
            .map_err(|e| format!("QUAI_BACKUP_VERIFY_SCHEDULE : {e}"))?
            .texte()
            .to_string();
        for (nom, v) in [
            ("QUAI_MASTER_KEY_FILE", &cle_maitresse),
            ("QUAI_SECRETS_DIR", &dossier_secrets),
            ("QUAI_PROXY_CONTROL_SOCKET", &socket_proxy),
            ("QUAI_BACKUP_DIR", &dossier_sauvegardes),
        ] {
            if !v.starts_with('/') {
                return Err(format!("{nom} : chemin absolu attendu ({v})"));
            }
        }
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
            cle_maitresse: PathBuf::from(cle_maitresse),
            dossier_secrets: PathBuf::from(dossier_secrets),
            socket_proxy: PathBuf::from(socket_proxy),
            dossier_sauvegardes: PathBuf::from(dossier_sauvegardes),
            verification_sauvegardes: verification,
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
        assert_eq!(c.cle_maitresse, PathBuf::from("/etc/quai/master.key"));
        assert_eq!(c.dossier_secrets, PathBuf::from("/run/quai/secrets"));
        assert_eq!(
            c.socket_proxy,
            PathBuf::from("/run/quai-proxy/controle.sock")
        );
        assert_eq!(
            c.dossier_sauvegardes,
            PathBuf::from("/var/lib/quai/sauvegardes")
        );
        assert_eq!(c.verification_sauvegardes, "0 5 * * 0");
    }

    #[test]
    fn cle_maitresse_du_credential_systemd_d_abord() {
        let c = charge(&[
            ("QUAI_MASTER_KEY_FILE", "/srv/cle"),
            ("QUAI_SECRETS_DIR", "/tmp/s"),
        ])
        .unwrap();
        assert_eq!(c.cle_maitresse, PathBuf::from("/srv/cle"));
        assert_eq!(c.dossier_secrets, PathBuf::from("/tmp/s"));
        let c = charge(&[
            ("QUAI_MASTER_KEY_FILE", "/srv/cle"),
            ("CREDENTIALS_DIRECTORY", "/run/credentials/quai.service/"),
        ])
        .unwrap();
        assert_eq!(
            c.cle_maitresse,
            PathBuf::from("/run/credentials/quai.service/master.key")
        );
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
            ("QUAI_BACKUP_DIR", "/srv/transit"),
            ("QUAI_BACKUP_VERIFY_SCHEDULE", "30  4 * * 6"),
        ])
        .unwrap();
        assert_eq!(c.dossier_sauvegardes, PathBuf::from("/srv/transit"));
        assert_eq!(c.verification_sauvegardes, "30 4 * * 6");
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
            ("QUAI_MASTER_KEY_FILE", "master.key"),
            ("QUAI_SECRETS_DIR", "secrets"),
            ("QUAI_PROXY_CONTROL_SOCKET", "controle.sock"),
            ("QUAI_BACKUP_DIR", "sauvegardes"),
            ("QUAI_BACKUP_VERIFY_SCHEDULE", "chaque dimanche"),
        ] {
            assert!(charge(&[faux]).unwrap_err().contains(faux.0), "{faux:?}");
        }
    }
}
