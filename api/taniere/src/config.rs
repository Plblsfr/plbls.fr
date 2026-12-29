use std::{collections::HashMap, path::PathBuf};

use commun::config::nettoie;

pub const SERVICES: [(&str, &str); 5] = [
    ("aegis", "http://aegis:8080"),
    ("regie", "http://regie-api:8080"),
    ("vigie", "http://vigie:8080"),
    ("grenier", "http://grenier-api:8080"),
    ("sentinelle", "http://sentinelle-api:8080"),
];

#[derive(Clone)]
pub struct Coolify {
    pub url: String,
    pub jeton: String,
}

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub port_public: u16,
    pub database_url: String,
    pub url: String,
    pub plbls_url: String,
    pub origines: Vec<String>,
    pub api_url: String,
    pub gateway_url: String,
    pub gateway_publique: String,
    pub jeton_gateway: String,
    pub jeton: String,
    pub role: String,
    pub services: HashMap<String, String>,
    pub coolify: Option<Coolify>,
    pub web: PathBuf,
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let url = |k: &str, defaut: &str| {
            env(k)
                .unwrap_or_else(|| defaut.into())
                .trim_end_matches('/')
                .to_string()
        };
        let requis = |k: &str| env(k).ok_or_else(|| format!("{k} manquant"));
        let port = |k: &str, defaut: u16| {
            env(k).map_or(Ok(defaut), |v| {
                v.parse().map_err(|_| format!("{k} invalide : {v}"))
            })
        };
        let plbls_url = url("TANIERE_PLBLS_URL", "https://plbls.fr");
        let gateway_publique = url("GATEWAY_URL", "https://api.plbls.fr/security");
        Ok(Self {
            port: port("TANIERE_PORT", 8080)?,
            port_public: port("TANIERE_PUBLIC_PORT", 8081)?,
            database_url: commun::env::url_base(&brut, "taniere")?,
            url: url("TANIERE_URL", "https://taniere.plbls.fr"),
            origines: env("TANIERE_ALLOWED_ORIGINS")
                .unwrap_or_else(|| plbls_url.clone())
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            plbls_url,
            api_url: url("TANIERE_API_URL", "https://api.plbls.fr"),
            gateway_url: url("GATEWAY_INTERNE_URL", &gateway_publique),
            gateway_publique,
            jeton_gateway: requis("GATEWAY_INTERNE_TOKEN")?,
            jeton: requis("TANIERE_TOKEN")?,
            role: env("TANIERE_ROLE").unwrap_or_else(|| "administrateur".into()),
            services: SERVICES
                .iter()
                .map(|(nom, defaut)| {
                    let cle = format!("TANIERE_{}_URL", nom.to_uppercase());
                    (nom.to_string(), url(&cle, defaut))
                })
                .collect(),
            coolify: env("COOLIFY_TOKEN")
                .zip(env("TANIERE_COOLIFY_URL"))
                .map(|(jeton, u)| Coolify {
                    url: u.trim_end_matches('/').to_string(),
                    jeton,
                }),
            web: PathBuf::from(env("TANIERE_WEB_DIR").unwrap_or_else(|| "/app/web".into())),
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

    const REQUIS: [(&str, &str); 3] = [
        ("DATABASE_URL", "postgres://x"),
        ("GATEWAY_INTERNE_TOKEN", "int"),
        ("TANIERE_TOKEN", "tok"),
    ];

    #[test]
    fn sans_jeton_elle_ne_demarre_pas() {
        for absent in ["DATABASE_URL", "GATEWAY_INTERNE_TOKEN", "TANIERE_TOKEN"] {
            let reste: Vec<_> = REQUIS.into_iter().filter(|(k, _)| *k != absent).collect();
            assert!(charge(&reste).err().unwrap().contains(absent));
        }
    }

    #[test]
    fn valeurs_par_defaut_et_lues() {
        let c = charge(&REQUIS).ok().unwrap();
        assert_eq!(c.database_url, "postgres://x/taniere");
        assert_eq!(c.role, "administrateur");
        assert_eq!((c.port, c.port_public), (8080, 8081));
        assert_eq!(c.gateway_url, "https://api.plbls.fr/security");
        assert_eq!(c.services["vigie"], "http://vigie:8080");
        assert!(c.coolify.is_none());
        assert_eq!(c.origines, ["https://plbls.fr"]);
        let mut v = REQUIS.to_vec();
        v.extend([
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            (
                "TANIERE_ALLOWED_ORIGINS",
                "https://plbls.fr/, tauri://localhost",
            ),
            ("TANIERE_VIGIE_URL", "http://ici:1/"),
            ("COOLIFY_URL", "https://taniere.test"),
            ("TANIERE_COOLIFY_URL", "https://coolify.test/"),
            ("COOLIFY_TOKEN", "c"),
        ]);
        let c = charge(&v).ok().unwrap();
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.gateway_publique, "https://api.plbls.fr/security");
        assert_eq!(c.services["vigie"], "http://ici:1");
        assert_eq!(c.origines, ["https://plbls.fr", "tauri://localhost"]);
        assert_eq!(c.coolify.unwrap().url, "https://coolify.test");
    }
}
