use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use serde_json::Value;

use super::{Condition, Definition, EtatVoulu, Service, Sonde, actions, depot};
use crate::{etat::AppState, http::Erreur, moteur::Sante};

pub const ATTENTE_MAX: Duration = Duration::from_secs(300);
const ATTENTE_DEMARRAGE: Duration = Duration::from_secs(30);
const SCRUTATION: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marque {
    EnCours,
    Fini,
}

fn visiter(
    nom: &str,
    parent: Option<&str>,
    services: &BTreeMap<&str, &Definition>,
    marques: &mut HashMap<String, Marque>,
    pile: &mut Vec<String>,
    sortie: &mut Vec<String>,
) -> Result<(), String> {
    match marques.get(nom) {
        Some(Marque::Fini) => return Ok(()),
        Some(Marque::EnCours) => {
            let debut = pile.iter().position(|p| p == nom).unwrap_or_default();
            let mut cycle = pile[debut..].to_vec();
            cycle.push(nom.to_string());
            return Err(format!("cycle de dépendances : {}", cycle.join(" → ")));
        }
        None => {}
    }
    let d = services.get(nom).ok_or_else(|| match parent {
        Some(p) => format!("dépendance inconnue : {nom} (depends_on de {p})"),
        None => format!("service {nom} inconnu"),
    })?;
    marques.insert(nom.to_string(), Marque::EnCours);
    pile.push(nom.to_string());
    for dep in &d.dependances {
        visiter(&dep.service, Some(nom), services, marques, pile, sortie)?;
    }
    pile.pop();
    marques.insert(nom.to_string(), Marque::Fini);
    sortie.push(nom.to_string());
    Ok(())
}

fn carte(services: &[Service]) -> BTreeMap<&str, &Definition> {
    services
        .iter()
        .map(|s| (s.nom.as_str(), &s.definition))
        .collect()
}

pub fn ordre(services: &[Service], nom: &str) -> Result<Vec<String>, String> {
    let mut sortie = vec![];
    visiter(
        nom,
        None,
        &carte(services),
        &mut HashMap::new(),
        &mut vec![],
        &mut sortie,
    )?;
    Ok(sortie)
}

pub fn ordre_global(services: &[Service]) -> Vec<String> {
    let c = carte(services);
    let mut marques = HashMap::new();
    let mut sortie = vec![];
    for s in services {
        let mut local = vec![];
        let mut m = marques.clone();
        match visiter(&s.nom, None, &c, &mut m, &mut vec![], &mut local) {
            Ok(()) => {
                marques = m;
                sortie.extend(local);
            }
            Err(e) => tracing::warn!("{}: {e}", s.nom),
        }
    }
    for s in services {
        if !sortie.contains(&s.nom) {
            sortie.push(s.nom.clone());
        }
    }
    sortie
}

fn echec(m: String) -> Erreur {
    Erreur::conflit("dependency_failed", m)
}

fn condition(c: Condition) -> &'static str {
    match c {
        Condition::Demarre => "started",
        Condition::Sain => "healthy",
    }
}

async fn verifier(state: &AppState, s: &Service, c: Condition) -> Result<bool, String> {
    let m = state.moteur();
    let cs = actions::conteneurs_du_service(m, &s.nom)
        .await
        .map_err(|e| e.to_string())?;
    let Some(conteneur) = cs.iter().filter(|c| c.etat.tourne()).max_by_key(|c| c.cree) else {
        return Ok(false);
    };
    if c == Condition::Demarre {
        return Ok(true);
    }
    let Some(h) = &s.definition.healthcheck else {
        return Err(format!(
            "{} n'a pas de healthcheck : condition healthy impossible",
            s.nom
        ));
    };
    match h.sonde()? {
        Sonde::Commande => match conteneur.sante {
            Some(Sante::Saine) | None => Ok(true),
            Some(Sante::Malsaine) => Err(format!("{} : healthcheck Docker en échec", s.nom)),
            Some(Sante::Demarrage) => Ok(false),
        },
        sonde => {
            let d = m
                .inspecter(&conteneur.id)
                .await
                .map_err(|e| e.to_string())?;
            let Some(ip) = crate::proxy::cibles::adresse(&d, &s.definition.reseaux) else {
                return Ok(false);
            };
            let delai = Duration::from_secs(h.delai_s.into());
            Ok(crate::deploiement::sante::sonder(&sonde, ip, delai)
                .await
                .is_ok())
        }
    }
}

pub async fn attendre(state: &AppState, s: &Service, c: Condition) -> Result<(), String> {
    let borne = match (&s.definition.healthcheck, c) {
        (Some(h), Condition::Sain) => crate::deploiement::sante::plafond(h).min(ATTENTE_MAX),
        _ => ATTENTE_DEMARRAGE,
    };
    let fin = tokio::time::Instant::now() + borne;
    loop {
        if verifier(state, s, c).await? {
            return Ok(());
        }
        if tokio::time::Instant::now() >= fin {
            return Err(format!(
                "{} : condition {} non atteinte en {} s",
                s.nom,
                condition(c),
                borne.as_secs()
            ));
        }
        tokio::time::sleep(SCRUTATION).await;
    }
}

async fn demarrer(state: &AppState, nom: &str) -> Result<Option<Value>, Erreur> {
    let verrou = state.verrou(nom);
    let _garde = verrou.lock().await;
    let s = depot::exiger(state.base(), nom).await?;
    let m = state.moteur();
    if actions::conteneurs_du_service(m, nom)
        .await?
        .iter()
        .any(|c| c.etat.tourne())
    {
        return Ok(None);
    }
    let ajouts = crate::coffre::injection::ajouts(state, &s).await?;
    let auth = crate::registre::identifiants_pour(state, &s.definition.image).await;
    let detail = actions::demarrer(m, &s, &ajouts, auth.as_ref())
        .await
        .map_err(|e| echec(format!("dépendance {nom} non démarrée : {e}")))?;
    depot::regler_etat_voulu(state.base(), nom, EtatVoulu::Demarre).await?;
    crate::proxy::cibles::signaler(state, nom).await;
    Ok(Some(detail))
}

pub async fn assurer(state: &AppState, s: &Service) -> Result<Vec<String>, Erreur> {
    if s.definition.dependances.is_empty() {
        return Ok(vec![]);
    }
    let services = depot::lister(state.base()).await?;
    let ordre = ordre(&services, &s.nom).map_err(echec)?;
    let par_nom: BTreeMap<&str, &Service> = services.iter().map(|x| (x.nom.as_str(), x)).collect();
    let mut demarres = vec![];
    for nom in &ordre {
        let Some(x) = par_nom.get(nom.as_str()) else {
            continue;
        };
        for dep in &x.definition.dependances {
            if let Some(d) = par_nom.get(dep.service.as_str()) {
                attendre(state, d, dep.condition).await.map_err(echec)?;
            }
        }
        if *nom != s.nom && demarrer(state, nom).await?.is_some() {
            tracing::info!("{nom} démarré : dépendance de {}", s.nom);
            demarres.push(nom.clone());
        }
    }
    Ok(demarres)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(nom: &str, deps: &[&str]) -> Service {
        let mut d = super::super::exemple();
        d.dependances = deps
            .iter()
            .map(|s| super::super::Dependance {
                service: s.to_string(),
                condition: Condition::Demarre,
            })
            .collect();
        Service {
            nom: nom.into(),
            definition: d,
            etat_voulu: EtatVoulu::Demarre,
            cree_le: String::new(),
            modifie_le: String::new(),
        }
    }

    #[test]
    fn ordre_des_dependances() {
        let s = [
            service("web", &["api", "redis"]),
            service("api", &["base", "redis"]),
            service("base", &[]),
            service("redis", &[]),
            service("seul", &[]),
        ];
        assert_eq!(ordre(&s, "web").unwrap(), ["base", "redis", "api", "web"]);
        assert_eq!(ordre(&s, "base").unwrap(), ["base"]);
        assert_eq!(ordre_global(&s), ["base", "redis", "api", "web", "seul"]);
        let c = [
            service("a", &["b"]),
            service("b", &["c"]),
            service("c", &["b"]),
            service("d", &["x"]),
            service("e", &[]),
        ];
        assert_eq!(
            ordre(&c, "a").unwrap_err(),
            "cycle de dépendances : b → c → b"
        );
        assert_eq!(
            ordre(&c, "d").unwrap_err(),
            "dépendance inconnue : x (depends_on de d)"
        );
        assert_eq!(ordre_global(&c), ["e", "a", "b", "c", "d"]);
    }
}
