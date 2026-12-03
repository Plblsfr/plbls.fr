use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::Serialize;

use super::{compose::ServiceCompose, interpolation::Valeurs};
use crate::coffre::{
    import::{analyser, suffixe_secret},
    modele::{COMMUN, Etat, Valeur},
    operations::Operation,
};

pub const PROJETS: [(&str, &str, &str); 9] = [
    (
        "security",
        "auth-gateway",
        include_str!("../../../../deploy/security/.env.example"),
    ),
    (
        "aegis",
        "aegis",
        include_str!("../../../../deploy/aegis/.env.example"),
    ),
    (
        "entracte",
        "entracte-api",
        include_str!("../../../../deploy/entracte/.env.example"),
    ),
    (
        "sillon",
        "sillon-api",
        include_str!("../../../../deploy/sillon/.env.example"),
    ),
    (
        "sablier",
        "sablier-api",
        include_str!("../../../../deploy/sablier/.env.example"),
    ),
    (
        "tirelire",
        "tirelire-api",
        include_str!("../../../../deploy/tirelire/.env.example"),
    ),
    (
        "griffon",
        "griffon-api",
        include_str!("../../../../deploy/griffon/.env.example"),
    ),
    (
        "regie",
        "regie-api",
        include_str!("../../../../deploy/regie/.env.example"),
    ),
    (
        "estompe",
        "estompe-api",
        include_str!("../../../../deploy/estompe/.env.example"),
    ),
];

const COMMUNES: &str = include_str!("../../../../deploy/.env.example");
const IMAGE: &str = include_str!("../../../../plbls.env");

pub const LECTEURS_EN_PLUS: [(&str, &str); 4] = [
    ("ENTRACTE_SERVICE_TOKEN", "estompe-api"),
    ("SILLON_SERVICE_TOKEN", "estompe-api"),
    ("SABLIER_ESTOMPE_TOKEN", "estompe-api"),
    ("QUAI_ESTOMPE_TOKEN", "estompe-api"),
];

pub const PREFIXE_AEGIS: &str = "AEGIS_TOKEN_";

pub struct Catalogue {
    pub communes: BTreeMap<String, bool>,
    pub projets: BTreeMap<String, Vec<(&'static str, bool)>>,
    pub image: BTreeMap<String, String>,
}

fn reference_vault(v: &str) -> bool {
    v.contains("${{")
}

pub fn catalogue() -> &'static Catalogue {
    static C: OnceLock<Catalogue> = OnceLock::new();
    C.get_or_init(|| {
        let cles = |t: &str| {
            analyser(t)
                .lignes
                .into_iter()
                .map(|l| (l.cle, reference_vault(l.valeur.texte())))
                .collect::<Vec<_>>()
        };
        let mut projets: BTreeMap<String, Vec<(&'static str, bool)>> = BTreeMap::new();
        for (_, service, texte) in PROJETS {
            for (k, r) in cles(texte) {
                projets.entry(k).or_default().push((service, r));
            }
        }
        Catalogue {
            communes: cles(COMMUNES).into_iter().collect(),
            projets,
            image: analyser(IMAGE)
                .lignes
                .into_iter()
                .map(|l| (l.cle, l.valeur.texte().to_string()))
                .collect(),
        }
    })
}

pub fn secret_detecte(k: &str) -> Option<&'static str> {
    if let Some(s) = suffixe_secret(k) {
        return Some(s);
    }
    let c = catalogue();
    let vault = c.communes.get(k).copied().unwrap_or(false)
        || c.projets.get(k).is_some_and(|l| l.iter().any(|(_, r)| *r));
    vault.then_some("vault")
}

pub fn est_secret(k: &str) -> bool {
    secret_detecte(k).is_some()
}

fn connue(k: &str) -> bool {
    let c = catalogue();
    c.communes.contains_key(k) || c.projets.contains_key(k) || c.image.contains_key(k)
}

pub fn valeurs_interpolation(
    colle: &BTreeMap<String, Valeur>,
    conteneurs: &BTreeMap<String, Vec<(String, String)>>,
) -> Valeurs {
    let mut v: Valeurs = colle
        .iter()
        .filter(|(_, x)| !reference_vault(x.texte()))
        .map(|(k, x)| (k.clone(), x.texte().to_string()))
        .collect();
    for env in conteneurs.values() {
        for (k, x) in env {
            v.entry(k.clone()).or_insert_with(|| x.clone());
        }
    }
    v
}

#[derive(Clone, Debug, Serialize)]
pub struct Variable {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    pub readers: Vec<String>,
    pub secret: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_detected: Option<&'static str>,
    pub source: &'static str,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub differs: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inherit: Vec<String>,
    pub default_decision: String,
    #[serde(skip)]
    pub valeur: Option<Valeur>,
}

pub struct Attribution {
    pub variables: Vec<Variable>,
    pub inconnues: BTreeMap<String, Vec<String>>,
}

pub struct Entrees<'a> {
    pub services: &'a [ServiceCompose],
    pub resolues: &'a BTreeSet<String>,
    pub colle: &'a BTreeMap<String, Valeur>,
    pub conteneurs: &'a BTreeMap<String, Vec<(String, String)>>,
    pub etat: &'a Etat,
    pub avant: &'a Etat,
}

fn ajouter(v: &mut Vec<String>, s: &str) {
    if !v.iter().any(|x| x == s) {
        v.push(s.to_string());
    }
}

pub fn attribuer(e: &Entrees) -> Attribution {
    let c = catalogue();
    let reference = |k: &str| e.services.iter().any(|s| s.references.contains(k));
    let mut cles: BTreeSet<String> = e.colle.keys().cloned().collect();
    let mut inconnues: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in e.services {
        cles.extend(s.references.iter().cloned());
        for (k, _) in e.conteneurs.get(&s.nom_compose).into_iter().flatten() {
            if s.cles_env.contains(k) {
                continue;
            }
            if connue(k) || reference(k) || e.resolues.contains(k) || e.colle.contains_key(k) {
                cles.insert(k.clone());
            } else {
                inconnues.entry(s.nom.clone()).or_default().push(k.clone());
            }
        }
    }
    let env_file: Vec<String> = e
        .services
        .iter()
        .filter(|s| s.env_file)
        .map(|s| s.nom.clone())
        .collect();
    let par_compose: BTreeMap<&str, &str> = e
        .services
        .iter()
        .map(|s| (s.nom_compose.as_str(), s.nom.as_str()))
        .collect();
    let mut variables = vec![];
    for k in cles {
        let mut notes = vec![];
        let mut valeurs_conteneurs: Vec<&str> = vec![];
        for s in e.services {
            if s.cles_env.contains(&k) {
                continue;
            }
            if let Some((_, x)) = e
                .conteneurs
                .get(&s.nom_compose)
                .and_then(|env| env.iter().find(|(c, _)| *c == k))
                && !valeurs_conteneurs.contains(&x.as_str())
            {
                valeurs_conteneurs.push(x);
            }
        }
        if valeurs_conteneurs.len() > 1 {
            notes.push(
                "valeurs différentes d'un conteneur à l'autre : celle du premier est retenue"
                    .to_string(),
            );
        }
        let du_conteneur = valeurs_conteneurs.first().map(|x| Valeur::from(*x));
        let colle = e.colle.get(&k);
        let mut reason = None;
        let mut differs = false;
        let (valeur, source) = match (colle, du_conteneur) {
            (Some(p), Some(c)) if !reference_vault(p.texte()) => {
                differs = p != &c;
                if differs {
                    notes.push("valeur du .env différente de celle du conteneur en cours : celle du .env est retenue".into());
                }
                (Some(p.clone()), "env")
            }
            (Some(p), None) if !reference_vault(p.texte()) => (Some(p.clone()), "env"),
            (Some(_), Some(c)) => {
                notes.push(
                    "référence ${{vault.…}} du .env : valeur du conteneur en cours retenue".into(),
                );
                (Some(c), "containers")
            }
            (Some(_), None) => {
                reason = Some("reference");
                (None, "env")
            }
            (None, Some(c)) => (Some(c), "containers"),
            (None, None) => (None, "none"),
        };
        let mut lecteurs: Vec<String> = vec![];
        for s in e.services {
            if s.references.contains(&k) {
                ajouter(&mut lecteurs, &s.nom);
            }
        }
        let refs_compose = !lecteurs.is_empty();
        for (svc, _) in c.projets.get(&k).into_iter().flatten() {
            if let Some(n) = par_compose.get(svc) {
                ajouter(&mut lecteurs, n);
            }
        }
        for (cle, svc) in LECTEURS_EN_PLUS {
            if cle == k
                && let Some(n) = par_compose.get(svc)
            {
                ajouter(&mut lecteurs, n);
            }
        }
        if k.starts_with(PREFIXE_AEGIS)
            && let Some(n) = par_compose.get("aegis")
        {
            ajouter(&mut lecteurs, n);
        }
        if c.communes.contains_key(&k) && !e.resolues.contains(&k) {
            for s in &env_file {
                ajouter(&mut lecteurs, s);
            }
        }
        let mut v = Variable {
            key: k.clone(),
            scope: None,
            readers: lecteurs.clone(),
            secret: false,
            secret_detected: secret_detecte(&k),
            source,
            status: "to_decide",
            reason,
            notes,
            value: None,
            differs,
            candidates: vec![],
            inherit: vec![],
            default_decision: "skip".into(),
            valeur: valeur.clone(),
        };
        v.scope = match lecteurs.len() {
            0 => None,
            1 => Some(lecteurs[0].clone()),
            _ => Some(COMMUN.to_string()),
        };
        let image = c.image.get(&k);
        if v.reason.is_none() {
            if lecteurs.is_empty() && e.resolues.contains(&k) {
                v.status = "ignored";
                v.reason = Some("compose_only");
            } else if !refs_compose
                && let (Some(i), Some(x)) = (image, &valeur)
                && i == x.texte()
            {
                v.status = "ignored";
                v.reason = Some("in_image");
            } else if valeur.is_none() {
                v.reason = Some("missing_value");
            } else if lecteurs.is_empty() {
                v.reason = Some("unknown");
                v.candidates = env_file.clone();
                if image.is_some() {
                    v.notes.push("remplace la valeur de plbls.env (dans les images) pour les services qui la lisent".into());
                }
            }
        }
        if v.reason.is_none()
            && let (Some(scope), Some(x)) = (v.scope.clone(), &valeur)
        {
            let existante = e.etat.entree(&scope, &k);
            v.secret = existante.map_or(v.secret_detected.is_some(), |x| x.secret);
            v.status = match existante {
                None => "new",
                Some(x2) if &x2.valeur == x => "same",
                Some(_) => "changed",
            };
            if scope == COMMUN {
                v.inherit = lecteurs
                    .iter()
                    .filter(|s| !e.etat.herite(s, &k))
                    .cloned()
                    .collect();
                if v.status == "same" && !v.inherit.is_empty() {
                    v.status = "changed";
                    v.reason = Some("inherit");
                }
                for s in &lecteurs {
                    if e.etat.entree(s, &k).is_some() {
                        v.notes.push(format!(
                            "{s} a sa propre valeur de {k}, qui l'emporte sur commun"
                        ));
                    }
                }
            }
            if matches!(v.status, "new" | "changed") {
                v.default_decision = scope.clone();
            }
        } else {
            v.secret = v.secret_detected.is_some()
                || std::iter::once(COMMUN)
                    .chain(lecteurs.iter().map(String::as_str))
                    .any(|p| e.etat.entree(p, &k).is_some_and(|x| x.secret));
        }
        let etait_secret = [COMMUN.to_string()]
            .iter()
            .chain(v.scope.iter())
            .chain(lecteurs.iter())
            .any(|p| e.avant.entree(p, &k).is_some_and(|x| x.secret));
        if !v.secret && !etait_secret {
            v.value = valeur.map(|x| x.texte().to_string());
        }
        variables.push(v);
    }
    Attribution {
        variables,
        inconnues,
    }
}

pub fn operations(
    v: &Variable,
    choix: &str,
    disponibles: &BTreeSet<String>,
    etat: &Etat,
) -> Result<Vec<Operation>, String> {
    if choix == "skip" {
        return Ok(vec![]);
    }
    let Some(valeur) = &v.valeur else {
        return Err(format!(
            "{} : aucune valeur (référence ou variable absente), la saisir dans le brouillon",
            v.key
        ));
    };
    let poser = |portee: &str| -> Option<Operation> {
        let existante = etat.entree(portee, &v.key);
        if existante.is_some_and(|x| &x.valeur == valeur) {
            return None;
        }
        Some(Operation::Set {
            scope: portee.to_string(),
            key: v.key.clone(),
            value: Some(valeur.clone()),
            secret: existante.is_none().then_some(v.secret),
            description: None,
            injection: None,
        })
    };
    if choix == COMMUN {
        let lecteurs = if v.readers.is_empty() {
            &v.candidates
        } else {
            &v.readers
        };
        let mut ops: Vec<Operation> = poser(COMMUN).into_iter().collect();
        for s in lecteurs {
            if disponibles.contains(s) && !etat.herite(s, &v.key) {
                ops.push(Operation::Inherit {
                    scope: s.clone(),
                    key: v.key.clone(),
                });
            }
        }
        return Ok(ops);
    }
    if !disponibles.contains(choix) {
        return Err(format!(
            "{} : portée {choix} inconnue (ni commun, ni service existant ou créé)",
            v.key
        ));
    }
    Ok(poser(choix).into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_embarque() {
        let c = catalogue();
        assert!(c.communes.contains_key("REDIS_PASSWORD"));
        assert!(c.communes["DATABASE_PASSWORD"]);
        assert!(!c.communes["GATEWAY_TAG"]);
        assert_eq!(c.projets["LIVEKIT_API_SECRET"], [("estompe-api", true)]);
        assert_eq!(
            c.projets["GATEWAY__OIDC__CLIENT_SECRET"][0].0,
            "auth-gateway"
        );
        assert!(c.image.contains_key("DATABASE_URL"));
        assert_eq!(secret_detecte("TIRELIRE_CHIFFREMENT_CLE"), Some("vault"));
        assert_eq!(secret_detecte("GIPHY_API_KEY"), Some("_KEY"));
        assert_eq!(secret_detecte("GATEWAY_TAG"), None);
        assert_eq!(secret_detecte("MEDIAS_NETWORK"), None);
    }
}
