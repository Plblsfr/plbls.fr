use axum::{
    Router,
    http::Method,
    middleware::{from_fn_with_state, map_response},
    response::Response,
    routing::{MethodRouter, delete, get, post, put},
};

use crate::{
    activite, badges, bibliotheque, demandes,
    droits::Droit::{Acces, Demande, Telechargement},
    etat::AppState,
    garde::{self, Garde},
    gestion, interne, intros, lecture, progression, push, telechargements,
};

pub struct Route {
    pub methode: Method,
    pub chemin: &'static str,
    pub garde: Garde,
}

const FLUX: Garde = Garde::Jeton(
    "jeton de flux signé, lié à la personne et vérifié contre ses droits à chaque requête",
);

const LIEN: Garde = Garde::Jeton(
    "lien de téléchargement signé, lié à la personne et au titre, vérifié contre ses droits à chaque requête",
);

pub fn table() -> Vec<(Route, MethodRouter<AppState>)> {
    let r = |methode: Method, chemin: &'static str, garde: Garde, mr: MethodRouter<AppState>| {
        (
            Route {
                methode,
                chemin,
                garde,
            },
            mr,
        )
    };
    vec![
        r(
            Method::GET,
            "/healthz",
            Garde::Public("santé du processus, sans donnée"),
            get(interne::sante),
        ),
        r(
            Method::GET,
            "/readyz",
            Garde::Public("disponibilité de la base, sans donnée"),
            get(interne::pret),
        ),
        r(
            Method::GET,
            "/connexion",
            Garde::Public("adresse publique des comptes, pour que l'app sache où se connecter"),
            get(interne::connexion),
        ),
        r(
            Method::GET,
            "/me",
            Garde::Session(
                "annonce à l'app l'identité et les permissions, y compris sans entracte:access",
            ),
            get(interne::moi),
        ),
        r(
            Method::GET,
            "/library",
            Garde::Droit(Acces),
            get(bibliotheque::liste),
        ),
        r(
            Method::GET,
            "/genres",
            Garde::Droit(Acces),
            get(bibliotheque::genres),
        ),
        r(
            Method::GET,
            "/titles/{id}",
            Garde::Droit(Acces),
            get(bibliotheque::detail),
        ),
        r(
            Method::GET,
            "/titles/{id}/seasons",
            Garde::Droit(Acces),
            get(bibliotheque::saisons),
        ),
        r(
            Method::GET,
            "/titles/{id}/seasons/{n}/episodes",
            Garde::Droit(Acces),
            get(bibliotheque::episodes),
        ),
        r(
            Method::GET,
            "/titles/{id}/seasons/{n}/image",
            Garde::Droit(Acces),
            get(bibliotheque::image_saison),
        ),
        r(
            Method::GET,
            "/titles/{id}/image",
            Garde::Droit(Acces),
            get(bibliotheque::image),
        ),
        r(
            Method::PUT,
            "/titles/{id}/progress",
            Garde::Droit(Acces),
            put(progression::progression),
        ),
        r(
            Method::PUT,
            "/titles/{id}/seen",
            Garde::Droit(Acces),
            put(progression::marquer_titre),
        ),
        r(
            Method::PUT,
            "/titles/{id}/seasons/{n}/seen",
            Garde::Droit(Acces),
            put(progression::marquer_saison),
        ),
        r(
            Method::DELETE,
            "/titles/{id}/continue",
            Garde::Droit(Acces),
            delete(progression::retirer_reprise),
        ),
        r(
            Method::POST,
            "/titles/{id}/intro-skipped",
            Garde::Droit(Acces),
            post(badges::intro_sautee),
        ),
        r(
            Method::POST,
            "/titles/{id}/outro-skipped",
            Garde::Droit(Acces),
            post(badges::fin_sautee),
        ),
        r(
            Method::GET,
            "/badges",
            Garde::Droit(Acces),
            get(badges::liste),
        ),
        r(
            Method::POST,
            "/titles/{id}/playback",
            Garde::Droit(Acces),
            post(lecture::ouvrir),
        ),
        r(
            Method::GET,
            "/continue",
            Garde::Droit(Acces),
            get(progression::reprise),
        ),
        r(
            Method::GET,
            "/history",
            Garde::Droit(Acces),
            get(progression::historique),
        ),
        r(
            Method::DELETE,
            "/history",
            Garde::Droit(Acces),
            delete(progression::retirer_historique),
        ),
        r(
            Method::DELETE,
            "/streams/{id}",
            Garde::Droit(Acces),
            delete(lecture::fermer),
        ),
        r(
            Method::GET,
            "/stream/{jeton}/direct",
            FLUX,
            get(lecture::direct),
        ),
        r(
            Method::GET,
            "/stream/{jeton}/hls.m3u8",
            FLUX,
            get(lecture::hls),
        ),
        r(
            Method::GET,
            "/stream/{jeton}/sub/{n}",
            FLUX,
            get(lecture::sous_titre),
        ),
        r(
            Method::GET,
            "/stream/{jeton}/{segment}",
            FLUX,
            get(lecture::segment),
        ),
        r(
            Method::POST,
            "/titles/{id}/download",
            Garde::Droit(Telechargement),
            post(telechargements::demander),
        ),
        r(
            Method::GET,
            "/download/{jeton}",
            LIEN,
            get(telechargements::fichier),
        ),
        r(
            Method::GET,
            "/search",
            Garde::Droit(Acces),
            get(demandes::rechercher),
        ),
        r(
            Method::GET,
            "/discover",
            Garde::Droit(Acces),
            get(demandes::decouvrir),
        ),
        r(
            Method::GET,
            "/search/series/{tmdb_id}",
            Garde::Droit(Acces),
            get(demandes::saisons_demandables),
        ),
        r(
            Method::GET,
            "/images/tmdb/{nom}",
            Garde::Droit(Acces),
            get(demandes::image_tmdb),
        ),
        r(
            Method::POST,
            "/requests",
            Garde::Droit(Demande),
            post(demandes::creer),
        ),
        r(
            Method::GET,
            "/requests/mine",
            Garde::Droit(Demande),
            get(demandes::miennes),
        ),
        r(
            Method::GET,
            "/admin/search",
            Garde::Taniere,
            get(demandes::rechercher),
        ),
        r(
            Method::GET,
            "/admin/search/series/{tmdb_id}",
            Garde::Taniere,
            get(demandes::saisons_demandables),
        ),
        r(
            Method::GET,
            "/admin/images/tmdb/{nom}",
            Garde::Taniere,
            get(demandes::image_tmdb),
        ),
        r(
            Method::GET,
            "/admin/requests",
            Garde::Taniere,
            get(demandes::liste_admin),
        ),
        r(
            Method::GET,
            "/admin/requests/options",
            Garde::Taniere,
            get(demandes::options_envoi),
        ),
        r(
            Method::POST,
            "/admin/requests/{id}/accept",
            Garde::Taniere,
            post(demandes::accepter),
        ),
        r(
            Method::POST,
            "/admin/requests/{id}/refuse",
            Garde::Taniere,
            post(demandes::refuser),
        ),
        r(
            Method::GET,
            "/admin/rejected",
            Garde::Taniere,
            get(bibliotheque::ecartes),
        ),
        r(
            Method::GET,
            "/admin/status",
            Garde::Taniere,
            get(bibliotheque::etat),
        ),
        r(
            Method::POST,
            "/admin/sync",
            Garde::Taniere,
            post(bibliotheque::lancer_synchro),
        ),
        r(
            Method::GET,
            "/admin/activity/tasks",
            Garde::Taniere,
            get(activite::taches),
        ),
        r(
            Method::DELETE,
            "/admin/activity/transcodes/{id}",
            Garde::Taniere,
            delete(activite::arreter_transcodage),
        ),
        r(
            Method::GET,
            "/admin/activity/history",
            Garde::Taniere,
            get(activite::historique),
        ),
        r(
            Method::GET,
            "/admin/activity/users",
            Garde::Taniere,
            get(activite::utilisateurs),
        ),
        r(
            Method::GET,
            "/admin/activity/system",
            Garde::Taniere,
            get(activite::systeme),
        ),
        r(
            Method::GET,
            "/admin/intros",
            Garde::Taniere,
            get(intros::liste),
        ),
        r(
            Method::PUT,
            "/admin/intros/mode",
            Garde::Taniere,
            put(intros::changer_mode),
        ),
        r(
            Method::POST,
            "/admin/intros/titles/{id}/analyze",
            Garde::Taniere,
            post(intros::analyser),
        ),
        r(
            Method::GET,
            "/admin/intros/titles/{id}",
            Garde::Taniere,
            get(intros::detail),
        ),
        r(
            Method::DELETE,
            "/admin/intros/titles/{id}",
            Garde::Taniere,
            delete(intros::effacer),
        ),
        r(
            Method::GET,
            "/admin/arr/titles",
            Garde::Taniere,
            get(gestion::titres),
        ),
        r(
            Method::POST,
            "/admin/arr/{service}/titles",
            Garde::Taniere,
            post(gestion::ajouter),
        ),
        r(
            Method::GET,
            "/admin/arr/{service}/titles/{id}",
            Garde::Taniere,
            get(gestion::fiche),
        ),
        r(
            Method::PUT,
            "/admin/arr/{service}/titles/{id}",
            Garde::Taniere,
            put(gestion::modifier),
        ),
        r(
            Method::DELETE,
            "/admin/arr/{service}/titles/{id}",
            Garde::Taniere,
            delete(gestion::supprimer),
        ),
        r(
            Method::PUT,
            "/admin/arr/{service}/episodes/monitor",
            Garde::Taniere,
            put(gestion::surveiller_episodes),
        ),
        r(
            Method::POST,
            "/admin/arr/{service}/search",
            Garde::Taniere,
            post(gestion::rechercher),
        ),
        r(
            Method::GET,
            "/admin/arr/{service}/releases",
            Garde::Taniere,
            get(gestion::releases),
        ),
        r(
            Method::POST,
            "/admin/arr/{service}/releases",
            Garde::Taniere,
            post(gestion::recuperer),
        ),
        r(
            Method::GET,
            "/admin/arr/queue",
            Garde::Taniere,
            get(gestion::file),
        ),
        r(
            Method::DELETE,
            "/admin/arr/{service}/queue/{id}",
            Garde::Taniere,
            delete(gestion::retirer),
        ),
        r(
            Method::GET,
            "/admin/arr/{service}/queue/{id}/import",
            Garde::Taniere,
            get(gestion::import_possible),
        ),
        r(
            Method::POST,
            "/admin/arr/{service}/queue/{id}/import",
            Garde::Taniere,
            post(gestion::importer),
        ),
        r(
            Method::GET,
            "/admin/arr/missing",
            Garde::Taniere,
            get(gestion::manquants),
        ),
        r(
            Method::GET,
            "/admin/arr/history",
            Garde::Taniere,
            get(gestion::historique),
        ),
        r(
            Method::GET,
            "/admin/arr/blocklist",
            Garde::Taniere,
            get(gestion::liste_noire),
        ),
        r(
            Method::DELETE,
            "/admin/arr/{service}/blocklist/{id}",
            Garde::Taniere,
            delete(gestion::retirer_de_la_liste_noire),
        ),
        r(
            Method::GET,
            "/push/key",
            Garde::Droit(Acces),
            get(push::cle),
        ),
        r(
            Method::PUT,
            "/push/subscription",
            Garde::Droit(Acces),
            put(push::abonner),
        ),
        r(
            Method::DELETE,
            "/push/subscription",
            Garde::Droit(Acces),
            delete(push::desabonner),
        ),
        r(
            Method::PUT,
            "/push/fcm",
            Garde::Droit(Acces),
            put(push::abonner_fcm),
        ),
        r(
            Method::DELETE,
            "/push/fcm",
            Garde::Droit(Acces),
            delete(push::desabonner_fcm),
        ),
        r(
            Method::GET,
            "/notifications",
            Garde::Droit(Acces),
            get(push::notifications),
        ),
        r(
            Method::POST,
            "/webhooks/radarr",
            Garde::Webhook(
                "appelé par Radarr avec le jeton ENTRACTE_WEBHOOK_TOKEN, déclenche une synchronisation",
            ),
            post(bibliotheque::webhook),
        ),
        r(
            Method::POST,
            "/webhooks/sonarr",
            Garde::Webhook(
                "appelé par Sonarr avec le jeton ENTRACTE_WEBHOOK_TOKEN, déclenche une synchronisation",
            ),
            post(bibliotheque::webhook),
        ),
        r(
            Method::GET,
            "/internal/titles/{id}",
            Garde::Service(
                "appel de serveur à serveur d'Estompe (salon cinéma), jeton ENTRACTE_SERVICE_TOKEN",
            ),
            get(interne::titre),
        ),
        r(
            Method::GET,
            "/internal/badges/{key}",
            Garde::Service(
                "appel de serveur à serveur d'Estompe (carte d'un badge dans une conversation), jeton ENTRACTE_SERVICE_TOKEN",
            ),
            get(badges::interne),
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

pub fn routeur(state: AppState) -> Router {
    let mut r: Router<AppState> = Router::new();
    for (route, mr) in table() {
        let couche = from_fn_with_state((state.clone(), route.garde), garde::garder);
        r = r.route(route.chemin, mr.route_layer(couche));
    }
    r.fallback(|| async { crate::http::introuvable() })
        .layer(from_fn_with_state(state.clone(), garde::politique_origine))
        .layer(map_response(securite))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn exception_sans_motif_refusee() {
        let fautive = Garde::Public("");
        assert!(fautive.motif().unwrap().split_whitespace().count() < 4);
    }

    #[test]
    fn routes_documentees_dans_openapi() {
        let texte = include_str!("../../../docs/entracte/openapi.yaml");
        let doc: serde_json::Value = serde_norway::from_str(texte).expect("openapi.yaml lisible");
        let chemins = doc["paths"].as_object().expect("paths");
        for (route, _) in table() {
            let methode = route.methode.as_str().to_ascii_lowercase();
            assert!(
                chemins
                    .get(route.chemin)
                    .and_then(|c| c.get(&methode))
                    .is_some(),
                "{} {} absent de docs/entracte/openapi.yaml",
                route.methode,
                route.chemin
            );
        }
        let nombre: usize = chemins
            .values()
            .map(|c| {
                c.as_object()
                    .map_or(0, |o| o.keys().filter(|k| *k != "parameters").count())
            })
            .sum();
        assert_eq!(
            nombre,
            table().len(),
            "openapi.yaml documente des routes qui n'existent pas"
        );
    }
}
