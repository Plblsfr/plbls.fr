use commun::env::Env;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub server: Server,
    pub redis: Redis,
    pub oidc: Oidc,
    pub session: Session,
    pub comptes: Comptes,
    pub identity: Identity,
    #[serde(default)]
    pub internal: Internal,
    #[serde(default)]
    pub rate_limit: RateLimit,
    #[serde(default)]
    pub smtp: Smtp,
    #[serde(default)]
    pub passkeys: Passkeys,
    #[serde(default)]
    pub routes: Vec<Route>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Server {
    pub bind: String,
    pub public_url: String,
    pub default_redirect: String,
    pub allowed_origin_suffix: String,
    /// Origines supplémentaires autorisées (extensions, dev local).
    #[serde(default)]
    pub extra_origins: Vec<String>,
    /// Durée de vie maximale d'un WebSocket relayé : à l'échéance le client se reconnecte, donc se réauthentifie.
    #[serde(default = "default_ws_lifetime")]
    pub ws_max_lifetime_secs: u64,
}

fn default_ws_lifetime() -> u64 {
    900
}

#[derive(Debug, Clone, Deserialize)]
pub struct Redis {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Oidc {
    /// URL publique du realm : `iss` des tokens et redirections du navigateur.
    pub issuer: String,
    /// URL du même realm joignable depuis le gateway (ex. `http://keycloak:8080/realms/plbls`) pour les appels
    /// serveur à serveur. Vide = on passe par `issuer`.
    #[serde(default)]
    pub internal_issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// Audience exigée des access tokens, et nom du scope Keycloak qui autorise un client à appeler l'API.
    pub audience: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Session {
    pub cookie_name: String,
    pub cookie_domain: String,
    #[serde(default = "default_true")]
    pub cookie_secure: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Comptes {
    pub mot_de_passe_min: usize,
    pub mot_de_passe_max: usize,
    pub essais_mot_de_passe: u64,
    pub envois_code: u64,
    pub essais_code: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct Identity {
    pub secret: String,
}

/// Routes `/internal/*` (réseau interne uniquement) : désactivées (404) tant que `token` est vide.
#[derive(Debug, Clone, Deserialize)]
pub struct Internal {
    #[serde(default)]
    pub token: String,
    /// Plafond de `max` sur `/internal/users` (`GATEWAY__INTERNAL__MAX_PAGE_SIZE`).
    #[serde(default = "default_max_page_size")]
    pub max_page_size: u32,
    #[serde(default)]
    pub list_all: bool,
}

impl Default for Internal {
    fn default() -> Self {
        Self {
            token: String::new(),
            max_page_size: default_max_page_size(),
            list_all: false,
        }
    }
}

fn default_max_page_size() -> u32 {
    100
}

/// Limite de débit par IP cliente sur `/auth/login`, `/auth/register` et `/auth/callback` (0 = désactivée).
#[derive(Debug, Clone, Deserialize)]
pub struct RateLimit {
    #[serde(default = "default_auth_per_minute")]
    pub auth_per_minute: u64,
}

impl Default for RateLimit {
    fn default() -> Self {
        Self {
            auth_per_minute: default_auth_per_minute(),
        }
    }
}

fn default_auth_per_minute() -> u64 {
    30
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Passkeys {
    #[serde(default)]
    pub rp_id: String,
    #[serde(default)]
    pub android_cert: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct Smtp {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub from: String,
}

impl std::fmt::Debug for Smtp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Smtp")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Route {
    pub prefix: String,
    pub upstream: String,
    #[serde(default)]
    pub strip_prefix: bool,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub forward_token: bool,
}

impl Settings {
    /// Adresses communes de `plbls.env` (`DOMAINE`, `GATEWAY_URL`, `WEB_PUBLIC_URL`, `KEYCLOAK_ISSUER`, `GATEWAY_COOKIE`), `config/default.toml`, puis le fichier optionnel `GATEWAY_CONFIG` (routes, dev),
    /// puis les variables `GATEWAY__SECTION__CLE`.
    pub fn load() -> anyhow::Result<Self> {
        Self::depuis(&Env::charger())
    }

    pub fn depuis(env: &Env) -> anyhow::Result<Self> {
        let present = |k: &str| env.get(k).filter(|v| !v.is_empty());
        let mut builder = config::Config::builder();
        for (cle, valeur) in [
            ("server.public_url", present("GATEWAY_URL")),
            (
                "server.default_redirect",
                present("WEB_PUBLIC_URL").map(|u| format!("{}/", u.trim_end_matches('/'))),
            ),
            ("server.allowed_origin_suffix", present("DOMAINE")),
            (
                "session.cookie_domain",
                present("DOMAINE").map(|d| format!(".{d}")),
            ),
            (
                "smtp.from",
                present("DOMAINE").map(|d| format!("{d} <no-reply@{d}>")),
            ),
            ("oidc.issuer", present("KEYCLOAK_ISSUER")),
            ("session.cookie_name", present("GATEWAY_COOKIE")),
            (
                "comptes.mot_de_passe_min",
                present("GATEWAY_MOT_DE_PASSE_MIN"),
            ),
            (
                "comptes.mot_de_passe_max",
                present("GATEWAY_MOT_DE_PASSE_MAX"),
            ),
            (
                "comptes.essais_mot_de_passe",
                present("GATEWAY_ESSAIS_MOT_DE_PASSE"),
            ),
            ("comptes.envois_code", present("GATEWAY_ENVOIS_CODE")),
            ("comptes.essais_code", present("GATEWAY_ESSAIS_CODE")),
        ] {
            if let Some(v) = valeur {
                builder = builder.set_default(cle, v)?;
            }
        }
        builder = builder.add_source(config::File::with_name("config/default"));
        if let Some(extra) = present("GATEWAY_CONFIG") {
            builder = builder.add_source(config::File::with_name(&extra));
        }
        let redis = commun::env::url_redis(|k| env.get(k)).map_err(anyhow::Error::msg)?;
        let cfg = builder
            .add_source(
                config::Environment::with_prefix("GATEWAY")
                    .separator("__")
                    .source(Some(env.vars().clone())),
            )
            .set_override_option("redis.url", Some(redis).filter(|v| !v.is_empty()))?
            .set_override_option("identity.secret", present("GATEWAY_IDENTITE_SECRET"))?
            .set_override_option("internal.token", present("GATEWAY_INTERNE_TOKEN"))?
            .build()?;
        let mut reglages: Self = cfg.try_deserialize()?;
        for route in &mut reglages.routes {
            if let Some(cle) = route.upstream.strip_prefix('$') {
                route.upstream =
                    commun::env::url_requise(|k| env.get(k), cle).map_err(anyhow::Error::msg)?;
            }
        }
        Ok(reglages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_communes() {
        let s = Settings::depuis(&Env::depuis([
            ("REDIS_URL", "redis://redis:6379"),
            ("REDIS_PASSWORD", "r"),
            ("GATEWAY_IDENTITE_SECRET", "id"),
            ("GATEWAY_INTERNE_TOKEN", "int"),
            ("DOMAINE", "exemple.fr"),
            ("GATEWAY_URL", "https://api.exemple.fr/security"),
            ("WEB_PUBLIC_URL", "https://exemple.fr"),
            ("KEYCLOAK_ISSUER", "https://auth.exemple.fr/realms/x"),
            ("GATEWAY_COOKIE", "sid"),
            ("GATEWAY_MOT_DE_PASSE_MIN", "8"),
            ("GATEWAY_MOT_DE_PASSE_MAX", "128"),
            ("GATEWAY_ESSAIS_MOT_DE_PASSE", "10"),
            ("GATEWAY_ENVOIS_CODE", "5"),
            ("GATEWAY_ESSAIS_CODE", "5"),
            ("GATEWAY__OIDC__CLIENT_SECRET", "cs"),
            ("GATEWAY__INTERNAL__LIST_ALL", "true"),
        ]))
        .unwrap();
        assert_eq!(s.redis.url, "redis://:r@redis:6379");
        assert_eq!(s.identity.secret, "id");
        assert_eq!(s.internal.token, "int");
        assert!(s.internal.list_all);
        assert_eq!(s.oidc.issuer, "https://auth.exemple.fr/realms/x");
        assert_eq!(s.server.public_url, "https://api.exemple.fr/security");
        assert_eq!(s.server.default_redirect, "https://exemple.fr/");
        assert_eq!(s.server.allowed_origin_suffix, "exemple.fr");
        assert_eq!(s.session.cookie_name, "sid");
        assert_eq!(s.session.cookie_domain, ".exemple.fr");
        assert_eq!(s.smtp.from, "exemple.fr <no-reply@exemple.fr>");
        assert!(Settings::depuis(&Env::depuis([("GATEWAY_IDENTITE_SECRET", "id")])).is_err());
    }

    #[test]
    fn les_routes_lisent_leur_service_dans_l_environnement() {
        let lire = |plus: &[(&'static str, &'static str)]| {
            let mut paires = vec![
                ("GATEWAY_CONFIG", "config/routes.toml"),
                ("REDIS_URL", "redis://redis:6379"),
                ("GATEWAY_IDENTITE_SECRET", "id"),
                ("GATEWAY__OIDC__CLIENT_SECRET", "cs"),
                ("DOMAINE", "exemple.fr"),
                ("GATEWAY_URL", "https://api.exemple.fr/security"),
                ("WEB_PUBLIC_URL", "https://exemple.fr"),
                ("KEYCLOAK_ISSUER", "https://auth.exemple.fr/realms/x"),
                ("GATEWAY_COOKIE", "sid"),
                ("GATEWAY_MOT_DE_PASSE_MIN", "8"),
                ("GATEWAY_MOT_DE_PASSE_MAX", "128"),
                ("GATEWAY_ESSAIS_MOT_DE_PASSE", "10"),
                ("GATEWAY_ENVOIS_CODE", "5"),
                ("GATEWAY_ESSAIS_CODE", "5"),
            ];
            paires.extend(plus);
            Settings::depuis(&Env::depuis(paires))
        };
        let s = lire(&[("AEGIS_URL", "http://aegis:8080/")]).unwrap();
        assert_eq!(s.routes[0].upstream, "http://aegis:8080");
        assert!(
            lire(&[])
                .unwrap_err()
                .to_string()
                .contains("AEGIS_URL manquant")
        );
    }

    #[test]
    fn adresses_absentes_refusees() {
        let communes = [
            ("REDIS_URL", "redis://redis:6379"),
            ("GATEWAY_IDENTITE_SECRET", "id"),
            ("GATEWAY__OIDC__CLIENT_SECRET", "cs"),
        ];
        let adresses = [
            ("DOMAINE", "exemple.fr"),
            ("GATEWAY_URL", "https://api.exemple.fr/security"),
            ("WEB_PUBLIC_URL", "https://exemple.fr"),
            ("KEYCLOAK_ISSUER", "https://auth.exemple.fr/realms/x"),
            ("GATEWAY_COOKIE", "sid"),
            ("GATEWAY_MOT_DE_PASSE_MIN", "8"),
            ("GATEWAY_MOT_DE_PASSE_MAX", "128"),
            ("GATEWAY_ESSAIS_MOT_DE_PASSE", "10"),
            ("GATEWAY_ENVOIS_CODE", "5"),
            ("GATEWAY_ESSAIS_CODE", "5"),
        ];
        let lire = |sans: &str| {
            let gardees = adresses.into_iter().filter(|(k, _)| *k != sans);
            Settings::depuis(&Env::depuis(communes.into_iter().chain(gardees)))
        };
        assert!(lire("").is_ok());
        for (absente, _) in adresses {
            assert!(lire(absente).is_err(), "{absente}");
        }
    }
}
