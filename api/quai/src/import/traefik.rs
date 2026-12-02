use std::collections::BTreeMap;

use crate::{
    moteur::Labels,
    proxy::route::{domaine_valide, prefixe_valide},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegleRoute {
    pub domaine: String,
    pub prefixe: String,
    pub port: u16,
    pub routeur: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Jeton {
    Nom(String),
    Texte(String),
    Ouvrante,
    Fermante,
    Virgule,
    Et,
    Ou,
    Non,
}

fn jetons(regle: &str) -> Result<Vec<Jeton>, String> {
    let mut sortie = vec![];
    let mut c = regle.chars().peekable();
    while let Some(x) = c.next() {
        match x {
            ' ' | '\t' | '\n' => {}
            '(' => sortie.push(Jeton::Ouvrante),
            ')' => sortie.push(Jeton::Fermante),
            ',' => sortie.push(Jeton::Virgule),
            '!' => sortie.push(Jeton::Non),
            '&' if c.next_if_eq(&'&').is_some() => sortie.push(Jeton::Et),
            '|' if c.next_if_eq(&'|').is_some() => sortie.push(Jeton::Ou),
            '`' | '"' | '\'' => {
                let mut t = String::new();
                loop {
                    match c.next() {
                        Some(f) if f == x => break,
                        Some(y) => t.push(y),
                        None => return Err("chaîne non fermée".into()),
                    }
                }
                sortie.push(Jeton::Texte(t));
            }
            y if y.is_ascii_alphanumeric() => {
                let mut n = String::from(y);
                while let Some(z) = c.next_if(|z| z.is_ascii_alphanumeric()) {
                    n.push(z);
                }
                sortie.push(Jeton::Nom(n));
            }
            y => return Err(format!("caractère inattendu « {y} »")),
        }
    }
    Ok(sortie)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Critere {
    Hote(String),
    Prefixe(String),
    Autre(String),
}

type Disjonction = Vec<Vec<Critere>>;

const TERMES_MAX: usize = 64;

struct Lecteur {
    jetons: Vec<Jeton>,
    i: usize,
}

impl Lecteur {
    fn voir(&self) -> Option<&Jeton> {
        self.jetons.get(self.i)
    }

    fn prendre(&mut self) -> Option<Jeton> {
        let j = self.jetons.get(self.i).cloned();
        self.i += 1;
        j
    }

    fn ou(&mut self) -> Result<Disjonction, String> {
        let mut d = self.et()?;
        while self.voir() == Some(&Jeton::Ou) {
            self.i += 1;
            d.extend(self.et()?);
            if d.len() > TERMES_MAX {
                return Err("règle trop longue".into());
            }
        }
        Ok(d)
    }

    fn et(&mut self) -> Result<Disjonction, String> {
        let mut d = self.facteur()?;
        while self.voir() == Some(&Jeton::Et) {
            self.i += 1;
            let droite = self.facteur()?;
            let mut produit = vec![];
            for a in &d {
                for b in &droite {
                    produit.push(a.iter().chain(b.iter()).cloned().collect());
                }
            }
            if produit.len() > TERMES_MAX {
                return Err("règle trop longue".into());
            }
            d = produit;
        }
        Ok(d)
    }

    fn facteur(&mut self) -> Result<Disjonction, String> {
        match self.prendre() {
            Some(Jeton::Ouvrante) => {
                let d = self.ou()?;
                match self.prendre() {
                    Some(Jeton::Fermante) => Ok(d),
                    _ => Err("« ) » attendue".into()),
                }
            }
            Some(Jeton::Non) => Err("négation « ! » non prise en charge".into()),
            Some(Jeton::Nom(n)) => {
                if self.prendre() != Some(Jeton::Ouvrante) {
                    return Err(format!("« ( » attendue après {n}"));
                }
                let mut args = vec![];
                loop {
                    match self.prendre() {
                        Some(Jeton::Texte(t)) => args.push(t),
                        Some(Jeton::Fermante) if args.is_empty() => break,
                        _ => return Err(format!("argument attendu dans {n}(…)")),
                    }
                    match self.prendre() {
                        Some(Jeton::Virgule) => {}
                        Some(Jeton::Fermante) => break,
                        _ => return Err(format!("« , » ou « ) » attendue dans {n}(…)")),
                    }
                }
                Ok(match n.as_str() {
                    "Host" => args.into_iter().map(|a| vec![Critere::Hote(a)]).collect(),
                    "PathPrefix" => args
                        .into_iter()
                        .map(|a| vec![Critere::Prefixe(a)])
                        .collect(),
                    _ => vec![vec![Critere::Autre(n)]],
                })
            }
            _ => Err("critère attendu".into()),
        }
    }
}

pub fn lire_regle(regle: &str) -> Result<Vec<(String, String)>, String> {
    let mut l = Lecteur {
        jetons: jetons(regle)?,
        i: 0,
    };
    let d = l.ou()?;
    if l.i != l.jetons.len() {
        return Err("texte en trop".into());
    }
    let mut sortie = vec![];
    for conj in d {
        let mut hotes = vec![];
        let mut prefixes = vec![];
        for c in conj {
            match c {
                Critere::Hote(h) => hotes.push(h),
                Critere::Prefixe(p) => prefixes.push(p),
                Critere::Autre(a) => {
                    return Err(format!(
                        "critère {a} non pris en charge (Host et PathPrefix seulement)"
                    ));
                }
            }
        }
        if hotes.len() != 1 || prefixes.len() > 1 {
            return Err("un Host et au plus un PathPrefix par alternative".into());
        }
        let domaine = hotes[0].trim().trim_end_matches('.').to_ascii_lowercase();
        let prefixe = prefixes
            .first()
            .map(|p| p.trim().trim_end_matches('/').to_string())
            .unwrap_or_default();
        if !domaine_valide(&domaine) {
            return Err(format!("domaine refusé ({domaine})"));
        }
        if !prefixe_valide(&prefixe) {
            return Err(format!("préfixe de chemin refusé ({prefixe})"));
        }
        sortie.push((domaine, prefixe));
    }
    Ok(sortie)
}

#[derive(Default)]
struct Routeur {
    regle: Option<String>,
    service: Option<String>,
    intergiciels: Vec<String>,
}

pub fn routes(labels: &Labels) -> (Vec<RegleRoute>, Vec<String>) {
    let mut avertissements = vec![];
    if labels
        .get("traefik.enable")
        .is_some_and(|v| v.eq_ignore_ascii_case("false"))
    {
        return (vec![], avertissements);
    }
    let mut routeurs: BTreeMap<&str, Routeur> = BTreeMap::new();
    let mut ports: BTreeMap<&str, Result<u16, String>> = BTreeMap::new();
    let mut autres = vec![];
    for (k, v) in labels {
        if let Some(reste) = k.strip_prefix("traefik.http.routers.") {
            let Some((nom, champ)) = reste.split_once('.') else {
                continue;
            };
            let r = routeurs.entry(nom).or_default();
            match champ {
                "rule" => r.regle = Some(v.clone()),
                "service" => r.service = Some(v.clone()),
                "middlewares" => {
                    r.intergiciels = v
                        .split(',')
                        .map(|m| m.trim().to_string())
                        .filter(|m| !m.is_empty())
                        .collect()
                }
                _ => {}
            }
        } else if let Some(reste) = k.strip_prefix("traefik.http.services.") {
            if let Some((nom, champ)) = reste.split_once('.') {
                match champ {
                    "loadbalancer.server.port" => {
                        ports.insert(
                            nom,
                            v.trim()
                                .parse::<u16>()
                                .ok()
                                .filter(|p| *p > 0)
                                .ok_or_else(|| v.clone()),
                        );
                    }
                    "loadbalancer.server.scheme" if v != "http" => {
                        avertissements.push(format!("{k}={v} : Quai joint les services en HTTP"));
                    }
                    _ => {}
                }
            }
        } else if k.starts_with("traefik.tcp.") || k.starts_with("traefik.udp.") {
            autres.push(k.clone());
        }
    }
    if !autres.is_empty() {
        avertissements.push(format!(
            "routeurs TCP ou UDP de Traefik non pris en charge : {}",
            autres.join(", ")
        ));
    }
    let mut sortie: Vec<RegleRoute> = vec![];
    for (nom, r) in &routeurs {
        let Some(regle) = &r.regle else {
            continue;
        };
        let port = match (&r.service, ports.len()) {
            (Some(s), _) => ports.get(s.trim_end_matches("@docker")),
            (None, 1) => ports.values().next(),
            _ => None,
        };
        let port = match port {
            Some(Ok(p)) => *p,
            Some(Err(v)) => {
                avertissements.push(format!("routeur {nom} : port invalide ({v})"));
                continue;
            }
            None => {
                avertissements.push(format!(
                    "routeur {nom} : port inconnu (traefik.http.services.<s>.loadbalancer.server.port)"
                ));
                continue;
            }
        };
        let gardes: Vec<&String> = r
            .intergiciels
            .iter()
            .filter(|m| !m.starts_with("redirect-to-https"))
            .collect();
        if !gardes.is_empty() {
            avertissements.push(format!(
                "routeur {nom} : middlewares non repris ({})",
                gardes
                    .iter()
                    .map(|m| m.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        match lire_regle(regle) {
            Ok(couples) => {
                for (domaine, prefixe) in couples {
                    if !sortie
                        .iter()
                        .any(|x| x.domaine == domaine && x.prefixe == prefixe)
                    {
                        sortie.push(RegleRoute {
                            domaine,
                            prefixe,
                            port,
                            routeur: nom.to_string(),
                        });
                    }
                }
            }
            Err(e) => avertissements.push(format!(
                "routeur {nom} : règle « {regle} » non reprise : {e}"
            )),
        }
    }
    (sortie, avertissements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regles() {
        assert_eq!(
            lire_regle("Host(`Chat.plbls.fr`)").unwrap(),
            [("chat.plbls.fr".to_string(), String::new())]
        );
        assert_eq!(
            lire_regle("(Host(`a.fr`) || Host(\"b.fr\")) && PathPrefix(`/api/`)").unwrap(),
            [
                ("a.fr".to_string(), "/api".to_string()),
                ("b.fr".to_string(), "/api".to_string())
            ]
        );
        assert_eq!(
            lire_regle("Host(`a.fr`, `b.fr`) && PathPrefix(`/`)")
                .unwrap()
                .len(),
            2
        );
        assert!(
            lire_regle("Host(`a.fr`) && Headers(`X`, `y`)")
                .unwrap_err()
                .contains("Headers")
        );
        assert!(lire_regle("PathPrefix(`/a`)").is_err());
        assert!(lire_regle("Host(`a.fr`) && Host(`b.fr`)").is_err());
        assert!(lire_regle("!Host(`a.fr`)").is_err());
        assert!(lire_regle("Host(`a.fr`").is_err());
        assert!(lire_regle("Host(`*.fr`)").is_err());
    }

    #[test]
    fn labels_dokploy() {
        let l: Labels = [
            ("traefik.enable", "true"),
            (
                "traefik.http.routers.app-web.rule",
                "Host(`estompe.plbls.fr`)",
            ),
            ("traefik.http.routers.app-web.entrypoints", "web"),
            (
                "traefik.http.routers.app-web.middlewares",
                "redirect-to-https@file",
            ),
            ("traefik.http.routers.app-web.service", "app-web"),
            (
                "traefik.http.routers.app-websecure.rule",
                "Host(`estompe.plbls.fr`)",
            ),
            (
                "traefik.http.routers.app-websecure.tls.certresolver",
                "letsencrypt",
            ),
            ("traefik.http.routers.app-websecure.service", "app-web"),
            (
                "traefik.http.routers.app-websecure.middlewares",
                "strip@docker",
            ),
            (
                "traefik.http.services.app-web.loadbalancer.server.port",
                "8080",
            ),
            ("traefik.tcp.routers.x.rule", "HostSNI(`*`)"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let (r, a) = routes(&l);
        assert_eq!(r.len(), 1);
        assert_eq!(
            (r[0].domaine.as_str(), r[0].prefixe.as_str(), r[0].port),
            ("estompe.plbls.fr", "", 8080)
        );
        assert_eq!(a.len(), 2, "{a:?}");
        assert!(a.iter().any(|x| x.contains("strip@docker")));
        let mut sans = l.clone();
        sans.insert("traefik.enable".into(), "false".into());
        assert!(routes(&sans).0.is_empty());
    }
}
