use std::{net::SocketAddr, path::PathBuf};

use commun::config::nettoie;

use super::acme::LETS_ENCRYPT;

pub const SOCKET_CONTROLE: &str = "/run/quai-proxy/controle.sock";
pub const SOCKET_DNS: &str = "/run/quai/dns.sock";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigProxy {
    pub base: PathBuf,
    pub cle: PathBuf,
    pub cle_par_systemd: bool,
    pub http: SocketAddr,
    pub https: SocketAddr,
    pub controle: PathBuf,
    pub dns: Option<PathBuf>,
    pub acme: Option<String>,
    pub contact: Option<String>,
}

fn adresse(v: Option<String>, nom: &str, defaut: u16) -> Result<SocketAddr, String> {
    match v {
        None => Ok(SocketAddr::from(([0, 0, 0, 0], defaut))),
        Some(v) => v
            .parse()
            .map_err(|_| format!("{nom} invalide (hôte:port attendu) : {v}")),
    }
}

impl ConfigProxy {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let base = env("QUAI_DB").unwrap_or_else(|| "/var/lib/quai/quai.db".into());
        let cle_par_systemd = env("CREDENTIALS_DIRECTORY").is_some();
        let cle = match env("CREDENTIALS_DIRECTORY") {
            Some(d) => format!("{}/proxy.key", d.trim_end_matches('/')),
            None => env("QUAI_PROXY_KEY_FILE").unwrap_or_else(|| "/etc/quai/proxy.key".into()),
        };
        let controle = env("QUAI_PROXY_CONTROL_SOCKET").unwrap_or_else(|| SOCKET_CONTROLE.into());
        for (nom, v) in [
            ("QUAI_DB", &base),
            ("QUAI_PROXY_KEY_FILE", &cle),
            ("QUAI_PROXY_CONTROL_SOCKET", &controle),
        ] {
            if !v.starts_with('/') {
                return Err(format!("{nom} : chemin absolu attendu ({v})"));
            }
        }
        let dns = match env("QUAI_DNS_SOCKET").as_deref() {
            None => Some(PathBuf::from(SOCKET_DNS)),
            Some("off") => None,
            Some(v) if v.starts_with('/') => Some(PathBuf::from(v)),
            Some(v) => {
                return Err(format!(
                    "QUAI_DNS_SOCKET : chemin absolu ou « off » attendu ({v})"
                ));
            }
        };
        let acme = match env("QUAI_ACME_DIRECTORY").as_deref() {
            None => Some(LETS_ENCRYPT.to_string()),
            Some("off") => None,
            Some(u) if u.starts_with("https://") => Some(u.to_string()),
            Some(u) => {
                return Err(format!(
                    "QUAI_ACME_DIRECTORY : URL https:// ou « off » attendue ({u})"
                ));
            }
        };
        Ok(Self {
            base: PathBuf::from(base),
            cle: PathBuf::from(cle),
            cle_par_systemd,
            http: adresse(env("QUAI_PROXY_HTTP_ADDR"), "QUAI_PROXY_HTTP_ADDR", 80)?,
            https: adresse(env("QUAI_PROXY_HTTPS_ADDR"), "QUAI_PROXY_HTTPS_ADDR", 443)?,
            controle: PathBuf::from(controle),
            dns,
            acme,
            contact: env("QUAI_ACME_EMAIL"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charge(paires: &[(&str, &str)]) -> Result<ConfigProxy, String> {
        ConfigProxy::from_env(|k| {
            paires
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn defauts_et_valeurs() {
        let c = charge(&[]).unwrap();
        assert_eq!(c.base, PathBuf::from("/var/lib/quai/quai.db"));
        assert_eq!(c.cle, PathBuf::from("/etc/quai/proxy.key"));
        assert!(!c.cle_par_systemd);
        assert_eq!(c.http.to_string(), "0.0.0.0:80");
        assert_eq!(c.https.to_string(), "0.0.0.0:443");
        assert_eq!(c.controle, PathBuf::from(SOCKET_CONTROLE));
        assert_eq!(c.acme.as_deref(), Some(LETS_ENCRYPT));
        assert_eq!(c.contact, None);
        assert_eq!(c.dns, Some(PathBuf::from(SOCKET_DNS)));
        assert_eq!(charge(&[("QUAI_DNS_SOCKET", "off")]).unwrap().dns, None);
        assert_eq!(
            charge(&[("QUAI_DNS_SOCKET", "/tmp/dns.sock")]).unwrap().dns,
            Some(PathBuf::from("/tmp/dns.sock"))
        );
        let c = charge(&[
            (
                "CREDENTIALS_DIRECTORY",
                "/run/credentials/quai-proxy.service",
            ),
            ("QUAI_PROXY_HTTP_ADDR", "127.0.0.1:8080"),
            ("QUAI_ACME_DIRECTORY", "off"),
            ("QUAI_ACME_EMAIL", "ops@plbls.fr"),
        ])
        .unwrap();
        assert_eq!(
            c.cle,
            PathBuf::from("/run/credentials/quai-proxy.service/proxy.key")
        );
        assert!(c.cle_par_systemd);
        assert_eq!(c.http.to_string(), "127.0.0.1:8080");
        assert_eq!(c.acme, None);
        assert_eq!(c.contact.as_deref(), Some("ops@plbls.fr"));
        for faux in [
            ("QUAI_PROXY_HTTPS_ADDR", "443"),
            ("QUAI_ACME_DIRECTORY", "http://x"),
            ("QUAI_PROXY_CONTROL_SOCKET", "relatif.sock"),
            ("QUAI_DNS_SOCKET", "dns.sock"),
        ] {
            assert!(charge(&[faux]).unwrap_err().contains(faux.0), "{faux:?}");
        }
    }
}
