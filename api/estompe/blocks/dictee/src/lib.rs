use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Extension,
    extract::{
        Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use estompe_core::{
    http::{text_error, write_err},
    openapi,
    state::AppState,
    ws::origine_autorisee,
};
use futures_util::{SinkExt, StreamExt};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error, Message as Amont},
};
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

const CHEMIN: &str = "/ws/dictee";
const TRAME_MAX: usize = 64 << 10;
const CONNEXION_MAX: Duration = Duration::from_secs(3);
const ECRITURE_MAX: Duration = Duration::from_secs(10);

type Moteur = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Default)]
struct EnCours(Mutex<HashSet<String>>);

struct Tour {
    en_cours: Arc<EnCours>,
    user_id: String,
}

impl EnCours {
    fn prendre(self: &Arc<Self>, user_id: &str) -> Option<Tour> {
        let mut e = self.0.lock().unwrap_or_else(|e| e.into_inner());
        e.insert(user_id.to_string()).then(|| Tour {
            en_cours: self.clone(),
            user_id: user_id.to_string(),
        })
    }
}

impl Drop for Tour {
    fn drop(&mut self) {
        let mut e = self.en_cours.0.lock().unwrap_or_else(|e| e.into_inner());
        e.remove(&self.user_id);
    }
}

pub fn mount(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    let mut operation = openapi::operation(
        "temps réel",
        "WebSocket de dictée : son mono 16 kHz en 16 bits, texte au fil de la voix (voir docs/dictee.md)",
        &[
            ("101", "Switching Protocols"),
            ("401", "bad_ticket"),
            ("409", "dictation_active"),
            ("501", "dictation_disabled"),
            ("503", "dictation_busy"),
        ],
        CHEMIN,
    );
    operation.security = Some(vec![]);
    let r = OpenApiRouter::new().route(CHEMIN, get(dictee));
    router.merge(
        openapi::documenter(r, CHEMIN, HttpMethod::Get, operation)
            .layer(Extension(Arc::<EnCours>::default())),
    )
}

async fn dictee(
    State(state): State<AppState>,
    Extension(en_cours): Extension<Arc<EnCours>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let ticket = q.get("ticket").map(String::as_str).unwrap_or_default();
    let Some((user_id, _)) = state.hub().redeem_ticket(ticket) else {
        return write_err(
            StatusCode::UNAUTHORIZED,
            "bad_ticket",
            "ticket invalide ou expiré",
        );
    };
    let upgrade = match upgrade {
        Ok(u) => u,
        Err(e) => return e.into_response(),
    };
    if !origine_autorisee(&state, &headers) {
        return text_error(StatusCode::FORBIDDEN, "origine non autorisée");
    }
    let url = &state.config().dictee_url;
    if url.is_empty() {
        return write_err(
            StatusCode::NOT_IMPLEMENTED,
            "dictation_disabled",
            "la dictée n'est pas activée sur ce serveur",
        );
    }
    let Some(tour) = en_cours.prendre(&user_id) else {
        return write_err(
            StatusCode::CONFLICT,
            "dictation_active",
            "une dictée est déjà en cours",
        );
    };
    let moteur = match timeout(CONNEXION_MAX, connect_async(url)).await {
        Ok(Ok((m, _))) => m,
        echec => {
            match echec {
                Ok(Err(Error::Http(r))) if r.status() == StatusCode::SERVICE_UNAVAILABLE => {}
                Ok(Err(e)) => tracing::warn!("dictée injoignable : {e}"),
                _ => tracing::warn!("dictée injoignable : délai dépassé"),
            }
            return write_err(
                StatusCode::SERVICE_UNAVAILABLE,
                "dictation_busy",
                "la dictée est occupée ou injoignable",
            );
        }
    };
    upgrade
        .max_message_size(TRAME_MAX)
        .max_frame_size(TRAME_MAX)
        .on_upgrade(move |client| relais(client, moteur, tour))
}

async fn relais(client: WebSocket, moteur: Moteur, _tour: Tour) {
    let (mut vers_client, mut du_client) = client.split();
    let (mut vers_moteur, mut du_moteur) = moteur.split();
    loop {
        let envoi = tokio::select! {
            m = du_client.next() => match m {
                Some(Ok(Message::Binary(son))) => {
                    timeout(ECRITURE_MAX, vers_moteur.send(Amont::Binary(son))).await.is_ok_and(|r| r.is_ok())
                }
                Some(Ok(Message::Text(_))) => {
                    timeout(ECRITURE_MAX, vers_moteur.send(Amont::text("fin"))).await.is_ok_and(|r| r.is_ok())
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => true,
                Some(Ok(Message::Close(_)) | Err(_)) | None => false,
            },
            m = du_moteur.next() => match m {
                Some(Ok(Amont::Text(t))) => {
                    timeout(ECRITURE_MAX, vers_client.send(Message::Text(t.as_str().into()))).await.is_ok_and(|r| r.is_ok())
                }
                Some(Ok(Amont::Ping(_) | Amont::Pong(_))) => true,
                _ => {
                    let _ = timeout(ECRITURE_MAX, vers_client.send(Message::Close(None))).await;
                    false
                }
            },
        };
        if !envoi {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mount;
    use dictee::{
        serveur::{Etat, routeur},
        session::Transcrire,
    };
    use estompe_core::{identity::Cred, state::AppState, testutil};
    use futures_util::{SinkExt, StreamExt};
    use std::time::Duration;
    use tokio::net::TcpListener;
    use tokio_tungstenite::{
        connect_async,
        tungstenite::{Error, Message, client::IntoClientRequest},
    };
    use utoipa_axum::router::OpenApiRouter;

    struct Faux(usize);

    impl Transcrire for Faux {
        fn ajouter(&mut self, son: &[f32]) -> String {
            self.0 += son.len();
            self.0.to_string()
        }
        fn terminer(self: Box<Self>) -> String {
            format!("{} échantillons", self.0)
        }
    }

    async fn ecouter(app: axum::Router) -> String {
        let ecoute = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = ecoute.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(ecoute, app).await });
        format!("ws://{adresse}")
    }

    struct Env {
        state: AppState,
        url: String,
    }

    impl Env {
        async fn avec(dictee_url: &str) -> Self {
            let state = AppState::new(testutil::config_avec(&[("DICTEE_URL", dictee_url)]), vec![]);
            let app = mount(OpenApiRouter::new()).split_for_parts().0;
            let url = ecouter(app.with_state(state.clone())).await;
            Self { state, url }
        }

        async fn nouveau(places: usize) -> Self {
            let etat = Etat::new(|| Box::new(Faux(0)), places, Duration::from_secs(10));
            Self::avec(&format!("{}/dictee", ecouter(routeur(etat)).await)).await
        }

        fn adresse(&self, user: &str) -> String {
            let ticket = self.state.hub().issue_ticket(
                user,
                Cred {
                    value: "jeton".into(),
                    cookie: false,
                },
            );
            format!("{}/ws/dictee?ticket={ticket}", self.url)
        }

        async fn refus(&self, user: &str) -> u16 {
            statut(connect_async(self.adresse(user)).await)
        }
    }

    fn statut<T>(r: Result<T, Error>) -> u16 {
        match r {
            Err(Error::Http(r)) => r.status().as_u16(),
            Err(e) => panic!("{e}"),
            Ok(_) => 101,
        }
    }

    #[tokio::test]
    async fn son_relaye_et_texte_rendu() {
        let e = Env::nouveau(1).await;
        let (mut ws, _) = connect_async(e.adresse("a")).await.unwrap();
        for _ in 0..3 {
            ws.send(vec![0_u8; 3200].into()).await.unwrap();
        }
        ws.send("fin".into()).await.unwrap();
        let mut dernier = String::new();
        while let Some(Ok(m)) = ws.next().await {
            if let Message::Text(t) = m {
                dernier = t.to_string();
            }
        }
        let v: serde_json::Value = serde_json::from_str(&dernier).unwrap();
        assert_eq!(v["texte"], "4800 échantillons");
        assert_eq!(v["fin"], true);
    }

    #[tokio::test]
    async fn refus_sans_ticket_ou_origine_etrangere() {
        let e = Env::nouveau(1).await;
        assert_eq!(
            statut(connect_async(format!("{}/ws/dictee?ticket=x", e.url)).await),
            401
        );
        let mut r = e.adresse("a").into_client_request().unwrap();
        r.headers_mut()
            .insert("origin", "https://ailleurs.example".parse().unwrap());
        assert_eq!(statut(connect_async(r).await), 403);
    }

    #[tokio::test]
    async fn une_dictee_par_personne_et_places_limitees() {
        let e = Env::nouveau(1).await;
        let _a = connect_async(e.adresse("a")).await.unwrap();
        assert_eq!(e.refus("a").await, 409);
        assert_eq!(e.refus("b").await, 503);
        assert_eq!(e.refus("b").await, 503);
    }

    #[tokio::test]
    async fn dictee_absente_ou_injoignable() {
        assert_eq!(Env::avec("").await.refus("a").await, 501);
        let ferme = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/dictee", ferme.local_addr().unwrap());
        drop(ferme);
        assert_eq!(Env::avec(&url).await.refus("a").await, 503);
    }
}
