use std::{sync::Arc, time::Duration};

use axum::{
    body::Bytes,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::Response,
};
use commun::taniere::Admin;
use russh::{
    Channel, ChannelMsg, Disconnect, client,
    keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key},
};
use serde::Deserialize;
use serde_json::json;
use tokio::time::{MissedTickBehavior, interval, timeout};

use crate::{
    config::Ssh,
    entree::{self, Entrant},
    etat::AppState,
    http::{erreur, ok},
    verrou,
};

const ATTENTE: Duration = Duration::from_secs(10);
const CONTROLE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Deserialize)]
struct Taille {
    cols: u16,
    rows: u16,
}

struct Serveur {
    empreinte: String,
}

impl client::Handler for Serveur {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        cle: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = cle else {
            return Ok(false);
        };
        let recue = key.fingerprint(HashAlg::Sha256).to_string();
        if recue != self.empreinte {
            tracing::warn!(%recue, "empreinte du serveur SSH inattendue");
        }
        Ok(recue == self.empreinte)
    }
}

pub async fn lire(State(state): State<AppState>) -> Response {
    ok(&json!({ "missing": state.config().ssh.as_ref().err() }))
}

pub async fn ouvrir(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    entetes: HeaderMap,
    demande: WebSocketUpgrade,
) -> Response {
    if entetes
        .get(header::ORIGIN)
        .is_none_or(|o| o != state.config().url.as_str())
    {
        return erreur(StatusCode::FORBIDDEN, "bad_origin", "origine non autorisée");
    }
    let Ok(ssh) = state.config().ssh.clone() else {
        return erreur(
            StatusCode::CONFLICT,
            "not_configured",
            "Le terminal n'est pas réglé.",
        );
    };
    tracing::info!("terminal du serveur ouvert");
    demande.on_upgrade(async move |mut ws| {
        let fin = match timeout(ATTENTE, connecter(&ssh)).await {
            Ok(Ok((session, canal))) => {
                let fin = relier(&state, &entetes, &admin, canal, &mut ws).await;
                session
                    .disconnect(Disconnect::ByApplication, "", "")
                    .await
                    .ok();
                fin
            }
            Ok(Err(message)) => message,
            Err(_) => "Le serveur ne répond pas en SSH.",
        };
        ws.send(Message::text(json!({ "end": fin }).to_string()))
            .await
            .ok();
        ws.send(Message::Close(None)).await.ok();
    })
}

async fn connecter(
    ssh: &Ssh,
) -> Result<(client::Handle<Serveur>, Channel<client::Msg>), &'static str> {
    let panne = |e: russh::Error| {
        tracing::warn!("terminal : {e}");
        match e {
            russh::Error::UnknownKey => {
                "Le serveur n'a pas l'empreinte attendue (TANIERE_SSH_EMPREINTE). Connexion refusée."
            }
            _ => "Le serveur ne répond pas en SSH.",
        }
    };
    let cle = decode_secret_key(&ssh.cle, None).map_err(|e| {
        tracing::warn!("terminal : {e}");
        "La clé TANIERE_SSH_CLE est illisible."
    })?;
    let mut reglages = client::Config::default();
    reglages.keepalive_interval = Some(ATTENTE);
    reglages.nodelay = true;
    let serveur = Serveur {
        empreinte: ssh.empreinte.clone(),
    };
    let mut session = client::connect(Arc::new(reglages), (ssh.hote.as_str(), ssh.port), serveur)
        .await
        .map_err(panne)?;
    let entree = session
        .authenticate_publickey(&ssh.compte, PrivateKeyWithHashAlg::new(Arc::new(cle), None))
        .await
        .map_err(panne)?;
    if !entree.success() {
        return Err("Le serveur refuse la clé de Tanière pour ce compte.");
    }
    let canal = session.channel_open_session().await.map_err(panne)?;
    canal
        .request_pty(false, "xterm-256color", 80, 24, 0, 0, &[])
        .await
        .map_err(panne)?;
    canal.request_shell(false).await.map_err(panne)?;
    Ok((session, canal))
}

async fn relier(
    state: &AppState,
    entetes: &HeaderMap,
    admin: &Admin,
    mut canal: Channel<client::Msg>,
    ws: &mut WebSocket,
) -> &'static str {
    let mut controle = interval(CONTROLE);
    controle.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = controle.tick() => {
                if !verrou::reste_ouvert(state, entetes, admin) || !entree::toujours_admin(state, entetes).await {
                    return "Tanière s'est verrouillée.";
                }
            }
            recu = ws.recv() => match recu {
                Some(Ok(Message::Binary(frappe))) => {
                    if !verrou::ouvert(state, entetes, admin) {
                        return "Tanière s'est verrouillée.";
                    }
                    if canal.data_bytes(frappe).await.is_err() {
                        return "La connexion au serveur est coupée.";
                    }
                }
                Some(Ok(Message::Text(t))) => {
                    if let Ok(t) = serde_json::from_str::<Taille>(&t) {
                        canal.window_change(t.cols.into(), t.rows.into(), 0, 0).await.ok();
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => return "Fermé.",
            },
            sortie = canal.wait() => match sortie {
                Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                    if ws.send(Message::Binary(Bytes::from(data.to_vec()))).await.is_err() {
                        return "Fermé.";
                    }
                }
                Some(ChannelMsg::ExitStatus { .. } | ChannelMsg::ExitSignal { .. } | ChannelMsg::Close) => return "La session est terminée.",
                Some(ChannelMsg::Failure) => return "Le serveur refuse d'ouvrir un terminal.",
                Some(_) => {}
                None => return "La connexion au serveur est coupée.",
            },
        }
    }
}
