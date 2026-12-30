use std::{collections::HashMap, path::PathBuf, time::Duration};

use commun::config::nettoie;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arr {
    pub url: String,
    pub cle: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qbittorrent {
    pub url: String,
    pub cle: Option<String>,
    pub utilisateur: String,
    pub mot_de_passe: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depots {
    pub dossier: PathBuf,
    pub vu_par_qbittorrent: String,
    pub vu_par_arr: String,
    pub plafond: u64,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub jeton_taniere: String,
    pub radarr: Option<Arr>,
    pub sonarr: Option<Arr>,
    pub lidarr: Option<Arr>,
    pub prowlarr: Option<Arr>,
    pub qbittorrent: Option<Qbittorrent>,
    pub periode_suivi: Duration,
    pub depots: Option<Depots>,
    pub reglages: PathBuf,
    pub adresses: HashMap<&'static str, String>,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let arr = |nom: &str| {
            env(&format!("REGIE_{nom}_URL"))
                .zip(env(&format!("REGIE_{nom}_CLE")))
                .map(|(url, cle)| Arr {
                    url: sans_slash(url),
                    cle,
                })
        };
        let adresses = [
            ("radarr", "REGIE_RADARR_URL"),
            ("sonarr", "REGIE_SONARR_URL"),
            ("lidarr", "REGIE_LIDARR_URL"),
            ("prowlarr", "REGIE_PROWLARR_URL"),
            ("qbittorrent", "REGIE_QBITTORRENT_URL"),
        ]
        .into_iter()
        .filter_map(|(genre, k)| Some((genre, sans_slash(env(k)?))))
        .collect();
        let reglages = commun::env::requise(&brut, "REGIE_REGLAGES")?;
        if !reglages.starts_with('/') || reglages.contains("..") {
            return Err(format!(
                "REGIE_REGLAGES : chemin absolu sans « .. » attendu ({reglages})"
            ));
        }
        let port = commun::env::nombre(&brut, "REGIE_PORT")?;
        let suivi_ms: u64 = commun::env::nombre(&brut, "REGIE_SUIVI_MS")?;
        if suivi_ms < 500 {
            return Err(format!(
                "REGIE_SUIVI_MS invalide (500 au moins) : {suivi_ms}"
            ));
        }
        let plafond_go: u64 = commun::env::nombre(&brut, "REGIE_DEPOTS_GO")?;
        let depots = match env("REGIE_DEPOTS") {
            None => None,
            Some(d) if !d.starts_with('/') || d.contains("..") => {
                return Err(format!(
                    "REGIE_DEPOTS : chemin absolu sans « .. » attendu ({d})"
                ));
            }
            Some(d) => {
                let d = sans_slash(d);
                Some(Depots {
                    vu_par_qbittorrent: env("REGIE_DEPOTS_QBITTORRENT")
                        .map_or_else(|| d.clone(), sans_slash),
                    vu_par_arr: env("REGIE_DEPOTS_ARR").map_or_else(|| d.clone(), sans_slash),
                    dossier: PathBuf::from(d),
                    plafond: plafond_go.saturating_mul(1 << 30),
                })
            }
        };
        Ok(Self {
            port,
            depots,
            reglages: PathBuf::from(reglages),
            adresses,
            periode_suivi: Duration::from_millis(suivi_ms),
            jeton_taniere: env("TANIERE_TOKEN").unwrap_or_default(),
            radarr: arr("RADARR"),
            sonarr: arr("SONARR"),
            lidarr: arr("LIDARR"),
            prowlarr: arr("PROWLARR"),
            qbittorrent: env("REGIE_QBITTORRENT_URL").map(|url| Qbittorrent {
                url: sans_slash(url),
                cle: env("REGIE_QBITTORRENT_CLE"),
                utilisateur: env("REGIE_QBITTORRENT_UTILISATEUR").unwrap_or_default(),
                mot_de_passe: env("REGIE_QBITTORRENT_MOT_DE_PASSE").unwrap_or_default(),
            }),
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
                .or_else(|| (k != "REGIE_DEPOTS").then(|| commun::env::reglage_du_depot(k))?)
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        let c = charge(&[]).unwrap();
        assert_eq!(c.port, 8080);
        assert!(c.jeton_taniere.is_empty());
        assert!(c.radarr.is_none() && c.sonarr.is_none() && c.lidarr.is_none());
        assert!(c.prowlarr.is_none() && c.qbittorrent.is_none());
        assert_eq!(c.periode_suivi, Duration::from_millis(1500));
        assert!(c.depots.is_none());
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("TANIERE_TOKEN", "\"tok\""),
            ("REGIE_PORT", "9000"),
            ("REGIE_RADARR_URL", "http://radarr:7878/"),
            ("REGIE_RADARR_CLE", "r"),
            ("REGIE_SONARR_URL", "http://sonarr:8989"),
            ("REGIE_LIDARR_URL", "http://lidarr:8686"),
            ("REGIE_LIDARR_CLE", "l"),
            ("REGIE_PROWLARR_CLE", "p"),
            ("REGIE_QBITTORRENT_URL", "http://qbittorrent:8080/"),
            ("REGIE_QBITTORRENT_CLE", "qbt_abc"),
            ("REGIE_QBITTORRENT_UTILISATEUR", "admin"),
            ("REGIE_QBITTORRENT_MOT_DE_PASSE", "secret"),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(c.jeton_taniere, "tok");
        assert_eq!(
            c.radarr,
            Some(Arr {
                url: "http://radarr:7878".into(),
                cle: "r".into()
            })
        );
        assert!(c.sonarr.is_none(), "une URL sans clé est ignorée");
        assert!(c.lidarr.is_some());
        assert!(c.prowlarr.is_none(), "une clé sans URL est ignorée");
        assert_eq!(
            c.qbittorrent,
            Some(Qbittorrent {
                url: "http://qbittorrent:8080".into(),
                cle: Some("qbt_abc".into()),
                utilisateur: "admin".into(),
                mot_de_passe: "secret".into()
            })
        );
    }

    #[test]
    fn erreurs() {
        let c = charge(&[("REGIE_DEPOTS", "/srv/medias/depots/")]).unwrap();
        assert_eq!(
            c.depots,
            Some(Depots {
                dossier: "/srv/medias/depots".into(),
                vu_par_qbittorrent: "/srv/medias/depots".into(),
                vu_par_arr: "/srv/medias/depots".into(),
                plafond: 200 << 30,
            })
        );
        let c = charge(&[
            ("REGIE_DEPOTS", "/depots"),
            ("REGIE_DEPOTS_QBITTORRENT", "/downloads/depots/"),
            ("REGIE_DEPOTS_ARR", "/data/depots"),
            ("REGIE_DEPOTS_GO", "5"),
        ])
        .unwrap()
        .depots
        .unwrap();
        assert_eq!(
            (
                c.vu_par_qbittorrent.as_str(),
                c.vu_par_arr.as_str(),
                c.plafond
            ),
            ("/downloads/depots", "/data/depots", 5 << 30)
        );
        for faux in [
            ("REGIE_PORT", "x"),
            ("REGIE_SUIVI_MS", "100"),
            ("REGIE_DEPOTS", "relatif"),
            ("REGIE_DEPOTS", "/srv/medias/../etc"),
            ("REGIE_DEPOTS_GO", "x"),
            ("REGIE_REGLAGES", "relatif"),
        ] {
            assert!(charge(&[faux]).unwrap_err().contains(faux.0), "{faux:?}");
        }
        let c = charge(&[("REGIE_SUIVI_MS", "3000")]).unwrap();
        assert_eq!(c.periode_suivi, Duration::from_millis(3000));
    }
}
