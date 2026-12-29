use commun::config::nettoie;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub gateway_url: String,
    pub cookie: String,
    pub pays: String,
    pub sync_heures: u64,
    pub accord_jours: i64,
    pub fichier_max: usize,
    pub envoi_max: usize,
    pub fichiers_max: usize,
    pub aegis: Option<(String, String)>,
    pub origines: Vec<String>,
    pub sirene_url: Option<String>,
    pub banque: Option<ConfigBanque>,
    pub contact: Option<String>,
    pub chiffrement: crate::chiffrement::Cle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigBanque {
    pub url: String,
    pub app: String,
    pub cle: String,
    pub retour: String,
    pub app_url: String,
}

const CLE_DE_TEST: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

fn nombre<T: std::str::FromStr>(nom: &str, valeur: Option<String>, defaut: T) -> Result<T, String> {
    match valeur {
        None => Ok(defaut),
        Some(v) => v.parse().map_err(|_| format!("{nom} invalide : {v}")),
    }
}

fn sans_slash(url: String) -> String {
    url.trim_end_matches('/').to_string()
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let database_url = commun::env::url_base(&brut, "tirelire")?;
        Ok(Self {
            port: nombre("TIRELIRE_PORT", env("TIRELIRE_PORT"), 8080)?,
            database_url,
            gateway_url: commun::env::url_gateway(&brut)?,
            cookie: commun::env::requise(&brut, "GATEWAY_COOKIE")?,
            pays: commun::env::requise(&brut, "TIRELIRE_PAYS")?,
            sync_heures: commun::env::entier_requis(&brut, "TIRELIRE_SYNC_HEURES")?,
            accord_jours: commun::env::entier_requis(&brut, "TIRELIRE_ACCORD_JOURS")?,
            fichier_max: commun::env::entier_requis::<usize>(&brut, "TIRELIRE_FICHIER_MAX_MO")?
                << 20,
            envoi_max: commun::env::entier_requis::<usize>(&brut, "TIRELIRE_ENVOI_MAX_MO")? << 20,
            fichiers_max: commun::env::entier_requis(&brut, "TIRELIRE_FICHIERS_MAX")?,
            aegis: env("AEGIS_URL")
                .map(sans_slash)
                .zip(env("AEGIS_TOKEN_TIRELIRE")),
            origines: commun::env::origines(&brut, "TIRELIRE_ALLOWED_ORIGINS"),
            sirene_url: match brut("TIRELIRE_SIRENE_URL").map(|v| nettoie(&v)) {
                None => Some(crate::sirene::URL_PUBLIQUE.to_string()),
                Some(v) if v.is_empty() => None,
                Some(v) => Some(v),
            },
            banque: env("TIRELIRE_ENABLEBANKING_APP_ID")
                .zip(env("TIRELIRE_ENABLEBANKING_KEY"))
                .map(|(app, cle)| -> Result<_, String> {
                    Ok(ConfigBanque {
                        url: sans_slash(
                            env("TIRELIRE_ENABLEBANKING_URL")
                                .unwrap_or_else(|| crate::enablebanking::URL_PUBLIQUE.into()),
                        ),
                        app,
                        cle,
                        retour: format!(
                            "{}/bank/callback",
                            commun::env::url_requise(&brut, "TIRELIRE_PUBLIC_URL")?
                        ),
                        app_url: format!(
                            "{}/#/tirelire/import",
                            commun::env::url_requise(&brut, "WEB_PUBLIC_URL")?
                        ),
                    })
                })
                .transpose()?,
            contact: env("TIRELIRE_CONTACT"),
            chiffrement: crate::chiffrement::Cle::depuis_base64(
                &env("TIRELIRE_CHIFFREMENT_CLE")
                    .ok_or_else(|| "TIRELIRE_CHIFFREMENT_CLE absente".to_string())?,
            )?,
        })
    }

    pub fn pour_tests(database_url: &str) -> Self {
        let mut c = Self::from_env(|k| match k {
            "DATABASE_URL" => Some("postgres://test".to_string()),
            "GATEWAY_URL" => Some("http://gateway.test".to_string()),
            "GATEWAY_COOKIE" => Some("__Secure-plbls_sid".to_string()),
            "TIRELIRE_FICHIER_MAX_MO" => Some("8".to_string()),
            "TIRELIRE_ENVOI_MAX_MO" => Some("32".to_string()),
            "TIRELIRE_FICHIERS_MAX" => Some("24".to_string()),
            "TIRELIRE_CHIFFREMENT_CLE" => Some(CLE_DE_TEST.to_string()),
            _ => commun::env::reglage_du_depot(k),
        })
        .expect("configuration de test");
        c.database_url = database_url.to_string();
        c.sirene_url = None;
        c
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
                .or_else(|| match k {
                    "GATEWAY_URL" => Some("https://gw".to_string()),
                    "GATEWAY_COOKIE" => Some("sid".to_string()),
                    "TIRELIRE_FICHIER_MAX_MO" => Some("8".to_string()),
                    "TIRELIRE_ENVOI_MAX_MO" => Some("32".to_string()),
                    "TIRELIRE_FICHIERS_MAX" => Some("24".to_string()),
                    _ => commun::env::reglage_du_depot(k),
                })
                .or_else(|| (k == "TIRELIRE_CHIFFREMENT_CLE").then(|| CLE_DE_TEST.to_string()))
        })
    }

    #[test]
    fn valeurs_par_defaut() {
        assert!(charge(&[]).unwrap_err().contains("DATABASE_URL"));
        let c = charge(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_url, "postgres://x/tirelire");
        assert_eq!(c.gateway_url, "https://gw");
        assert!(c.aegis.is_none());
        assert!(c.origines.is_empty());
        assert!(c.banque.is_none());
        assert!(c.contact.is_none());
        assert_eq!(
            c.sirene_url.as_deref(),
            Some("https://recherche-entreprises.api.gouv.fr/search")
        );
    }

    #[test]
    fn sirene_desactivee_par_une_valeur_vide() {
        let base = ("DATABASE_URL", "postgres://x");
        let c = charge(&[base, ("TIRELIRE_SIRENE_URL", "")]).unwrap();
        assert_eq!(c.sirene_url, None);
        let c = charge(&[base, ("TIRELIRE_SIRENE_URL", "\"\"")]).unwrap();
        assert_eq!(c.sirene_url, None);
        let c = charge(&[base, ("TIRELIRE_SIRENE_URL", "http://faux:9000/search")]).unwrap();
        assert_eq!(c.sirene_url.as_deref(), Some("http://faux:9000/search"));
        assert_eq!(Config::pour_tests("postgres://t").sirene_url, None);
    }

    #[test]
    fn valeurs_lues() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://postgres-main:5432"),
            ("DATABASE_USER", "plbls"),
            ("GATEWAY_URL", "https://g/"),
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            ("AEGIS_URL", "http://aegis:8080/"),
            ("AEGIS_TOKEN_TIRELIRE", "\"tok\""),
            ("AEGIS_TOKEN_REGIE", "autre"),
            ("TIRELIRE_PORT", "9000"),
            (
                "TIRELIRE_ALLOWED_ORIGINS",
                "https://a.fr/, https://tauri.localhost,",
            ),
        ])
        .unwrap();
        assert_eq!(c.port, 9000);
        assert_eq!(
            c.database_url,
            "postgres://plbls@postgres-main:5432/tirelire"
        );
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.aegis, Some(("http://aegis:8080".into(), "tok".into())));
        assert_eq!(c.origines, vec!["https://a.fr", "https://tauri.localhost"]);
    }

    #[test]
    fn banque_activee_par_l_application_et_la_cle() {
        let base = ("DATABASE_URL", "postgres://x");
        let app = ("TIRELIRE_ENABLEBANKING_APP_ID", "app");
        let cle = ("TIRELIRE_ENABLEBANKING_KEY", "cle");
        let api = ("TIRELIRE_PUBLIC_URL", "https://api.exemple.fr/tirelire/");
        let web = ("WEB_PUBLIC_URL", "https://exemple.fr/");
        assert!(charge(&[base, app]).unwrap().banque.is_none());
        assert!(charge(&[base, cle]).unwrap().banque.is_none());
        for (reste, absente) in [(web, "TIRELIRE_PUBLIC_URL"), (api, "WEB_PUBLIC_URL")] {
            assert!(
                charge(&[base, app, cle, reste])
                    .unwrap_err()
                    .contains(absente)
            );
        }
        let c = charge(&[base, app, cle, api, web]).unwrap();
        assert_eq!(
            c.banque,
            Some(ConfigBanque {
                url: "https://api.enablebanking.com".into(),
                app: "app".into(),
                cle: "cle".into(),
                retour: "https://api.exemple.fr/tirelire/bank/callback".into(),
                app_url: "https://exemple.fr/#/tirelire/import".into(),
            })
        );
        let c = charge(&[
            base,
            app,
            cle,
            api,
            web,
            ("TIRELIRE_ENABLEBANKING_URL", "http://faux:9000/"),
            ("TIRELIRE_CONTACT", "contact@exemple.fr"),
        ])
        .unwrap();
        assert_eq!(c.banque.unwrap().url, "http://faux:9000");
        assert_eq!(c.contact.as_deref(), Some("contact@exemple.fr"));
    }

    #[test]
    fn aegis_sans_jeton_ignore() {
        let c = charge(&[
            ("DATABASE_URL", "postgres://x"),
            ("AEGIS_URL", "http://aegis:8080"),
        ])
        .unwrap();
        assert!(c.aegis.is_none());
    }

    #[test]
    fn erreurs() {
        let base = ("DATABASE_URL", "postgres://x");
        assert!(
            charge(&[base, ("TIRELIRE_PORT", "x")])
                .unwrap_err()
                .contains("TIRELIRE_PORT")
        );
        assert!(charge(&[("DATABASE_URL", "postgres-main")]).is_err());
    }
}
