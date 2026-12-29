mod auth;
mod connexions;
mod courriel;
mod identity;
mod oidc;
mod origin;
mod routes;
mod session;
mod settings;
#[cfg(test)]
mod testutil;

use std::sync::Arc;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, Method, header},
    middleware,
};
use tower_http::cors::{AllowOrigin, CorsLayer};

use settings::Settings;

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub store: session::Store,
    pub oidc: Arc<oidc::Oidc>,
    pub courriel: Option<courriel::Courriel>,
    /// Client du reverse proxy : pas de redirections suivies, pas de durée maximale (streaming).
    pub proxy_http: reqwest::Client,
}

fn cors(settings: Arc<Settings>) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .is_ok_and(|o| origin::origin_allowed(&settings.server, o))
        }))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            HeaderName::from_static("x-estompe-platform"),
            HeaderName::from_static("x-estompe-version"),
        ])
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    commun::journal::initialiser("security");

    let settings = Arc::new(Settings::load()?);
    let redis = redis::Client::open(settings.redis.url.as_str())?
        .get_connection_manager()
        .await?;
    let proxy_http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(5))
        // délai d'inactivité (pas de durée totale) : le streaming continue, un upstream bloqué est coupé
        .read_timeout(std::time::Duration::from_secs(60))
        .build()?;

    let state = AppState {
        store: session::Store::new(redis),
        oidc: Arc::new(oidc::Oidc::new(settings.oidc.clone())?),
        courriel: courriel::Courriel::depuis(&settings.smtp),
        proxy_http,
        settings: settings.clone(),
    };

    tokio::spawn(connexions::suivre(state.clone()));

    let app = Router::new()
        .merge(routes::health::router())
        .merge(routes::assets::router())
        .merge(routes::web::router())
        .merge(routes::compte::router())
        .merge(routes::internal::router())
        .merge(routes::proxy::router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            routes::web::rate_limit,
        ))
        .layer(cors(settings.clone()))
        .layer(middleware::from_fn(commun::journal::requetes))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&settings.server.bind).await?;
    tracing::info!("auth-gateway à l'écoute sur {}", settings.server.bind);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use commun::env::Env;
    use tower::ServiceExt;

    #[tokio::test]
    async fn les_en_tetes_du_front_passent_la_demande_prealable() {
        let settings = Settings::depuis(&Env::depuis([
            ("REDIS_URL", "redis://redis:6379"),
            ("GATEWAY_IDENTITE_SECRET", "id"),
            ("DOMAINE", "exemple.fr"),
            ("GATEWAY_URL", "https://api.exemple.fr/security"),
            ("WEB_PUBLIC_URL", "https://exemple.fr"),
            ("KEYCLOAK_ISSUER", "https://auth.exemple.fr/realms/x"),
            ("GATEWAY_COOKIE", "sid"),
            ("GATEWAY_MOT_DE_PASSE_MIN", "8"),
            ("GATEWAY_MOT_DE_PASSE_MAX", "128"),
            ("GATEWAY_ESSAIS_MOT_DE_PASSE", "10"),
            ("GATEWAY_ENVOIS_CODE", "5"),
            ("GATEWAY_ESSAIS_CODE", "5"),
            ("GATEWAY__INTERNAL__MAX_PAGE_SIZE", "100"),
            ("GATEWAY__OIDC__CLIENT_SECRET", "cs"),
        ]))
        .unwrap();
        let app: Router = Router::new().layer(cors(Arc::new(settings)));
        let demande = Request::options("/auth/account")
            .header(header::ORIGIN, "https://exemple.fr")
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
            .body(Body::empty())
            .unwrap();
        let reponse = app.oneshot(demande).await.unwrap();
        let permis = reponse.headers()[header::ACCESS_CONTROL_ALLOW_HEADERS]
            .to_str()
            .unwrap();
        for entete in [
            "authorization",
            "content-type",
            "x-estompe-platform",
            "x-estompe-version",
        ] {
            assert!(permis.split(',').any(|p| p == entete), "{entete}: {permis}");
        }
    }
}
