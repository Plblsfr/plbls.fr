use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::Method,
    middleware::{from_fn_with_state, map_response},
    response::Response,
    routing::{MethodRouter, delete, get, patch, post, put},
};

use crate::{
    corbeille, dossiers,
    droits::Droit,
    etat::AppState,
    fichiers,
    garde::{self, Garde},
    interne, notes, partages, recherche, synchro,
};

pub const CORPS_NOTE_MAX: usize = 2 * 1024 * 1024;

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

pub fn table(fichier_max: usize) -> Vec<Entree> {
    let a = || Garde::Droit(Droit::Acces);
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
                "annonce à l'app l'identité et les permissions, y compris sans griffon:access",
            ),
            get(interne::moi),
        ),
        entree(Method::GET, "/sync", a(), get(synchro::synchroniser)),
        entree(Method::POST, "/folders", a(), post(dossiers::creer)),
        entree(
            Method::PATCH,
            "/folders/{id}",
            a(),
            patch(dossiers::modifier),
        ),
        entree(
            Method::DELETE,
            "/folders/{id}",
            a(),
            delete(dossiers::supprimer),
        ),
        entree(
            Method::POST,
            "/folders/{id}/restore",
            a(),
            post(dossiers::restaurer),
        ),
        entree(
            Method::POST,
            "/notes",
            a(),
            post(notes::creer).layer(DefaultBodyLimit::max(CORPS_NOTE_MAX)),
        ),
        entree(Method::GET, "/notes/{id}", a(), get(notes::lire)),
        entree(
            Method::PUT,
            "/notes/{id}",
            a(),
            put(notes::modifier).layer(DefaultBodyLimit::max(CORPS_NOTE_MAX)),
        ),
        entree(Method::DELETE, "/notes/{id}", a(), delete(notes::supprimer)),
        entree(
            Method::POST,
            "/notes/{id}/restore",
            a(),
            post(notes::restaurer),
        ),
        entree(
            Method::POST,
            "/notes/{id}/files",
            a(),
            post(fichiers::envoyer).layer(DefaultBodyLimit::max(fichier_max)),
        ),
        entree(Method::GET, "/files/{id}", a(), get(fichiers::lire)),
        entree(
            Method::DELETE,
            "/files/{id}",
            a(),
            delete(fichiers::supprimer),
        ),
        entree(Method::DELETE, "/trash", a(), delete(corbeille::vider)),
        entree(Method::GET, "/search", a(), get(recherche::chercher)),
        entree(Method::GET, "/shares", a(), get(partages::lister)),
        entree(Method::POST, "/shares", a(), post(partages::creer)),
        entree(
            Method::DELETE,
            "/shares/{id}",
            a(),
            delete(partages::supprimer),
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
    {
        let t = table(state.config().fichier_max);
        construire(state, t)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OPENAPI: &str = include_str!("../../../docs/griffon/openapi.yaml");

    type Paires = BTreeSet<(String, String)>;

    fn du_code() -> Paires {
        table(0)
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
        for (route, _) in table(0) {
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
            "routes absentes de docs/griffon/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/griffon/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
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
