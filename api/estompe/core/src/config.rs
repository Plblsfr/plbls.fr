use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct Livekit {
    pub url: String,
    pub api_url: String,
    pub key: String,
    pub secret: String,
    pub max_participants: i32,
    pub max_screen_fps: i64,
    pub max_screen_height: i64,
    pub allow_video: bool,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Aegis {
    pub url: String,
    pub token: String,
    pub redis_url: String,
    pub redis_prefix: String,
    pub resources_url: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub listen_addr: String,
    pub database_url: String,
    pub gateway_url: String,
    pub cookie: String,
    pub max_emojis: i64,
    pub max_salons: i64,
    pub max_roles: i64,
    pub max_message: usize,
    pub max_pieces_jointes: usize,
    pub max_vocal_minutes: i64,
    pub max_envoi_heure_octets: i64,
    pub max_envoi_jour_octets: i64,
    pub max_fichier_octets: i64,
    pub max_vocal_octets: i64,
    pub max_avatar_octets: i64,
    pub max_fond_octets: i64,
    pub max_emoji_octets: i64,
    pub erreurs_jours: i32,
    pub max_sons: i64,
    pub max_son_octets: usize,
    pub allowed_origins: Vec<String>,
    pub aegis: Aegis,
    pub data_dir: String,
    pub max_storage_bytes: i64,
    pub max_user_storage_bytes: i64,
    pub max_video_bytes: i64,
    pub metrics_token: String,
    pub giphy_key: String,
    pub youtube_key: String,
    pub vapid_public: String,
    pub vapid_private: String,
    pub vapid_subject: String,
    pub fcm_service_account: String,
    pub transcribe_url: String,
    pub transcribe_model: String,
    pub transcribe_alpha: bool,
    pub transcribe_language: String,
    pub transcribe_par_heure: usize,
    pub transcribe_simultanees: usize,
    pub listenbrainz_url: String,
    pub listenbrainz_labs_url: String,
    pub dictee_url: String,
    pub entracte_url: String,
    pub entracte_token: String,
    pub sablier_token: String,
    pub escale_token: String,
    pub sentinelle_token: String,
    pub livekit: Livekit,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Debug for Livekit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Livekit").finish_non_exhaustive()
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("listen_addr", &self.listen_addr)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn load(getenv: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |k: &str| getenv(k).unwrap_or_default();
        let env = |k: &str, def: &str| {
            getenv(k)
                .filter(|v| !v.is_empty())
                .unwrap_or(def.to_string())
        };
        let entier = |k: &str| get(k).parse::<i64>().unwrap_or(0);
        let octets = |k: &str, def: &str, facteur: i64| {
            env(k, def)
                .parse::<i64>()
                .ok()
                .filter(|n| *n >= 1)
                .and_then(|n| n.checked_mul(facteur))
                .ok_or_else(|| ConfigError(format!("{k} doit être un entier >= 1")))
        };
        let max_storage_bytes = octets("MAX_STORAGE_GB", "20", 1 << 30)?;
        let max_user_storage_bytes = octets("MAX_USER_STORAGE_MB", "2048", 1 << 20)?;
        let max_video_bytes = octets("MAX_VIDEO_SIZE_MB", "100", 1 << 20)?;
        let max_participants = commun::env::requise(&getenv, "VOICE_MAX_PARTICIPANTS")
            .map_err(ConfigError)?
            .parse()
            .ok()
            .filter(|n| *n >= 2)
            .ok_or_else(|| ConfigError("VOICE_MAX_PARTICIPANTS doit être un entier >= 2".into()))?;
        let database_url = if get("DATABASE_URL").is_empty() {
            String::new()
        } else {
            commun::env::url_base(&getenv, "estompe").map_err(ConfigError)?
        };
        let adresse = |k: &str| commun::env::url_requise(&getenv, k).map_err(ConfigError);
        let nombre = |k: &str| commun::env::entier_requis::<usize>(&getenv, k).map_err(ConfigError);
        let plafond = |k: &str| commun::env::entier_requis::<i64>(&getenv, k).map_err(ConfigError);
        let taille = |k: &str, facteur: i64| {
            plafond(k)?
                .checked_mul(facteur)
                .ok_or_else(|| ConfigError(format!("{k} trop grand")))
        };
        let redis_url = commun::env::url_redis(&getenv).map_err(ConfigError)?;
        let c = Config {
            listen_addr: env("LISTEN_ADDR", ":8080"),
            database_url,
            gateway_url: commun::env::url_gateway(&getenv).map_err(ConfigError)?,
            cookie: commun::env::requise(&getenv, "GATEWAY_COOKIE").map_err(ConfigError)?,
            max_emojis: plafond("MAX_EMOJIS")?,
            max_salons: plafond("MAX_CHANNELS")?,
            max_roles: plafond("MAX_ROLES")?,
            max_message: nombre("MAX_MESSAGE_LENGTH")?,
            max_pieces_jointes: nombre("MAX_ATTACHMENTS")?,
            max_vocal_minutes: plafond("MAX_VOICE_MINUTES")?,
            max_envoi_heure_octets: taille("MAX_UPLOAD_HOUR_MB", 1 << 20)?,
            max_envoi_jour_octets: taille("MAX_UPLOAD_DAY_MB", 1 << 20)?,
            max_fichier_octets: taille("MAX_FILE_SIZE_MB", 1 << 20)?,
            max_vocal_octets: taille("MAX_VOICE_SIZE_MB", 1 << 20)?,
            max_avatar_octets: taille("MAX_AVATAR_KB", 1 << 10)?,
            max_fond_octets: taille("MAX_BACKGROUND_KB", 1 << 10)?,
            max_emoji_octets: taille("MAX_EMOJI_KB", 1 << 10)?,
            erreurs_jours: commun::env::entier_requis(&getenv, "ERRORS_RETENTION_DAYS")
                .map_err(ConfigError)?,
            max_sons: plafond("MAX_SOUNDS")?,
            max_son_octets: nombre("MAX_SOUND_KB")? << 10,
            allowed_origins: commun::env::origines(&getenv, "ALLOWED_ORIGINS"),
            aegis: Aegis {
                url: adresse("AEGIS_URL")?,
                token: get("AEGIS_TOKEN_ESTOMPE"),
                redis_url,
                redis_prefix: env("AEGIS_REDIS_PREFIX", "aegis"),
                resources_url: adresse("AEGIS_RESOURCES_URL")?,
            },
            data_dir: env("DATA_DIR", "/data"),
            max_storage_bytes,
            max_user_storage_bytes,
            max_video_bytes,
            metrics_token: get("METRICS_TOKEN"),
            giphy_key: get("GIPHY_API_KEY"),
            youtube_key: get("YOUTUBE_API_KEY"),
            vapid_public: get("VAPID_PUBLIC_KEY"),
            vapid_private: get("VAPID_PRIVATE_KEY"),
            vapid_subject: get("VAPID_SUBJECT"),
            fcm_service_account: get("FCM_SERVICE_ACCOUNT"),
            transcribe_url: get("TRANSCRIBE_URL"),
            transcribe_model: env("TRANSCRIBE_MODEL", "Systran/faster-whisper-small"),
            transcribe_alpha: get("TRANSCRIBE_ALPHA") != "false",
            transcribe_language: get("TRANSCRIBE_LANGUAGE"),
            transcribe_par_heure: nombre("TRANSCRIBE_PAR_HEURE")?,
            transcribe_simultanees: nombre("TRANSCRIBE_SIMULTANEES")?,
            listenbrainz_url: adresse("LISTENBRAINZ_URL")?,
            listenbrainz_labs_url: adresse("LISTENBRAINZ_LABS_URL")?,
            dictee_url: get("DICTEE_URL"),
            entracte_url: get("ENTRACTE_INTERNE_URL")
                .trim_end_matches('/')
                .to_string(),
            entracte_token: get("ENTRACTE_SERVICE_TOKEN"),
            sablier_token: get("SABLIER_ESTOMPE_TOKEN"),
            escale_token: get("ESCALE_ESTOMPE_TOKEN"),
            sentinelle_token: get("SENTINELLE_TOKEN"),
            livekit: Livekit {
                url: env("LIVEKIT_URL", &get("VOICE_URL")),
                api_url: adresse("LIVEKIT_API_URL")?,
                key: get("LIVEKIT_API_KEY"),
                secret: get("LIVEKIT_API_SECRET"),
                max_participants,
                max_screen_fps: entier("VOICE_MAX_SCREEN_FPS"),
                max_screen_height: entier("VOICE_MAX_SCREEN_HEIGHT"),
                allow_video: get("LIVEKIT_ALLOW_VIDEO") == "true",
            },
        };
        for (nom, valeur) in [
            ("DATABASE_URL", &c.database_url),
            ("AEGIS_TOKEN_ESTOMPE", &c.aegis.token),
            ("LIVEKIT_URL", &c.livekit.url),
            ("LIVEKIT_API_KEY", &c.livekit.key),
            ("LIVEKIT_API_SECRET", &c.livekit.secret),
        ] {
            if valeur.is_empty() {
                return Err(ConfigError(format!("{nom} manquant")));
            }
        }
        Ok(c)
    }

    pub fn entracte_actif(&self) -> bool {
        !self.entracte_url.is_empty() && !self.entracte_token.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const OBLIGATOIRES: [(&str, &str); 16] = [
        ("LISTENBRAINZ_URL", "http://listenbrainz"),
        ("LISTENBRAINZ_LABS_URL", "http://labs"),
        ("MAX_EMOJIS", "50"),
        ("MAX_SOUNDS", "30"),
        ("MAX_SOUND_KB", "1024"),
        ("VOICE_MAX_PARTICIPANTS", "10"),
        ("GATEWAY_COOKIE", "sid"),
        ("DATABASE_URL", "postgres://x"),
        ("GATEWAY_URL", "https://gw"),
        ("AEGIS_TOKEN_ESTOMPE", "tok"),
        ("LIVEKIT_URL", "wss://lk"),
        ("AEGIS_URL", "http://aegis:8080"),
        ("AEGIS_RESOURCES_URL", "http://estompe-api:8080"),
        ("LIVEKIT_API_URL", "http://livekit:7880"),
        ("LIVEKIT_API_KEY", "k"),
        ("LIVEKIT_API_SECRET", "s"),
    ];

    fn charge(extra: &[(&str, &str)]) -> Result<Config, ConfigError> {
        charge_sans(&[], extra)
    }

    #[test]
    fn debug_masque_les_secrets() {
        let c = charge(&[]).unwrap();
        let texte = format!("{c:?}");
        for secret in ["postgres://x", "tok", "wss://lk", "LIVEKIT"] {
            assert!(!texte.contains(secret), "{texte}");
        }
    }

    fn charge_sans(sans: &[&str], extra: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let mut m: HashMap<String, String> = OBLIGATOIRES
            .iter()
            .filter(|(k, _)| !sans.contains(k))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        m.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Config::load(|k| {
            m.get(k).cloned().or_else(|| {
                (!sans.contains(&k)
                    && (k.starts_with("MAX_")
                        || k.starts_with("TRANSCRIBE_")
                        || k == "ERRORS_RETENTION_DAYS"))
                    .then(|| commun::env::reglage_du_depot(k))?
            })
        })
    }

    fn erreur(r: Result<Config, ConfigError>) -> String {
        r.unwrap_err().to_string()
    }

    #[test]
    fn valeurs_par_defaut() {
        let c = charge(&[]).unwrap();
        assert_eq!(c.listen_addr, ":8080");
        assert_eq!(c.database_url, "postgres://x/estompe");
        assert_eq!(c.gateway_url, "https://gw");
        assert!(c.allowed_origins.is_empty());
        assert_eq!(c.aegis.url, "http://aegis:8080");
        assert_eq!(c.aegis.token, "tok");
        assert_eq!(c.data_dir, "/data");
        assert_eq!(c.max_storage_bytes, 20 << 30);
        assert_eq!(c.max_user_storage_bytes, 2048 << 20);
        assert_eq!(c.max_video_bytes, 100 << 20);
        assert_eq!(c.metrics_token, "");
        assert_eq!(c.giphy_key, "");
        assert_eq!(c.youtube_key, "");
        assert_eq!(c.vapid_public, "");
        assert_eq!(c.vapid_private, "");
        assert_eq!(c.vapid_subject, "");
        assert_eq!(c.fcm_service_account, "");
        assert_eq!(c.transcribe_url, "");
        assert_eq!(c.transcribe_model, "Systran/faster-whisper-small");
        assert!(c.transcribe_alpha);
        assert_eq!(c.transcribe_language, "");
        assert_eq!(c.livekit.url, "wss://lk");
        assert_eq!(c.livekit.api_url, "http://livekit:7880");
        assert_eq!(
            (c.livekit.key.as_str(), c.livekit.secret.as_str()),
            ("k", "s")
        );
        assert_eq!(
            (c.livekit.max_screen_fps, c.livekit.max_screen_height),
            (0, 0)
        );
        assert!(!c.livekit.allow_video);
    }

    #[test]
    fn gateway_joint_par_le_reseau_interne() {
        let c = charge(&[
            ("GATEWAY_URL", "https://public"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080"),
        ])
        .unwrap();
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("LISTEN_ADDR", ":9000"),
            ("GATEWAY_URL", "http://gw"),
            ("ALLOWED_ORIGINS", " https://a , ,https://b,"),
            ("DATA_DIR", "/tmp/d"),
            ("MAX_STORAGE_GB", "3"),
            ("MAX_USER_STORAGE_MB", "5"),
            ("MAX_VIDEO_SIZE_MB", "7"),
            ("METRICS_TOKEN", "m"),
            ("GIPHY_API_KEY", "g"),
            ("YOUTUBE_API_KEY", "y"),
            ("VAPID_PUBLIC_KEY", "pub"),
            ("VAPID_PRIVATE_KEY", "priv"),
            ("VAPID_SUBJECT", "mailto:x@y.z"),
            ("FCM_SERVICE_ACCOUNT", "fcm"),
            ("TRANSCRIBE_URL", "http://t"),
            ("TRANSCRIBE_MODEL", "mod"),
            ("TRANSCRIBE_ALPHA", "false"),
            ("TRANSCRIBE_LANGUAGE", "fr"),
            ("DICTEE_URL", "ws://d"),
            ("LIVEKIT_API_URL", "http://lk:1"),
            ("VOICE_MAX_SCREEN_FPS", "30"),
            ("VOICE_MAX_SCREEN_HEIGHT", "1080"),
            ("LIVEKIT_ALLOW_VIDEO", "true"),
        ])
        .unwrap();
        assert_eq!(c.listen_addr, ":9000");
        assert_eq!(c.gateway_url, "http://gw");
        assert_eq!(c.allowed_origins, ["https://a", "https://b"]);
        assert_eq!(c.data_dir, "/tmp/d");
        assert_eq!(c.max_storage_bytes, 3 << 30);
        assert_eq!(c.max_user_storage_bytes, 5 << 20);
        assert_eq!(c.max_video_bytes, 7 << 20);
        assert_eq!(c.metrics_token, "m");
        assert_eq!(c.giphy_key, "g");
        assert_eq!(c.youtube_key, "y");
        assert_eq!(
            (c.vapid_public.as_str(), c.vapid_private.as_str()),
            ("pub", "priv")
        );
        assert_eq!(c.vapid_subject, "mailto:x@y.z");
        assert_eq!(c.fcm_service_account, "fcm");
        assert_eq!(c.transcribe_url, "http://t");
        assert_eq!(c.transcribe_model, "mod");
        assert!(!c.transcribe_alpha);
        assert_eq!(c.transcribe_language, "fr");
        assert_eq!(c.dictee_url, "ws://d");
        assert_eq!(c.livekit.api_url, "http://lk:1");
        assert_eq!(
            (c.livekit.max_screen_fps, c.livekit.max_screen_height),
            (30, 1080)
        );
        assert!(c.livekit.allow_video);
    }

    #[test]
    fn cas_limites() {
        let c = charge(&[
            ("VOICE_MAX_SCREEN_FPS", "abc"),
            ("VOICE_MAX_SCREEN_HEIGHT", "+720"),
            ("LIVEKIT_ALLOW_VIDEO", "1"),
            ("TRANSCRIBE_ALPHA", "autre"),
            ("MAX_STORAGE_GB", ""),
        ])
        .unwrap();
        assert_eq!(
            (c.livekit.max_screen_fps, c.livekit.max_screen_height),
            (0, 720)
        );
        assert!(!c.livekit.allow_video);
        assert!(c.transcribe_alpha);
        assert_eq!(c.max_storage_bytes, 20 << 30);
    }

    #[test]
    fn plafonds_invalides() {
        for (var, facteur) in [
            ("MAX_STORAGE_GB", "doit être un entier >= 1"),
            ("MAX_USER_STORAGE_MB", "doit être un entier >= 1"),
            ("MAX_VIDEO_SIZE_MB", "doit être un entier >= 1"),
        ] {
            for v in ["abc", "0", "-1", "1.5", "99999999999999"] {
                assert_eq!(
                    erreur(charge(&[(var, v)])),
                    format!("{var} {facteur}"),
                    "{var}={v}"
                );
            }
        }
    }

    #[test]
    fn ordre_de_validation() {
        assert_eq!(
            erreur(charge_sans(
                &["DATABASE_URL"],
                &[("MAX_STORAGE_GB", "0"), ("MAX_USER_STORAGE_MB", "0")]
            )),
            "MAX_STORAGE_GB doit être un entier >= 1"
        );
        assert_eq!(
            erreur(charge_sans(
                &["DATABASE_URL"],
                &[("MAX_USER_STORAGE_MB", "0"), ("MAX_VIDEO_SIZE_MB", "0")]
            )),
            "MAX_USER_STORAGE_MB doit être un entier >= 1"
        );
        assert_eq!(
            erreur(charge_sans(
                &["DATABASE_URL"],
                &[("MAX_VIDEO_SIZE_MB", "0")]
            )),
            "MAX_VIDEO_SIZE_MB doit être un entier >= 1"
        );
    }

    #[test]
    fn variable_manquante() {
        for (nom, _) in OBLIGATOIRES {
            assert_eq!(erreur(charge_sans(&[nom], &[])), format!("{nom} manquant"));
        }
        assert_eq!(
            erreur(charge_sans(
                &["LIVEKIT_API_SECRET", "LIVEKIT_URL", "DATABASE_URL"],
                &[]
            )),
            "DATABASE_URL manquant"
        );
        assert_eq!(
            erreur(charge_sans(&["LIVEKIT_API_SECRET", "LIVEKIT_API_KEY"], &[])),
            "LIVEKIT_API_KEY manquant"
        );
        assert_eq!(
            erreur(charge_sans(&["DATABASE_URL"], &[("DATABASE_URL", "")])),
            "DATABASE_URL manquant"
        );
    }

    #[test]
    fn aegis() {
        let c = charge(&[]).unwrap();
        assert_eq!(c.aegis.redis_prefix, "aegis");
        let c = charge(&[
            ("AEGIS_URL", "http://aegis:9000/"),
            ("AEGIS_RESOURCES_URL", "http://api:8080/"),
        ])
        .unwrap();
        assert_eq!(c.aegis.url, "http://aegis:9000");
        assert_eq!(c.aegis.resources_url, "http://api:8080");
        assert_eq!(c.aegis.redis_url, "");
        let c = charge(&[
            ("REDIS_URL", "redis://redis:6379"),
            ("REDIS_PASSWORD", "mdp"),
        ])
        .unwrap();
        assert_eq!(c.aegis.redis_url, "redis://:mdp@redis:6379");
    }
}
