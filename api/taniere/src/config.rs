use std::{collections::HashMap, path::PathBuf};

use commun::config::nettoie;

pub const SERVICES: [(&str, &str); 6] = [
    ("estompe", "http://estompe-api:8080"),
    ("regie", "http://regie-api:8080"),
    ("sablier", "http://sablier-api:8080"),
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
    pub database_url: String,
    pub url: String,
    pub plbls_url: String,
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
        let port = match env("TANIERE_PORT") {
            None => 8080,
            Some(v) => v
                .parse()
                .map_err(|_| format!("TANIERE_PORT invalide : {v}"))?,
        };
        let adresse = |k: &str| commun::env::url_requise(&brut, k);
        Ok(Self {
            port,
            database_url: commun::env::url_base(&brut, "taniere")?,
            url: adresse("TANIERE_PUBLIC_URL")?,
            plbls_url: adresse("WEB_PUBLIC_URL")?,
            api_url: adresse("TANIERE_API_URL")?,
            gateway_url: commun::env::url_gateway(&brut)?,
            gateway_publique: adresse("GATEWAY_URL")?,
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
                .zip(env("COOLIFY_URL"))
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

    const REQUIS: [(&str, &str); 7] = [
        ("DATABASE_URL", "postgres://x"),
        ("GATEWAY_INTERNE_TOKEN", "int"),
        ("TANIERE_TOKEN", "tok"),
        ("GATEWAY_URL", "https://api.exemple.fr/security"),
        ("TANIERE_PUBLIC_URL", "https://administration.exemple.fr/"),
        ("TANIERE_API_URL", "https://api.exemple.fr"),
        ("WEB_PUBLIC_URL", "https://exemple.fr"),
    ];

    #[test]
    fn sans_jeton_ni_adresse_elle_ne_demarre_pas() {
        for (absent, _) in REQUIS {
            let reste: Vec<_> = REQUIS.into_iter().filter(|(k, _)| *k != absent).collect();
            assert!(charge(&reste).err().unwrap().contains(absent));
        }
    }

    #[test]
    fn valeurs_par_defaut_et_lues() {
        let c = charge(&REQUIS).ok().unwrap();
        assert_eq!(c.database_url, "postgres://x/taniere");
        assert_eq!(c.role, "administrateur");
        assert_eq!(c.url, "https://administration.exemple.fr");
        assert_eq!(c.plbls_url, "https://exemple.fr");
        assert_eq!(c.gateway_url, "https://api.exemple.fr/security");
        assert_eq!(c.services["vigie"], "http://vigie:8080");
        assert!(c.coolify.is_none());
        let mut v = REQUIS.to_vec();
        v.extend([
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("TANIERE_VIGIE_URL", "http://ici:1/"),
            ("COOLIFY_URL", "https://coolify.test/"),
            ("COOLIFY_TOKEN", "c"),
        ]);
        let c = charge(&v).ok().unwrap();
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.gateway_publique, "https://api.exemple.fr/security");
        assert_eq!(c.services["vigie"], "http://ici:1");
        assert_eq!(c.coolify.unwrap().url, "https://coolify.test");
    }
}
