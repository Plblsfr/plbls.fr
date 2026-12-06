use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::json;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    http::{write_err, write_json},
    servers::{self, uuid_valide},
    state::AppState,
};

const CHEMIN: &str = "/internal/escale/partages/{message}";

pub fn router() -> OpenApiRouter<AppState> {
    let routeur = OpenApiRouter::new().route(CHEMIN, get(partage));
    let op = crate::openapi::operation(
        "interne",
        "Dit à Escale si `lecteur` (`sub`) voit le message `message` et si ce message contient le lien du voyage `voyage` (`#/voyages/partage/<voyage>`) : `{auteur, pseudo}` (`sub` et pseudo de l'auteur du message), 404 sinon. Jeton `ESCALE_ESTOMPE_TOKEN`, réseau interne ; 404 sans ce jeton",
        &[
            ("200", "ok"),
            ("400", "`lecteur` ou `voyage` (uuid) manquant"),
            ("401", "jeton d'Escale attendu"),
            (
                "404",
                "message invisible, sans le lien, ou jeton non configuré",
            ),
        ],
        CHEMIN,
    );
    crate::openapi::documenter(routeur, CHEMIN, utoipa::openapi::HttpMethod::Get, op)
}

pub fn lien_present(contenu: &str, id: &str) -> bool {
    let motif = format!("#/voyages/partage/{}", id.to_lowercase());
    let bas = contenu.to_lowercase();
    bas.match_indices(&motif).any(|(i, _)| {
        bas[i + motif.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_hexdigit() || c == '-'))
    })
}

#[derive(Deserialize)]
struct Demande {
    lecteur: Option<String>,
    voyage: Option<String>,
}

async fn partage(
    State(state): State<AppState>,
    Path(message): Path<String>,
    Query(d): Query<Demande>,
    h: HeaderMap,
) -> Response {
    let attendu = &state.config().escale_token;
    if attendu.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let donne = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !crate::api::jetons_egaux(attendu, donne) {
        return write_err(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "jeton d'Escale attendu",
        );
    }
    let (Some(lecteur), Some(voyage)) = (
        d.lecteur.filter(|s| !s.trim().is_empty()),
        d.voyage.filter(|v| uuid_valide(v)),
    ) else {
        return write_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "lecteur et voyage (uuid) sont obligatoires",
        );
    };
    let sans = || write_err(StatusCode::NOT_FOUND, "no_share", "message sans ce voyage");
    let Ok(message) = message.parse::<i64>() else {
        return sans();
    };
    let pool = match servers::pool(&state) {
        Ok(p) => p,
        Err(r) => return r,
    };
    match auteur(pool, message, &lecteur, &voyage).await {
        Ok(Some((sub, pseudo))) => {
            write_json(StatusCode::OK, &json!({ "auteur": sub, "pseudo": pseudo }))
        }
        Ok(None) => sans(),
        Err(e) => servers::bd(e),
    }
}

async fn auteur(
    pool: &sqlx::PgPool,
    message: i64,
    lecteur: &str,
    voyage: &str,
) -> Result<Option<(String, String)>, sqlx::Error> {
    let Some(id) = crate::users::user_by_sub(pool, lecteur)
        .await?
        .map(|u| u.id)
    else {
        return Ok(None);
    };
    if !crate::salons::voit_message(pool, message, &id).await? {
        return Ok(None);
    }
    let ligne: Option<(String, String, String)> = sqlx::query_as(
        "SELECT m.content, u.keycloak_sub, u.pseudo FROM messages m JOIN users u ON u.id = m.author_id WHERE m.id=$1",
    )
    .bind(message)
    .fetch_optional(pool)
    .await?;
    Ok(ligne
        .and_then(|(contenu, sub, pseudo)| lien_present(&contenu, voyage).then_some((sub, pseudo))))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::servers::tests::{appel, env_avec_blocs, membre};

    #[test]
    fn lien_exact() {
        let id = "0b5e6c1e-1111-4222-8333-444455556666";
        assert!(lien_present(
            &format!("🚗 Été · 2 jours\nhttps://e.fr/#/voyages/partage/{id}"),
            id
        ));
        assert!(lien_present(
            &format!("x #/voyages/partage/{} y", id.to_uppercase()),
            id
        ));
        assert!(!lien_present(&format!("#/voyages/partage/{id}0"), id));
        assert!(!lien_present("#/voyages/partage/", id));
        assert!(lien_present(&format!("#/voyages/partage/{id}?m=3"), id));
    }

    async fn message(
        pool: &sqlx::PgPool,
        dm: Option<&str>,
        salon: Option<&str>,
        auteur: &str,
        contenu: &str,
    ) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO messages (dm_id, channel_id, author_id, content) VALUES ($1::uuid, $2::uuid, $3::uuid, $4) RETURNING id",
        )
        .bind(dm)
        .bind(salon)
        .bind(auteur)
        .bind(contenu)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn partage_de_voyage_pour_escale() {
        let droits = |r: &crate::testutil::Requete| crate::testutil::reponse_droits(r, |_, _| true);
        let Some(e) = env_avec_blocs(droits, vec![], &[]).await else {
            return;
        };
        let voyage = "0b5e6c1e-1111-4222-8333-444455556666";
        let chemin = |m: i64, lecteur: &str| {
            format!("/internal/escale/partages/{m}?lecteur=sub-{lecteur}&voyage={voyage}")
        };
        assert_eq!(
            appel(&e, "jeton-escale", "GET", &chemin(1, "bob"), None)
                .await
                .0,
            StatusCode::NOT_FOUND,
            "sans jeton configuré"
        );
        let droits = |r: &crate::testutil::Requete| crate::testutil::reponse_droits(r, |_, _| true);
        let Some(e) =
            env_avec_blocs(droits, vec![], &[("ESCALE_ESTOMPE_TOKEN", "jeton-escale")]).await
        else {
            return;
        };
        let pool = e.state.pool().ok().unwrap().clone();
        let alice = membre(&e, "alice").await;
        let bob = membre(&e, "bob").await;
        membre(&e, "carole").await;
        let (ua, ub) = if alice < bob {
            (&alice, &bob)
        } else {
            (&bob, &alice)
        };
        let dm: String = sqlx::query_scalar(
            "INSERT INTO dm_conversations (user_a, user_b) VALUES ($1::uuid, $2::uuid) RETURNING id::text",
        )
        .bind(ua)
        .bind(ub)
        .fetch_one(&pool)
        .await
        .unwrap();
        let lien = format!("🚗 Été · 1 jour\nhttps://estompe.test/#/voyages/partage/{voyage}");
        let de_alice = message(&pool, Some(&dm), None, &alice, &lien).await;
        let sans_lien = message(&pool, Some(&dm), None, &alice, "bonjour").await;
        let (s, v) = appel(&e, "jeton-escale", "GET", &chemin(de_alice, "bob"), None).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        assert_eq!(v, json!({"auteur": "sub-alice", "pseudo": "alice"}));
        for jeton in ["", "faux", "alice"] {
            let (s, _) = appel(&e, jeton, "GET", &chemin(de_alice, "bob"), None).await;
            assert_eq!(s, StatusCode::UNAUTHORIZED, "{jeton}");
        }
        for (m, lecteur) in [
            (de_alice, "carole"),
            (sans_lien, "bob"),
            (de_alice, "inconnu"),
            (999_999, "bob"),
        ] {
            let (s, v) = appel(&e, "jeton-escale", "GET", &chemin(m, lecteur), None).await;
            assert_eq!(
                (s, v["error"].as_str()),
                (StatusCode::NOT_FOUND, Some("no_share")),
                "{m} {lecteur}"
            );
        }
        for requete in [
            "",
            "?lecteur=sub-bob",
            "?lecteur=sub-bob&voyage=x",
            &format!("?voyage={voyage}"),
        ] {
            let (s, _) = appel(
                &e,
                "jeton-escale",
                "GET",
                &format!("/internal/escale/partages/{de_alice}{requete}"),
                None,
            )
            .await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{requete}");
        }
        let serveur: String = sqlx::query_scalar(
            "INSERT INTO servers (name, owner_id) VALUES ('S', $1::uuid) RETURNING id::text",
        )
        .bind(&alice)
        .fetch_one(&pool)
        .await
        .unwrap();
        for u in [&alice, &bob] {
            sqlx::query(
                "INSERT INTO server_members (server_id, user_id) VALUES ($1::uuid, $2::uuid)",
            )
            .bind(&serveur)
            .bind(u)
            .execute(&pool)
            .await
            .unwrap();
        }
        let salon: String = sqlx::query_scalar(
            "INSERT INTO channels (server_id, name, kind) VALUES ($1::uuid, 'general', 'text') RETURNING id::text",
        )
        .bind(&serveur)
        .fetch_one(&pool)
        .await
        .unwrap();
        let dans_salon = message(&pool, None, Some(&salon), &alice, &lien).await;
        let statut = |v: (StatusCode, Value)| v.0;
        assert_eq!(
            statut(appel(&e, "jeton-escale", "GET", &chemin(dans_salon, "bob"), None).await),
            StatusCode::NOT_FOUND,
            "salon sans view_channel"
        );
        sqlx::query("INSERT INTO roles (server_id, name, position, permissions, is_default) VALUES ($1::uuid, '@everyone', 0, $2, true)")
            .bind(&serveur)
            .bind(crate::salons::VOIR_SALON)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            statut(appel(&e, "jeton-escale", "GET", &chemin(dans_salon, "bob"), None).await),
            StatusCode::OK
        );
        assert_eq!(
            statut(
                appel(
                    &e,
                    "jeton-escale",
                    "GET",
                    &chemin(dans_salon, "carole"),
                    None
                )
                .await
            ),
            StatusCode::NOT_FOUND
        );
    }
}
