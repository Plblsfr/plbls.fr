use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const COMMUN: &str = "commun";
pub const TAILLE_VALEUR_MAX: usize = 64 * 1024;
pub const TAILLE_CLE_MAX: usize = 128;
pub const TAILLE_DESCRIPTION_MAX: usize = 1024;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Valeur(Zeroizing<String>);

impl<'de> Deserialize<'de> for Valeur {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(Self::from)
    }
}

impl std::fmt::Debug for Valeur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Valeur(…)")
    }
}

impl From<&str> for Valeur {
    fn from(v: &str) -> Self {
        Self(Zeroizing::new(v.to_string()))
    }
}

impl From<String> for Valeur {
    fn from(v: String) -> Self {
        Self(Zeroizing::new(v))
    }
}

impl Valeur {
    pub fn texte(&self) -> &str {
        &self.0
    }

    pub fn depuis_octets(octets: Zeroizing<Vec<u8>>) -> Option<Self> {
        let texte = std::str::from_utf8(&octets).ok()?;
        Some(Self::from(texte))
    }

    pub fn verifier(&self) -> Result<(), String> {
        if self.0.len() > TAILLE_VALEUR_MAX {
            return Err(format!("valeur de {TAILLE_VALEUR_MAX} octets au plus"));
        }
        if self.0.contains('\0') {
            return Err("valeur : caractère nul refusé".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Injection {
    #[default]
    #[serde(rename = "env")]
    Env,
    #[serde(rename = "file")]
    Fichier,
}

impl Injection {
    pub fn texte(self) -> &'static str {
        match self {
            Injection::Env => "env",
            Injection::Fichier => "fichier",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        [Injection::Env, Injection::Fichier]
            .into_iter()
            .find(|i| i.texte() == v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entree {
    pub valeur: Valeur,
    pub secret: bool,
    pub injection: Injection,
    pub description: String,
    pub cree_le: String,
    pub modifie_le: String,
    pub tourne_le: Option<String>,
}

impl Entree {
    pub fn meme_contenu(&self, autre: &Entree) -> bool {
        self.valeur == autre.valeur
            && self.secret == autre.secret
            && self.injection == autre.injection
            && self.description == autre.description
    }
}

pub type Id = (String, String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Etat {
    pub entrees: BTreeMap<Id, Entree>,
    pub heritages: BTreeSet<Id>,
    pub services: BTreeSet<String>,
    pub dechiffre: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origine {
    Propre,
    Heritee,
}

pub fn cle_valide(k: &str) -> bool {
    k.len() <= TAILLE_CLE_MAX && crate::services::cle_variable_valide(k)
}

pub fn portee_valide(p: &str) -> bool {
    p == COMMUN || crate::services::nom_valide(p)
}

impl Etat {
    pub fn entree(&self, portee: &str, cle: &str) -> Option<&Entree> {
        self.entrees.get(&(portee.to_string(), cle.to_string()))
    }

    pub fn de_la_portee<'a>(
        &'a self,
        portee: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a Entree)> + 'a {
        self.entrees
            .iter()
            .filter(move |((p, _), _)| p == portee)
            .map(|((_, k), e)| (k.as_str(), e))
    }

    pub fn herite(&self, service: &str, cle: &str) -> bool {
        self.heritages
            .contains(&(service.to_string(), cle.to_string()))
    }

    pub fn heritees<'a>(&'a self, service: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.heritages
            .iter()
            .filter(move |(s, _)| s == service)
            .map(|(_, k)| k.as_str())
    }

    pub fn heritiers<'a>(&'a self, cle: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.heritages
            .iter()
            .filter(move |(_, k)| k == cle)
            .map(|(s, _)| s.as_str())
    }

    pub fn portees(&self) -> BTreeSet<String> {
        let mut p: BTreeSet<String> = self.services.clone();
        p.insert(COMMUN.into());
        p.extend(self.entrees.keys().map(|(p, _)| p.clone()));
        p
    }

    pub fn effectif<'a>(&'a self, service: &'a str) -> BTreeMap<&'a str, (&'a Entree, Origine)> {
        let mut env: BTreeMap<&str, (&Entree, Origine)> = BTreeMap::new();
        for k in self.heritees(service) {
            if let Some(e) = self.entree(COMMUN, k) {
                env.insert(k, (e, Origine::Heritee));
            }
        }
        for ((p, k), e) in &self.entrees {
            if p == service {
                env.insert(k.as_str(), (e, Origine::Propre));
            }
        }
        env
    }

    pub fn empreinte_service(&self, service: &str) -> Vec<(String, Valeur, Injection)> {
        self.effectif(service)
            .into_iter()
            .map(|(k, (e, _))| (k.to_string(), e.valeur.clone(), e.injection))
            .collect()
    }

    pub fn services_concernes(&self, apres: &Etat) -> Vec<String> {
        apres
            .services
            .iter()
            .filter(|s| self.empreinte_service(s) != apres.empreinte_service(s))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
pub fn entree_test(valeur: &str, secret: bool) -> Entree {
    Entree {
        valeur: Valeur::from(valeur),
        secret,
        injection: Injection::Env,
        description: String::new(),
        cree_le: "t0".into(),
        modifie_le: "t0".into(),
        tourne_le: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeur_jamais_affichee() {
        let v = Valeur::from("s3cr3t");
        assert_eq!(format!("{v:?}"), "Valeur(…)");
        let e = entree_test("s3cr3t", true);
        assert!(!format!("{e:?}").contains("s3cr3t"));
    }

    #[test]
    fn effectif_propre_puis_herite() {
        let mut e = Etat::default();
        e.services.insert("web".into());
        let mut poser = |p: &str, k: &str, v: &str| {
            e.entrees
                .insert((p.into(), k.into()), entree_test(v, false));
        };
        poser(COMMUN, "A", "commun-a");
        poser(COMMUN, "B", "commun-b");
        poser(COMMUN, "C", "commun-c");
        poser("web", "B", "web-b");
        poser("web", "D", "web-d");
        e.heritages.insert(("web".into(), "A".into()));
        e.heritages.insert(("web".into(), "B".into()));
        e.heritages.insert(("web".into(), "Z".into()));
        let env: Vec<(&str, &str, Origine)> = e
            .effectif("web")
            .into_iter()
            .map(|(k, (v, o))| (k, v.valeur.texte(), o))
            .collect();
        assert_eq!(
            env,
            vec![
                ("A", "commun-a", Origine::Heritee),
                ("B", "web-b", Origine::Propre),
                ("D", "web-d", Origine::Propre),
            ]
        );
        let mut apres = e.clone();
        apres
            .entrees
            .get_mut(&(COMMUN.to_string(), "C".to_string()))
            .unwrap()
            .valeur = Valeur::from("autre");
        assert!(e.services_concernes(&apres).is_empty());
        apres
            .entrees
            .get_mut(&(COMMUN.to_string(), "A".to_string()))
            .unwrap()
            .valeur = Valeur::from("autre");
        assert_eq!(e.services_concernes(&apres), vec!["web".to_string()]);
    }
}
