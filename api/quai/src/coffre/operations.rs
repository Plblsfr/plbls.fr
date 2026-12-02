use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::modele::{
    COMMUN, Entree, Etat, Id, Injection, TAILLE_DESCRIPTION_MAX, Valeur, cle_valide, portee_valide,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Set {
        scope: String,
        key: String,
        #[serde(default, skip_serializing)]
        value: Option<Valeur>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secret: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        injection: Option<Injection>,
    },
    Delete {
        scope: String,
        key: String,
    },
    Rename {
        scope: String,
        key: String,
        new_key: String,
    },
    SetSecret {
        scope: String,
        key: String,
        secret: bool,
    },
    Inherit {
        scope: String,
        key: String,
    },
    Uninherit {
        scope: String,
        key: String,
    },
}

impl Operation {
    pub fn portee(&self) -> &str {
        match self {
            Operation::Set { scope, .. }
            | Operation::Delete { scope, .. }
            | Operation::Rename { scope, .. }
            | Operation::SetSecret { scope, .. }
            | Operation::Inherit { scope, .. }
            | Operation::Uninherit { scope, .. } => scope,
        }
    }

    pub fn cle(&self) -> &str {
        match self {
            Operation::Set { key, .. }
            | Operation::Delete { key, .. }
            | Operation::Rename { key, .. }
            | Operation::SetSecret { key, .. }
            | Operation::Inherit { key, .. }
            | Operation::Uninherit { key, .. } => key,
        }
    }

    pub fn valeur(&self) -> Option<&Valeur> {
        match self {
            Operation::Set { value, .. } => value.as_ref(),
            _ => None,
        }
    }

    pub fn avec_valeur(mut self, v: Option<Valeur>) -> Self {
        if let Operation::Set { value, .. } = &mut self {
            *value = v;
        }
        self
    }

    pub fn verifier(&self) -> Result<(), String> {
        let (p, k) = (self.portee(), self.cle());
        if !portee_valide(p) {
            return Err(format!("scope invalide : {p}"));
        }
        if !cle_valide(k) {
            return Err(format!("key invalide : {k}"));
        }
        match self {
            Operation::Set {
                value, description, ..
            } => {
                if let Some(v) = value {
                    v.verifier().map_err(|e| format!("{k} : {e}"))?;
                }
                if description
                    .as_ref()
                    .is_some_and(|d| d.len() > TAILLE_DESCRIPTION_MAX)
                {
                    return Err(format!(
                        "{k} : description de {TAILLE_DESCRIPTION_MAX} octets au plus"
                    ));
                }
            }
            Operation::Rename { new_key, .. } if !cle_valide(new_key) => {
                return Err(format!("new_key invalide : {new_key}"));
            }
            Operation::Inherit { .. } | Operation::Uninherit { .. } if p == COMMUN => {
                return Err("seul un service hérite des clés communes".into());
            }
            _ => {}
        }
        Ok(())
    }
}

fn id(p: &str, k: &str) -> Id {
    (p.to_string(), k.to_string())
}

#[derive(Clone, Debug)]
pub struct Application {
    pub etat: Etat,
    pub origines: BTreeMap<Id, Id>,
}

impl Application {
    pub fn depuis(etat: &Etat) -> Self {
        Self {
            etat: etat.clone(),
            origines: BTreeMap::new(),
        }
    }

    fn portee_ecrivable(&self, p: &str) -> Result<(), String> {
        if p == COMMUN || self.etat.services.contains(p) {
            Ok(())
        } else {
            Err(format!("service {p} inconnu"))
        }
    }

    pub fn appliquer(&mut self, op: &Operation, maintenant: &str) -> Result<(), String> {
        op.verifier()?;
        let (p, k) = (op.portee(), op.cle());
        let e = &mut self.etat;
        let inconnue = || format!("{p} n'a pas de clé {k}");
        match op {
            Operation::Set {
                value,
                secret,
                description,
                injection,
                ..
            } => {
                self.portee_ecrivable(p)?;
                let e = &mut self.etat;
                match e.entrees.get(&id(p, k)) {
                    Some(avant) => {
                        let mut n = avant.clone();
                        if let Some(v) = value {
                            n.valeur = v.clone();
                        }
                        n.secret = secret.unwrap_or(n.secret);
                        n.injection = injection.unwrap_or(n.injection);
                        if let Some(d) = description {
                            n.description = d.clone();
                        }
                        if !n.meme_contenu(avant) {
                            n.modifie_le = maintenant.into();
                            let tourne = n.valeur != avant.valeur || (n.secret && !avant.secret);
                            n.tourne_le = match (n.secret, tourne) {
                                (false, _) => None,
                                (true, true) => Some(maintenant.into()),
                                (true, false) => avant.tourne_le.clone(),
                            };
                            e.entrees.insert(id(p, k), n);
                        }
                    }
                    None => {
                        let v = value
                            .clone()
                            .ok_or_else(|| format!("{k} : valeur requise pour une nouvelle clé"))?;
                        let s = secret.unwrap_or(false);
                        e.entrees.insert(
                            id(p, k),
                            Entree {
                                valeur: v,
                                secret: s,
                                injection: injection.unwrap_or_default(),
                                description: description.clone().unwrap_or_default(),
                                cree_le: maintenant.into(),
                                modifie_le: maintenant.into(),
                                tourne_le: s.then(|| maintenant.into()),
                            },
                        );
                        self.origines.remove(&id(p, k));
                    }
                }
            }
            Operation::Delete { .. } => {
                e.entrees.remove(&id(p, k)).ok_or_else(inconnue)?;
                self.origines.remove(&id(p, k));
                if p == COMMUN {
                    e.heritages.retain(|(_, c)| c != k);
                }
            }
            Operation::Rename { new_key, .. } => {
                if new_key == k {
                    return Ok(());
                }
                self.portee_ecrivable(p)?;
                let e = &mut self.etat;
                if e.entrees.contains_key(&id(p, new_key)) {
                    return Err(format!("{p} a déjà une clé {new_key}"));
                }
                let mut n = e.entrees.remove(&id(p, k)).ok_or_else(inconnue)?;
                n.modifie_le = maintenant.into();
                e.entrees.insert(id(p, new_key), n);
                if p == COMMUN {
                    let heritiers: Vec<String> = e.heritiers(k).map(str::to_string).collect();
                    for s in heritiers {
                        e.heritages.remove(&id(&s, k));
                        e.heritages.insert(id(&s, new_key));
                    }
                }
                let origine = self.origines.remove(&id(p, k)).unwrap_or_else(|| id(p, k));
                self.origines.insert(id(p, new_key), origine);
            }
            Operation::SetSecret { secret, .. } => {
                let n = e.entrees.get_mut(&id(p, k)).ok_or_else(inconnue)?;
                if n.secret != *secret {
                    n.secret = *secret;
                    n.modifie_le = maintenant.into();
                    n.tourne_le = secret.then(|| maintenant.into());
                }
            }
            Operation::Inherit { .. } => {
                self.portee_ecrivable(p)?;
                let e = &mut self.etat;
                if e.entree(COMMUN, k).is_none() {
                    return Err(format!("commun n'a pas de clé {k}"));
                }
                e.heritages.insert(id(p, k));
            }
            Operation::Uninherit { .. } => {
                if !e.heritages.remove(&id(p, k)) {
                    return Err(format!("{p} n'hérite pas de {k}"));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Changement {
    pub key: String,
    pub change: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_key: Option<String>,
    pub secret: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was_secret: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EcartPortee {
    pub scope: String,
    pub changes: Vec<Changement>,
}

fn champs(avant: &Entree, apres: &Entree) -> Vec<&'static str> {
    let mut c = vec![];
    if avant.valeur != apres.valeur {
        c.push("value");
    }
    if avant.secret != apres.secret {
        c.push("secret");
    }
    if avant.description != apres.description {
        c.push("description");
    }
    if avant.injection != apres.injection {
        c.push("injection");
    }
    c
}

fn visible(e: &Entree, jamais_secret: bool) -> Option<String> {
    jamais_secret.then(|| e.valeur.texte().to_string())
}

pub fn ecarts(avant: &Etat, a: &Application) -> Vec<EcartPortee> {
    let apres = &a.etat;
    let mut par_portee: BTreeMap<String, Vec<Changement>> = BTreeMap::new();
    let mut renommees = std::collections::BTreeSet::new();
    for ((p, k), n) in &apres.entrees {
        let origine = a.origines.get(&id(p, k)).filter(|o| {
            *o != &id(p, k) && avant.entrees.contains_key(*o) && !apres.entrees.contains_key(*o)
        });
        let (ancienne, change, previous_key) = match origine {
            Some(o) => {
                renommees.insert(o.clone());
                (avant.entrees.get(o), "renamed", Some(o.1.clone()))
            }
            None => match avant.entrees.get(&id(p, k)) {
                Some(v) if v.meme_contenu(n) => continue,
                Some(v) => (Some(v), "modified", None),
                None => (None, "added", None),
            },
        };
        let jamais_secret = !n.secret && ancienne.is_none_or(|v| !v.secret);
        par_portee.entry(p.clone()).or_default().push(Changement {
            key: k.clone(),
            change,
            previous_key,
            secret: n.secret,
            was_secret: ancienne.map(|v| v.secret),
            fields: ancienne.map(|v| champs(v, n)).unwrap_or_default(),
            value: if ancienne.is_none_or(|v| v.valeur != n.valeur) {
                visible(n, jamais_secret)
            } else {
                None
            },
            previous_value: ancienne
                .filter(|v| v.valeur != n.valeur)
                .and_then(|v| visible(v, jamais_secret)),
        });
    }
    for ((p, k), v) in &avant.entrees {
        if apres.entrees.contains_key(&id(p, k)) || renommees.contains(&id(p, k)) {
            continue;
        }
        par_portee.entry(p.clone()).or_default().push(Changement {
            key: k.clone(),
            change: "deleted",
            previous_key: None,
            secret: v.secret,
            was_secret: None,
            fields: vec![],
            value: None,
            previous_value: visible(v, !v.secret),
        });
    }
    let heritage = |(s, k): &Id, change: &'static str, source: &Etat| {
        (
            s.clone(),
            Changement {
                key: k.clone(),
                change,
                previous_key: None,
                secret: source.entree(COMMUN, k).is_some_and(|e| e.secret),
                was_secret: None,
                fields: vec![],
                value: None,
                previous_value: None,
            },
        )
    };
    for h in apres.heritages.difference(&avant.heritages) {
        let (s, c) = heritage(h, "inherited", apres);
        par_portee.entry(s).or_default().push(c);
    }
    for h in avant.heritages.difference(&apres.heritages) {
        let (s, c) = heritage(h, "uninherited", avant);
        par_portee.entry(s).or_default().push(c);
    }
    let mut sortie: Vec<EcartPortee> = par_portee
        .into_iter()
        .map(|(scope, mut changes)| {
            changes.sort_by(|a, b| a.key.cmp(&b.key));
            EcartPortee { scope, changes }
        })
        .collect();
    sortie.sort_by_key(|e| e.scope != COMMUN);
    sortie
}

#[derive(Clone, Debug)]
pub struct Simulation {
    pub application: Application,
    pub erreurs: Vec<(i64, String)>,
}

pub fn simuler(avant: &Etat, ops: &[(i64, Operation)], maintenant: &str) -> Simulation {
    let mut a = Application::depuis(avant);
    let mut erreurs = vec![];
    for (n, op) in ops {
        let mut essai = a.clone();
        match essai.appliquer(op, maintenant) {
            Ok(()) => a = essai,
            Err(e) => erreurs.push((*n, e)),
        }
    }
    Simulation {
        application: a,
        erreurs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coffre::modele::entree_test;

    fn etat() -> Etat {
        let mut e = Etat::default();
        e.services.insert("web".into());
        e.services.insert("api".into());
        e.entrees.insert(
            id(COMMUN, "DATABASE_URL"),
            entree_test("postgres://x", false),
        );
        e.entrees
            .insert(id(COMMUN, "REDIS_PASSWORD"), entree_test("r3dis", true));
        e.entrees
            .insert(id("web", "RUST_LOG"), entree_test("info", false));
        e.entrees
            .insert(id("web", "API_TOKEN"), entree_test("t0k3n", true));
        e.heritages.insert(id("web", "REDIS_PASSWORD"));
        e.heritages.insert(id("api", "REDIS_PASSWORD"));
        e
    }

    fn op(v: serde_json::Value) -> Operation {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn lecture_des_operations() {
        let o = op(
            serde_json::json!({"op": "set", "scope": "web", "key": "A", "value": "x", "secret": true}),
        );
        assert_eq!(o.valeur(), Some(&Valeur::from("x")));
        let texte = serde_json::to_string(&o).unwrap();
        assert!(!texte.contains("\"x\""), "{texte}");
        for faux in [
            serde_json::json!({"op": "set", "scope": "web", "key": "A", "valeur": "x"}),
            serde_json::json!({"op": "purge", "scope": "web", "key": "A"}),
            serde_json::json!({"op": "delete", "scope": "web"}),
        ] {
            assert!(
                serde_json::from_value::<Operation>(faux.clone()).is_err(),
                "{faux}"
            );
        }
        for (faux, attendu) in [
            (
                serde_json::json!({"op": "delete", "scope": "Web", "key": "A"}),
                "scope",
            ),
            (
                serde_json::json!({"op": "delete", "scope": "web", "key": "A-B"}),
                "key",
            ),
            (
                serde_json::json!({"op": "rename", "scope": "web", "key": "A", "new_key": "1A"}),
                "new_key",
            ),
            (
                serde_json::json!({"op": "inherit", "scope": "commun", "key": "A"}),
                "service",
            ),
            (
                serde_json::json!({"op": "set", "scope": "web", "key": "A", "value": "a\u{0}b"}),
                "nul",
            ),
        ] {
            let e = op(faux.clone()).verifier().unwrap_err();
            assert!(e.contains(attendu), "{faux} : {e}");
        }
    }

    #[test]
    fn simulation_et_ecarts() {
        let avant = etat();
        let ops: Vec<(i64, Operation)> = [
            serde_json::json!({"op": "set", "scope": "web", "key": "RUST_LOG", "value": "debug"}),
            serde_json::json!({"op": "set", "scope": "web", "key": "GIPHY_API_KEY", "value": "g1phy", "secret": true}),
            serde_json::json!({"op": "set", "scope": "web", "key": "API_TOKEN", "value": "n0uv3au"}),
            serde_json::json!({"op": "rename", "scope": "commun", "key": "REDIS_PASSWORD", "new_key": "REDIS_PASS"}),
            serde_json::json!({"op": "delete", "scope": "web", "key": "INCONNUE"}),
            serde_json::json!({"op": "inherit", "scope": "web", "key": "DATABASE_URL"}),
            serde_json::json!({"op": "uninherit", "scope": "api", "key": "REDIS_PASS"}),
            serde_json::json!({"op": "set", "scope": "absent", "key": "A", "value": "x"}),
            serde_json::json!({"op": "set", "scope": "web", "key": "NOUVELLE"}),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, v)| (i as i64 + 1, op(v)))
        .collect();
        let s = simuler(&avant, &ops, "t1");
        assert_eq!(
            s.erreurs.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            vec![5, 8, 9]
        );
        let apres = &s.application.etat;
        let t = apres.entree("web", "API_TOKEN").unwrap();
        assert_eq!(t.valeur, Valeur::from("n0uv3au"));
        assert!(t.secret);
        assert_eq!(t.tourne_le.as_deref(), Some("t1"));
        assert!(apres.herite("web", "REDIS_PASS"));
        assert!(!apres.herite("api", "REDIS_PASS"));
        assert!(!apres.herite("web", "REDIS_PASSWORD"));
        let e = ecarts(&avant, &s.application);
        let texte = serde_json::to_string(&e).unwrap();
        for secret in ["g1phy", "n0uv3au", "t0k3n", "r3dis"] {
            assert!(!texte.contains(secret), "{secret} dans {texte}");
        }
        assert_eq!(e[0].scope, "commun");
        assert_eq!(e[0].changes[0].change, "renamed");
        assert_eq!(
            e[0].changes[0].previous_key.as_deref(),
            Some("REDIS_PASSWORD")
        );
        let web: Vec<(&str, &str)> = e
            .iter()
            .find(|p| p.scope == "web")
            .unwrap()
            .changes
            .iter()
            .map(|c| (c.key.as_str(), c.change))
            .collect();
        assert_eq!(
            web,
            vec![
                ("API_TOKEN", "modified"),
                ("DATABASE_URL", "inherited"),
                ("GIPHY_API_KEY", "added"),
                ("REDIS_PASS", "inherited"),
                ("REDIS_PASSWORD", "uninherited"),
                ("RUST_LOG", "modified"),
            ]
        );
        let rust_log = &e.iter().find(|p| p.scope == "web").unwrap().changes[5];
        assert_eq!(rust_log.value.as_deref(), Some("debug"));
        assert_eq!(rust_log.previous_value.as_deref(), Some("info"));
        assert_eq!(
            avant.services_concernes(apres),
            vec!["api".to_string(), "web".to_string()]
        );
    }

    #[test]
    fn basculer_secret_ne_devoile_pas_la_valeur() {
        let avant = etat();
        let s = simuler(
            &avant,
            &[(
                1,
                op(
                    serde_json::json!({"op": "set_secret", "scope": "web", "key": "API_TOKEN", "secret": false}),
                ),
            )],
            "t1",
        );
        assert!(s.erreurs.is_empty());
        let e = ecarts(&avant, &s.application);
        assert_eq!(e[0].changes[0].fields, vec!["secret"]);
        assert!(!serde_json::to_string(&e).unwrap().contains("t0k3n"));
        assert!(avant.services_concernes(&s.application.etat).is_empty());
        let s = simuler(
            &avant,
            &[(
                1,
                op(
                    serde_json::json!({"op": "set", "scope": "web", "key": "RUST_LOG", "value": "info"}),
                ),
            )],
            "t1",
        );
        assert!(ecarts(&avant, &s.application).is_empty());
        assert_eq!(s.application.etat, avant);
    }
}
