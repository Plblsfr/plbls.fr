use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub conservation_jours: i32,
    pub conservation_courante_jours: i32,
    pub jeton_taniere: String,
    pub jeton_journaux: String,
    pub jeton_analyse: String,
    pub estompe_url: String,
    pub cloudflare_url: String,
    pub cloudflare_zone: String,
    pub cloudflare_jeton: String,
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(
            |k| match k {
                "DATABASE_USER" | "DATABASE_PASSWORD" => brut(&format!("SENTINELLE_{k}")),
                _ => brut(k),
            },
            "sentinelle",
        )?;
        let port = commun::env::nombre(&brut, "SENTINELLE_PORT")?;
        Ok(Self {
            port,
            database_url,
            conservation_jours: commun::env::entier_requis(&brut, "SENTINELLE_CONSERVATION_JOURS")?,
            conservation_courante_jours: commun::env::entier_requis(
                &brut,
                "SENTINELLE_CONSERVATION_COURANTE_JOURS",
            )?,
            jeton_taniere: env("TANIERE_TOKEN").unwrap_or_default(),
            jeton_journaux: env("SENTINELLE_TOKEN").unwrap_or_default(),
            jeton_analyse: env("SENTINELLE_ANALYSE_TOKEN").unwrap_or_default(),
            estompe_url: env("SENTINELLE_ESTOMPE_URL")
                .map(sans_slash)
                .unwrap_or_default(),
            cloudflare_url: sans_slash(commun::env::url_requise(&brut, "CLOUDFLARE_API_URL")?),
            cloudflare_zone: env("CLOUDFLARE_ZONE_ID").unwrap_or_default(),
            cloudflare_jeton: env("CLOUDFLARE_BLOCAGE_TOKEN").unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOUDFLARE: (&str, &str) = ("CLOUDFLARE_API_URL", "https://cloudflare.exemple.fr/");

    fn charge(paires: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(|k| {
            paires
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| v.to_string())
                .or_else(|| commun::env::reglage_du_depot(k))
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x"), CLOUDFLARE]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/sentinelle");
        assert!(c.jeton_taniere.is_empty());
        assert!(c.jeton_journaux.is_empty());
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            CLOUDFLARE,
            ("DATABASE_URL", "postgres://x"),
            ("DATABASE_USER", "plbls"),
            ("DATABASE_PASSWORD", "commun"),
            ("SENTINELLE_DATABASE_USER", "sentinelle"),
            ("SENTINELLE_DATABASE_PASSWORD", "seul"),
            ("TANIERE_TOKEN", "\"tok\""),
            ("SENTINELLE_PORT", "9000"),
            ("SENTINELLE_TOKEN", "j"),
        ])
        .unwrap();
        assert_eq!(c.database_url, "postgres://sentinelle:seul@x/sentinelle");
        assert_eq!(c.port, 9000);
        assert_eq!(c.jeton_taniere, "tok");
        assert_eq!(c.jeton_journaux, "j");
        assert_eq!(c.cloudflare_url, "https://cloudflare.exemple.fr");
        assert!(c.cloudflare_jeton.is_empty());
        assert!(
            charge(&[("DATABASE_URL", "postgres://x"), ("SENTINELLE_PORT", "x")])
                .unwrap_err()
                .contains("SENTINELLE_PORT")
        );
    }
}
