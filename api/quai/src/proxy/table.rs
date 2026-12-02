use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use super::route::{Options, Route, prefixe_couvre};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entree {
    pub route: i64,
    pub domaine: String,
    pub prefixe: String,
    pub service: String,
    pub port: u16,
    pub options: Options,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableRoutage {
    par_domaine: HashMap<String, Vec<Arc<Entree>>>,
    cibles: BTreeMap<String, IpAddr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    Aucune,
    SansCible(Arc<Entree>),
    Cible(Arc<Entree>, SocketAddr),
}

pub fn normaliser_hote(hote: &str) -> String {
    let sans_port = match hote.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') && p.chars().all(|c| c.is_ascii_digit()) => h,
        _ => hote,
    };
    sans_port.trim_end_matches('.').to_ascii_lowercase()
}

impl TableRoutage {
    pub fn new(routes: &[Route], cibles: BTreeMap<String, IpAddr>) -> Self {
        let mut par_domaine: HashMap<String, Vec<Arc<Entree>>> = HashMap::new();
        for r in routes {
            let d = &r.definition;
            par_domaine
                .entry(d.domaine.clone())
                .or_default()
                .push(Arc::new(Entree {
                    route: r.id,
                    domaine: d.domaine.clone(),
                    prefixe: d.prefixe.clone(),
                    service: d.service.clone(),
                    port: d.port,
                    options: d.options.clone(),
                }));
        }
        for v in par_domaine.values_mut() {
            v.sort_by_key(|e| std::cmp::Reverse(e.prefixe.len()));
        }
        Self {
            par_domaine,
            cibles,
        }
    }

    pub fn routes(&self) -> usize {
        self.par_domaine.values().map(Vec::len).sum()
    }

    pub fn domaines(&self) -> impl Iterator<Item = &str> {
        self.par_domaine.keys().map(String::as_str)
    }

    pub fn cible(&self, service: &str) -> Option<IpAddr> {
        self.cibles.get(service).copied()
    }

    pub fn cibles(&self) -> &BTreeMap<String, IpAddr> {
        &self.cibles
    }

    pub fn routee(&self, ip: IpAddr) -> bool {
        self.cibles.values().any(|c| *c == ip)
    }

    pub fn avec_cible(&self, service: &str, ip: IpAddr) -> Self {
        let mut t = self.clone();
        t.cibles.insert(service.to_string(), ip);
        t
    }

    pub fn resoudre(&self, hote: &str, chemin: &str) -> Resolution {
        let Some(entrees) = self.par_domaine.get(&normaliser_hote(hote)) else {
            return Resolution::Aucune;
        };
        let Some(e) = entrees.iter().find(|e| prefixe_couvre(&e.prefixe, chemin)) else {
            return Resolution::Aucune;
        };
        match self.cibles.get(&e.service) {
            Some(ip) => Resolution::Cible(e.clone(), SocketAddr::new(*ip, e.port)),
            None => Resolution::SansCible(e.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::route::Definition;

    fn route(id: i64, domaine: &str, prefixe: &str, service: &str, port: u16) -> Route {
        Route {
            id,
            definition: Definition {
                domaine: domaine.into(),
                prefixe: prefixe.into(),
                service: service.into(),
                port,
                options: Options::default(),
            },
            cree_le: String::new(),
            modifie_le: String::new(),
        }
    }

    fn table() -> TableRoutage {
        TableRoutage::new(
            &[
                route(1, "estompe.plbls.fr", "", "web", 80),
                route(2, "estompe.plbls.fr", "/api", "api", 8080),
                route(3, "estompe.plbls.fr", "/api/medias", "medias", 9000),
                route(4, "regie.plbls.fr", "", "regie", 3000),
                route(5, "autre.plbls.fr", "/seul", "seul", 1),
            ],
            BTreeMap::from([
                ("web".to_string(), "172.18.0.2".parse().unwrap()),
                ("api".to_string(), "172.18.0.3".parse().unwrap()),
                ("medias".to_string(), "172.18.0.4".parse().unwrap()),
                ("seul".to_string(), "172.18.0.9".parse().unwrap()),
            ]),
        )
    }

    fn cible(r: Resolution) -> Option<(i64, String)> {
        match r {
            Resolution::Cible(e, a) => Some((e.route, a.to_string())),
            _ => None,
        }
    }

    #[test]
    fn domaine_puis_plus_long_prefixe() {
        let t = table();
        assert_eq!(t.routes(), 5);
        let cas = [
            ("estompe.plbls.fr", "/", Some((1, "172.18.0.2:80"))),
            ("Estompe.PLBLS.fr:443", "/x", Some((1, "172.18.0.2:80"))),
            ("estompe.plbls.fr.", "/apix", Some((1, "172.18.0.2:80"))),
            ("estompe.plbls.fr", "/api", Some((2, "172.18.0.3:8080"))),
            (
                "estompe.plbls.fr",
                "/api/v1/x",
                Some((2, "172.18.0.3:8080")),
            ),
            (
                "estompe.plbls.fr",
                "/api/medias/1",
                Some((3, "172.18.0.4:9000")),
            ),
            ("autre.plbls.fr", "/seul/x", Some((5, "172.18.0.9:1"))),
        ];
        for (hote, chemin, attendu) in cas {
            assert_eq!(
                cible(t.resoudre(hote, chemin)),
                attendu.map(|(i, a)| (i, a.to_string())),
                "{hote}{chemin}"
            );
        }
        assert_eq!(t.resoudre("inconnu.plbls.fr", "/"), Resolution::Aucune);
        assert_eq!(t.resoudre("autre.plbls.fr", "/"), Resolution::Aucune);
        assert!(matches!(
            t.resoudre("regie.plbls.fr", "/"),
            Resolution::SansCible(e) if e.service == "regie"
        ));
    }

    #[test]
    fn bascule_ne_change_que_la_cible_du_service() {
        let t = table();
        let ip: IpAddr = "172.18.0.20".parse().unwrap();
        let u = t.avec_cible("api", ip);
        assert_eq!(
            cible(u.resoudre("estompe.plbls.fr", "/api")),
            Some((2, "172.18.0.20:8080".into()))
        );
        assert_eq!(
            cible(u.resoudre("estompe.plbls.fr", "/")),
            Some((1, "172.18.0.2:80".into()))
        );
        assert!(u.routee(ip) && !u.routee("172.18.0.3".parse().unwrap()));
        assert!(t.routee("172.18.0.3".parse().unwrap()));
    }

    #[test]
    fn hotes_normalises() {
        assert_eq!(normaliser_hote("A.fr:8443"), "a.fr");
        assert_eq!(normaliser_hote("a.fr."), "a.fr");
        assert_eq!(normaliser_hote("[::1]"), "[::1]");
    }
}
