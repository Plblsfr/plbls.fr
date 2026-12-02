use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use estompe_core::{
    api::jetons_egaux,
    http::{champ_texte, decode, internal, write_err, write_json},
    openapi,
    state::{AppState, Diffusion},
};
use serde_json::json;
use sqlx::PgPool;
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

pub const CHEMIN: &str = "/internal/quai/notify";
pub const APP: &str = "quai";
pub const TITRE_MAX: usize = 200;
pub const TEXTE_MAX: usize = 3000;
pub const ETIQUETTE_MAX: usize = 64;
pub const URL: &str = "/#/quai";

pub fn routes(router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    let r = router.route(CHEMIN, post(notifier));
    let op = openapi::operation(
        "interne",
        "Pousse une alerte de Quai sur les appareils abonnés (Web Push, FCM) des comptes qui ont la permission `quai:*` demandée, résolue par aegis : `{permission, title, body, tag}` → `{accounts, devices}`. Jeton `QUAI_ESTOMPE_TOKEN` ; 404 sans ce jeton",
        &[
            ("200", "ok"),
            (
                "400",
                "permission hors de l'application quai, titre vide ou trop long, texte ou étiquette invalide",
            ),
            ("401", "jeton de Quai attendu"),
            ("404", "jeton non configuré"),
            ("501", "no_push (ni VAPID ni FCM)"),
            ("503", "aegis_unavailable"),
        ],
        CHEMIN,
    );
    openapi::documenter(r, CHEMIN, HttpMethod::Post, op)
}

fn cle_valide(c: &str, max: usize, autres: &[char]) -> bool {
    !c.is_empty()
        && c.len() <= max
        && c.chars()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || autres.contains(&x))
}

pub fn permission_valide(p: &str) -> bool {
    p.strip_prefix(APP)
        .and_then(|r| r.strip_prefix(':'))
        .is_some_and(|k| cle_valide(k, 64, &['.', '-', '_']))
}

pub struct Demande {
    pub permission: String,
    pub titre: String,
    pub texte: String,
    pub etiquette: String,
}

pub fn lire(corps: &serde_json::Map<String, serde_json::Value>) -> Result<Demande, &'static str> {
    let texte = |nom: &str| champ_texte(corps, nom).ok_or("champ texte attendu");
    let permission = texte("permission")?;
    if !permission_valide(&permission) {
        return Err("permission : une permission de l'application quai (quai:<clé>)");
    }
    let titre = texte("title")?.trim().to_string();
    if titre.is_empty() || titre.chars().count() > TITRE_MAX {
        return Err("title : de 1 à 200 caractères");
    }
    let texte_brut = texte("body")?;
    if texte_brut.chars().count() > TEXTE_MAX {
        return Err("body : 3000 caractères au plus");
    }
    let etiquette = texte("tag")?;
    let etiquette = match etiquette.as_str() {
        "" => APP.to_string(),
        e if cle_valide(e, ETIQUETTE_MAX, &['-']) => format!("{APP}-{e}"),
        _ => return Err("tag : 64 caractères au plus, minuscules, chiffres et tirets"),
    };
    Ok(Demande {
        permission,
        titre,
        texte: texte_brut,
        etiquette,
    })
}

async fn abonnes(pool: &PgPool) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT DISTINCT u.id::text, u.keycloak_sub FROM push_subscriptions p JOIN users u ON u.id = p.user_id
         WHERE u.keycloak_sub IS NOT NULL AND u.keycloak_sub <> '' ORDER BY 1",
    )
    .fetch_all(pool)
    .await
}

async fn notifier(State(etat): State<AppState>, h: HeaderMap, corps: Body) -> Response {
    let attendu = &etat.config().quai_token;
    if attendu.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let donne = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !jetons_egaux(attendu, donne) {
        return write_err(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "jeton de Quai attendu",
        );
    }
    let corps = match decode(corps).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let d = match lire(&corps) {
        Ok(d) => d,
        Err(m) => return write_err(StatusCode::BAD_REQUEST, "bad_request", m),
    };
    let pool = match etat.pool() {
        Ok(p) => p,
        Err(e) => return e.into_response(),
    };
    let candidats = match abonnes(pool).await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("base : {e}");
            return internal();
        }
    };
    let comptes = if candidats.is_empty() {
        Vec::new()
    } else {
        let subs: Vec<String> = candidats.iter().map(|(_, s)| s.clone()).collect();
        match etat.permissions().autorises(&d.permission, &subs).await {
            Ok(a) => candidats
                .into_iter()
                .filter(|(_, s)| a.contains(s))
                .map(|(id, _)| id)
                .collect(),
            Err(_) => {
                return write_err(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "aegis_unavailable",
                    "aegis injoignable",
                );
            }
        }
    };
    let nombre = comptes.len();
    let diffusion = Diffusion {
        comptes,
        titre: d.titre,
        texte: d.texte,
        etiquette: d.etiquette,
        url: URL.into(),
        genre: APP.into(),
    };
    match etat.diffuser(&diffusion).await {
        Some(appareils) => {
            tracing::info!(
                "notify : alerte de Quai ({}) vers {nombre} compte(s), {appareils} appareil(s)",
                d.permission
            );
            write_json(
                StatusCode::OK,
                &json!({ "accounts": nombre, "devices": appareils }),
            )
        }
        None => write_err(
            StatusCode::NOT_IMPLEMENTED,
            "no_push",
            "notifications push non configurées",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_permissions_de_quai() {
        for p in ["quai:read", "quai:operate", "quai:admin", "quai:a.b-c_d"] {
            assert!(permission_valide(p), "{p}");
        }
        for p in [
            "",
            "quai",
            "quai:",
            "quai:Read",
            "quai:read ",
            "estompe:admin",
            "aegis:admin",
            "quaix:read",
            "xquai:read",
            "quai:read:x",
        ] {
            assert!(!permission_valide(p), "{p}");
        }
        assert!(!permission_valide(&format!("quai:{}", "a".repeat(65))));
    }

    #[test]
    fn lecture_de_la_demande() {
        let objet = |v: serde_json::Value| v.as_object().unwrap().clone();
        let d = lire(&objet(
            json!({"permission": "quai:read", "title": "  Quai : test  "}),
        ))
        .unwrap();
        assert_eq!(
            (d.titre.as_str(), d.texte.as_str(), d.etiquette.as_str()),
            ("Quai : test", "", "quai")
        );
        let d = lire(&objet(
            json!({"permission": "quai:operate", "title": "t", "body": "b", "tag": "alertes-3-9"}),
        ))
        .unwrap();
        assert_eq!(
            (d.permission.as_str(), d.etiquette.as_str()),
            ("quai:operate", "quai-alertes-3-9")
        );
        let t = "é".repeat(TITRE_MAX);
        assert!(lire(&objet(json!({"permission": "quai:read", "title": t}))).is_ok());
        assert!(lire(&objet(json!({"permission": "quai:read", "title": "t", "tag": "a".repeat(ETIQUETTE_MAX + 1)}))).is_err());
        assert!(lire(&objet(json!({"title": "t"}))).is_err());
    }
}
