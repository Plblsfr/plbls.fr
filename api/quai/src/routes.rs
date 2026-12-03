use axum::{
    Router,
    http::Method,
    middleware::{from_fn_with_state, map_response},
    response::Response,
    routing::{MethodRouter, delete, get, post, put},
};

use crate::{
    adoption, alertes, coffre, console, deploiement, dns,
    droits::Droit,
    etat::AppState,
    garde::{self, Garde},
    import, interne, journal, journaux, maj, metriques, proxy, reconciliation, registre,
    ressources, sauvegarde, services, sondes,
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
    vec![
        entree(
            Method::GET,
            "/healthz",
            Garde::Public("santé du processus, sans donnée"),
            get(interne::sante),
        ),
        entree(
            Method::GET,
            "/console",
            Garde::Public("page statique de la console locale, sans donnée"),
            get(console::page),
        ),
        entree(
            Method::GET,
            "/console/",
            Garde::Public("page statique de la console locale, sans donnée"),
            get(console::page),
        ),
        entree(
            Method::GET,
            "/console/status",
            Garde::Public("état d'ouverture de la console, lu avant toute connexion, sans secret"),
            get(console::statut),
        ),
        entree(
            Method::GET,
            "/console/{*path}",
            Garde::Public("fichiers statiques embarqués de la console locale, sans donnée"),
            get(console::fichier),
        ),
        entree(
            Method::GET,
            "/me",
            Garde::Session(
                "annonce à l'app l'identité et les trois permissions, y compris sans aucune",
            ),
            get(interne::moi),
        ),
        entree(
            Method::GET,
            "/update",
            Garde::Droit(Droit::Lire),
            get(maj::http::lire),
        ),
        entree(
            Method::POST,
            "/update/check",
            Garde::Droit(Droit::Administrer),
            post(maj::http::verifier),
        ),
        entree(
            Method::POST,
            "/update",
            Garde::Droit(Droit::Administrer),
            post(maj::http::lancer),
        ),
        entree(
            Method::GET,
            "/services",
            Garde::Droit(Droit::Lire),
            get(services::http::lister),
        ),
        entree(
            Method::POST,
            "/services",
            Garde::Droit(Droit::Administrer),
            post(services::http::creer),
        ),
        entree(
            Method::GET,
            "/services/{name}",
            Garde::Droit(Droit::Lire),
            get(services::http::lire),
        ),
        entree(
            Method::PUT,
            "/services/{name}",
            Garde::Droit(Droit::Administrer),
            put(services::http::modifier),
        ),
        entree(
            Method::DELETE,
            "/services/{name}",
            Garde::Droit(Droit::Administrer),
            delete(services::http::supprimer),
        ),
        entree(
            Method::PUT,
            "/services/{name}/image",
            Garde::Droit(Droit::Administrer),
            put(services::http::changer_image),
        ),
        entree(
            Method::GET,
            "/services/{name}/tags",
            Garde::Droit(Droit::Lire),
            get(registre::http::tags),
        ),
        entree(
            Method::GET,
            "/services/{name}/metrics",
            Garde::Droit(Droit::Lire),
            get(metriques::http::service),
        ),
        entree(
            Method::GET,
            "/services/{name}/health",
            Garde::Droit(Droit::Lire),
            get(metriques::sante::lire),
        ),
        entree(
            Method::GET,
            "/services/{name}/logs",
            Garde::Droit(Droit::Lire),
            get(journaux::http::lister),
        ),
        entree(
            Method::GET,
            "/services/{name}/logs/stream",
            Garde::Droit(Droit::Lire),
            get(journaux::http::suivre),
        ),
        entree(
            Method::PUT,
            "/services/{name}/logs/retention",
            Garde::Droit(Droit::Administrer),
            put(journaux::http::regler_retention),
        ),
        entree(
            Method::POST,
            "/services/{name}/start",
            Garde::Droit(Droit::Operer),
            post(services::http::demarrer),
        ),
        entree(
            Method::POST,
            "/services/{name}/stop",
            Garde::Droit(Droit::Operer),
            post(services::http::arreter),
        ),
        entree(
            Method::POST,
            "/services/{name}/restart",
            Garde::Droit(Droit::Operer),
            post(services::http::redemarrer),
        ),
        entree(
            Method::GET,
            "/services/{name}/init-dump",
            Garde::Droit(Droit::Administrer),
            get(services::dump::consulter),
        ),
        entree(
            Method::PUT,
            "/services/{name}/init-dump",
            Garde::Droit(Droit::Administrer),
            put(services::dump::envoyer),
        ),
        entree(
            Method::DELETE,
            "/services/{name}/init-dump",
            Garde::Droit(Droit::Administrer),
            delete(services::dump::supprimer),
        ),
        entree(
            Method::POST,
            "/services/{name}/takeover",
            Garde::Droit(Droit::Operer),
            post(deploiement::http::reprendre),
        ),
        entree(
            Method::POST,
            "/services/{name}/handback",
            Garde::Droit(Droit::Operer),
            post(services::origine::rendre),
        ),
        entree(
            Method::POST,
            "/services/{name}/release-origin",
            Garde::Droit(Droit::Administrer),
            post(services::origine::liberer_origine),
        ),
        entree(
            Method::GET,
            "/services/{name}/deployments",
            Garde::Droit(Droit::Lire),
            get(deploiement::http::lister),
        ),
        entree(
            Method::POST,
            "/services/{name}/deployments",
            Garde::Droit(Droit::Operer),
            post(deploiement::http::creer),
        ),
        entree(
            Method::GET,
            "/services/{name}/deployments/{id}",
            Garde::Droit(Droit::Lire),
            get(deploiement::http::lire),
        ),
        entree(
            Method::GET,
            "/services/{name}/deployments/{id}/events",
            Garde::Droit(Droit::Lire),
            get(deploiement::http::suivre),
        ),
        entree(
            Method::POST,
            "/services/{name}/deployments/{id}/rollback",
            Garde::Droit(Droit::Operer),
            post(deploiement::http::retour),
        ),
        entree(
            Method::POST,
            "/services/{name}/deployments/{id}/cancel",
            Garde::Droit(Droit::Operer),
            post(deploiement::http::annuler),
        ),
        entree(
            Method::GET,
            "/routes",
            Garde::Droit(Droit::Lire),
            get(proxy::http::lister),
        ),
        entree(
            Method::POST,
            "/routes",
            Garde::Droit(Droit::Administrer),
            post(proxy::http::creer),
        ),
        entree(
            Method::GET,
            "/routes/{id}",
            Garde::Droit(Droit::Lire),
            get(proxy::http::lire),
        ),
        entree(
            Method::PUT,
            "/routes/{id}",
            Garde::Droit(Droit::Administrer),
            put(proxy::http::modifier),
        ),
        entree(
            Method::DELETE,
            "/routes/{id}",
            Garde::Droit(Droit::Administrer),
            delete(proxy::http::supprimer),
        ),
        entree(
            Method::GET,
            "/dns",
            Garde::Droit(Droit::Lire),
            get(dns::http::etat),
        ),
        entree(
            Method::GET,
            "/dns/zones/{zone}/records",
            Garde::Droit(Droit::Lire),
            get(dns::http::zone),
        ),
        entree(
            Method::GET,
            "/dns/domains/{domain}",
            Garde::Droit(Droit::Lire),
            get(dns::http::domaine),
        ),
        entree(
            Method::PUT,
            "/dns/domains/{domain}",
            Garde::Droit(Droit::Administrer),
            put(dns::http::appliquer),
        ),
        entree(
            Method::DELETE,
            "/dns/domains/{domain}",
            Garde::Droit(Droit::Administrer),
            delete(dns::http::retirer),
        ),
        entree(
            Method::GET,
            "/containers",
            Garde::Droit(Droit::Lire),
            get(ressources::conteneurs),
        ),
        entree(
            Method::GET,
            "/containers/{id}",
            Garde::Droit(Droit::Lire),
            get(ressources::conteneur),
        ),
        entree(
            Method::GET,
            "/images",
            Garde::Droit(Droit::Lire),
            get(ressources::images),
        ),
        entree(
            Method::POST,
            "/images/prune",
            Garde::Droit(Droit::Administrer),
            post(registre::http::nettoyer),
        ),
        entree(
            Method::GET,
            "/registry",
            Garde::Droit(Droit::Lire),
            get(registre::http::lire),
        ),
        entree(
            Method::PUT,
            "/registry",
            Garde::Droit(Droit::Administrer),
            put(registre::http::enregistrer),
        ),
        entree(
            Method::DELETE,
            "/registry",
            Garde::Droit(Droit::Administrer),
            delete(registre::http::supprimer),
        ),
        entree(
            Method::GET,
            "/registry/images",
            Garde::Droit(Droit::Lire),
            get(registre::http::images),
        ),
        entree(
            Method::GET,
            "/volumes",
            Garde::Droit(Droit::Lire),
            get(ressources::volumes),
        ),
        entree(
            Method::POST,
            "/volumes",
            Garde::Droit(Droit::Administrer),
            post(ressources::creer_volume),
        ),
        entree(
            Method::DELETE,
            "/volumes/{name}",
            Garde::Droit(Droit::Administrer),
            delete(ressources::supprimer_volume),
        ),
        entree(
            Method::POST,
            "/volumes/{name}/adopt",
            Garde::Droit(Droit::Administrer),
            post(adoption::adopter_volume),
        ),
        entree(
            Method::POST,
            "/volumes/{name}/release",
            Garde::Droit(Droit::Administrer),
            post(adoption::liberer_volume),
        ),
        entree(
            Method::GET,
            "/networks",
            Garde::Droit(Droit::Lire),
            get(ressources::reseaux),
        ),
        entree(
            Method::POST,
            "/networks",
            Garde::Droit(Droit::Administrer),
            post(ressources::creer_reseau),
        ),
        entree(
            Method::POST,
            "/networks/{name}/adopt",
            Garde::Droit(Droit::Administrer),
            post(adoption::adopter_reseau),
        ),
        entree(
            Method::GET,
            "/reconciliation",
            Garde::Droit(Droit::Lire),
            get(reconciliation::lire),
        ),
        entree(
            Method::GET,
            "/metrics/host",
            Garde::Droit(Droit::Lire),
            get(metriques::http::hote),
        ),
        entree(
            Method::GET,
            "/metrics",
            Garde::Jeton(
                "exposition Prometheus : QUAI_PROMETHEUS_TOKEN en Bearer, comparé à temps constant, pour un collecteur sans session ; 404 tant que QUAI_PROMETHEUS n'est pas true",
            ),
            get(metriques::prometheus::exposer),
        ),
        entree(
            Method::GET,
            "/probes",
            Garde::Droit(Droit::Lire),
            get(sondes::http::lister),
        ),
        entree(
            Method::POST,
            "/probes",
            Garde::Droit(Droit::Administrer),
            post(sondes::http::creer),
        ),
        entree(
            Method::POST,
            "/probes/from-routes",
            Garde::Droit(Droit::Administrer),
            post(sondes::http::depuis_routes),
        ),
        entree(
            Method::GET,
            "/probes/{id}",
            Garde::Droit(Droit::Lire),
            get(sondes::http::lire),
        ),
        entree(
            Method::PUT,
            "/probes/{id}",
            Garde::Droit(Droit::Administrer),
            put(sondes::http::modifier),
        ),
        entree(
            Method::DELETE,
            "/probes/{id}",
            Garde::Droit(Droit::Administrer),
            delete(sondes::http::supprimer),
        ),
        entree(
            Method::GET,
            "/alerts",
            Garde::Droit(Droit::Lire),
            get(alertes::http::lister),
        ),
        entree(
            Method::POST,
            "/alerts/{id}/ack",
            Garde::Droit(Droit::Operer),
            post(alertes::http::accuser),
        ),
        entree(
            Method::GET,
            "/alerts/rules",
            Garde::Droit(Droit::Lire),
            get(alertes::http::lister_regles),
        ),
        entree(
            Method::POST,
            "/alerts/rules",
            Garde::Droit(Droit::Administrer),
            post(alertes::http::creer_regle),
        ),
        entree(
            Method::PUT,
            "/alerts/rules/{id}",
            Garde::Droit(Droit::Administrer),
            put(alertes::http::modifier_regle),
        ),
        entree(
            Method::DELETE,
            "/alerts/rules/{id}",
            Garde::Droit(Droit::Administrer),
            delete(alertes::http::supprimer_regle),
        ),
        entree(
            Method::GET,
            "/alerts/channels",
            Garde::Droit(Droit::Administrer),
            get(alertes::http::lister_canaux),
        ),
        entree(
            Method::POST,
            "/alerts/channels",
            Garde::Droit(Droit::Administrer),
            post(alertes::http::creer_canal),
        ),
        entree(
            Method::PUT,
            "/alerts/channels/{id}",
            Garde::Droit(Droit::Administrer),
            put(alertes::http::modifier_canal),
        ),
        entree(
            Method::DELETE,
            "/alerts/channels/{id}",
            Garde::Droit(Droit::Administrer),
            delete(alertes::http::supprimer_canal),
        ),
        entree(
            Method::POST,
            "/alerts/channels/{id}/test",
            Garde::Droit(Droit::Administrer),
            post(alertes::http::tester_canal),
        ),
        entree(
            Method::GET,
            "/alerts/silences",
            Garde::Droit(Droit::Lire),
            get(alertes::http::lister_silences),
        ),
        entree(
            Method::POST,
            "/alerts/silences",
            Garde::Droit(Droit::Operer),
            post(alertes::http::creer_silence),
        ),
        entree(
            Method::DELETE,
            "/alerts/silences/{id}",
            Garde::Droit(Droit::Operer),
            delete(alertes::http::supprimer_silence),
        ),
        entree(
            Method::GET,
            "/alerts/update",
            Garde::Droit(Droit::Lire),
            get(alertes::http::mise_a_jour),
        ),
        entree(
            Method::POST,
            "/alerts/update/check",
            Garde::Droit(Droit::Operer),
            post(alertes::http::verifier_mise_a_jour),
        ),
        entree(
            Method::GET,
            "/audit",
            Garde::Droit(Droit::Lire),
            get(journal::lister),
        ),
        entree(
            Method::GET,
            "/vault",
            Garde::Droit(Droit::Lire),
            get(coffre::http::resume),
        ),
        entree(
            Method::GET,
            "/vault/scopes/{scope}",
            Garde::Droit(Droit::Lire),
            get(coffre::http::portee),
        ),
        entree(
            Method::POST,
            "/vault/scopes/{scope}/{key}/reveal",
            Garde::Droit(Droit::Administrer),
            post(coffre::http::reveler),
        ),
        entree(
            Method::GET,
            "/vault/search",
            Garde::Droit(Droit::Lire),
            get(coffre::http::rechercher),
        ),
        entree(
            Method::GET,
            "/vault/draft",
            Garde::Droit(Droit::Administrer),
            get(coffre::http::brouillon),
        ),
        entree(
            Method::POST,
            "/vault/draft",
            Garde::Droit(Droit::Administrer),
            post(coffre::http::ajouter),
        ),
        entree(
            Method::DELETE,
            "/vault/draft",
            Garde::Droit(Droit::Administrer),
            delete(coffre::http::abandonner),
        ),
        entree(
            Method::POST,
            "/vault/draft/apply",
            Garde::Droit(Droit::Administrer),
            post(coffre::http::appliquer),
        ),
        entree(
            Method::POST,
            "/vault/import/preview",
            Garde::Droit(Droit::Administrer),
            post(coffre::http::apercu),
        ),
        entree(
            Method::POST,
            "/vault/import",
            Garde::Droit(Droit::Administrer),
            post(coffre::http::importer),
        ),
        entree(
            Method::POST,
            "/import/compose/preview",
            Garde::Droit(Droit::Administrer),
            post(import::http::apercu),
        ),
        entree(
            Method::POST,
            "/import/compose",
            Garde::Droit(Droit::Administrer),
            post(import::http::importer),
        ),
        entree(
            Method::GET,
            "/backups",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::resume),
        ),
        entree(
            Method::GET,
            "/backups/destination",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lire_destination),
        ),
        entree(
            Method::PUT,
            "/backups/destination",
            Garde::Droit(Droit::Administrer),
            put(sauvegarde::http::configurer),
        ),
        entree(
            Method::POST,
            "/backups/key/reveal",
            Garde::Droit(Droit::Administrer),
            post(sauvegarde::http::reveler_cle),
        ),
        entree(
            Method::GET,
            "/backups/targets",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lister_cibles),
        ),
        entree(
            Method::POST,
            "/backups/targets",
            Garde::Droit(Droit::Administrer),
            post(sauvegarde::http::creer_cible),
        ),
        entree(
            Method::PUT,
            "/backups/targets/{id}",
            Garde::Droit(Droit::Administrer),
            put(sauvegarde::http::modifier_cible),
        ),
        entree(
            Method::DELETE,
            "/backups/targets/{id}",
            Garde::Droit(Droit::Administrer),
            delete(sauvegarde::http::supprimer_cible),
        ),
        entree(
            Method::POST,
            "/backups/targets/{id}/run",
            Garde::Droit(Droit::Operer),
            post(sauvegarde::http::lancer),
        ),
        entree(
            Method::GET,
            "/backups/runs",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lister_executions),
        ),
        entree(
            Method::GET,
            "/backups/runs/{id}",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lire_execution),
        ),
        entree(
            Method::GET,
            "/backups/snapshots",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lister_instantanes),
        ),
        entree(
            Method::POST,
            "/backups/snapshots/refresh",
            Garde::Droit(Droit::Operer),
            post(sauvegarde::http::resynchroniser),
        ),
        entree(
            Method::GET,
            "/backups/snapshots/{id}",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lire_instantane),
        ),
        entree(
            Method::POST,
            "/backups/snapshots/{id}/verify",
            Garde::Droit(Droit::Operer),
            post(sauvegarde::http::verifier),
        ),
        entree(
            Method::POST,
            "/backups/snapshots/{id}/restore",
            Garde::Droit(Droit::Administrer),
            post(sauvegarde::http::restaurer),
        ),
        entree(
            Method::GET,
            "/backups/restores",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lister_restaurations),
        ),
        entree(
            Method::GET,
            "/backups/restores/{id}",
            Garde::Droit(Droit::Lire),
            get(sauvegarde::http::lire_restauration),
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
        .with_state(state)
}

pub fn routeur(state: AppState) -> Router {
    construire(state, table())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OPENAPI: &str = include_str!("../../../docs/quai/openapi.yaml");

    type Paires = BTreeSet<(String, String)>;

    fn du_code() -> Paires {
        table()
            .iter()
            .map(|(r, _)| {
                (
                    r.methode.as_str().to_ascii_lowercase(),
                    r.chemin.replace("{*", "{"),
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
            "routes absentes de docs/quai/openapi.yaml : {manquantes:?}"
        );
        assert!(
            en_trop.is_empty(),
            "docs/quai/openapi.yaml documente des routes qui n'existent pas : {en_trop:?}"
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
