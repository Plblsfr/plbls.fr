use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::Method,
    middleware::{from_fn_with_state, map_response},
    response::Response,
    routing::{MethodRouter, delete, get, patch, post, put},
};

use crate::{
    albums, analyse, corbeille,
    droits::Droit,
    envois,
    etat::AppState,
    garde::{self, Garde},
    interne, lecture, medias, recherche, retouche, synchro, traitement,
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
                "annonce à l'app l'identité et les permissions, y compris sans pellicule:access",
            ),
            get(interne::moi),
        ),
        entree(Method::POST, "/uploads", a(), post(envois::creer)),
        entree(Method::GET, "/uploads/{id}", a(), get(envois::lire)),
        entree(
            Method::PUT,
            "/uploads/{id}",
            a(),
            put(envois::morceau).layer(DefaultBodyLimit::max(envois::MORCEAU_MAX)),
        ),
        entree(
            Method::POST,
            "/uploads/{id}/complete",
            a(),
            post(envois::terminer),
        ),
        entree(Method::GET, "/media", a(), get(medias::lister)),
        entree(Method::GET, "/media/{id}", a(), get(medias::lire)),
        entree(Method::PATCH, "/media/{id}", a(), patch(medias::modifier)),
        entree(
            Method::DELETE,
            "/media/{id}",
            a(),
            delete(medias::supprimer),
        ),
        entree(
            Method::POST,
            "/media/{id}/restore",
            a(),
            post(medias::restaurer),
        ),
        entree(
            Method::GET,
            "/media/{id}/original",
            a(),
            get(lecture::original),
        ),
        entree(
            Method::GET,
            "/media/{id}/thumbnail",
            a(),
            get(lecture::miniature),
        ),
        entree(
            Method::GET,
            "/media/{id}/preview",
            a(),
            get(lecture::apercu),
        ),
        entree(Method::GET, "/media/{id}/edited", a(), get(lecture::rendu)),
        entree(
            Method::GET,
            "/media/{id}/edited/thumbnail",
            a(),
            get(lecture::rendu_miniature),
        ),
        entree(Method::GET, "/media/{id}/edits", a(), get(retouche::lire)),
        entree(
            Method::PUT,
            "/media/{id}/edits",
            a(),
            put(retouche::deposer).layer(DefaultBodyLimit::max(retouche::CORPS_MAX)),
        ),
        entree(Method::GET, "/media/{id}/video", a(), get(lecture::video)),
        entree(
            Method::POST,
            "/media/{id}/stream",
            a(),
            post(lecture::billet),
        ),
        entree(
            Method::GET,
            "/media/{id}/stream",
            Garde::Public(
                "lecteur vidéo des apps sans cookie : billet signé lié au média, valable six heures",
            ),
            get(lecture::flux_billet),
        ),
        entree(
            Method::GET,
            "/media/{id}/analysis",
            a(),
            get(analyse::du_media),
        ),
        entree(
            Method::PUT,
            "/media/{id}/analysis",
            a(),
            put(analyse::deposer),
        ),
        entree(
            Method::GET,
            "/analysis/pending",
            a(),
            get(analyse::en_attente),
        ),
        entree(Method::GET, "/processing", a(), get(traitement::avancement)),
        entree(Method::GET, "/timeline", a(), get(recherche::frise)),
        entree(Method::GET, "/places", a(), get(recherche::lieux)),
        entree(Method::GET, "/memories", a(), get(recherche::souvenirs)),
        entree(Method::GET, "/people", a(), get(analyse::personnes)),
        entree(Method::PATCH, "/people/{id}", a(), patch(analyse::renommer)),
        entree(
            Method::POST,
            "/people/{id}/merge",
            a(),
            post(analyse::fusionner),
        ),
        entree(Method::DELETE, "/trash", a(), delete(corbeille::vider)),
        entree(Method::GET, "/sync", a(), get(synchro::synchroniser)),
        entree(
            Method::POST,
            "/devices/{device}/removed",
            a(),
            post(synchro::retires),
        ),
        entree(Method::GET, "/albums", a(), get(albums::lister)),
        entree(Method::POST, "/albums", a(), post(albums::creer)),
        entree(Method::GET, "/albums/{id}", a(), get(albums::lire)),
        entree(Method::PATCH, "/albums/{id}", a(), patch(albums::modifier)),
        entree(
            Method::DELETE,
            "/albums/{id}",
            a(),
            delete(albums::supprimer),
        ),
        entree(
            Method::POST,
            "/albums/{id}/media",
            a(),
            post(albums::ajouter),
        ),
        entree(
            Method::DELETE,
            "/albums/{id}/media/{media}",
            a(),
            delete(albums::retirer),
        ),
        entree(
            Method::POST,
            "/albums/{id}/shares",
            a(),
            post(albums::partager),
        ),
        entree(
            Method::DELETE,
            "/albums/{id}/shares/{share}",
            a(),
            delete(albums::departager),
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

    const OPENAPI: &str = include_str!("../../../docs/pellicule/openapi.yaml");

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
            "routes absentes de docs/pellicule/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/pellicule/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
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
