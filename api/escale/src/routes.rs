use axum::{
    Router,
    http::Method,
    middleware::{from_fn_with_state, map_response},
    response::Response,
    routing::{MethodRouter, delete, get, patch, post, put},
};

use crate::{
    alertes, carte_routiere,
    droits::Droit,
    etat::AppState,
    garde::{self, Garde},
    interne, meteo, recherche, statistiques, voyages,
};

pub struct Route {
    pub methode: Method,
    pub chemin: &'static str,
    pub garde: Garde,
}

pub type Entree = (Route, MethodRouter<AppState>);

pub fn entree(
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
    let a = || Garde::Droit(Droit::Escale);
    let v = || Garde::Droit(Droit::Virage);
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
            Method::GET,
            "/me",
            Garde::Session(
                "annonce à l'app l'identité et les permissions, y compris sans escale:access",
            ),
            get(interne::moi),
        ),
        entree(
            Method::GET,
            "/voyages/vehicules",
            a(),
            get(voyages::lister_vehicules),
        ),
        entree(
            Method::POST,
            "/voyages/vehicules",
            a(),
            post(voyages::creer_vehicule),
        ),
        entree(
            Method::PUT,
            "/voyages/vehicules/{vid}",
            a(),
            put(voyages::modifier_vehicule),
        ),
        entree(
            Method::DELETE,
            "/voyages/vehicules/{vid}",
            a(),
            delete(voyages::supprimer_vehicule),
        ),
        entree(Method::GET, "/voyages", a(), get(voyages::lister_voyages)),
        entree(Method::POST, "/voyages", a(), post(voyages::creer_voyage)),
        entree(
            Method::GET,
            "/voyages/hebergements",
            a(),
            get(voyages::rechercher_hebergements),
        ),
        entree(
            Method::GET,
            "/voyages/partages/{id}",
            a(),
            get(voyages::lire_partage),
        ),
        entree(Method::GET, "/voyages/{id}", a(), get(voyages::lire_voyage)),
        entree(
            Method::PATCH,
            "/voyages/{id}",
            a(),
            patch(voyages::modifier_voyage),
        ),
        entree(
            Method::DELETE,
            "/voyages/{id}",
            a(),
            delete(voyages::supprimer_voyage),
        ),
        entree(
            Method::PUT,
            "/voyages/{id}/etapes",
            a(),
            put(voyages::remplacer_etapes),
        ),
        entree(
            Method::PATCH,
            "/voyages/{id}/etapes/{eid}",
            a(),
            patch(voyages::modifier_etape),
        ),
        entree(
            Method::POST,
            "/voyages/{id}/calcul",
            a(),
            post(voyages::calculer),
        ),
        entree(
            Method::POST,
            "/trajets",
            v(),
            post(voyages::calculer_trajets),
        ),
        entree(
            Method::POST,
            "/trajets/carburant",
            v(),
            post(voyages::carburant_du_trajet),
        ),
        entree(
            Method::GET,
            "/virage/invitation",
            v(),
            get(interne::invitation_virage),
        ),
        entree(
            Method::POST,
            "/virage/statistiques",
            v(),
            post(statistiques::recevoir),
        ),
        entree(
            Method::DELETE,
            "/virage/statistiques",
            v(),
            delete(statistiques::effacer),
        ),
        entree(Method::GET, "/alertes", v(), get(alertes::lister)),
        entree(Method::GET, "/lieux", v(), get(alertes::lieux)),
        entree(Method::GET, "/meteo", v(), get(meteo::pluie)),
        entree(Method::GET, "/recherche", v(), get(recherche::chercher)),
        entree(
            Method::GET,
            "/carte-routiere",
            v(),
            get(carte_routiere::version),
        ),
        entree(
            Method::GET,
            "/carte-routiere/{version}/{niveau}/{tuile}",
            v(),
            get(carte_routiere::tuile),
        ),
    ]
}

async fn securite(mut r: Response) -> Response {
    let h = r.headers_mut();
    h.insert(
        "x-content-type-options",
        "nosniff".parse().expect("en-tête"),
    );
    h.insert("referrer-policy", "no-referrer".parse().expect("en-tête"));
    r
}

pub fn construire(state: AppState, entrees: Vec<Entree>) -> Router {
    let mut r: Router<AppState> = Router::new();
    for (route, mr) in entrees {
        let couche = from_fn_with_state((state.clone(), route.garde), garde::garder);
        r = r.route(route.chemin, mr.route_layer(couche));
    }
    r.fallback(|| async { crate::http::introuvable() })
        .layer(from_fn_with_state(state.clone(), garde::politique_origine))
        .layer(map_response(securite))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(state)
}

pub fn routeur(state: AppState) -> Router {
    construire(state, table())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OPENAPI: &str = include_str!("../../../docs/escale/openapi.yaml");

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
            "routes absentes de docs/escale/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/escale/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
        );
    }

    #[test]
    fn ecart_detecte_dans_les_deux_sens() {
        let sans_me = OPENAPI.replace("\n  /me:\n", "\n  /moi:\n");
        let (manquantes, en_trop) = ecarts(&du_code(), &documentees(&sans_me));
        assert_eq!(manquantes, ["GET /me"]);
        assert_eq!(en_trop, ["GET /moi"]);
    }
}
