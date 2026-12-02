use std::collections::{BTreeMap, BTreeSet};

pub type Valeurs = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Op {
    Aucun,
    Defaut { vide: bool, texte: String },
    Requis { vide: bool, message: String },
    Alternative { vide: bool, texte: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Morceau {
    Texte(String),
    Var { nom: String, op: Op },
}

fn debut_nom(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn suite_nom(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn fermeture(corps: &str) -> Option<usize> {
    let mut profondeur = 1;
    let mut i = 0;
    let octets = corps.as_bytes();
    while i < octets.len() {
        match octets[i] {
            b'$' if octets.get(i + 1) == Some(&b'$') => i += 1,
            b'$' if octets.get(i + 1) == Some(&b'{') => {
                profondeur += 1;
                i += 1;
            }
            b'}' => {
                profondeur -= 1;
                if profondeur == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn operateur(nom: &str, reste: &str) -> Result<Op, String> {
    let (vide, r) = match reste.strip_prefix(':') {
        Some(r) => (true, r),
        None => (false, reste),
    };
    let mut c = r.chars();
    let op = match (reste.is_empty(), c.next()) {
        (true, _) => return Ok(Op::Aucun),
        (_, Some('-')) => Op::Defaut {
            vide,
            texte: c.as_str().into(),
        },
        (_, Some('?')) => Op::Requis {
            vide,
            message: c.as_str().into(),
        },
        (_, Some('+')) => Op::Alternative {
            vide,
            texte: c.as_str().into(),
        },
        _ => {
            return Err(format!(
                "interpolation invalide : « ${{{nom}{reste}}} » (${{VAR}}, ${{VAR:-défaut}}, ${{VAR:?message}} ou ${{VAR:+texte}})"
            ));
        }
    };
    Ok(op)
}

fn decouper(t: &str) -> Result<Vec<Morceau>, String> {
    let mut sortie = vec![];
    let mut texte = String::new();
    let mut reste = t;
    while let Some(i) = reste.find('$') {
        texte.push_str(&reste[..i]);
        let apres = &reste[i + 1..];
        if let Some(suite) = apres.strip_prefix('$') {
            texte.push('$');
            reste = suite;
        } else if let Some(corps) = apres.strip_prefix('{') {
            let fin = fermeture(corps).ok_or("interpolation : « } » manquante après « ${ »")?;
            let dedans = &corps[..fin];
            let longueur = dedans
                .char_indices()
                .find(|(_, c)| !suite_nom(*c))
                .map_or(dedans.len(), |(i, _)| i);
            let nom = &dedans[..longueur];
            if !nom.starts_with(debut_nom) {
                return Err(format!(
                    "interpolation : nom de variable attendu dans « ${{{dedans}}} »"
                ));
            }
            let op = operateur(nom, &dedans[longueur..])?;
            sortie.push(Morceau::Texte(std::mem::take(&mut texte)));
            sortie.push(Morceau::Var {
                nom: nom.into(),
                op,
            });
            reste = &corps[fin + 1..];
        } else if apres.starts_with(debut_nom) {
            let longueur = apres
                .char_indices()
                .find(|(_, c)| !suite_nom(*c))
                .map_or(apres.len(), |(i, _)| i);
            sortie.push(Morceau::Texte(std::mem::take(&mut texte)));
            sortie.push(Morceau::Var {
                nom: apres[..longueur].into(),
                op: Op::Aucun,
            });
            reste = &apres[longueur..];
        } else {
            texte.push('$');
            reste = apres;
        }
    }
    texte.push_str(reste);
    sortie.push(Morceau::Texte(texte));
    Ok(sortie)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    pub texte: String,
    pub utilisees: BTreeSet<String>,
    pub manquantes: BTreeSet<String>,
}

fn valeur<'a>(v: &'a Valeurs, nom: &str, vide: bool) -> Option<&'a str> {
    v.get(nom)
        .map(String::as_str)
        .filter(|x| !(vide && x.is_empty()))
}

fn resoudre_dans(t: &str, v: &Valeurs, r: &mut Resolution) -> Result<String, String> {
    let mut sortie = String::new();
    for m in decouper(t)? {
        match m {
            Morceau::Texte(x) => sortie.push_str(&x),
            Morceau::Var { nom, op } => {
                r.utilisees.insert(nom.clone());
                match op {
                    Op::Aucun => match v.get(&nom) {
                        Some(x) => sortie.push_str(x),
                        None => {
                            r.manquantes.insert(nom);
                        }
                    },
                    Op::Defaut { vide, texte } => match valeur(v, &nom, vide) {
                        Some(x) => sortie.push_str(x),
                        None => sortie.push_str(&resoudre_dans(&texte, v, r)?),
                    },
                    Op::Requis { vide, message } => match valeur(v, &nom, vide) {
                        Some(x) => sortie.push_str(x),
                        None if message.is_empty() => {
                            return Err(format!("variable {nom} obligatoire"));
                        }
                        None => return Err(format!("variable {nom} obligatoire : {message}")),
                    },
                    Op::Alternative { vide, texte } => {
                        if valeur(v, &nom, vide).is_some() {
                            sortie.push_str(&resoudre_dans(&texte, v, r)?);
                        }
                    }
                }
            }
        }
    }
    Ok(sortie)
}

pub fn resoudre(t: &str, v: &Valeurs) -> Result<Resolution, String> {
    let mut r = Resolution::default();
    r.texte = resoudre_dans(t, v, &mut r)?;
    Ok(r)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gardee {
    pub texte: String,
    pub references: BTreeSet<String>,
    pub manquantes: BTreeSet<String>,
    pub defauts: BTreeSet<String>,
}

fn echapper(t: &str) -> String {
    t.replace('$', "$$")
}

pub fn garder(t: &str, v: &Valeurs) -> Result<Gardee, String> {
    let mut g = Gardee::default();
    for m in decouper(t)? {
        match m {
            Morceau::Texte(x) => g.texte.push_str(&echapper(&x)),
            Morceau::Var { nom, op } => {
                let reference = |g: &mut Gardee, nom: &str| {
                    g.texte.push_str(&format!("${{{nom}}}"));
                    g.references.insert(nom.to_string());
                    if !v.contains_key(nom) {
                        g.manquantes.insert(nom.to_string());
                    }
                };
                match op {
                    Op::Aucun | Op::Requis { .. } => reference(&mut g, &nom),
                    Op::Defaut { vide, texte } => {
                        if valeur(v, &nom, vide).is_some() {
                            reference(&mut g, &nom);
                        } else {
                            let r = resoudre(&texte, v)?;
                            g.texte.push_str(&echapper(&r.texte));
                            g.defauts.insert(nom);
                        }
                    }
                    Op::Alternative { vide, texte } => {
                        if valeur(v, &nom, vide).is_some() {
                            g.texte.push_str(&echapper(&resoudre(&texte, v)?.texte));
                        }
                        g.defauts.insert(nom);
                    }
                }
            }
        }
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v() -> Valeurs {
        Valeurs::from([
            ("A".to_string(), "1".to_string()),
            ("VIDE".to_string(), String::new()),
            ("P".to_string(), "x$y".to_string()),
        ])
    }

    #[test]
    fn resolution() {
        let r = |t: &str| resoudre(t, &v()).map(|r| r.texte);
        assert_eq!(r("a ${A} $A $$A $ $${A}").unwrap(), "a 1 1 $A $ ${A}");
        assert_eq!(
            r("${B:-def}|${VIDE:-def}|${VIDE-def}|${B-d}").unwrap(),
            "def|def||d"
        );
        assert_eq!(r("${B:-${A}}${B:-/srv/${A}/x}").unwrap(), "1/srv/1/x");
        assert_eq!(r("${A:+oui}${B:+non}${VIDE+v}${VIDE:+w}").unwrap(), "ouiv");
        assert_eq!(r("${P}").unwrap(), "x$y");
        assert!(
            r("${B:?B est obligatoire}")
                .unwrap_err()
                .contains("B est obligatoire")
        );
        assert!(r("${VIDE:?}").is_err());
        assert_eq!(r("${VIDE?}").unwrap(), "");
        assert!(r("${A").is_err());
        assert!(r("${A:x}").is_err());
        assert!(r("${1}").is_err());
        let res = resoudre("${B} ${A}", &v()).unwrap();
        assert_eq!(res.texte, " 1");
        assert!(res.manquantes.contains("B"));
        assert_eq!(res.utilisees.len(), 2);
    }

    #[test]
    fn gardee() {
        let g = garder(
            "--pass ${A:?obligatoire} $$HOME 5$ ${B:-déf$$} ${VIDE:-} $A ${C}",
            &v(),
        )
        .unwrap();
        assert_eq!(g.texte, "--pass ${A} $$HOME 5$$ déf$$  ${A} ${C}");
        assert_eq!(
            g.references,
            BTreeSet::from(["A".to_string(), "C".to_string()])
        );
        assert_eq!(g.manquantes, BTreeSet::from(["C".to_string()]));
        assert_eq!(
            g.defauts,
            BTreeSet::from(["B".to_string(), "VIDE".to_string()])
        );
        assert_eq!(
            crate::services::interpoler(&g.texte, |k| (k == "A")
                .then_some("1")
                .or((k == "C").then_some("c")))
            .unwrap(),
            "--pass 1 $HOME 5$ déf$  1 c"
        );
        assert_eq!(garder("${A:+oui}", &v()).unwrap().texte, "oui");
    }
}
