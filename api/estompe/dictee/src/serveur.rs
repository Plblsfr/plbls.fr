use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc as canal},
    time::{Instant, timeout_at},
};

use crate::{
    TAUX, echantillons,
    moteur::Moteur,
    session::{Son, Transcrire, transcrire},
};

const TRAME_MAX: usize = 64 << 10;
const FILE_MAX: usize = 1024;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub bibliotheques: PathBuf,
    pub modele: PathBuf,
    pub fils: i32,
    pub simultanees: usize,
    pub duree_max: Duration,
}

impl Config {
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let nombre = |cle: &str, max: u32| {
            commun::env::nombre(&env, cle)
                .ok()
                .filter(|n| (1..=max).contains(n))
                .ok_or_else(|| format!("{cle} : entier de 1 à {max} attendu"))
        };
        let chemin = |cle: &str| commun::env::requise(&env, cle).map(PathBuf::from);
        Ok(Self {
            port: nombre("DICTEE_PORT", 65_535)? as u16,
            bibliotheques: chemin("DICTEE_BIBLIOTHEQUES")?,
            modele: chemin("DICTEE_MODELE")?,
            fils: nombre("DICTEE_FILS", 64)? as i32,
            simultanees: nombre("DICTEE_SIMULTANEES", 64)? as usize,
            duree_max: Duration::from_secs(nombre("DICTEE_DUREE_MAX", 3600)?.into()),
        })
    }
}

type Ouvrir = dyn Fn() -> Box<dyn Transcrire> + Send + Sync;

#[derive(Clone)]
pub struct Etat {
    ouvrir: Arc<Ouvrir>,
    places: Arc<Semaphore>,
    duree_max: Duration,
}

impl Etat {
    pub fn new(
        ouvrir: impl Fn() -> Box<dyn Transcrire> + Send + Sync + 'static,
        simultanees: usize,
        duree_max: Duration,
    ) -> Self {
        Self {
            ouvrir: Arc::new(ouvrir),
            places: Arc::new(Semaphore::new(simultanees)),
            duree_max,
        }
    }

    pub fn depuis(moteur: Arc<Moteur>, c: &Config) -> Self {
        Self::new(
            move || Box::new(moteur.commencer()),
            c.simultanees,
            c.duree_max,
        )
    }
}

pub fn routeur(etat: Etat) -> Router {
    Router::new()
        .route("/healthz", get(sante))
        .route("/dictee", get(dictee))
        .layer(axum::middleware::from_fn(commun::journal::requetes))
        .with_state(etat)
}

async fn sante(State(etat): State<Etat>) -> Json<serde_json::Value> {
    Json(json!({ "places": etat.places.available_permits() }))
}

async fn dictee(State(etat): State<Etat>, upgrade: WebSocketUpgrade) -> Response {
    let Ok(place) = etat.places.clone().try_acquire_owned() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    upgrade
        .max_message_size(TRAME_MAX)
        .max_frame_size(TRAME_MAX)
        .on_upgrade(move |socket| session(etat, socket, place))
}

fn reponse(texte: &str, fin: bool) -> Message {
    Message::Text(json!({ "texte": texte, "fin": fin }).to_string().into())
}

async fn session(etat: Etat, socket: WebSocket, place: OwnedSemaphorePermit) {
    let (mut envoi, mut reception) = socket.split();
    let (sons, sons_recus) = mpsc::sync_channel(FILE_MAX);
    let (textes, mut textes_recus) = canal::unbounded_channel();
    let flux = (etat.ouvrir)();
    std::thread::spawn(move || {
        let _place = place;
        transcrire(flux, &sons_recus, |texte, fin| {
            textes.send(reponse(texte, fin)).is_ok()
        });
    });

    let octets_max = etat.duree_max.as_secs() as usize * TAUX * 2;
    let ecoute = async {
        let mut octets = 0;
        let fin = Instant::now() + etat.duree_max;
        loop {
            let son = match timeout_at(fin, reception.next()).await {
                Ok(Some(Ok(Message::Binary(b)))) => {
                    octets += b.len();
                    Son::Morceau(echantillons(&b))
                }
                Ok(Some(Ok(Message::Text(_)))) | Err(_) => Son::Fin,
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
                Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => return false,
            };
            let fini = matches!(son, Son::Fin) || octets >= octets_max;
            if sons.try_send(son).is_err() {
                return false;
            }
            if fini {
                return octets < octets_max || sons.try_send(Son::Fin).is_ok();
            }
        }
    };
    tokio::pin!(ecoute);
    let mut ecoute_finie = false;
    loop {
        tokio::select! {
            garder = &mut ecoute, if !ecoute_finie => {
                if !garder {
                    return;
                }
                ecoute_finie = true;
            }
            texte = textes_recus.recv() => match texte {
                Some(t) => if envoi.send(t).await.is_err() { return },
                None => break,
            },
        }
    }
    let _ = envoi.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::{connect_async, tungstenite};

    struct Faux(usize);

    impl Transcrire for Faux {
        fn ajouter(&mut self, son: &[f32]) -> String {
            self.0 += son.len();
            format!("{} échantillons", self.0)
        }
        fn terminer(self: Box<Self>) -> String {
            format!("fini à {}", self.0)
        }
    }

    async fn lancer(simultanees: usize, duree_max: Duration) -> String {
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = ecoute.local_addr().unwrap();
        let etat = Etat::new(|| Box::new(Faux(0)), simultanees, duree_max);
        tokio::spawn(async move { axum::serve(ecoute, routeur(etat)).await });
        format!("ws://{adresse}/dictee")
    }

    async fn finale(
        ws: &mut (impl StreamExt<Item = Result<tungstenite::Message, tungstenite::Error>> + Unpin),
    ) -> String {
        while let Some(Ok(m)) = ws.next().await {
            if let tungstenite::Message::Text(t) = m {
                let v: serde_json::Value = serde_json::from_str(&t).unwrap();
                if v["fin"] == true {
                    return v["texte"].as_str().unwrap().to_string();
                }
            }
        }
        panic!("pas de texte final")
    }

    #[tokio::test]
    async fn texte_final_apres_tout_le_son() {
        let url = lancer(1, Duration::from_secs(10)).await;
        let (mut ws, _) = connect_async(&url).await.unwrap();
        for _ in 0..20 {
            ws.send(vec![0_u8; 3200].into()).await.unwrap();
        }
        ws.send("fin".into()).await.unwrap();
        assert_eq!(finale(&mut ws).await, "fini à 32000");
    }

    #[tokio::test]
    async fn place_unique_rendue_a_la_fin() {
        let url = lancer(1, Duration::from_secs(10)).await;
        let (premiere, _) = connect_async(&url).await.unwrap();
        assert!(matches!(
            connect_async(&url).await,
            Err(tungstenite::Error::Http(r)) if r.status() == 503
        ));
        drop(premiere);
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            if connect_async(&url).await.is_ok() {
                return;
            }
        }
        panic!("place jamais rendue");
    }

    #[tokio::test]
    async fn duree_maximale_termine_la_dictee() {
        let url = lancer(1, Duration::from_secs(1)).await;
        let (mut ws, _) = connect_async(&url).await.unwrap();
        ws.send(vec![0_u8; 32_000].into()).await.unwrap();
        assert_eq!(finale(&mut ws).await, "fini à 16000");
    }

    #[test]
    fn config_bornee() {
        let c = Config::from_env(commun::env::reglage_du_depot).unwrap();
        assert_eq!((c.port, c.fils, c.simultanees), (8080, 2, 2));
        assert!(Config::from_env(|_| None).is_err());
        assert!(
            Config::from_env(|k| if k == "DICTEE_FILS" {
                Some("0".into())
            } else {
                commun::env::reglage_du_depot(k)
            })
            .is_err()
        );
    }
}
