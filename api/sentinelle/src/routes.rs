use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::Method,
    middleware::from_fn_with_state,
    routing::{MethodRouter, delete, get, post},
};

use crate::{
    anomalies, bannis,
    etat::AppState,
    failles,
    garde::{self, Garde},
    interne, journaux,
};

pub struct Route {
    pub methode: Method,
    pub chemin: &'static str,
    pub garde: Garde,
}

pub type Entree = (Route, MethodRouter<AppState>);

fn entree(
    methode: Method,
    chemin: &'static str,
    garde: Garde,
    mr: MethodRouter<AppState>,
) -> Entree {
    (
        Route {
            methode,
            chemin,
            garde,
        },
        mr,
    )
}

pub fn table() -> Vec<Entree> {
    let admin = || Garde::Taniere;
    vec![
        entree(
            Method::GET,
            "/healthz",
            Garde::Public("santé du processus, sans donnée"),
            get(interne::sante),
        ),
        entree(
            Method::GET,
            "/readyz",
            Garde::Public("disponibilité de la base, sans donnée"),
            get(interne::pret),
        ),
        entree(
            Method::POST,
            commun::journal::RECEPTION,
            Garde::Service("lots de journaux envoyés par les services avec SENTINELLE_TOKEN"),
            post(journaux::recevoir),
        ),
        entree(
            Method::POST,
            "/internal/bans",
            Garde::Service("adresses bannies, lues par l'agent du VPS avec SENTINELLE_TOKEN"),
            post(bannis::accorder),
        ),
        entree(
            Method::POST,
            "/analyses",
            Garde::Analyse(
                "résultats de l'analyse quotidienne, envoyés par GitHub avec SENTINELLE_ANALYSE_TOKEN",
            ),
            post(failles::recevoir),
        ),
        entree(Method::GET, "/flaws", admin(), get(failles::lister)),
        entree(Method::GET, "/overview", admin(), get(anomalies::apercu)),
        entree(Method::GET, "/logs", admin(), get(journaux::lister)),
        entree(Method::GET, "/bans", admin(), get(bannis::lister)),
        entree(Method::POST, "/bans", admin(), post(bannis::bannir)),
        entree(Method::DELETE, "/bans", admin(), delete(bannis::debannir)),
    ]
}

const CORPS_MAX: usize = 8 * 1024 * 1024;

pub fn routeur(state: AppState) -> Router {
    let mut r: Router<AppState> = Router::new();
    for (route, mr) in table() {
        let couche = from_fn_with_state((state.clone(), route.garde), garde::garder);
        r = r.route(route.chemin, mr.route_layer(couche));
    }
    r.fallback(|| async { crate::http::introuvable() })
        .layer(DefaultBodyLimit::max(CORPS_MAX))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OPENAPI: &str = include_str!("../../../docs/sentinelle/openapi.yaml");

    type Paires = BTreeSet<(String, String)>;

    fn du_code() -> Paires {
        table()
            .iter()
            .map(|(r, _)| {
                (
                    r.methode.as_str().to_ascii_lowercase(),
                    r.chemin.to_string(),
                )
            })
            .collect()
    }

    fn documentees(texte: &str) -> Paires {
        let doc: serde_json::Value = serde_norway::from_str(texte).expect("openapi.yaml lisible");
        doc["paths"]
            .as_object()
            .expect("paths")
            .iter()
            .flat_map(|(chemin, c)| {
                c.as_object()
                    .into_iter()
                    .flat_map(|o| o.keys())
                    .filter(|k| *k != "parameters")
                    .map(move |m| (m.to_string(), chemin.clone()))
            })
            .collect()
    }

    fn ecarts(code: &Paires, doc: &Paires) -> (Vec<String>, Vec<String>) {
        let texte = |s: &mut dyn Iterator<Item = &(String, String)>| {
            s.map(|(m, c)| format!("{} {c}", m.to_ascii_uppercase()))
                .collect::<Vec<_>>()
        };
        (
            texte(&mut code.difference(doc)),
            texte(&mut doc.difference(code)),
        )
    }

    #[test]
    fn chaque_route_a_une_permission_ou_une_exception_motivee() {
        let mut vues = std::collections::HashSet::new();
        for (route, _) in table() {
            assert!(
                vues.insert((route.methode.clone(), route.chemin)),
                "{} {} en double",
                route.methode,
                route.chemin
            );
            if let Some(m) = route.garde.motif() {
                assert!(
                    m.split_whitespace().count() >= 4,
                    "{} {} : exception sans motif",
                    route.methode,
                    route.chemin
                );
            }
        }
    }

    #[test]
    fn routes_et_openapi_identiques() {
        let (manquantes, en_trop) = ecarts(&du_code(), &documentees(OPENAPI));
        assert!(
            manquantes.is_empty(),
            "routes absentes de docs/sentinelle/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/sentinelle/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
        );
    }

    #[test]
    fn ecart_detecte_dans_les_deux_sens() {
        let renommee = OPENAPI.replace("\n  /overview:\n", "\n  /autre:\n");
        let (manquantes, en_trop) = ecarts(&du_code(), &documentees(&renommee));
        assert_eq!(manquantes, ["GET /overview"]);
        assert_eq!(en_trop, ["GET /autre"]);
    }
}
