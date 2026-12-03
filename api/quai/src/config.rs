use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::PathBuf,
    time::Duration,
};

use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub adresse: SocketAddr,
    pub base: PathBuf,
    pub docker: String,
    pub gateway_url: String,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub estompe_public: Option<String>,
    pub periode_reconciliation: Duration,
    pub cle_maitresse: PathBuf,
    pub cle_par_systemd: bool,
    pub dossier_secrets: PathBuf,
    pub dossier_fichiers: PathBuf,
    pub dossier_dumps: PathBuf,
    pub dump_max_octets: u64,
    pub socket_proxy: PathBuf,
    pub dossier_sauvegardes: PathBuf,
    pub verification_sauvegardes: String,
    pub github_api_url: String,
    pub images_gardees: usize,
    pub socket_dns: Option<PathBuf>,
    pub console: Option<PathBuf>,
    pub installation: PathBuf,
    pub cle_publique: PathBuf,
    pub ipv4: Option<Ipv4Addr>,
    pub ipv6: Option<Ipv6Addr>,
    pub cloudflare_api: String,
    pub trace_v4: String,
    pub trace_v6: String,
    pub metriques_periode: Duration,
    pub metriques_disques: Vec<String>,
    pub prometheus: Option<String>,
    pub seuils: crate::metriques::Seuils,
    pub logs_lignes_max: i64,
    pub logs_jours: i64,
    pub cert_alerte_jours: i64,
    pub alertes_periode: Duration,
    pub alertes_regroupement: i64,
    pub alertes_prives: bool,
    pub mise_a_jour: Option<String>,
    pub smtp: Option<crate::alertes::smtp::Smtp>,
    pub estompe: Option<crate::alertes::estompe::Estompe>,
}

fn ip_publique<T: std::str::FromStr + Into<IpAddr> + Copy>(
    v: Option<String>,
    nom: &str,
) -> Result<Option<T>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    match v.parse::<T>() {
        Ok(ip) if commun::http::est_publique(ip.into()) => Ok(Some(ip)),
        _ => Err(format!("{nom} : adresse IP publique attendue ({v})")),
    }
}

fn pourcentage(v: Option<String>, nom: &str, defaut: f64) -> Result<f64, String> {
    match v {
        None => Ok(defaut),
        Some(v) => v
            .parse::<f64>()
            .ok()
            .filter(|n| *n > 0.0 && *n <= 100.0)
            .ok_or_else(|| format!("{nom} invalide (pourcentage de 1 à 100) : {v}")),
    }
}

fn entier(v: Option<String>, nom: &str, defaut: i64, plage: (i64, i64)) -> Result<i64, String> {
    match v {
        None => Ok(defaut),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (plage.0..=plage.1).contains(n))
            .ok_or_else(|| format!("{nom} invalide ({} à {}) : {v}", plage.0, plage.1)),
    }
}

fn booleen(v: Option<String>, nom: &str, defaut: bool) -> Result<bool, String> {
    match v.as_deref() {
        None => Ok(defaut),
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(v) => Err(format!("{nom} invalide (true ou false) : {v}")),
    }
}

fn smtp(
    env: impl Fn(&str) -> Option<String>,
) -> Result<Option<crate::alertes::smtp::Smtp>, String> {
    use crate::alertes::smtp::{Securite, Smtp};
    let Some(hote) = env("QUAI_SMTP_HOST") else {
        return Ok(None);
    };
    let securite = match env("QUAI_SMTP_TLS") {
        None => Securite::StartTls,
        Some(v) => Securite::lire(&v)
            .ok_or_else(|| format!("QUAI_SMTP_TLS invalide (starttls, tls ou none) : {v}"))?,
    };
    let port = entier(
        env("QUAI_SMTP_PORT"),
        "QUAI_SMTP_PORT",
        securite.port().into(),
        (1, 65_535),
    )? as u16;
    let expediteur = env("QUAI_SMTP_FROM").unwrap_or_default();
    if !crate::alertes::modele::courriel_valide(&expediteur) {
        return Err(format!(
            "QUAI_SMTP_FROM : adresse d'expéditeur requise avec QUAI_SMTP_HOST ({expediteur})"
        ));
    }
    let utilisateur = env("QUAI_SMTP_USER");
    let mot_de_passe = env("QUAI_SMTP_PASSWORD").map(zeroize::Zeroizing::new);
    if utilisateur.is_some() != mot_de_passe.is_some() {
        return Err("QUAI_SMTP_USER et QUAI_SMTP_PASSWORD vont ensemble".into());
    }
    if utilisateur.is_some() && securite == Securite::Aucune {
        return Err("QUAI_SMTP_USER : authentification refusée avec QUAI_SMTP_TLS=none".into());
    }
    Ok(Some(Smtp {
        hote,
        port,
        securite,
        utilisateur,
        mot_de_passe,
        expediteur,
    }))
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
        let cle_par_systemd = env("CREDENTIALS_DIRECTORY").is_some();
        let cle_maitresse = match env("CREDENTIALS_DIRECTORY") {
            Some(d) => format!("{}/master.key", d.trim_end_matches('/')),
            None => env("QUAI_MASTER_KEY_FILE").unwrap_or_else(|| "/etc/quai/master.key".into()),
        };
        let dossier_secrets = env("QUAI_SECRETS_DIR").unwrap_or_else(|| "/run/quai/secrets".into());
        let dossier_fichiers =
            env("QUAI_FICHIERS_DIR").unwrap_or_else(|| "/var/lib/quai/fichiers".into());
        let dossier_dumps = env("QUAI_DUMPS_DIR").unwrap_or_else(|| "/var/lib/quai/dumps".into());
        let dump_max_mib: u64 = match env("QUAI_DUMP_MAX_MIB") {
            None => 10240,
            Some(v) => v
                .parse()
                .ok()
                .filter(|n| (1..=1_048_576).contains(n))
                .ok_or_else(|| format!("QUAI_DUMP_MAX_MIB invalide (1 à 1048576) : {v}"))?,
        };
        let socket_proxy = env("QUAI_PROXY_CONTROL_SOCKET")
            .unwrap_or_else(|| crate::proxy::config::SOCKET_CONTROLE.into());
        let dossier_sauvegardes =
            env("QUAI_BACKUP_DIR").unwrap_or_else(|| "/var/lib/quai/sauvegardes".into());
        let verification = env("QUAI_BACKUP_VERIFY_SCHEDULE").unwrap_or_else(|| "0 5 * * 0".into());
        let verification = crate::sauvegarde::planification::Planification::lire(&verification)
            .map_err(|e| format!("QUAI_BACKUP_VERIFY_SCHEDULE : {e}"))?
            .texte()
            .to_string();
        let socket_dns = match env("QUAI_DNS_SOCKET") {
            None => Some(crate::proxy::config::SOCKET_DNS.to_string()),
            Some(v) if v == "off" => None,
            Some(v) => Some(v),
        };
        let console = match env("QUAI_CONSOLE_TOKEN_FILE") {
            None => Some("/etc/quai/console.hash".to_string()),
            Some(v) if v == "off" => None,
            Some(v) => Some(v),
        };
        let installation = env("QUAI_INSTALL_DIR").unwrap_or_else(|| "/opt/quai".into());
        let cle_publique =
            env("QUAI_MINISIGN_PUBKEY_FILE").unwrap_or_else(|| "/etc/quai/minisign.pub".into());
        for (nom, v) in [
            ("QUAI_MASTER_KEY_FILE", &cle_maitresse),
            ("QUAI_SECRETS_DIR", &dossier_secrets),
            ("QUAI_FICHIERS_DIR", &dossier_fichiers),
            ("QUAI_DUMPS_DIR", &dossier_dumps),
            ("QUAI_PROXY_CONTROL_SOCKET", &socket_proxy),
            ("QUAI_BACKUP_DIR", &dossier_sauvegardes),
            ("QUAI_INSTALL_DIR", &installation),
            ("QUAI_MINISIGN_PUBKEY_FILE", &cle_publique),
        ]
        .into_iter()
        .chain(socket_dns.as_ref().map(|v| ("QUAI_DNS_SOCKET", v)))
        .chain(console.as_ref().map(|v| ("QUAI_CONSOLE_TOKEN_FILE", v)))
        {
            if !v.starts_with('/') {
                return Err(format!("{nom} : chemin absolu attendu ({v})"));
            }
        }
        let images_gardees: usize = match env("QUAI_IMAGES_GARDEES") {
            None => 3,
            Some(v) => v
                .parse()
                .ok()
                .filter(|n| (1..=50).contains(n))
                .ok_or_else(|| format!("QUAI_IMAGES_GARDEES invalide (1 à 50) : {v}"))?,
        };
        let github = env("QUAI_GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".into());
        if !github.starts_with("https://") && !github.starts_with("http://") {
            return Err(format!(
                "QUAI_GITHUB_API_URL : URL http(s) attendue ({github})"
            ));
        }
        let metriques: u64 =
            match env("QUAI_METRIQUES_SECONDES") {
                None => 10,
                Some(v) => v.parse().ok().filter(|n| *n >= 5).ok_or_else(|| {
                    format!("QUAI_METRIQUES_SECONDES invalide (5 au moins) : {v}")
                })?,
            };
        let disques: Vec<String> = env("QUAI_METRIQUES_DISQUES")
            .unwrap_or_else(|| "/,/var/lib/docker,/var/lib/quai".into())
            .split(',')
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty())
            .collect();
        if let Some(d) = disques.iter().find(|d| !d.starts_with('/')) {
            return Err(format!(
                "QUAI_METRIQUES_DISQUES : chemins absolus attendus ({d})"
            ));
        }
        let prometheus = match env("QUAI_PROMETHEUS").as_deref() {
            None | Some("false") => None,
            Some("true") => match env("QUAI_PROMETHEUS_TOKEN") {
                Some(j) if j.len() >= 32 => Some(j),
                _ => {
                    return Err(
                        "QUAI_PROMETHEUS_TOKEN : jeton de 32 caractères au moins requis avec QUAI_PROMETHEUS=true".into(),
                    );
                }
            },
            Some(v) => return Err(format!("QUAI_PROMETHEUS invalide (true ou false) : {v}")),
        };
        let seuils = crate::metriques::Seuils {
            cpu: pourcentage(env("QUAI_SEUIL_CPU"), "QUAI_SEUIL_CPU", 90.0)?,
            memoire: pourcentage(env("QUAI_SEUIL_MEMOIRE"), "QUAI_SEUIL_MEMOIRE", 90.0)?,
            disque: pourcentage(env("QUAI_SEUIL_DISQUE"), "QUAI_SEUIL_DISQUE", 90.0)?,
        };
        let logs_lignes_max = entier(
            env("QUAI_LOGS_LIGNES_MAX"),
            "QUAI_LOGS_LIGNES_MAX",
            50_000,
            crate::journaux::PLAGE_LIGNES,
        )?;
        let logs_jours = entier(
            env("QUAI_LOGS_JOURS"),
            "QUAI_LOGS_JOURS",
            7,
            crate::journaux::PLAGE_JOURS,
        )?;
        let cert_alerte_jours = entier(
            env("QUAI_CERT_ALERTE_JOURS"),
            "QUAI_CERT_ALERTE_JOURS",
            14,
            (1, 90),
        )?;
        let alertes_secondes = entier(
            env("QUAI_ALERTES_SECONDES"),
            "QUAI_ALERTES_SECONDES",
            15,
            (5, 3600),
        )?;
        let alertes_regroupement = entier(
            env("QUAI_ALERTES_REGROUPEMENT_SECONDES"),
            "QUAI_ALERTES_REGROUPEMENT_SECONDES",
            60,
            (0, 3600),
        )?;
        let alertes_prives = booleen(
            env("QUAI_ALERTES_ADRESSES_PRIVEES"),
            "QUAI_ALERTES_ADRESSES_PRIVEES",
            false,
        )?;
        let depot = env("QUAI_MISE_A_JOUR_DEPOT").unwrap_or_else(|| "Plblsfr/plbls.fr".into());
        let partie = |p: &str| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if !depot
            .split_once('/')
            .is_some_and(|(a, b)| partie(a) && partie(b))
        {
            return Err(format!(
                "QUAI_MISE_A_JOUR_DEPOT : propriétaire/dépôt attendu ({depot})"
            ));
        }
        let mise_a_jour =
            booleen(env("QUAI_MISE_A_JOUR"), "QUAI_MISE_A_JOUR", true)?.then_some(depot);
        let smtp = smtp(env)?;
        let estompe = crate::alertes::estompe::Estompe::depuis_env(env)?;
        let origines: Vec<String> = env("QUAI_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(|o| o.trim().trim_end_matches('/').to_string())
            .filter(|o| !o.is_empty())
            .collect();
        let estompe_public = env("QUAI_ESTOMPE_PUBLIC_URL").map(sans_slash);
        if let Some(u) = &estompe_public {
            let origine = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"))
                .is_some_and(|h| !h.is_empty() && !h.contains(['/', '?', '#', ' ']));
            if !origine {
                return Err(format!(
                    "QUAI_ESTOMPE_PUBLIC_URL : origine http(s) du front d'Estompe attendue, sans chemin ({u})"
                ));
            }
            if !origines.contains(u) {
                return Err(format!(
                    "QUAI_ESTOMPE_PUBLIC_URL : {u} absente de QUAI_ALLOWED_ORIGINS, Estompe ne pourrait pas appeler Quai"
                ));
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
            origines,
            estompe_public,
            periode_reconciliation: Duration::from_secs(periode),
            cle_maitresse: PathBuf::from(cle_maitresse),
            cle_par_systemd,
            dossier_secrets: PathBuf::from(dossier_secrets),
            dossier_fichiers: PathBuf::from(dossier_fichiers),
            dossier_dumps: PathBuf::from(dossier_dumps),
            dump_max_octets: dump_max_mib * 1024 * 1024,
            socket_proxy: PathBuf::from(socket_proxy),
            dossier_sauvegardes: PathBuf::from(dossier_sauvegardes),
            verification_sauvegardes: verification,
            github_api_url: sans_slash(github),
            images_gardees,
            socket_dns: socket_dns.map(PathBuf::from),
            console: console.map(PathBuf::from),
            installation: PathBuf::from(installation),
            cle_publique: PathBuf::from(cle_publique),
            ipv4: ip_publique(env("QUAI_PUBLIC_IPV4"), "QUAI_PUBLIC_IPV4")?,
            ipv6: ip_publique(env("QUAI_PUBLIC_IPV6"), "QUAI_PUBLIC_IPV6")?,
            cloudflare_api: crate::dns::cloudflare::API.into(),
            trace_v4: crate::dns::ip::TRACE_V4.into(),
            trace_v6: crate::dns::ip::TRACE_V6.into(),
            metriques_periode: Duration::from_secs(metriques),
            metriques_disques: disques,
            prometheus,
            seuils,
            logs_lignes_max,
            logs_jours,
            cert_alerte_jours,
            alertes_periode: Duration::from_secs(alertes_secondes as u64),
            alertes_regroupement,
            alertes_prives,
            mise_a_jour,
            smtp,
            estompe,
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
        assert!(c.aegis.is_none() && c.origines.is_empty() && c.estompe_public.is_none());
        assert_eq!(c.periode_reconciliation, Duration::from_secs(60));
        assert_eq!(c.cle_maitresse, PathBuf::from("/etc/quai/master.key"));
        assert_eq!(c.dossier_secrets, PathBuf::from("/run/quai/secrets"));
        assert_eq!(c.dossier_fichiers, PathBuf::from("/var/lib/quai/fichiers"));
        assert_eq!(c.dossier_dumps, PathBuf::from("/var/lib/quai/dumps"));
        assert_eq!(c.dump_max_octets, 10240 * 1024 * 1024);
        assert_eq!(
            c.socket_proxy,
            PathBuf::from("/run/quai-proxy/controle.sock")
        );
        assert_eq!(
            c.dossier_sauvegardes,
            PathBuf::from("/var/lib/quai/sauvegardes")
        );
        assert_eq!(c.verification_sauvegardes, "0 5 * * 0");
        assert_eq!(c.github_api_url, "https://api.github.com");
        assert_eq!(c.images_gardees, 3);
        assert_eq!(c.socket_dns, Some(PathBuf::from("/run/quai/dns.sock")));
        assert_eq!(c.console, Some(PathBuf::from("/etc/quai/console.hash")));
        assert_eq!(c.installation, PathBuf::from("/opt/quai"));
        assert_eq!(c.cle_publique, PathBuf::from("/etc/quai/minisign.pub"));
        assert!(c.ipv4.is_none() && c.ipv6.is_none());
        assert_eq!(c.cloudflare_api, "https://api.cloudflare.com/client/v4");
        assert_eq!(c.metriques_periode, Duration::from_secs(10));
        assert_eq!(
            c.metriques_disques,
            ["/", "/var/lib/docker", "/var/lib/quai"]
        );
        assert!(c.prometheus.is_none());
        assert_eq!(
            (c.seuils.cpu, c.seuils.memoire, c.seuils.disque),
            (90.0, 90.0, 90.0)
        );
        assert_eq!(
            (c.logs_lignes_max, c.logs_jours, c.cert_alerte_jours),
            (50_000, 7, 14)
        );
    }

    #[test]
    fn alertes_et_smtp() {
        let c = charge(&[]).unwrap();
        assert_eq!(c.alertes_periode, Duration::from_secs(15));
        assert_eq!((c.alertes_regroupement, c.alertes_prives), (60, false));
        assert_eq!(c.mise_a_jour.as_deref(), Some("Plblsfr/plbls.fr"));
        assert!(c.smtp.is_none());
        let c = charge(&[
            ("QUAI_ALERTES_SECONDES", "30"),
            ("QUAI_ALERTES_REGROUPEMENT_SECONDES", "0"),
            ("QUAI_ALERTES_ADRESSES_PRIVEES", "true"),
            ("QUAI_MISE_A_JOUR", "false"),
            ("QUAI_SMTP_HOST", "smtp.exemple.fr"),
            ("QUAI_SMTP_FROM", "quai@plbls.fr"),
            ("QUAI_SMTP_USER", "quai"),
            ("QUAI_SMTP_PASSWORD", "mot-de-passe"),
        ])
        .unwrap();
        assert_eq!(c.alertes_periode, Duration::from_secs(30));
        assert_eq!((c.alertes_regroupement, c.alertes_prives), (0, true));
        assert!(c.mise_a_jour.is_none());
        let s = c.smtp.unwrap();
        assert_eq!((s.hote.as_str(), s.port), ("smtp.exemple.fr", 587));
        assert!(!format!("{s:?}").contains("mot-de-passe"));
        let c = charge(&[
            ("QUAI_SMTP_HOST", "mailpit"),
            ("QUAI_SMTP_FROM", "quai@plbls.fr"),
            ("QUAI_SMTP_TLS", "none"),
            ("QUAI_SMTP_PORT", "1025"),
        ])
        .unwrap();
        assert_eq!(c.smtp.unwrap().port, 1025);
        for faux in [
            vec![("QUAI_ALERTES_SECONDES", "1")],
            vec![("QUAI_ALERTES_REGROUPEMENT_SECONDES", "-1")],
            vec![("QUAI_ALERTES_ADRESSES_PRIVEES", "oui")],
            vec![("QUAI_MISE_A_JOUR", "1")],
            vec![("QUAI_MISE_A_JOUR_DEPOT", "plbls")],
            vec![("QUAI_SMTP_HOST", "h")],
            vec![
                ("QUAI_SMTP_HOST", "h"),
                ("QUAI_SMTP_FROM", "q@p.fr"),
                ("QUAI_SMTP_TLS", "ssl"),
            ],
            vec![
                ("QUAI_SMTP_HOST", "h"),
                ("QUAI_SMTP_FROM", "q@p.fr"),
                ("QUAI_SMTP_USER", "u"),
            ],
        ] {
            let e = charge(&faux).unwrap_err();
            assert!(e.contains("QUAI_"), "{faux:?} : {e}");
            assert!(!e.contains("mot-de-passe"));
        }
    }

    #[test]
    fn journaux_et_certificats() {
        let c = charge(&[
            ("QUAI_LOGS_LIGNES_MAX", "2000"),
            ("QUAI_LOGS_JOURS", "30"),
            ("QUAI_CERT_ALERTE_JOURS", "21"),
        ])
        .unwrap();
        assert_eq!(
            (c.logs_lignes_max, c.logs_jours, c.cert_alerte_jours),
            (2000, 30, 21)
        );
        for (k, v) in [
            ("QUAI_LOGS_LIGNES_MAX", "10"),
            ("QUAI_LOGS_JOURS", "0"),
            ("QUAI_CERT_ALERTE_JOURS", "x"),
        ] {
            assert!(charge(&[(k, v)]).unwrap_err().contains(k));
        }
    }

    #[test]
    fn metriques_et_prometheus() {
        let jeton = "j".repeat(32);
        let c = charge(&[
            ("QUAI_METRIQUES_SECONDES", "5"),
            ("QUAI_METRIQUES_DISQUES", "/, /srv ,"),
            ("QUAI_PROMETHEUS", "true"),
            ("QUAI_PROMETHEUS_TOKEN", &jeton),
            ("QUAI_SEUIL_CPU", "75.5"),
        ])
        .unwrap();
        assert_eq!(c.metriques_periode, Duration::from_secs(5));
        assert_eq!(c.metriques_disques, ["/", "/srv"]);
        assert_eq!(c.prometheus.as_deref(), Some(jeton.as_str()));
        assert_eq!(c.seuils.cpu, 75.5);
        let c = charge(&[
            ("QUAI_PROMETHEUS", "false"),
            ("QUAI_PROMETHEUS_TOKEN", &jeton),
        ])
        .unwrap();
        assert!(c.prometheus.is_none());
        let e = charge(&[
            ("QUAI_PROMETHEUS", "true"),
            ("QUAI_PROMETHEUS_TOKEN", "court"),
        ])
        .unwrap_err();
        assert!(e.contains("QUAI_PROMETHEUS_TOKEN"), "{e}");
        assert!(!e.contains("court"), "{e}");
    }

    #[test]
    fn dns_et_ip_publique() {
        let c = charge(&[
            ("QUAI_DNS_SOCKET", "/run/q/dns.sock"),
            ("QUAI_PUBLIC_IPV4", "51.15.20.30"),
            ("QUAI_PUBLIC_IPV6", "2a01:4f8::1"),
        ])
        .unwrap();
        assert_eq!(c.socket_dns, Some(PathBuf::from("/run/q/dns.sock")));
        assert_eq!(c.ipv4, Some("51.15.20.30".parse().unwrap()));
        assert_eq!(c.ipv6, Some("2a01:4f8::1".parse().unwrap()));
        let c = charge(&[
            ("QUAI_PUBLIC_IPV4", ""),
            ("QUAI_DNS_SOCKET", "off"),
            ("QUAI_CONSOLE_TOKEN_FILE", "off"),
        ])
        .unwrap();
        assert!(c.ipv4.is_none());
        assert_eq!(c.socket_dns, None);
        assert_eq!(c.console, None);
        let c = charge(&[("QUAI_CONSOLE_TOKEN_FILE", "/srv/console.hash")]).unwrap();
        assert_eq!(c.console, Some(PathBuf::from("/srv/console.hash")));
    }

    #[test]
    fn cle_maitresse_du_credential_systemd_d_abord() {
        let c = charge(&[
            ("QUAI_MASTER_KEY_FILE", "/srv/cle"),
            ("QUAI_SECRETS_DIR", "/tmp/s"),
        ])
        .unwrap();
        assert_eq!(c.cle_maitresse, PathBuf::from("/srv/cle"));
        assert!(!c.cle_par_systemd);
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
        assert!(c.cle_par_systemd);
    }

    #[test]
    fn url_publique_d_estompe() {
        let origines = (
            "QUAI_ALLOWED_ORIGINS",
            "https://estompe.plbls.fr,https://tauri.localhost",
        );
        let c = charge(&[
            origines,
            ("QUAI_ESTOMPE_PUBLIC_URL", "https://estompe.plbls.fr/"),
        ])
        .unwrap();
        assert_eq!(
            c.estompe_public.as_deref(),
            Some("https://estompe.plbls.fr")
        );
        for faux in [
            "https://autre.plbls.fr",
            "estompe.plbls.fr",
            "https://estompe.plbls.fr/#/quai",
            "javascript:alert(1)",
        ] {
            let e = charge(&[origines, ("QUAI_ESTOMPE_PUBLIC_URL", faux)]).unwrap_err();
            assert!(e.contains("QUAI_ESTOMPE_PUBLIC_URL"), "{faux} : {e}");
        }
        assert!(
            charge(&[("QUAI_ESTOMPE_PUBLIC_URL", "https://estompe.plbls.fr")])
                .unwrap_err()
                .contains("QUAI_ALLOWED_ORIGINS")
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
            ("QUAI_GITHUB_API_URL", "http://127.0.0.1:9000/"),
            ("QUAI_IMAGES_GARDEES", "5"),
        ])
        .unwrap();
        assert_eq!(c.github_api_url, "http://127.0.0.1:9000");
        assert_eq!(c.images_gardees, 5);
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
        assert!(c.estompe_public.is_none());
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
            ("QUAI_FICHIERS_DIR", "fichiers"),
            ("QUAI_PROXY_CONTROL_SOCKET", "controle.sock"),
            ("QUAI_BACKUP_DIR", "sauvegardes"),
            ("QUAI_BACKUP_VERIFY_SCHEDULE", "chaque dimanche"),
            ("QUAI_IMAGES_GARDEES", "0"),
            ("QUAI_IMAGES_GARDEES", "51"),
            ("QUAI_GITHUB_API_URL", "api.github.com"),
            ("QUAI_DNS_SOCKET", "dns.sock"),
            ("QUAI_CONSOLE_TOKEN_FILE", "console.hash"),
            ("QUAI_INSTALL_DIR", "opt/quai"),
            ("QUAI_MINISIGN_PUBKEY_FILE", "minisign.pub"),
            ("QUAI_PUBLIC_IPV4", "10.0.0.1"),
            ("QUAI_PUBLIC_IPV4", "2a01:4f8::1"),
            ("QUAI_PUBLIC_IPV4", "x"),
            ("QUAI_PUBLIC_IPV6", "51.15.20.30"),
            ("QUAI_PUBLIC_IPV6", "::1"),
            ("QUAI_METRIQUES_SECONDES", "4"),
            ("QUAI_METRIQUES_DISQUES", "/,var"),
            ("QUAI_PROMETHEUS", "oui"),
            ("QUAI_PROMETHEUS", "true"),
            ("QUAI_SEUIL_CPU", "0"),
            ("QUAI_SEUIL_MEMOIRE", "101"),
            ("QUAI_SEUIL_DISQUE", "x"),
        ] {
            assert!(charge(&[faux]).unwrap_err().contains(faux.0), "{faux:?}");
        }
    }
}
