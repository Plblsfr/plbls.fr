use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, Method, header},
    middleware::map_response_with_state,
    response::Response,
    routing::{MethodRouter, any, delete, get, patch, post, put},
};
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};

use crate::{
    appareils, attente, composes, deploiement,
    entree::{self, Entrant, Garde},
    essais,
    etat::AppState,
    interne, postgres, relais, sauvegardes, serveurs, services, signalements, terminal, variables,
    verrou,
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

pub fn table(capture_max: usize) -> Vec<Entree> {
    let admin = || Garde::Admin;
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
        entree(Method::GET, "/api/moi", admin(), get(moi)),
        entree(
            Method::POST,
            "/api/verrou/defi",
            Garde::AdminVerrouille,
            post(verrou::defier),
        ),
        entree(
            Method::POST,
            "/api/verrou",
            Garde::AdminVerrouille,
            post(verrou::ouvrir),
        ),
        entree(
            Method::DELETE,
            "/api/verrou",
            Garde::AdminVerrouille,
            delete(verrou::fermer),
        ),
        entree(
            Method::GET,
            "/api/verrou/appareils",
            admin(),
            get(appareils::lister),
        ),
        entree(
            Method::POST,
            "/api/verrou/appareils",
            admin(),
            post(appareils::ajouter),
        ),
        entree(
            Method::DELETE,
            "/api/verrou/appareils/{id}",
            admin(),
            delete(appareils::retirer),
        ),
        entree(
            Method::POST,
            "/api/verrou/appareils/{id}/defi",
            Garde::AdminVerrouille,
            post(appareils::defier),
        ),
        entree(
            Method::POST,
            "/api/verrou/appareils/{id}/ouvrir",
            Garde::AdminVerrouille,
            post(appareils::ouvrir),
        ),
        entree(Method::GET, "/api/attente", admin(), get(attente::lire)),
        entree(
            Method::GET,
            "/api/attente/nombre",
            Garde::AdminDepuisPlbls,
            get(attente::nombre),
        ),
        entree(
            Method::GET,
            "/api/deploiement",
            admin(),
            get(deploiement::lire),
        ),
        entree(
            Method::POST,
            "/api/deploiement/lancer",
            admin(),
            post(deploiement::lancer),
        ),
        entree(
            Method::GET,
            "/api/deploiement/services",
            admin(),
            get(deploiement::services),
        ),
        entree(
            Method::GET,
            "/api/deploiement/historique",
            admin(),
            get(deploiement::historique),
        ),
        entree(
            Method::POST,
            "/api/deploiement/confirmer",
            admin(),
            post(deploiement::confirmer),
        ),
        entree(
            Method::POST,
            "/api/deploiement/arreter",
            admin(),
            post(deploiement::arreter),
        ),
        entree(Method::GET, "/api/composes", admin(), get(composes::lister)),
        entree(Method::GET, "/api/serveurs", admin(), get(serveurs::lister)),
        entree(
            Method::PUT,
            "/api/serveurs/{uuid}/menage",
            Garde::AdminProuve,
            put(serveurs::regler_menage),
        ),
        entree(
            Method::POST,
            "/api/serveurs/{uuid}/menage",
            admin(),
            post(serveurs::faire_menage),
        ),
        entree(
            Method::GET,
            "/api/serveurs/{uuid}/proxy",
            Garde::AdminProuve,
            get(serveurs::lire_proxy),
        ),
        entree(
            Method::PUT,
            "/api/serveurs/{uuid}/proxy",
            Garde::AdminProuve,
            put(serveurs::ecrire_proxy),
        ),
        entree(
            Method::POST,
            "/api/serveurs/{uuid}/proxy/redemarrer",
            Garde::AdminProuve,
            post(serveurs::redemarrer_proxy),
        ),
        entree(
            Method::GET,
            "/api/services/{genre}/{uuid}",
            admin(),
            get(services::lire),
        ),
        entree(
            Method::GET,
            "/api/services/{genre}/{uuid}/journal",
            admin(),
            get(services::journal),
        ),
        entree(
            Method::POST,
            "/api/services/{genre}/{uuid}/action",
            admin(),
            post(services::agir),
        ),
        entree(
            Method::POST,
            "/api/services/{genre}/{uuid}/commande",
            Garde::AdminProuve,
            post(services::commander),
        ),
        entree(
            Method::GET,
            "/api/services/{genre}/{uuid}/commande/{tache}",
            admin(),
            get(services::resultat),
        ),
        entree(
            Method::GET,
            "/api/services/{genre}/{uuid}/volumes",
            admin(),
            get(sauvegardes::lister),
        ),
        entree(
            Method::PUT,
            "/api/services/{genre}/{uuid}/volumes/{id}",
            admin(),
            put(sauvegardes::programmer),
        ),
        entree(
            Method::POST,
            "/api/services/{genre}/{uuid}/volumes/{id}/copie",
            admin(),
            post(sauvegardes::copier),
        ),
        entree(
            Method::GET,
            "/api/terminal",
            Garde::AdminProuve,
            get(terminal::lire),
        ),
        entree(
            Method::GET,
            "/api/terminal/session",
            Garde::AdminProuve,
            get(terminal::ouvrir),
        ),
        entree(
            Method::POST,
            "/api/composes",
            admin(),
            post(composes::enregistrer),
        ),
        entree(
            Method::GET,
            "/api/variables",
            admin(),
            get(variables::lister),
        ),
        entree(
            Method::POST,
            "/api/variables/reveler",
            admin(),
            post(variables::reveler),
        ),
        entree(
            Method::POST,
            "/api/variables/appliquer",
            admin(),
            post(variables::appliquer),
        ),
        entree(
            Method::DELETE,
            "/api/variables/attente",
            admin(),
            delete(variables::oublier),
        ),
        entree(
            Method::PUT,
            "/api/variables/reglages/{cle}",
            admin(),
            put(variables::regler),
        ),
        entree(Method::GET, "/api/postgres", admin(), get(postgres::lister)),
        entree(
            Method::GET,
            "/api/postgres/{serveur}/{base}",
            admin(),
            get(postgres::schemas),
        ),
        entree(
            Method::POST,
            "/api/postgres/{serveur}/{base}",
            Garde::AdminProuve,
            post(postgres::executer),
        ),
        entree(
            Method::GET,
            "/api/postgres/{serveur}/{base}/{schema}/{table}",
            admin(),
            get(postgres::table),
        ),
        entree(
            Method::GET,
            "/api/postgres/{serveur}/{base}/{schema}/{table}/lignes",
            admin(),
            get(postgres::lignes),
        ),
        entree(
            Method::GET,
            "/api/essais/{serveur}",
            admin(),
            get(essais::lire),
        ),
        entree(
            Method::POST,
            "/api/essais/{serveur}",
            Garde::AdminProuve,
            post(essais::lancer),
        ),
        entree(
            Method::POST,
            "/api/signalements",
            Garde::Connecte,
            post(signalements::creer),
        ),
        entree(
            Method::GET,
            "/api/signalements",
            Garde::Connecte,
            get(signalements::les_miens),
        ),
        entree(
            Method::POST,
            "/api/signalements/{id}/captures",
            Garde::Connecte,
            post(signalements::joindre).layer(DefaultBodyLimit::max(capture_max)),
        ),
        entree(
            Method::GET,
            "/api/admin/signalements",
            admin(),
            get(signalements::lister),
        ),
        entree(
            Method::GET,
            "/api/admin/signalements/{id}",
            admin(),
            get(signalements::lire),
        ),
        entree(
            Method::PATCH,
            "/api/admin/signalements/{id}",
            admin(),
            patch(signalements::modifier),
        ),
        entree(
            Method::DELETE,
            "/api/admin/signalements/{id}",
            admin(),
            delete(signalements::supprimer),
        ),
        entree(
            Method::GET,
            "/api/admin/captures/{id}",
            admin(),
            get(signalements::capture),
        ),
    ]
}

async fn moi(
    axum::extract::State(state): axum::extract::State<AppState>,
    Entrant(a): Entrant,
) -> Response {
    crate::http::ok(&json!({
        "sub": a.sub,
        "name": a.nom,
        "plbls": state.config().plbls_url,
        "gateway": state.config().gateway_publique,
        "lock_minutes": state.config().verrou_minutes,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn securite(
    axum::extract::State(state): axum::extract::State<AppState>,
    mut r: Response,
) -> Response {
    let gateway = &state.config().gateway_publique;
    let origine = gateway
        .match_indices('/')
        .nth(2)
        .map_or(gateway.as_str(), |(i, _)| &gateway[..i]);
    let csp = format!(
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; \
         img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; form-action {origine}; \
         base-uri 'none'; frame-ancestors 'none'"
    );
    let h = r.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if let Ok(csp) = HeaderValue::from_str(&csp) {
        h.entry(header::CONTENT_SECURITY_POLICY).or_insert(csp);
    }
    h.entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    r
}

fn servies(state: &AppState, publiques: bool) -> Router<AppState> {
    table(state.config().capture_mo.saturating_mul(1 << 20))
        .into_iter()
        .filter(|(route, _)| match route.garde {
            Garde::Public(_) => true,
            Garde::Connecte | Garde::AdminDepuisPlbls => publiques,
            Garde::Admin | Garde::AdminProuve | Garde::AdminVerrouille => !publiques,
        })
        .fold(Router::new(), |r, (route, mr)| {
            let garde = (state.clone(), route.garde);
            r.route(
                route.chemin,
                mr.route_layer(axum::middleware::from_fn_with_state(garde, entree::garder)),
            )
        })
}

pub fn routeur_public(state: AppState) -> Router {
    servies(&state, true)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            entree::cors,
        ))
        .layer(map_response_with_state(state.clone(), securite))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(state)
}

pub fn routeur(state: AppState) -> Router {
    let web = &state.config().web;
    servies(&state, false)
        .route(
            "/api/{*reste}",
            any(relais::relayer)
                .layer::<_, std::convert::Infallible>(axum::middleware::from_fn_with_state(
                    (state.clone(), Garde::Admin),
                    entree::garder,
                ))
                .layer(DefaultBodyLimit::disable()),
        )
        .fallback_service(ServeDir::new(web).fallback(ServeFile::new(web.join("index.html"))))
        .layer(map_response_with_state(state.clone(), securite))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OPENAPI: &str = include_str!("../../../docs/taniere/openapi.yaml");

    type Paires = BTreeSet<(String, String)>;

    fn du_code() -> Paires {
        table(1)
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
        for (route, _) in table(1) {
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
            "routes absentes de docs/taniere/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/taniere/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
        );
    }

    #[test]
    fn ecart_detecte_dans_les_deux_sens() {
        let renommee = OPENAPI.replace("\n  /api/moi:\n", "\n  /autre:\n");
        let (manquantes, en_trop) = ecarts(&du_code(), &documentees(&renommee));
        assert_eq!(manquantes, ["GET /api/moi"]);
        assert_eq!(en_trop, ["GET /autre"]);
    }
}
