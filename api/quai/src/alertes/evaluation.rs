use std::collections::{BTreeSet, HashMap, HashSet};

use super::modele::{GenreRegle, Regle, Silence};

pub const CALME_PONCTUEL: i64 = 3600;

#[derive(Clone, Debug, PartialEq)]
pub struct Constat {
    pub genre: GenreRegle,
    pub sujet: String,
    pub service: Option<String>,
    pub valeur: Option<f64>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnCours {
    pub id: i64,
    pub regle: Option<i64>,
    pub sujet: String,
    pub service: Option<String>,
    pub silencieuse: bool,
    pub dernier_le: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Ouvrir {
        regle: i64,
        constat: Constat,
        occurrences: i64,
        silencieuse: bool,
    },
    Repeter {
        id: i64,
        constat: Constat,
        occurrences: i64,
    },
    Resoudre {
        id: i64,
        notifier: bool,
    },
}

pub struct Entrees<'a> {
    pub regles: &'a [Regle],
    pub constats: &'a [Constat],
    pub signaux: &'a [Constat],
    pub en_cours: &'a [EnCours],
    pub silences: &'a [Silence],
    pub evalues: &'a BTreeSet<GenreRegle>,
    pub maintenant: i64,
}

pub fn retenu(r: &Regle, c: &Constat) -> bool {
    let d = &r.definition;
    if d.kind != c.genre
        || d.service
            .as_deref()
            .is_some_and(|s| Some(s) != c.service.as_deref())
    {
        return false;
    }
    match (d.kind, d.threshold, c.valeur) {
        (GenreRegle::Disque | GenreRegle::Memoire, Some(s), Some(v)) => v >= s,
        (GenreRegle::Certificat, Some(s), Some(v)) => v < s,
        (GenreRegle::Disque | GenreRegle::Memoire | GenreRegle::Certificat, _, _) => false,
        _ => true,
    }
}

pub fn silencee(silences: &[Silence], regle: Option<i64>, service: Option<&str>) -> bool {
    silences.iter().any(|s| s.couvre(regle, service))
}

pub fn evaluer(attentes: &mut HashMap<(i64, String), i64>, e: &Entrees) -> Vec<Action> {
    let actives: Vec<&Regle> = e.regles.iter().filter(|r| r.definition.enabled).collect();
    let ouverte = |regle: i64, sujet: &str| {
        e.en_cours
            .iter()
            .find(|a| a.regle == Some(regle) && a.sujet == sujet)
    };
    let mut actions = vec![];
    let mut vus: HashSet<(i64, String)> = HashSet::new();
    for r in actives.iter().filter(|r| !r.definition.kind.ponctuel()) {
        for c in e.constats.iter().filter(|c| retenu(r, c)) {
            let cle = (r.id, c.sujet.clone());
            if !vus.insert(cle.clone()) || ouverte(r.id, &c.sujet).is_some() {
                continue;
            }
            let depuis = *attentes.entry(cle.clone()).or_insert(e.maintenant);
            if e.maintenant - depuis >= r.definition.for_s {
                attentes.remove(&cle);
                actions.push(Action::Ouvrir {
                    regle: r.id,
                    constat: c.clone(),
                    occurrences: 1,
                    silencieuse: silencee(e.silences, Some(r.id), c.service.as_deref()),
                });
            }
        }
    }
    attentes.retain(|k, _| vus.contains(k));
    let mut repetees: HashMap<i64, usize> = HashMap::new();
    let mut ouvertes: HashMap<(i64, String), usize> = HashMap::new();
    for s in e.signaux {
        for r in actives
            .iter()
            .filter(|r| r.definition.kind.ponctuel() && retenu(r, s))
        {
            if let Some(a) = ouverte(r.id, &s.sujet) {
                match repetees.get(&a.id) {
                    Some(&i) => {
                        if let Action::Repeter {
                            constat,
                            occurrences,
                            ..
                        } = &mut actions[i]
                        {
                            *constat = s.clone();
                            *occurrences += 1;
                        }
                    }
                    None => {
                        repetees.insert(a.id, actions.len());
                        actions.push(Action::Repeter {
                            id: a.id,
                            constat: s.clone(),
                            occurrences: 1,
                        });
                    }
                }
                continue;
            }
            let cle = (r.id, s.sujet.clone());
            match ouvertes.get(&cle) {
                Some(&i) => {
                    if let Action::Ouvrir {
                        constat,
                        occurrences,
                        ..
                    } = &mut actions[i]
                    {
                        *constat = s.clone();
                        *occurrences += 1;
                    }
                }
                None => {
                    ouvertes.insert(cle, actions.len());
                    actions.push(Action::Ouvrir {
                        regle: r.id,
                        constat: s.clone(),
                        occurrences: 1,
                        silencieuse: silencee(e.silences, Some(r.id), s.service.as_deref()),
                    });
                }
            }
        }
    }
    for a in e.en_cours {
        let Some(r) = a.regle.and_then(|id| actives.iter().find(|r| r.id == id)) else {
            actions.push(Action::Resoudre {
                id: a.id,
                notifier: false,
            });
            continue;
        };
        let d = &r.definition;
        if d.kind.ponctuel() {
            if !repetees.contains_key(&a.id) && e.maintenant - a.dernier_le >= CALME_PONCTUEL {
                actions.push(Action::Resoudre {
                    id: a.id,
                    notifier: false,
                });
            }
        } else if e.evalues.contains(&d.kind) && !vus.contains(&(r.id, a.sujet.clone())) {
            actions.push(Action::Resoudre {
                id: a.id,
                notifier: d.notify_resolved
                    && !a.silencieuse
                    && !silencee(e.silences, a.regle, a.service.as_deref()),
            });
        }
    }
    actions
}
