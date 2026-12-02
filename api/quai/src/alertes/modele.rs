use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

macro_rules! enumeration {
    ($nom:ident { $($variante:ident = $cle:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $nom {
            $(#[serde(rename = $cle)] $variante,)+
        }

        impl $nom {
            pub const TOUS: &[$nom] = &[$($nom::$variante,)+];

            pub fn cle(self) -> &'static str {
                match self {
                    $($nom::$variante => $cle,)+
                }
            }

            pub fn lire(v: &str) -> Option<Self> {
                Self::TOUS.iter().copied().find(|g| g.cle() == v)
            }
        }
    };
}

enumeration!(GenreRegle {
    ServiceTombe = "service_down",
    Healthcheck = "healthcheck_failed",
    Disque = "disk",
    Memoire = "memory",
    Certificat = "certificate",
    Sauvegarde = "backup_failed",
    Sonde = "probe_down",
    Deploiement = "deploy_failed",
    MiseAJour = "quai_update",
    Redemarrage = "container_restart",
});

enumeration!(Severite {
    Info = "info",
    Avertissement = "warning",
    Critique = "critical",
});

enumeration!(GenreCanal {
    Webhook = "webhook",
    Discord = "discord",
    Ntfy = "ntfy",
    Courriel = "email",
    EstompePush = "estompe_push",
});

impl GenreRegle {
    pub fn ponctuel(self) -> bool {
        matches!(
            self,
            GenreRegle::Sauvegarde | GenreRegle::Deploiement | GenreRegle::Redemarrage
        )
    }

    pub fn plage_seuil(self) -> Option<(f64, f64)> {
        match self {
            GenreRegle::Disque | GenreRegle::Memoire => Some((1.0, 100.0)),
            GenreRegle::Certificat => Some((1.0, 90.0)),
            _ => None,
        }
    }

    pub fn par_service(self) -> bool {
        matches!(
            self,
            GenreRegle::ServiceTombe
                | GenreRegle::Healthcheck
                | GenreRegle::Certificat
                | GenreRegle::Sonde
                | GenreRegle::Deploiement
                | GenreRegle::Redemarrage
        )
    }
}

pub const DELAI_MAX: i64 = 86_400;
pub const CANAUX_MAX: usize = 20;
pub const SILENCE_MIN: i64 = 60;
pub const SILENCE_MAX: i64 = 30 * 86_400;

fn vrai() -> bool {
    true
}

fn avertissement() -> Severite {
    Severite::Avertissement
}

pub fn nom_valide(nom: &mut String) -> Result<(), String> {
    *nom = nom.trim().to_string();
    if nom.is_empty() || nom.chars().count() > 100 || nom.chars().any(char::is_control) {
        return Err("name : de 1 à 100 caractères, sans caractère de contrôle".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefinitionRegle {
    pub name: String,
    pub kind: GenreRegle,
    #[serde(default = "vrai")]
    pub enabled: bool,
    #[serde(default = "avertissement")]
    pub severity: Severite,
    #[serde(default)]
    pub threshold: Option<f64>,
    #[serde(default)]
    pub for_s: i64,
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default = "vrai")]
    pub notify_resolved: bool,
    #[serde(default)]
    pub channels: Vec<i64>,
}

impl DefinitionRegle {
    pub fn valider(&mut self) -> Result<(), String> {
        nom_valide(&mut self.name)?;
        let k = self.kind;
        match (k.plage_seuil(), self.threshold) {
            (Some((a, b)), Some(s)) if s.is_finite() && (a..=b).contains(&s) => {}
            (Some((a, b)), _) => {
                return Err(format!("threshold : de {a} à {b} pour {}", k.cle()));
            }
            (None, Some(_)) => return Err(format!("threshold : sans objet pour {}", k.cle())),
            (None, None) => {}
        }
        if !(0..=DELAI_MAX).contains(&self.for_s) {
            return Err(format!("for_s : de 0 à {DELAI_MAX}"));
        }
        if k.ponctuel() && self.for_s != 0 {
            return Err(format!(
                "for_s : 0 pour {} (évènement ponctuel, sans durée)",
                k.cle()
            ));
        }
        if self.service.is_some() && !k.par_service() {
            return Err(format!("service : sans objet pour {}", k.cle()));
        }
        if k.ponctuel() && self.notify_resolved {
            self.notify_resolved = false;
        }
        self.channels.sort_unstable();
        self.channels.dedup();
        if self.channels.len() > CANAUX_MAX {
            return Err(format!("channels : {CANAUX_MAX} au plus"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Regle {
    pub id: i64,
    #[serde(flatten)]
    pub definition: DefinitionRegle,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefinitionCanal {
    pub name: String,
    pub kind: GenreCanal,
    #[serde(default = "vrai")]
    pub enabled: bool,
    #[serde(default)]
    pub config: Map<String, Value>,
    #[serde(default)]
    pub secrets: Map<String, Value>,
}

pub struct Forme {
    pub secrets: &'static [&'static str],
    pub requis: &'static [&'static str],
}

impl GenreCanal {
    pub fn forme(self) -> Forme {
        match self {
            GenreCanal::Webhook => Forme {
                secrets: &["url", "secret"],
                requis: &["url"],
            },
            GenreCanal::Discord => Forme {
                secrets: &["url"],
                requis: &["url"],
            },
            GenreCanal::Ntfy => Forme {
                secrets: &["token"],
                requis: &[],
            },
            GenreCanal::Courriel | GenreCanal::EstompePush => Forme {
                secrets: &[],
                requis: &[],
            },
        }
    }
}

pub const NTFY_DEFAUT: &str = "https://ntfy.sh";
pub const DESTINATAIRES_MAX: usize = 10;
const HOTES_DISCORD: [&str; 4] = [
    "discord.com",
    "discordapp.com",
    "canary.discord.com",
    "ptb.discord.com",
];

pub fn url_valide(texte: &str, prives: bool, quoi: &str) -> Result<reqwest::Url, String> {
    let u = reqwest::Url::parse(texte).map_err(|_| format!("{quoi} : URL invalide"))?;
    if texte.len() > 2048 || u.fragment().is_some() {
        return Err(format!("{quoi} : sans fragment, 2048 caractères au plus"));
    }
    if !commun::http::url_publique(&u, prives) {
        return Err(format!(
            "{quoi} : URL http(s) vers une adresse publique attendue, sans identifiants (QUAI_ALERTES_ADRESSES_PRIVEES=true pour un réseau privé)"
        ));
    }
    if !prives && u.scheme() != "https" {
        return Err(format!("{quoi} : https attendu"));
    }
    Ok(u)
}

pub fn courriel_valide(a: &str) -> bool {
    let Some((local, domaine)) = a.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && a.len() <= 254
        && domaine.contains('.')
        && !domaine.starts_with('.')
        && !domaine.ends_with('.')
        && a.chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '<' | '>' | ',' | ';' | '"' | '\\'))
        && !domaine.contains('@')
}

fn texte<'a>(config: &'a Map<String, Value>, cle: &str) -> Result<Option<&'a str>, String> {
    match config.get(cle) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("config.{cle} : texte attendu")),
    }
}

fn cles_connues(config: &Map<String, Value>, connues: &[&str]) -> Result<(), String> {
    match config.keys().find(|k| !connues.contains(&k.as_str())) {
        Some(k) => Err(format!("config.{k} : champ inconnu")),
        None => Ok(()),
    }
}

pub struct Valide {
    pub config: Value,
    pub cible: String,
}

pub fn valider_canal(
    genre: GenreCanal,
    config: &Map<String, Value>,
    secrets: &BTreeMap<String, String>,
    prives: bool,
) -> Result<Valide, String> {
    let forme = genre.forme();
    if let Some(k) = secrets
        .keys()
        .find(|k| !forme.secrets.contains(&k.as_str()))
    {
        return Err(format!("secrets.{k} : champ inconnu pour {}", genre.cle()));
    }
    if let Some(k) = forme.requis.iter().find(|k| !secrets.contains_key(**k)) {
        return Err(format!("secrets.{k} : requis pour {}", genre.cle()));
    }
    let hote = |u: &reqwest::Url| u.host_str().unwrap_or_default().to_string();
    match genre {
        GenreCanal::Webhook => {
            cles_connues(config, &[])?;
            let u = url_valide(&secrets["url"], prives, "secrets.url")?;
            if secrets.get("secret").is_some_and(|s| s.len() < 16) {
                return Err("secrets.secret : 16 caractères au moins".into());
            }
            Ok(Valide {
                config: json!({}),
                cible: hote(&u),
            })
        }
        GenreCanal::Discord => {
            cles_connues(config, &[])?;
            let u = url_valide(&secrets["url"], prives, "secrets.url")?;
            if !prives
                && (!HOTES_DISCORD.contains(&u.host_str().unwrap_or_default())
                    || !u.path().starts_with("/api/webhooks/"))
            {
                return Err(
                    "secrets.url : URL de webhook Discord attendue (https://discord.com/api/webhooks/…)"
                        .into(),
                );
            }
            Ok(Valide {
                config: json!({}),
                cible: hote(&u),
            })
        }
        GenreCanal::Ntfy => {
            cles_connues(config, &["server", "topic"])?;
            let serveur = texte(config, "server")?.unwrap_or(NTFY_DEFAUT);
            let u = url_valide(serveur, prives, "config.server")?;
            if u.query().is_some() {
                return Err("config.server : sans paramètres".into());
            }
            let sujet = texte(config, "topic")?.unwrap_or_default();
            if sujet.is_empty()
                || sujet.len() > 64
                || !sujet
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(
                    "config.topic : de 1 à 64 caractères parmi A-Z, a-z, 0-9, - et _".into(),
                );
            }
            let serveur = u.as_str().trim_end_matches('/').to_string();
            Ok(Valide {
                cible: format!("{}/{sujet}", hote(&u)),
                config: json!({ "server": serveur, "topic": sujet }),
            })
        }
        GenreCanal::Courriel => {
            cles_connues(config, &["to"])?;
            let to: Vec<String> = match config.get("to") {
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|v| v.as_str().map(|s| s.trim().to_ascii_lowercase()))
                    .collect::<Option<_>>()
                    .ok_or("config.to : liste d'adresses attendue")?,
                _ => return Err("config.to : liste d'adresses attendue".into()),
            };
            if to.is_empty() || to.len() > DESTINATAIRES_MAX {
                return Err(format!("config.to : de 1 à {DESTINATAIRES_MAX} adresses"));
            }
            if let Some(a) = to.iter().find(|a| !courriel_valide(a)) {
                return Err(format!("config.to : adresse invalide ({a})"));
            }
            Ok(Valide {
                cible: to.join(", "),
                config: json!({ "to": to }),
            })
        }
        GenreCanal::EstompePush => {
            cles_connues(config, &["permission"])?;
            let p = texte(config, "permission")?.unwrap_or("quai:read");
            if !["quai:read", "quai:operate", "quai:admin"].contains(&p) {
                return Err("config.permission : quai:read, quai:operate ou quai:admin".into());
            }
            Ok(Valide {
                cible: p.to_string(),
                config: json!({ "permission": p }),
            })
        }
    }
}

pub fn fusionner_secrets(
    genre: GenreCanal,
    mut existants: BTreeMap<String, String>,
    saisis: &Map<String, Value>,
) -> Result<BTreeMap<String, String>, String> {
    existants.retain(|k, _| genre.forme().secrets.contains(&k.as_str()));
    for (k, v) in saisis {
        match v {
            Value::Null => {
                existants.remove(k);
            }
            Value::String(s) if s.is_empty() => {
                existants.remove(k);
            }
            Value::String(s) if s.len() <= 4096 => {
                existants.insert(k.clone(), s.clone());
            }
            _ => {
                return Err(format!(
                    "secrets.{k} : texte de 4096 caractères au plus ou null"
                ));
            }
        }
    }
    Ok(existants)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Canal {
    pub id: i64,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "kind")]
    pub genre: GenreCanal,
    #[serde(rename = "enabled")]
    pub actif: bool,
    pub config: Value,
    #[serde(rename = "secrets")]
    pub secrets_poses: Vec<String>,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "last_sent_at")]
    pub dernier_envoi: Option<String>,
    #[serde(rename = "last_error")]
    pub derniere_erreur: Option<String>,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefinitionSilence {
    #[serde(default)]
    pub rule_id: Option<i64>,
    #[serde(default)]
    pub service: Option<String>,
    pub duration_s: i64,
    #[serde(default)]
    pub reason: Option<String>,
}

impl DefinitionSilence {
    pub fn valider(&mut self) -> Result<(), String> {
        if !(SILENCE_MIN..=SILENCE_MAX).contains(&self.duration_s) {
            return Err(format!("duration_s : de {SILENCE_MIN} à {SILENCE_MAX}"));
        }
        if let Some(r) = &mut self.reason {
            *r = r.trim().to_string();
            if r.chars().count() > 200 {
                return Err("reason : 200 caractères au plus".into());
            }
            if r.is_empty() {
                self.reason = None;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Silence {
    pub id: i64,
    pub scope: &'static str,
    pub rule_id: Option<i64>,
    pub service: Option<String>,
    #[serde(rename = "until")]
    pub jusqu_a: String,
    #[serde(skip)]
    pub fin: i64,
    pub reason: Option<String>,
    pub created_by: String,
    pub created_at: String,
    pub active: bool,
}

impl Silence {
    pub fn couvre(&self, regle: Option<i64>, service: Option<&str>) -> bool {
        self.rule_id.is_none_or(|r| Some(r) == regle)
            && self.service.as_deref().is_none_or(|s| Some(s) == service)
    }
}

pub fn portee(regle: Option<i64>, service: Option<&str>) -> &'static str {
    match (regle, service) {
        (None, None) => "global",
        (Some(_), None) => "rule",
        (None, Some(_)) => "service",
        (Some(_), Some(_)) => "rule_service",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regle(v: Value) -> Result<DefinitionRegle, String> {
        let mut d: DefinitionRegle = serde_json::from_value(v).map_err(|e| e.to_string())?;
        d.valider()?;
        Ok(d)
    }

    #[test]
    fn regles_validees_selon_le_genre() {
        let d = regle(
            json!({"name": " Disque ", "kind": "disk", "threshold": 85, "channels": [2, 1, 2]}),
        )
        .unwrap();
        assert_eq!(
            (d.name.as_str(), d.channels.as_slice()),
            ("Disque", &[1, 2][..])
        );
        assert!(d.enabled && d.notify_resolved && d.severity == Severite::Avertissement);
        for faux in [
            json!({"name": "d", "kind": "disk"}),
            json!({"name": "d", "kind": "disk", "threshold": 0}),
            json!({"name": "d", "kind": "certificate", "threshold": 120}),
            json!({"name": "d", "kind": "service_down", "threshold": 3}),
            json!({"name": "d", "kind": "backup_failed", "for_s": 60}),
            json!({"name": "d", "kind": "memory", "threshold": 90, "service": "web"}),
            json!({"name": "", "kind": "quai_update"}),
            json!({"name": "d", "kind": "inconnu"}),
            json!({"name": "d", "kind": "probe_down", "for_s": 90_000}),
        ] {
            assert!(regle(faux.clone()).is_err(), "{faux}");
        }
        let d =
            regle(json!({"name": "s", "kind": "backup_failed", "notify_resolved": true})).unwrap();
        assert!(!d.notify_resolved);
    }

    #[test]
    fn canaux_valides_et_adresses_privees_refusees() {
        let s = |p: &[(&str, &str)]| -> BTreeMap<String, String> {
            p.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let c = |v: Value| v.as_object().unwrap().clone();
        let v = valider_canal(
            GenreCanal::Webhook,
            &c(json!({})),
            &s(&[("url", "https://hooks.exemple.fr/x?t=1")]),
            false,
        )
        .unwrap();
        assert_eq!(v.cible, "hooks.exemple.fr");
        for url in [
            "http://hooks.exemple.fr/x",
            "https://127.0.0.1/x",
            "https://10.0.0.2/x",
            "https://u:p@h.fr/",
        ] {
            assert!(
                valider_canal(
                    GenreCanal::Webhook,
                    &c(json!({})),
                    &s(&[("url", url)]),
                    false
                )
                .is_err(),
                "{url}"
            );
        }
        assert!(
            valider_canal(
                GenreCanal::Webhook,
                &c(json!({})),
                &s(&[("url", "http://127.0.0.1:9/x")]),
                true
            )
            .is_ok()
        );
        assert!(valider_canal(GenreCanal::Webhook, &c(json!({})), &s(&[]), false).is_err());
        assert!(
            valider_canal(
                GenreCanal::Discord,
                &c(json!({})),
                &s(&[("url", "https://exemple.fr/api/webhooks/1/a")]),
                false
            )
            .is_err()
        );
        assert!(
            valider_canal(
                GenreCanal::Discord,
                &c(json!({})),
                &s(&[("url", "https://discord.com/api/webhooks/1/a")]),
                false
            )
            .is_ok()
        );
        let n = valider_canal(
            GenreCanal::Ntfy,
            &c(json!({"topic": "quai-ops"})),
            &s(&[]),
            false,
        )
        .unwrap();
        assert_eq!(
            n.config,
            json!({"server": "https://ntfy.sh", "topic": "quai-ops"})
        );
        assert!(
            valider_canal(
                GenreCanal::Ntfy,
                &c(json!({"topic": "a b"})),
                &s(&[]),
                false
            )
            .is_err()
        );
        let m = valider_canal(
            GenreCanal::Courriel,
            &c(json!({"to": ["Ops@Exemple.fr"]})),
            &s(&[]),
            false,
        )
        .unwrap();
        assert_eq!(m.config, json!({"to": ["ops@exemple.fr"]}));
        assert!(
            valider_canal(
                GenreCanal::Courriel,
                &c(json!({"to": ["pas une adresse"]})),
                &s(&[]),
                false
            )
            .is_err()
        );
        assert!(
            valider_canal(GenreCanal::Courriel, &c(json!({"to": []})), &s(&[]), false).is_err()
        );
        let p = valider_canal(GenreCanal::EstompePush, &c(json!({})), &s(&[]), false).unwrap();
        assert_eq!(p.config, json!({"permission": "quai:read"}));
        assert!(
            valider_canal(
                GenreCanal::Webhook,
                &c(json!({"x": 1})),
                &s(&[("url", "https://h.fr/")]),
                false
            )
            .is_err()
        );
        assert!(
            valider_canal(
                GenreCanal::Ntfy,
                &c(json!({"topic": "t"})),
                &s(&[("url", "https://h.fr/")]),
                false
            )
            .is_err()
        );
    }

    #[test]
    fn secrets_fusionnes_sans_les_rendre() {
        let avant = BTreeMap::from([
            ("url".to_string(), "https://a.fr/".to_string()),
            ("secret".into(), "s".repeat(16)),
        ]);
        let saisis = json!({"secret": null}).as_object().unwrap().clone();
        let apres = fusionner_secrets(GenreCanal::Webhook, avant.clone(), &saisis).unwrap();
        assert_eq!(apres.keys().collect::<Vec<_>>(), ["url"]);
        let apres = fusionner_secrets(GenreCanal::Discord, avant, &Map::new()).unwrap();
        assert_eq!(apres.keys().collect::<Vec<_>>(), ["url"]);
    }

    #[test]
    fn silences_et_portees() {
        let s = Silence {
            id: 1,
            scope: "service",
            rule_id: None,
            service: Some("web".into()),
            jusqu_a: String::new(),
            fin: 0,
            reason: None,
            created_by: String::new(),
            created_at: String::new(),
            active: true,
        };
        assert!(s.couvre(Some(3), Some("web")));
        assert!(!s.couvre(Some(3), Some("api")));
        assert!(!s.couvre(Some(3), None));
        assert_eq!(portee(None, None), "global");
        assert_eq!(portee(Some(1), Some("web")), "rule_service");
    }
}
