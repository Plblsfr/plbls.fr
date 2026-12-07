#![allow(clippy::result_large_err)]

mod livekit;

use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, OnceLock},
    time::Instant,
};

use axum::{
    Extension,
    body::{Body, to_bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use estompe_core::{
    api::ActiveUser,
    audit,
    http::{champ, champ_texte, decode, internal, write_err, write_json},
    messages::{Conv, EvenementMessage, SYSTEME},
    openapi,
    roles::{self, Access, Perm},
    sablier::{self, Evenement},
    servers::{self, pool, uuid_valide},
    state::{AppState, Horloge, ParticipantsVocal, Vocal, VocalInjoignable},
};
use livekit::{Erreur, Lk, Mod, Participant, capacite, salle, salon_de};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use utoipa::openapi::{HttpMethod, path::Operation};
use utoipa_axum::router::OpenApiRouter;

mod apercu;
use apercu::*;
mod deplacement;
use deplacement::*;
mod jeton;
use jeton::*;
mod moderation;
use moderation::*;
mod outils;
use outils::*;
mod salons;
use salons::*;
mod temps;
use temps::{Compteur, Present, TRANCHE};
mod webhook;
use webhook::*;

const CORPS_WEBHOOK_MAX: usize = 1 << 16;
const SESSION_MAX: i64 = 12 * 3600;
const HORODATAGE: &str = "YYYY-MM-DD\"T\"HH24:MI:SS.US";

type Params = Path<HashMap<String, String>>;

struct Salon {
    id: String,
    serveur: String,
    limite: i32,
    perms: Perm,
}

struct Cible {
    salon: Salon,
    acces: Access,
    acces_cible: Access,
    uid: String,
}

struct Accroche(AppState);

impl Vocal for Accroche {
    fn sortir_du_serveur<'a>(
        &'a self,
        serveur: &'a str,
        membre: &'a str,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            let Ok(pool) = self.0.pool() else { return };
            if let Ok(salons) = salons_vocaux(pool, serveur).await {
                evincer(&Lk::new(&self.0.config().livekit), &salons, membre).await;
            }
        })
    }

    fn participants<'a>(
        &'a self,
        salon: &'a str,
    ) -> Pin<Box<dyn Future<Output = ParticipantsVocal> + Send + 'a>> {
        Box::pin(async move {
            match Lk::new(&self.0.config().livekit).participants(salon).await {
                Ok(ps) => Ok(ps.iter().map(|p| json!(p)).collect()),
                Err(Erreur::Absent) => Ok(Vec::new()),
                Err(_) => Err(VocalInjoignable),
            }
        })
    }
}

struct Suivi {
    compteur: tokio::sync::Mutex<Compteur>,
    horloge: Horloge,
}

#[derive(Clone)]
pub struct Presences(Arc<Suivi>);

impl Presences {
    pub fn nouvelles(horloge: Horloge) -> Self {
        Presences(Arc::new(Suivi {
            compteur: tokio::sync::Mutex::default(),
            horloge,
        }))
    }

    pub fn partagees() -> Self {
        static PARTAGEES: OnceLock<Presences> = OnceLock::new();
        PARTAGEES
            .get_or_init(|| Presences::nouvelles(Arc::new(Instant::now)))
            .clone()
    }

    pub async fn suivre(
        &self,
        pool: &PgPool,
        partage: Option<(&str, bool)>,
    ) -> Result<Vec<Evenement>, sqlx::Error> {
        let mut compteur = self.0.compteur.lock().await;
        let presents: Vec<Present> = sqlx::query_as::<_, (String, String, String, String, String)>(
            "SELECT v.channel_id::text, c.server_id::text, c.kind, v.user_id::text, u.keycloak_sub
             FROM voice_sessions v JOIN channels c ON c.id = v.channel_id JOIN users u ON u.id = v.user_id",
        )
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|(salon, serveur, kind, id, sub)| Present {
            salon,
            serveur,
            cinema: kind == "cinema",
            id,
            sub,
        })
        .collect();
        let t = (self.0.horloge)();
        let mut sorties = compteur.observer(&presents, t);
        if let Some((id, actif)) = partage {
            sorties.extend(compteur.partager(id, actif, t));
        }
        sorties.extend(compteur.battre(t));
        Ok(sorties
            .into_iter()
            .map(|(sub, donnees)| Evenement::nouveau(sub, donnees))
            .collect())
    }

    async fn emettre(&self, state: &AppState, pool: &PgPool, partage: Option<(&str, bool)>) {
        match self.suivre(pool, partage).await {
            Ok(evenements) => sablier::emettre(state, evenements),
            Err(e) => tracing::warn!("vocal : temps de présence : {e}"),
        }
    }
}

pub fn brancher(state: &AppState) {
    state.definir_vocal(Arc::new(Accroche(state.clone())));
    if state.emetteur().actif() {
        let etat = state.clone();
        tokio::spawn(async move {
            let presences = Presences::partagees();
            let mut tic = tokio::time::interval(TRANCHE);
            loop {
                tic.tick().await;
                if let Ok(pool) = etat.pool() {
                    presences.emettre(&etat, pool, None).await;
                }
            }
        });
    }
    state.sur_droits_modifies(|s, serveur, membre| async move {
        synchroniser(&s, &serveur, &membre).await;
    });
    state.sur_acces_retire(|s, user| async move {
        let Ok(pool) = s.pool() else { return };
        if let Ok(salons) =
            sqlx::query_scalar::<_, String>("SELECT id::text FROM channels WHERE kind = ANY($1)")
                .bind(&servers::TYPES_VOCAUX[..])
                .fetch_all(pool)
                .await
        {
            evincer(&Lk::new(&s.config().livekit), &salons, &user).await;
        }
    });
}

fn operation(resume: &str, reponses: &[(&str, &str)], chemin: &str) -> Operation {
    openapi::operation("vocal", resume, reponses, chemin)
}

pub fn routes() -> OpenApiRouter<AppState> {
    routes_avec(Presences::nouvelles(Arc::new(Instant::now)))
}

pub fn routes_avec(presences: Presences) -> OpenApiRouter<AppState> {
    let mut webhook_op = operation(
        "Webhook LiveKit (signé), relayé en évènement `voice.state`",
        &[("204", "ok"), ("401", "bad_signature")],
        "/voice/webhook",
    );
    webhook_op.security = Some(vec![]);
    let r = OpenApiRouter::new()
        .route("/voice/{cid}/token", post(jeton))
        .route("/servers/{id}/voice", get(presents))
        .route("/servers/{id}/voice/stats", get(statistiques))
        .route("/voice/{cid}/participants/{uid}/mod", put(moderer))
        .route("/servers/{id}/voice/moderation-log", get(journal))
        .route("/voice/webhook", post(webhook))
        .route("/voice/{cid}/participants/{uid}/move", put(deplacer))
        .route(
            "/voice/{cid}/participants/{uid}/disconnect",
            post(deconnecter),
        )
        .route(
            "/voice/{cid}/screen-preview",
            put(deposer_apercu).delete(retirer_apercu),
        )
        .route("/voice/{cid}/screen-preview/{uid}", get(lire_apercu));
    let documentees = [
        (
            "/voice/{cid}/token",
            HttpMethod::Post,
            operation(
                "Jeton pour rejoindre un salon vocal avec le client LiveKit",
                &[
                    ("200", "ok"),
                    ("400", "not_voice_channel"),
                    ("403", "forbidden"),
                    ("404", "not_found"),
                    (
                        "409",
                        "voice_full : limite du salon atteinte (10 participants au plus)",
                    ),
                    ("502", "voice_unavailable"),
                ],
                "/voice/{cid}/token",
            ),
        ),
        (
            "/servers/{id}/voice",
            HttpMethod::Get,
            operation(
                "Participants présents dans chaque salon vocal",
                &[
                    ("200", "ok"),
                    ("404", "not_found"),
                    ("502", "voice_unavailable"),
                ],
                "/servers/{id}/voice",
            ),
        ),
        (
            "/servers/{id}/voice/stats",
            HttpMethod::Get,
            operation(
                "Temps passé en vocal (secondes) par membre dans ce serveur, session en cours comprise",
                &[("200", "ok"), ("404", "not_found")],
                "/servers/{id}/voice/stats",
            ),
        ),
        (
            "/voice/{cid}/participants/{uid}/mod",
            HttpMethod::Put,
            operation(
                "Couper ou rétablir le micro et/ou le son d'un participant pour tout le salon (EST-102)",
                &[
                    ("204", "ok"),
                    ("400", "corps invalide"),
                    ("403", "forbidden"),
                    ("409", "not_in_voice"),
                    ("502", "voice_unavailable"),
                ],
                "/voice/{cid}/participants/{uid}/mod",
            ),
        ),
        (
            "/servers/{id}/voice/moderation-log",
            HttpMethod::Get,
            operation(
                "Journal des coupures de micro ou de son (100 dernières, les plus récentes d'abord)",
                &[("200", "ok"), ("403", "forbidden"), ("404", "not_found")],
                "/servers/{id}/voice/moderation-log",
            ),
        ),
        ("/voice/webhook", HttpMethod::Post, webhook_op),
        (
            "/voice/{cid}/participants/{uid}/move",
            HttpMethod::Put,
            operation(
                "Déplacer un participant vers un autre salon vocal du serveur",
                &[
                    ("204", "ok"),
                    ("400", "invalid_channel"),
                    ("403", "forbidden"),
                    ("404", "not_found"),
                    ("409", "`not_in_voice` ou `cannot_join`"),
                    ("502", "voice_unavailable"),
                ],
                "/voice/{cid}/participants/{uid}/move",
            ),
        ),
        (
            "/voice/{cid}/participants/{uid}/disconnect",
            HttpMethod::Post,
            operation(
                "Déconnecter un participant du vocal sans l'expulser du serveur",
                &[
                    ("204", "ok"),
                    ("403", "forbidden"),
                    ("404", "not_found"),
                    ("409", "not_in_voice"),
                    ("502", "voice_unavailable"),
                ],
                "/voice/{cid}/participants/{uid}/disconnect",
            ),
        ),
        (
            "/voice/{cid}/screen-preview",
            HttpMethod::Put,
            operation(
                "Dépose la dernière image de son partage d'écran (JPEG, 256 Kio au plus), gardée 90 s en mémoire",
                &[
                    ("204", "ok"),
                    ("400", "bad_image"),
                    ("404", "not_found"),
                    ("409", "not_sharing"),
                    ("413", "too_large"),
                    ("502", "voice_unavailable"),
                ],
                "/voice/{cid}/screen-preview",
            ),
        ),
        (
            "/voice/{cid}/screen-preview",
            HttpMethod::Delete,
            operation(
                "Retire l'aperçu de son partage d'écran",
                &[("204", "ok"), ("404", "not_found")],
                "/voice/{cid}/screen-preview",
            ),
        ),
        (
            "/voice/{cid}/screen-preview/{uid}",
            HttpMethod::Get,
            operation(
                "Dernière image du partage d'écran d'un participant (JPEG)",
                &[("200", "ok"), ("404", "`not_found` ou `no_preview`")],
                "/voice/{cid}/screen-preview/{uid}",
            ),
        ),
    ];
    documentees
        .into_iter()
        .fold(r, |r, (chemin, methode, op)| {
            openapi::documenter(r, chemin, methode, op)
        })
        .layer(Extension(presences))
        .layer(Extension(Apercus::default()))
}

pub fn mount(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router.merge(routes_avec(Presences::partagees()))
}

#[cfg(test)]
mod tests;
