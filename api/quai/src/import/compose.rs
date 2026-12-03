use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use super::interpolation::{Valeurs, garder, resoudre};
use crate::{
    moteur::{Labels, Redemarrage},
    services::{
        Condition, Definition, Dependance, FichierService, HealthcheckService, MODE_FICHIER,
        Origine, PortService, Strategie, VolumeService, nom_valide,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Remarque {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct ServiceCompose {
    pub nom_compose: String,
    pub nom: String,
    pub definition: Option<Definition>,
    pub erreurs: Vec<String>,
    pub env_file: bool,
    pub references: BTreeSet<String>,
    pub manquantes: BTreeSet<String>,
    pub cles_env: BTreeSet<String>,
    pub labels: Labels,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ressource {
    pub name: String,
    pub docker_name: String,
    pub external: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    pub services: Vec<String>,
}

#[derive(Debug)]
pub struct Import {
    pub projet: String,
    pub services: Vec<ServiceCompose>,
    pub reseaux: Vec<Ressource>,
    pub volumes: Vec<Ressource>,
    pub resolues: BTreeSet<String>,
    pub avertissements: Vec<Remarque>,
    pub notes: Vec<Remarque>,
}

pub struct Brut {
    racine: Map<String, Value>,
    pub nom: Option<String>,
}

pub fn lire_yaml(texte: &str) -> Result<Brut, String> {
    let mut y: serde_norway::Value =
        serde_norway::from_str(texte).map_err(|e| format!("compose : YAML illisible : {e}"))?;
    y.apply_merge()
        .map_err(|e| format!("compose : clé de fusion « << » invalide : {e}"))?;
    let racine = match serde_json::to_value(y) {
        Ok(Value::Object(m)) => m,
        Ok(_) => return Err("compose : objet YAML attendu à la racine".into()),
        Err(e) => return Err(format!("compose : {e}")),
    };
    if !racine.get("services").is_some_and(Value::is_object) {
        return Err("compose : section services absente".into());
    }
    let nom = racine.get("name").and_then(scalaire);
    Ok(Brut { racine, nom })
}

impl Brut {
    pub fn services(&self) -> Vec<String> {
        self.racine["services"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }
}

pub fn projet_valide(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 64
        && p.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && p.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

pub fn prefixe_valide(p: &str) -> bool {
    p.len() <= 24
        && p.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !p.starts_with('-')
}

fn scalaire(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn vrai(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    }
}

pub fn nom_quai(prefixe: &str, nom_compose: &str) -> String {
    let n: String = nom_compose
        .to_ascii_lowercase()
        .chars()
        .map(|c| if matches!(c, '_' | '.') { '-' } else { c })
        .collect();
    format!("{prefixe}{n}")
}

pub fn decouper_image(reference: &str) -> (String, String, Option<String>) {
    let (sans_digest, digest) = match reference.split_once('@') {
        Some((a, d)) => (a, Some(d.to_string())),
        None => (reference, None),
    };
    let dernier = sans_digest.rfind('/').map_or(0, |i| i + 1);
    match sans_digest[dernier..].rfind(':') {
        Some(i) => (
            sans_digest[..dernier + i].to_string(),
            sans_digest[dernier + i + 1..].to_string(),
            digest,
        ),
        None => (sans_digest.to_string(), "latest".into(), digest),
    }
}

pub fn duree_s(t: &str) -> Result<f64, String> {
    let erreur = || format!("durée invalide « {t} » (10s, 1m30s, 500ms…)");
    let mut total = 0.0;
    let mut reste = t.trim();
    if reste.is_empty() {
        return Err(erreur());
    }
    while !reste.is_empty() {
        let fin = reste
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .ok_or_else(erreur)?;
        let n: f64 = reste[..fin].parse().map_err(|_| erreur())?;
        reste = &reste[fin..];
        let unite = ["ns", "us", "µs", "ms", "s", "m", "h"]
            .into_iter()
            .filter(|u| reste.starts_with(u))
            .max_by_key(|u| u.len())
            .ok_or_else(erreur)?;
        total += n * match unite {
            "ns" => 1e-9,
            "us" | "µs" => 1e-6,
            "ms" => 1e-3,
            "s" => 1.0,
            "m" => 60.0,
            _ => 3600.0,
        };
        reste = &reste[unite.len()..];
    }
    Ok(total)
}

pub fn mots(t: &str) -> Result<Vec<String>, String> {
    let mut sortie = vec![];
    let mut courant: Option<String> = None;
    let mut c = t.chars();
    while let Some(x) = c.next() {
        match x {
            ' ' | '\t' | '\n' => {
                if let Some(m) = courant.take() {
                    sortie.push(m);
                }
            }
            '\'' => {
                let m = courant.get_or_insert_with(String::new);
                loop {
                    match c.next() {
                        Some('\'') => break,
                        Some(y) => m.push(y),
                        None => return Err("guillemet simple non fermé".into()),
                    }
                }
            }
            '"' => {
                let m = courant.get_or_insert_with(String::new);
                loop {
                    match c.next() {
                        Some('"') => break,
                        Some('\\') => match c.next() {
                            Some(y @ ('"' | '\\' | '$' | '`')) => m.push(y),
                            Some(y) => {
                                m.push('\\');
                                m.push(y);
                            }
                            None => return Err("guillemet double non fermé".into()),
                        },
                        Some(y) => m.push(y),
                        None => return Err("guillemet double non fermé".into()),
                    }
                }
            }
            '\\' => {
                if let Some(y) = c.next() {
                    courant.get_or_insert_with(String::new).push(y);
                }
            }
            y => courant.get_or_insert_with(String::new).push(y),
        }
    }
    sortie.extend(courant);
    Ok(sortie)
}

const CHAMPS_IGNORES: [&str; 1] = ["expose"];

const CHAMPS_LUS: [&str; 22] = [
    "image",
    "command",
    "environment",
    "env_file",
    "volumes",
    "networks",
    "ports",
    "healthcheck",
    "restart",
    "stop_grace_period",
    "cap_drop",
    "cap_add",
    "security_opt",
    "read_only",
    "tmpfs",
    "user",
    "configs",
    "depends_on",
    "labels",
    "expose",
    "secrets",
    "entrypoint",
];

struct Contexte<'a> {
    racine: &'a Map<String, Value>,
    projet: String,
    prefixe: &'a str,
    valeurs: &'a Valeurs,
    secret: &'a dyn Fn(&str) -> bool,
    resolues: BTreeSet<String>,
    avertissements: Vec<Remarque>,
    notes: Vec<Remarque>,
    reseaux: BTreeMap<String, Ressource>,
    volumes: BTreeMap<String, Ressource>,
    noms: BTreeMap<String, String>,
}

struct EnCours {
    s: ServiceCompose,
}

impl EnCours {
    fn erreur(&mut self, m: impl Into<String>) {
        self.s.erreurs.push(m.into());
    }
}

impl Contexte<'_> {
    fn avertir(&mut self, service: Option<&str>, champ: &str, message: impl Into<String>) {
        self.avertissements.push(Remarque {
            service: service.map(str::to_string),
            field: Some(champ.into()),
            message: message.into(),
        });
    }

    fn noter(&mut self, service: Option<&str>, champ: &str, message: impl Into<String>) {
        self.notes.push(Remarque {
            service: service.map(str::to_string),
            field: Some(champ.into()),
            message: message.into(),
        });
    }

    fn res(&mut self, e: &mut EnCours, champ: &str, t: &str) -> Option<String> {
        match resoudre(t, self.valeurs) {
            Ok(r) => {
                let secretes: Vec<&String> =
                    r.utilisees.iter().filter(|k| (self.secret)(k)).collect();
                if !secretes.is_empty() {
                    e.erreur(format!(
                        "{champ} : variable secrète {} interpolée hors de command et environment (Quai ne l'interpole pas ailleurs, sa valeur entrerait dans la définition)",
                        secretes.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", ")
                    ));
                    return None;
                }
                for m in &r.manquantes {
                    self.avertir(
                        Some(&e.s.nom_compose),
                        champ,
                        format!("variable {m} absente : remplacée par une chaîne vide"),
                    );
                }
                self.resolues.extend(r.utilisees);
                Some(r.texte)
            }
            Err(m) => {
                e.erreur(format!("{champ} : {m}"));
                None
            }
        }
    }

    fn res_global(&mut self, champ: &str, t: &str) -> Result<String, String> {
        let r = resoudre(t, self.valeurs).map_err(|m| format!("{champ} : {m}"))?;
        self.resolues.extend(r.utilisees);
        Ok(r.texte)
    }

    fn garder(&mut self, e: &mut EnCours, champ: &str, t: &str) -> Option<String> {
        match garder(t, self.valeurs) {
            Ok(g) => {
                for d in &g.defauts {
                    self.noter(
                        Some(&e.s.nom_compose),
                        champ,
                        format!("{d} sans valeur : défaut du compose écrit dans la définition"),
                    );
                }
                self.resolues.extend(g.defauts);
                e.s.references.extend(g.references);
                e.s.manquantes.extend(g.manquantes);
                Some(g.texte)
            }
            Err(m) => {
                e.erreur(format!("{champ} : {m}"));
                None
            }
        }
    }

    fn reseau(&mut self, e: &mut EnCours, cle: &str) -> Option<(String, bool)> {
        if let Some(r) = self.reseaux.get_mut(cle) {
            if !r.services.contains(&e.s.nom) {
                r.services.push(e.s.nom.clone());
            }
            return Some((r.docker_name.clone(), r.internal));
        }
        let decl = self
            .racine
            .get("networks")
            .and_then(|n| n.get(cle))
            .cloned();
        if decl.is_none() && cle != "default" {
            self.avertir(
                Some(&e.s.nom_compose),
                "networks",
                format!("réseau {cle} absent de la section networks"),
            );
        }
        let decl = decl.unwrap_or(Value::Null);
        let externe = match decl.get("external") {
            Some(Value::Object(o)) => {
                if let Some(n) = o.get("name").and_then(scalaire) {
                    return self.nommer_reseau(e, cle, &n, true, false);
                }
                true
            }
            v => vrai(v),
        };
        let interne = vrai(decl.get("internal"));
        let nom = match decl.get("name").and_then(scalaire) {
            Some(n) => n,
            None if externe => cle.to_string(),
            None => format!("{}_{cle}", self.projet),
        };
        self.nommer_reseau(e, cle, &nom, externe, interne)
    }

    fn nommer_reseau(
        &mut self,
        e: &mut EnCours,
        cle: &str,
        nom: &str,
        externe: bool,
        interne: bool,
    ) -> Option<(String, bool)> {
        let nom = match self.res_global(&format!("networks.{cle}.name"), nom) {
            Ok(n) if !n.is_empty() => n,
            Ok(_) => {
                e.erreur(format!("networks : nom du réseau {cle} vide"));
                return None;
            }
            Err(m) => {
                e.erreur(m);
                return None;
            }
        };
        self.reseaux.insert(
            cle.to_string(),
            Ressource {
                name: cle.into(),
                docker_name: nom.clone(),
                external: externe,
                internal: interne,
                services: vec![e.s.nom.clone()],
            },
        );
        Some((nom, interne))
    }

    fn volume(&mut self, e: &mut EnCours, cle: &str) -> Option<String> {
        if let Some(v) = self.volumes.get_mut(cle) {
            if !v.services.contains(&e.s.nom) {
                v.services.push(e.s.nom.clone());
            }
            return Some(v.docker_name.clone());
        }
        let decl = self.racine.get("volumes").and_then(|n| n.get(cle)).cloned();
        if decl.is_none() {
            self.avertir(
                Some(&e.s.nom_compose),
                "volumes",
                format!("volume {cle} absent de la section volumes"),
            );
        }
        let decl = decl.unwrap_or(Value::Null);
        let externe = match decl.get("external") {
            Some(Value::Object(_)) => true,
            v => vrai(v),
        };
        let nom = decl
            .get("name")
            .or_else(|| decl.get("external").and_then(|x| x.get("name")))
            .and_then(scalaire)
            .unwrap_or_else(|| {
                if externe {
                    cle.to_string()
                } else {
                    format!("{}_{cle}", self.projet)
                }
            });
        let nom = match self.res_global(&format!("volumes.{cle}.name"), &nom) {
            Ok(n) => n,
            Err(m) => {
                e.erreur(m);
                return None;
            }
        };
        self.volumes.insert(
            cle.to_string(),
            Ressource {
                name: cle.into(),
                docker_name: nom.clone(),
                external: externe,
                internal: false,
                services: vec![e.s.nom.clone()],
            },
        );
        Some(nom)
    }

    fn liste(&mut self, e: &mut EnCours, champ: &str, v: &Value) -> Vec<String> {
        match v {
            Value::Array(a) => a
                .iter()
                .filter_map(|x| match scalaire(x) {
                    Some(s) => Some(s),
                    None => {
                        e.erreur(format!("{champ} : liste de textes attendue"));
                        None
                    }
                })
                .collect(),
            Value::Null => vec![],
            x => match scalaire(x) {
                Some(s) => vec![s],
                None => {
                    e.erreur(format!("{champ} : texte ou liste attendu"));
                    vec![]
                }
            },
        }
    }

    fn service(&mut self, nom_compose: &str, v: &Value) -> ServiceCompose {
        let mut e = EnCours {
            s: ServiceCompose {
                nom_compose: nom_compose.into(),
                nom: self.noms[nom_compose].clone(),
                definition: None,
                erreurs: vec![],
                env_file: false,
                references: BTreeSet::new(),
                manquantes: BTreeSet::new(),
                cles_env: BTreeSet::new(),
                labels: Labels::new(),
            },
        };
        let s = nom_compose;
        let Some(m) = v.as_object() else {
            e.erreur("objet attendu");
            return e.s;
        };
        if !nom_valide(&e.s.nom) {
            e.erreur(format!(
                "nom Quai « {} » invalide (1 à 48 caractères a-z, 0-9, « - » ; « commun » réservé) : choisir un prefix",
                e.s.nom
            ));
        } else if e.s.nom != format!("{}{nom_compose}", self.prefixe) {
            self.noter(Some(s), "name", format!("service Quai {}", e.s.nom));
        }
        for k in m.keys() {
            if k.starts_with("x-") || CHAMPS_LUS.contains(&k.as_str()) {
                continue;
            }
            self.avertir(Some(s), k, format!("champ {k} non pris en charge : ignoré"));
        }
        for k in CHAMPS_IGNORES {
            if m.contains_key(k) {
                self.noter(
                    Some(s),
                    k,
                    "ignoré : sur un réseau Docker, tous les ports d'un conteneur sont joignables",
                );
            }
        }
        if m.contains_key("entrypoint") {
            self.avertir(
                Some(s),
                "entrypoint",
                "entrypoint non pris en charge : le conteneur gardera celui de l'image",
            );
        }
        if m.contains_key("secrets") {
            self.avertir(
                Some(s),
                "secrets",
                "secrets Compose non repris : les mettre dans le coffre du service (injection file)",
            );
        }
        let image = match m.get("image").and_then(scalaire) {
            Some(i) => self.res(&mut e, "image", &i),
            None => {
                e.erreur("image absente (build non pris en charge)");
                None
            }
        };
        let (image, tag) = match image {
            Some(i) => {
                let (image, tag, digest) = decouper_image(&i);
                if let Some(d) = digest {
                    self.noter(
                        Some(s),
                        "image",
                        format!(
                            "digest {d} non repris : la définition porte le tag {tag}, chaque déploiement épingle le digest qu'il tire"
                        ),
                    );
                }
                (image, tag)
            }
            None => (String::new(), String::new()),
        };
        let commande = match m.get("command") {
            None | Some(Value::Null) => None,
            Some(Value::String(t)) => match mots(t) {
                Ok(a) => Some(a),
                Err(x) => {
                    e.erreur(format!("command : {x}"));
                    None
                }
            },
            Some(v) => Some(self.liste(&mut e, "command", v)),
        };
        let commande = commande.map(|a| {
            a.iter()
                .filter_map(|x| self.garder(&mut e, "command", x))
                .collect::<Vec<_>>()
        });
        let mut variables = BTreeMap::new();
        let mut env = vec![];
        match m.get("environment") {
            Some(Value::Object(o)) => {
                for (k, v) in o {
                    env.push((k.clone(), scalaire(v)));
                }
            }
            Some(Value::Array(a)) => {
                for x in a {
                    let t = scalaire(x).unwrap_or_default();
                    match t.split_once('=') {
                        Some((k, v)) => env.push((k.to_string(), Some(v.to_string()))),
                        None => env.push((t, None)),
                    }
                }
            }
            None | Some(Value::Null) => {}
            Some(_) => e.erreur("environment : objet ou liste attendu"),
        }
        for (k, v) in env {
            e.s.cles_env.insert(k.clone());
            match v {
                Some(v) => {
                    if let Some(t) = self.garder(&mut e, &format!("environment.{k}"), &v) {
                        variables.insert(k, t);
                    }
                }
                None if self.valeurs.contains_key(&k) => {
                    e.s.references.insert(k.clone());
                    variables.insert(k.clone(), format!("${{{k}}}"));
                }
                None => self.avertir(
                    Some(s),
                    &format!("environment.{k}"),
                    format!("{k} sans valeur ni variable du même nom : ignorée"),
                ),
            }
        }
        if let Some(f) = m.get("env_file") {
            let fichiers: Vec<String> = match f {
                Value::Array(a) => a
                    .iter()
                    .filter_map(|x| scalaire(x).or_else(|| x.get("path").and_then(scalaire)))
                    .collect(),
                Value::Object(o) => o.get("path").and_then(scalaire).into_iter().collect(),
                x => scalaire(x).into_iter().collect(),
            };
            for chemin in fichiers {
                if matches!(chemin.as_str(), ".env" | "./.env") {
                    e.s.env_file = true;
                } else {
                    self.avertir(
                        Some(s),
                        "env_file",
                        format!("env_file {chemin} non lu : seul le .env de la stack est repris (variables collées)"),
                    );
                }
            }
        }
        let mut tmpfs: Vec<String> = vec![];
        let mut volumes = vec![];
        if let Some(v) = m.get("volumes") {
            let liste = match v {
                Value::Array(a) => a.clone(),
                _ => {
                    e.erreur("volumes : liste attendue");
                    vec![]
                }
            };
            for x in &liste {
                if let Some(v) = self.montage(&mut e, x, &mut tmpfs) {
                    volumes.push(v);
                }
            }
        }
        if let Some(t) = m.get("tmpfs") {
            for x in self.liste(&mut e, "tmpfs", t) {
                if let Some(r) = self.res(&mut e, "tmpfs", &x) {
                    tmpfs.push(r);
                }
            }
        }
        let mut reseaux: Vec<(String, bool, bool)> = vec![];
        let cles: Vec<(String, Option<Map<String, Value>>)> = match m.get("networks") {
            None | Some(Value::Null) => vec![("default".into(), None)],
            Some(Value::Array(a)) => a.iter().filter_map(scalaire).map(|k| (k, None)).collect(),
            Some(Value::Object(o)) => o
                .iter()
                .map(|(k, v)| (k.clone(), v.as_object().cloned()))
                .collect(),
            Some(_) => {
                e.erreur("networks : liste ou objet attendu");
                vec![]
            }
        };
        for (cle, options) in cles {
            if let Some(o) = options.filter(|o| !o.is_empty()) {
                self.avertir(
                    Some(s),
                    &format!("networks.{cle}"),
                    format!(
                        "options du réseau non reprises ({}) : Quai donne l'alias {} sur chaque réseau",
                        o.keys().cloned().collect::<Vec<_>>().join(", "),
                        e.s.nom
                    ),
                );
            }
            if let Some((nom, interne)) = self.reseau(&mut e, &cle) {
                reseaux.push((nom, interne, cle == "default"));
            }
        }
        reseaux.sort_by_key(|(_, interne, defaut)| (*interne, !*defaut));
        let mut ports = vec![];
        if let Some(p) = m.get("ports") {
            for x in p.as_array().cloned().unwrap_or_default() {
                if let Some(port) = self.port(&mut e, &x) {
                    ports.push(port);
                }
            }
        }
        let healthcheck = match m.get("healthcheck") {
            Some(h) => self.healthcheck(&mut e, h),
            None => None,
        };
        let redemarrage = match m.get("restart").and_then(scalaire) {
            None => {
                self.noter(Some(s), "restart", "absent : « no », comme Compose");
                Redemarrage::Jamais
            }
            Some(r) => {
                let (base, max) = r.split_once(':').unwrap_or((&r, ""));
                if !max.is_empty() {
                    self.avertir(
                        Some(s),
                        "restart",
                        format!("nombre d'essais {max} non repris"),
                    );
                }
                Redemarrage::lire(base).unwrap_or_else(|| {
                    e.erreur(format!("restart : valeur inconnue ({r})"));
                    Redemarrage::Jamais
                })
            }
        };
        let delai_arret_s = match m.get("stop_grace_period").and_then(scalaire) {
            None => 10,
            Some(t) => match duree_s(&t) {
                Ok(d) => self.secondes(Some(s), "stop_grace_period", d, 0),
                Err(x) => {
                    e.erreur(format!("stop_grace_period : {x}"));
                    10
                }
            },
        };
        let mut cap_drop = vec![];
        let mut cap_add = vec![];
        for (champ, cible) in [("cap_drop", &mut cap_drop), ("cap_add", &mut cap_add)] {
            if let Some(v) = m.get(champ) {
                *cible = self.liste(&mut e, champ, v);
            }
        }
        let mut sans_nouveaux_privileges = false;
        if let Some(v) = m.get("security_opt") {
            for o in self.liste(&mut e, "security_opt", v) {
                match o.as_str() {
                    "no-new-privileges" | "no-new-privileges:true" | "no-new-privileges=true" => {
                        sans_nouveaux_privileges = true
                    }
                    "no-new-privileges:false" => {}
                    autre => self.avertir(
                        Some(s),
                        "security_opt",
                        format!("option {autre} non prise en charge"),
                    ),
                }
            }
        }
        let utilisateur = match m.get("user").and_then(scalaire) {
            Some(u) => self.res(&mut e, "user", &u),
            None => None,
        };
        let fichiers = match m.get("configs") {
            Some(c) => self.configs(&mut e, c),
            None => vec![],
        };
        let mut dependances = vec![];
        match m.get("depends_on") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) => {
                for d in a.iter().filter_map(scalaire) {
                    dependances.push((d, Condition::Demarre));
                }
            }
            Some(Value::Object(o)) => {
                for (d, opt) in o {
                    let condition = match opt.get("condition").and_then(scalaire).as_deref() {
                        None | Some("service_started") => Condition::Demarre,
                        Some("service_healthy") => Condition::Sain,
                        Some(autre) => {
                            self.avertir(
                                Some(s),
                                "depends_on",
                                format!("{d} : condition {autre} non prise en charge, « started » retenue"),
                            );
                            Condition::Demarre
                        }
                    };
                    if let Some(o) = opt.as_object() {
                        let autres: Vec<&String> =
                            o.keys().filter(|k| k.as_str() != "condition").collect();
                        if !autres.is_empty() {
                            self.avertir(
                                Some(s),
                                "depends_on",
                                format!(
                                    "{d} : options non reprises ({})",
                                    autres
                                        .iter()
                                        .map(|k| k.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                ),
                            );
                        }
                    }
                    dependances.push((d.clone(), condition));
                }
            }
            Some(_) => e.erreur("depends_on : liste ou objet attendu"),
        }
        let dependances: Vec<Dependance> = dependances
            .into_iter()
            .filter_map(|(d, condition)| match self.noms.get(&d) {
                Some(n) => Some(Dependance {
                    service: n.clone(),
                    condition,
                }),
                None => {
                    self.avertir(
                        Some(s),
                        "depends_on",
                        format!("service {d} absent du compose"),
                    );
                    None
                }
            })
            .collect();
        if let Some(l) = m.get("labels") {
            let paires: Vec<(String, String)> = match l {
                Value::Object(o) => o
                    .iter()
                    .map(|(k, v)| (k.clone(), scalaire(v).unwrap_or_default()))
                    .collect(),
                Value::Array(a) => a
                    .iter()
                    .filter_map(scalaire)
                    .map(|x| match x.split_once('=') {
                        Some((k, v)) => (k.to_string(), v.to_string()),
                        None => (x, String::new()),
                    })
                    .collect(),
                _ => vec![],
            };
            let mut autres = vec![];
            for (k, v) in paires {
                if k.starts_with("traefik.") {
                    if let Some(v) = self.res(&mut e, &format!("labels.{k}"), &v) {
                        e.s.labels.insert(k, v);
                    }
                } else if !k.starts_with("com.docker.compose.") {
                    autres.push(k);
                }
            }
            if !autres.is_empty() {
                self.avertir(
                    Some(s),
                    "labels",
                    format!("labels non repris : {}", autres.join(", ")),
                );
            }
        }
        let d = Definition {
            image,
            tag,
            commande,
            variables,
            volumes,
            reseaux: reseaux.into_iter().map(|(n, _, _)| n).collect(),
            ports,
            healthcheck,
            strategie: Strategie::Recreation,
            redemarrage,
            delai_arret_s,
            delai_drainage_s: 30,
            cap_drop,
            cap_add,
            sans_nouveaux_privileges,
            racine_lecture_seule: vrai(m.get("read_only")),
            tmpfs,
            utilisateur,
            fichiers,
            dependances,
            origine: Some(Origine {
                projet: self.projet.clone(),
                service: nom_compose.into(),
            }),
        };
        if e.s.erreurs.is_empty() {
            if let Err(x) = d.valider() {
                e.erreur(x);
            } else if d.dependances.iter().any(|x| x.service == e.s.nom) {
                e.erreur("depends_on : un service ne dépend pas de lui-même");
            }
        }
        e.s.definition = Some(d);
        e.s
    }

    fn secondes(&mut self, service: Option<&str>, champ: &str, d: f64, min: u32) -> u32 {
        let arrondi = d.round().max(f64::from(min)).min(f64::from(u32::MAX));
        if (arrondi - d).abs() > 1e-9 {
            self.noter(service, champ, format!("{d}s arrondi à {arrondi}s"));
        }
        arrondi as u32
    }

    fn montage(
        &mut self,
        e: &mut EnCours,
        x: &Value,
        tmpfs: &mut Vec<String>,
    ) -> Option<VolumeService> {
        let s = e.s.nom_compose.clone();
        let (genre, source, cible, lecture_seule) = match x {
            Value::String(t) => {
                let t = self.res(e, "volumes", t)?;
                let parties: Vec<&str> = t.split(':').collect();
                let (source, cible, mode) = match parties.as_slice() {
                    [c] => {
                        self.avertir(
                            Some(&s),
                            "volumes",
                            format!("volume anonyme {c} non repris"),
                        );
                        return None;
                    }
                    [a, b] => (*a, *b, ""),
                    [a, b, m] => (*a, *b, *m),
                    _ => {
                        e.erreur(format!("volumes : « source:cible[:mode] » attendu ({t})"));
                        return None;
                    }
                };
                let mut ro = false;
                for o in mode.split(',').filter(|o| !o.is_empty()) {
                    match o {
                        "ro" => ro = true,
                        "rw" | "z" | "Z" | "cached" | "delegated" | "consistent" | "nocopy" => {}
                        autre => self.avertir(
                            Some(&s),
                            "volumes",
                            format!("option {autre} non reprise ({t})"),
                        ),
                    }
                }
                let genre = if source.starts_with('/')
                    || source.starts_with('.')
                    || source.starts_with('~')
                {
                    "bind"
                } else {
                    "volume"
                };
                (genre.to_string(), source.to_string(), cible.to_string(), ro)
            }
            Value::Object(o) => {
                let genre = o
                    .get("type")
                    .and_then(scalaire)
                    .unwrap_or_else(|| "volume".into());
                let cible = self.res(
                    e,
                    "volumes",
                    &o.get("target").and_then(scalaire).unwrap_or_default(),
                )?;
                if genre == "tmpfs" {
                    let taille = o
                        .get("tmpfs")
                        .and_then(|t| t.get("size"))
                        .and_then(scalaire);
                    tmpfs.push(match taille {
                        Some(t) => format!("{cible}:size={t}"),
                        None => cible,
                    });
                    return None;
                }
                let source = match o.get("source").and_then(scalaire) {
                    Some(src) => self.res(e, "volumes", &src)?,
                    None => {
                        self.avertir(
                            Some(&s),
                            "volumes",
                            format!("volume anonyme {cible} non repris"),
                        );
                        return None;
                    }
                };
                for k in o.keys() {
                    if !matches!(
                        k.as_str(),
                        "type" | "source" | "target" | "read_only" | "volume" | "bind"
                    ) {
                        self.avertir(
                            Some(&s),
                            "volumes",
                            format!("option {k} non reprise ({cible})"),
                        );
                    }
                }
                if !matches!(genre.as_str(), "volume" | "bind") {
                    self.avertir(
                        Some(&s),
                        "volumes",
                        format!("type {genre} non pris en charge ({cible})"),
                    );
                    return None;
                }
                (genre, source, cible, vrai(o.get("read_only")))
            }
            _ => {
                e.erreur("volumes : texte ou objet attendu");
                return None;
            }
        };
        let source = if genre == "bind" {
            if !source.starts_with('/') {
                self.avertir(
                    Some(&s),
                    "volumes",
                    format!("chemin relatif {source} non repris : chemin absolu de l'hôte attendu"),
                );
                return None;
            }
            source
        } else {
            self.volume(e, &source)?
        };
        Some(VolumeService {
            source,
            cible,
            lecture_seule,
            partage: false,
        })
    }

    fn port(&mut self, e: &mut EnCours, x: &Value) -> Option<PortService> {
        let s = e.s.nom_compose.clone();
        let plage = |t: &str| -> Result<(u16, Option<u16>), String> {
            let n = |v: &str| {
                v.trim()
                    .parse::<u16>()
                    .map_err(|_| format!("port invalide ({t})"))
            };
            match t.split_once('-') {
                Some((a, b)) => Ok((n(a)?, Some(n(b)?))),
                None => Ok((n(t)?, None)),
            }
        };
        let (ip, hote, conteneur, protocole) = match x {
            Value::Object(o) => {
                for k in o.keys() {
                    if !matches!(
                        k.as_str(),
                        "target" | "published" | "host_ip" | "protocol" | "mode"
                    ) {
                        self.avertir(Some(&s), "ports", format!("option {k} non reprise"));
                    }
                }
                let cible = scalaire(o.get("target").unwrap_or(&Value::Null)).unwrap_or_default();
                let publie = o.get("published").and_then(scalaire).unwrap_or_default();
                let ip = o
                    .get("host_ip")
                    .and_then(scalaire)
                    .unwrap_or_else(|| "0.0.0.0".into());
                let proto = o
                    .get("protocol")
                    .and_then(scalaire)
                    .unwrap_or_else(|| "tcp".into());
                let publie = self.res(e, "ports", &publie)?;
                let ip = self.res(e, "ports", &ip)?;
                (ip, publie, cible, proto)
            }
            v => {
                let t = self.res(e, "ports", &scalaire(v).unwrap_or_default())?;
                let (corps, proto) = t.split_once('/').unwrap_or((&t, "tcp"));
                let (ip, reste) = if let Some(r) = corps.strip_prefix('[') {
                    match r.split_once("]:") {
                        Some((ip, reste)) => (ip.to_string(), reste.to_string()),
                        None => {
                            e.erreur(format!("ports : adresse IPv6 mal formée ({t})"));
                            return None;
                        }
                    }
                } else {
                    let parties: Vec<&str> = corps.split(':').collect();
                    match parties.as_slice() {
                        [_] | [_, _] => ("0.0.0.0".to_string(), corps.to_string()),
                        [ip, h, c] => (ip.to_string(), format!("{h}:{c}")),
                        _ => {
                            e.erreur(format!(
                                "ports : « [ip:]hôte:conteneur[/proto] » attendu ({t})"
                            ));
                            return None;
                        }
                    }
                };
                let (h, c) = match reste.split_once(':') {
                    Some((h, c)) => (h.to_string(), c.to_string()),
                    None => (String::new(), reste.clone()),
                };
                (ip, h, c, proto.to_string())
            }
        };
        if hote.is_empty() {
            self.avertir(
                Some(&s),
                "ports",
                format!("port {conteneur} publié sur un port aléatoire de l'hôte : non repris"),
            );
            return None;
        }
        let ((h, hf), (c, cf)) = match (plage(&hote), plage(&conteneur)) {
            (Ok(h), Ok(c)) => (h, c),
            (Err(m), _) | (_, Err(m)) => {
                e.erreur(format!("ports : {m}"));
                return None;
            }
        };
        let (hf, cf) = match (hf, cf) {
            (Some(a), None) if a != h => {
                e.erreur(format!(
                    "ports : plage {hote} vers un seul port {conteneur} non prise en charge"
                ));
                return None;
            }
            (Some(_), None) => (None, None),
            (None, Some(b)) => (Some(h + (b - c.min(b))), Some(b)),
            x => x,
        };
        Some(PortService {
            hote: h,
            conteneur: c,
            protocole: protocole.to_ascii_lowercase(),
            ip,
            hote_fin: hf,
            conteneur_fin: cf,
        })
    }

    fn healthcheck(&mut self, e: &mut EnCours, h: &Value) -> Option<HealthcheckService> {
        let s = e.s.nom_compose.clone();
        let o = h.as_object()?;
        if vrai(o.get("disable")) {
            self.noter(Some(&s), "healthcheck", "désactivé");
            return None;
        }
        for k in o.keys() {
            if !matches!(
                k.as_str(),
                "test" | "interval" | "timeout" | "retries" | "start_period" | "disable"
            ) {
                self.avertir(Some(&s), "healthcheck", format!("option {k} non reprise"));
            }
        }
        let test = match o.get("test") {
            Some(Value::String(t)) => vec!["CMD-SHELL".to_string(), t.clone()],
            Some(v @ Value::Array(_)) => self.liste(e, "healthcheck.test", v),
            _ => {
                self.avertir(
                    Some(&s),
                    "healthcheck",
                    "test absent : healthcheck de l'image",
                );
                return None;
            }
        };
        if test.first().map(String::as_str) == Some("NONE") {
            self.noter(Some(&s), "healthcheck", "NONE : sans healthcheck");
            return None;
        }
        let test: Vec<String> = test
            .iter()
            .filter_map(|t| self.res(e, "healthcheck.test", t))
            .collect();
        let duree = |champ: &str, defaut: u32, min: u32, ctx: &mut Self, e: &mut EnCours| match o
            .get(champ)
            .and_then(scalaire)
        {
            None => defaut,
            Some(t) => match duree_s(&t) {
                Ok(d) => ctx.secondes(Some(&s), &format!("healthcheck.{champ}"), d, min),
                Err(x) => {
                    e.erreur(format!("healthcheck.{champ} : {x}"));
                    defaut
                }
            },
        };
        let intervalle_s = duree("interval", 30, 1, self, e);
        let delai_s = duree("timeout", 30, 1, self, e);
        let demarrage_s = duree("start_period", 0, 0, self, e);
        let essais = match o.get("retries") {
            None => 3,
            Some(v) => scalaire(v).and_then(|t| t.parse().ok()).unwrap_or_else(|| {
                e.erreur("healthcheck.retries : entier attendu");
                3
            }),
        };
        Some(HealthcheckService {
            test,
            intervalle_s,
            delai_s,
            essais,
            demarrage_s,
        })
    }

    fn configs(&mut self, e: &mut EnCours, c: &Value) -> Vec<FichierService> {
        let s = e.s.nom_compose.clone();
        let mut sortie = vec![];
        for x in c.as_array().cloned().unwrap_or_default() {
            let (source, cible, mode) = match &x {
                Value::Object(o) => {
                    for k in o.keys() {
                        if !matches!(k.as_str(), "source" | "target" | "mode") {
                            self.avertir(Some(&s), "configs", format!("option {k} non reprise"));
                        }
                    }
                    (
                        o.get("source").and_then(scalaire).unwrap_or_default(),
                        o.get("target").and_then(scalaire),
                        o.get("mode").cloned(),
                    )
                }
                v => (scalaire(v).unwrap_or_default(), None, None),
            };
            let cible = cible.unwrap_or_else(|| format!("/{source}"));
            let decl = self
                .racine
                .get("configs")
                .and_then(|c| c.get(&source))
                .cloned()
                .unwrap_or(Value::Null);
            let contenu = match decl.get("content").and_then(scalaire) {
                Some(t) => {
                    let r = self.res(e, &format!("configs.{source}"), &t);
                    if r.is_some() && t.contains('$') {
                        self.noter(
                            Some(&s),
                            "configs",
                            format!("{source} : variables résolues dans le contenu"),
                        );
                    }
                    r
                }
                None => {
                    self.avertir(
                        Some(&s),
                        "configs",
                        format!("config {source} sans content (file, environment, external) : non reprise, l'écrire en content ou dans files"),
                    );
                    None
                }
            };
            let Some(contenu) = contenu else {
                continue;
            };
            let mode = match mode {
                None => None,
                Some(v) => match scalaire(&v)
                    .and_then(|t| u32::from_str_radix(t.trim_start_matches("0o"), 8).ok())
                {
                    Some(m) => Some(m).filter(|m| *m != MODE_FICHIER),
                    None => {
                        e.erreur(format!("configs.{source} : mode octal attendu"));
                        None
                    }
                },
            };
            sortie.push(FichierService {
                cible,
                contenu,
                mode,
            });
        }
        sortie
    }
}

pub struct Parametres<'a> {
    pub projet: &'a str,
    pub prefixe: &'a str,
    pub valeurs: &'a Valeurs,
    pub secret: &'a dyn Fn(&str) -> bool,
}

pub fn convertir(b: &Brut, p: &Parametres) -> Import {
    let mut ctx = Contexte {
        racine: &b.racine,
        projet: p.projet.into(),
        prefixe: p.prefixe,
        valeurs: p.valeurs,
        secret: p.secret,
        resolues: BTreeSet::new(),
        avertissements: vec![],
        notes: vec![],
        reseaux: BTreeMap::new(),
        volumes: BTreeMap::new(),
        noms: b
            .services()
            .into_iter()
            .map(|n| (n.clone(), nom_quai(p.prefixe, &n)))
            .collect(),
    };
    for k in b.racine.keys() {
        match k.as_str() {
            "name" | "services" | "networks" | "volumes" | "configs" => {}
            "version" => ctx.noter(None, k, "obsolète, ignoré"),
            x if x.starts_with("x-") => {}
            _ => ctx.avertir(
                None,
                k,
                format!("section {k} non prise en charge : ignorée"),
            ),
        }
    }
    for (section, permis) in [
        (
            "networks",
            &["external", "name", "internal", "driver", "attachable"][..],
        ),
        ("volumes", &["external", "name"][..]),
        (
            "configs",
            &["content", "file", "environment", "external", "name"][..],
        ),
    ] {
        if let Some(Value::Object(o)) = b.racine.get(section) {
            for (nom, decl) in o {
                for k in decl
                    .as_object()
                    .map(|d| d.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default()
                {
                    let pilote_par_defaut = k == "driver"
                        && decl.get("driver").and_then(scalaire).as_deref() == Some("bridge");
                    if !permis.contains(&k.as_str()) || (k == "driver" && !pilote_par_defaut) {
                        ctx.avertir(
                            None,
                            &format!("{section}.{nom}.{k}"),
                            "non repris (si Quai crée la ressource)",
                        );
                    }
                }
            }
        }
    }
    let mut doublons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (c, q) in &ctx.noms {
        doublons.entry(q.clone()).or_default().push(c.clone());
    }
    let services_bruts: Vec<(String, Value)> = b.racine["services"]
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    let mut services = vec![];
    for (nom, v) in &services_bruts {
        let mut s = ctx.service(nom, v);
        if doublons.get(&s.nom).is_some_and(|d| d.len() > 1) {
            s.erreurs.push(format!(
                "nom Quai {} donné par plusieurs services du compose",
                s.nom
            ));
        }
        services.push(s);
    }
    Import {
        projet: ctx.projet,
        services,
        reseaux: ctx.reseaux.into_values().collect(),
        volumes: ctx.volumes.into_values().collect(),
        resolues: ctx.resolues,
        avertissements: ctx.avertissements,
        notes: ctx.notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images() {
        assert_eq!(
            decouper_image("ghcr.io/plblsfr/security:1.2"),
            ("ghcr.io/plblsfr/security".into(), "1.2".into(), None)
        );
        assert_eq!(
            decouper_image("registre:5000/a/b"),
            ("registre:5000/a/b".into(), "latest".into(), None)
        );
        assert_eq!(
            decouper_image("redis:8-alpine@sha256:abc"),
            ("redis".into(), "8-alpine".into(), Some("sha256:abc".into()))
        );
    }

    #[test]
    fn durees_et_mots() {
        assert_eq!(duree_s("10s").unwrap(), 10.0);
        assert_eq!(duree_s("1m30s").unwrap(), 90.0);
        assert_eq!(duree_s("1h").unwrap(), 3600.0);
        assert!((duree_s("500ms").unwrap() - 0.5).abs() < 1e-9);
        assert!((duree_s("1.5s").unwrap() - 1.5).abs() < 1e-9);
        for ko in ["", "10", "s", "10x", "1m30"] {
            assert!(duree_s(ko).is_err(), "{ko}");
        }
        assert_eq!(
            mots("redis-server --save '' \"a b\" c\\ d --x=\"\\$y\"").unwrap(),
            ["redis-server", "--save", "", "a b", "c d", "--x=$y"]
        );
        assert!(mots("'a").is_err());
    }
}
