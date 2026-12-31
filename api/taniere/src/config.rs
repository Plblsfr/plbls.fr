use std::{collections::HashMap, path::PathBuf};

use base64::{Engine, engine::general_purpose::STANDARD};
use commun::config::nettoie;
use sqlx::postgres::PgConnectOptions;

const SERVICES: [(&str, &str); 6] = [
    ("aegis", "TANIERE_AEGIS_URL"),
    ("entracte", "ENTRACTE_INTERNE_URL"),
    ("regie", "TANIERE_REGIE_URL"),
    ("vigie", "TANIERE_VIGIE_URL"),
    ("grenier", "TANIERE_GRENIER_URL"),
    ("sentinelle", "TANIERE_SENTINELLE_URL"),
];

#[derive(Clone)]
pub struct Coolify {
    pub url: String,
    pub jeton: String,
}

#[derive(Clone)]
pub struct Depot {
    pub url: String,
    pub branche: String,
    pub jeton: String,
}

#[derive(Clone)]
pub struct Ssh {
    pub hote: String,
    pub port: u16,
    pub compte: String,
    pub cle: String,
    pub empreinte: String,
}

#[derive(Clone)]
pub struct ServeurPostgres {
    pub nom: String,
    pub options: PgConnectOptions,
}

impl ServeurPostgres {
    pub fn base(&self) -> &str {
        self.options.get_database().unwrap_or("postgres")
    }
}

#[derive(Clone)]
pub struct Essai {
    pub dossier: String,
    pub projet: String,
    pub reseau: String,
    pub image: String,
    pub memoire: String,
    pub disque_go: u64,
    pub minutes: u64,
    pub port: u16,
}

const POSTGRES: &str = "TANIERE_POSTGRES_SERVEURS";

fn serveurs_postgres(commune: &str, autres: &str) -> Result<Vec<ServeurPostgres>, String> {
    let commune: PgConnectOptions = commune
        .parse()
        .map_err(|_| "DATABASE_URL invalide".to_string())?;
    let mut serveurs = Vec::<ServeurPostgres>::new();
    for entree in autres.split_whitespace() {
        let (nom, url) = entree
            .split_once('=')
            .filter(|(nom, _)| !nom.is_empty() && !nom.contains("://"))
            .ok_or_else(|| format!("{POSTGRES} invalide : écrire nom=postgres://…"))?;
        if serveurs.iter().any(|s| s.nom == nom) {
            return Err(format!("{POSTGRES} invalide : {nom} en double"));
        }
        serveurs.push(ServeurPostgres {
            nom: nom.to_string(),
            options: url
                .parse()
                .map_err(|_| format!("{POSTGRES} invalide : adresse de {nom}"))?,
        });
    }
    let place = |o: &PgConnectOptions| (o.get_host().to_string(), o.get_port());
    if !serveurs
        .iter()
        .any(|s| s.nom == commune.get_host() || place(&s.options) == place(&commune))
    {
        serveurs.insert(
            0,
            ServeurPostgres {
                nom: commune.get_host().to_string(),
                options: commune,
            },
        );
    }
    Ok(serveurs)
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
    pub cookie: String,
    pub captures_max: usize,
    pub capture_mo: usize,
    pub signalements_heure: i64,
    pub gateway_publique: String,
    pub jeton_gateway: String,
    pub jeton: String,
    pub role: String,
    pub verrou_minutes: u64,
    pub defi_secondes: u64,
    pub journal_lignes: u32,
    pub commande_secondes: u32,
    pub sauvegarde_frequence: String,
    pub sauvegarde_copies: u32,
    pub essai: Essai,
    pub preuve_minutes: u64,
    pub services: HashMap<String, String>,
    pub coolify: Option<Coolify>,
    pub depot: Option<Depot>,
    pub ssh: Result<Ssh, Vec<&'static str>>,
    pub postgres: Vec<ServeurPostgres>,
    pub postgres_lignes: u32,
    pub postgres_caracteres: u32,
    pub postgres_secondes: u64,
    pub web: PathBuf,
}

impl Config {
    pub fn from_env(brut: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let env = |k: &str| brut(k).map(|v| nettoie(&v)).filter(|v| !v.is_empty());
        let requis = |k: &str| env(k).ok_or_else(|| format!("{k} manquant"));
        let adresse = |k: &str| commun::env::url_requise(&brut, k);
        let database_url = commun::env::url_base(&brut, "taniere")?;
        Ok(Self {
            port: commun::env::nombre(&brut, "TANIERE_PORT")?,
            port_public: commun::env::nombre(&brut, "TANIERE_PUBLIC_PORT")?,
            postgres: serveurs_postgres(&database_url, &env(POSTGRES).unwrap_or_default())?,
            postgres_lignes: commun::env::entier_requis(&brut, "TANIERE_POSTGRES_LIGNES")?,
            postgres_caracteres: commun::env::entier_requis(&brut, "TANIERE_POSTGRES_CARACTERES")?,
            postgres_secondes: commun::env::entier_requis(&brut, "TANIERE_POSTGRES_SECONDES")?,
            database_url,
            url: adresse("TANIERE_URL")?,
            origines: commun::env::origines(&brut, "TANIERE_ALLOWED_ORIGINS"),
            plbls_url: adresse("WEB_PUBLIC_URL")?,
            api_url: adresse("TANIERE_API_URL")?,
            gateway_url: commun::env::url_gateway(&brut)?,
            cookie: requis("GATEWAY_COOKIE")?,
            captures_max: commun::env::entier_requis(&brut, "TANIERE_CAPTURES_MAX")?,
            capture_mo: commun::env::entier_requis(&brut, "TANIERE_CAPTURE_MO")?,
            signalements_heure: commun::env::entier_requis(&brut, "TANIERE_SIGNALEMENTS_HEURE")?,
            gateway_publique: adresse("GATEWAY_URL")?,
            jeton_gateway: requis("GATEWAY_INTERNE_TOKEN")?,
            jeton: requis("TANIERE_TOKEN")?,
            role: requis("TANIERE_ROLE")?,
            verrou_minutes: commun::env::entier_requis(&brut, "TANIERE_VERROU_MINUTES")?,
            journal_lignes: commun::env::entier_requis(&brut, "TANIERE_JOURNAL_LIGNES")?,
            commande_secondes: commun::env::entier_requis(&brut, "TANIERE_COMMANDE_SECONDES")?,
            sauvegarde_frequence: requis("TANIERE_SAUVEGARDE_FREQUENCE")?,
            sauvegarde_copies: commun::env::entier_requis(&brut, "TANIERE_SAUVEGARDE_COPIES")?,
            essai: Essai {
                dossier: requis("TANIERE_ESSAI_DOSSIER")?,
                projet: requis("TANIERE_ESSAI_PROJET")?,
                reseau: requis("TANIERE_ESSAI_RESEAU")?,
                image: requis("TANIERE_ESSAI_IMAGE")?,
                memoire: requis("TANIERE_ESSAI_MEMOIRE")?,
                disque_go: commun::env::entier_requis(&brut, "TANIERE_ESSAI_DISQUE_GO")?,
                minutes: commun::env::entier_requis(&brut, "TANIERE_ESSAI_MINUTES")?,
                port: 5432,
            },
            defi_secondes: commun::env::entier_requis(&brut, "TANIERE_DEFI_SECONDES")?,
            preuve_minutes: commun::env::entier_requis(&brut, "TANIERE_PREUVE_MINUTES")?,
            services: SERVICES
                .iter()
                .map(|(nom, cle)| Ok((nom.to_string(), adresse(cle)?)))
                .collect::<Result<_, String>>()?,
            coolify: env("COOLIFY_TOKEN")
                .zip(env("TANIERE_COOLIFY_URL"))
                .map(|(jeton, u)| Coolify {
                    url: u.trim_end_matches('/').to_string(),
                    jeton,
                }),
            depot: {
                let (url, branche) = (
                    adresse("TANIERE_DEPOT_URL")?,
                    requis("TANIERE_DEPOT_BRANCHE")?,
                );
                env("TANIERE_DEPOT_TOKEN").map(|jeton| Depot {
                    url,
                    branche,
                    jeton,
                })
            },
            ssh: {
                let port = commun::env::nombre(&brut, "TANIERE_SSH_PORT")?;
                let cles = [
                    "TANIERE_SSH_HOTE",
                    "TANIERE_SSH_COMPTE",
                    "TANIERE_SSH_CLE",
                    "TANIERE_SSH_EMPREINTE",
                ];
                match cles.map(env) {
                    [Some(hote), Some(compte), Some(cle), Some(empreinte)] => {
                        let cle = STANDARD
                            .decode(cle)
                            .ok()
                            .and_then(|c| String::from_utf8(c).ok())
                            .ok_or("TANIERE_SSH_CLE invalide : la clé privée en base64")?;
                        Ok(Ssh {
                            hote,
                            port,
                            compte,
                            cle,
                            empreinte,
                        })
                    }
                    valeurs => Err(cles
                        .into_iter()
                        .zip(valeurs)
                        .filter_map(|(k, v)| v.is_none().then_some(k))
                        .collect()),
                }
            },
            web: PathBuf::from(requis("TANIERE_WEB_DIR")?),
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

    const REQUIS: [(&str, &str); 41] = [
        ("TANIERE_PORT", "8080"),
        ("TANIERE_PUBLIC_PORT", "8081"),
        ("TANIERE_ROLE", "administrateur"),
        ("TANIERE_SSH_PORT", "22"),
        ("TANIERE_JOURNAL_LIGNES", "500"),
        ("TANIERE_COMMANDE_SECONDES", "600"),
        ("TANIERE_SAUVEGARDE_FREQUENCE", "daily"),
        ("TANIERE_SAUVEGARDE_COPIES", "7"),
        ("TANIERE_ESSAI_DOSSIER", "data/coolify/backups/databases/"),
        ("TANIERE_ESSAI_PROJET", "Essais-Taniere"),
        ("TANIERE_ESSAI_RESEAU", "coolify"),
        ("TANIERE_ESSAI_IMAGE", "postgres"),
        ("TANIERE_ESSAI_MEMOIRE", "2g"),
        ("TANIERE_ESSAI_DISQUE_GO", "10"),
        ("TANIERE_ESSAI_MINUTES", "60"),
        ("TANIERE_VERROU_MINUTES", "10"),
        ("TANIERE_DEFI_SECONDES", "60"),
        ("TANIERE_PREUVE_MINUTES", "5"),
        ("TANIERE_POSTGRES_LIGNES", "100"),
        ("TANIERE_POSTGRES_CARACTERES", "200"),
        ("TANIERE_POSTGRES_SECONDES", "25"),
        ("TANIERE_DEPOT_URL", "https://git.exemple.fr/repos/a/b"),
        ("TANIERE_DEPOT_BRANCHE", "main"),
        ("TANIERE_WEB_DIR", "/app/web"),
        ("TANIERE_CAPTURE_MO", "10"),
        ("TANIERE_SIGNALEMENTS_HEURE", "5"),
        ("TANIERE_CAPTURES_MAX", "5"),
        ("GATEWAY_COOKIE", "sid"),
        ("DATABASE_URL", "postgres://x"),
        ("GATEWAY_INTERNE_TOKEN", "int"),
        ("TANIERE_TOKEN", "tok"),
        ("GATEWAY_URL", "https://api.exemple.fr/security"),
        ("TANIERE_URL", "https://administration.exemple.fr/"),
        ("TANIERE_API_URL", "https://api.exemple.fr"),
        ("WEB_PUBLIC_URL", "https://exemple.fr"),
        ("TANIERE_AEGIS_URL", "http://aegis:8080"),
        ("ENTRACTE_INTERNE_URL", "http://entracte:8080"),
        ("TANIERE_REGIE_URL", "http://regie:8080"),
        ("TANIERE_VIGIE_URL", "http://vigie:8080"),
        ("TANIERE_GRENIER_URL", "http://grenier:8080"),
        ("TANIERE_SENTINELLE_URL", "http://sentinelle:8080"),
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
        assert_eq!((c.port, c.port_public), (8080, 8081));
        assert_eq!(c.url, "https://administration.exemple.fr");
        assert_eq!(c.plbls_url, "https://exemple.fr");
        assert_eq!(c.gateway_url, "https://api.exemple.fr/security");
        assert_eq!(c.services["vigie"], "http://vigie:8080");
        assert!(c.coolify.is_none() && c.depot.is_none());
        assert_eq!(c.origines, ["https://exemple.fr"]);
        let mut v = REQUIS.to_vec();
        v.retain(|(k, _)| *k != "TANIERE_VIGIE_URL");
        v.extend([
            ("GATEWAY_INTERNE_URL", "http://auth-gateway:8080/"),
            (
                "TANIERE_ALLOWED_ORIGINS",
                " http://tauri.localhost/, tauri://localhost",
            ),
            ("TANIERE_VIGIE_URL", "http://ici:1/"),
            ("COOLIFY_URL", "https://taniere.test"),
            ("TANIERE_COOLIFY_URL", "https://coolify.test/"),
            ("COOLIFY_TOKEN", "c"),
            ("TANIERE_DEPOT_TOKEN", "d"),
        ]);
        let c = charge(&v).ok().unwrap();
        assert_eq!(c.gateway_url, "http://auth-gateway:8080");
        assert_eq!(c.gateway_publique, "https://api.exemple.fr/security");
        assert_eq!(c.services["vigie"], "http://ici:1");
        assert_eq!(
            c.origines,
            [
                "https://exemple.fr",
                "http://tauri.localhost",
                "tauri://localhost"
            ]
        );
        assert_eq!(c.depot.unwrap().branche, "main");
        assert_eq!(c.coolify.unwrap().url, "https://coolify.test");
    }

    #[test]
    fn serveurs_postgres_nommes_sans_montrer_leur_mot_de_passe() {
        let commune = "postgres://moi:secret@principal:5432/taniere";
        let noms = |autres: &str| {
            serveurs_postgres(commune, autres)
                .map(|l| l.into_iter().map(|s| s.nom).collect::<Vec<_>>())
        };
        assert_eq!(noms("").unwrap(), ["principal"]);
        assert_eq!(
            noms("medias=postgres://a:b@arr:5432\n essais=postgres://c:d@essais/x").unwrap(),
            ["principal", "medias", "essais"]
        );
        assert_eq!(
            noms("commun=postgres://root:b@principal:5432/postgres").unwrap(),
            ["commun"]
        );
        for faux in [
            "postgres://a:motdepasse@arr/x?a=b",
            "medias",
            "medias=motdepasse",
            "a=postgres://a:motdepasse@x a=postgres://a:motdepasse@y",
        ] {
            let e = noms(faux).unwrap_err();
            assert!(e.contains(POSTGRES) && !e.contains("motdepasse"), "{e}");
        }
        assert_eq!(
            serveurs_postgres(commune, "medias=postgres://a:b@arr:5432").unwrap()[1].base(),
            "postgres"
        );
    }
}
