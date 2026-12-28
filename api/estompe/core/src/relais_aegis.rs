use std::{collections::HashMap, sync::LazyLock, time::Duration};

use axum::{
    body::to_bytes,
    extract::{Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::any,
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;
use sqlx::PgPool;
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    administration::Admin,
    http::{CORPS_MAX, champ, premier_objet, write_err},
    openapi,
    state::AppState,
};

const PREFIXE: &str = "/admin/acces";
const REPONSE_MAX: usize = 4 << 20;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("client HTTP")
});

pub const ROUTES: &[(&str, &[HttpMethod], &str)] = &[
    (
        "/catalog",
        &[HttpMethod::Get],
        "Catalogue : applications, types de ressource et permissions déclarés",
    ),
    (
        "/resources/{app}/{type}",
        &[HttpMethod::Get],
        "Instances d'un type de ressource (serveurs…)",
    ),
    (
        "/permissions/{name}/holders",
        &[HttpMethod::Get],
        "Rôles, groupes et comptes qui mentionnent une permission",
    ),
    (
        "/permissions/purge-obsolete",
        &[HttpMethod::Post],
        "Supprimer les permissions obsolètes",
    ),
    (
        "/accounts",
        &[HttpMethod::Get],
        "Annuaire des comptes (recherche par e-mail, nom, sub ou pseudo) ; `pseudo` et `user_id` ajoutés à chaque compte",
    ),
    (
        "/accounts/{sub}",
        &[HttpMethod::Get],
        "Fiche d'un compte : rôles, groupes, règles directes",
    ),
    (
        "/accounts/{sub}/effective",
        &[HttpMethod::Get],
        "Droits effectifs expliqués d'un compte",
    ),
    (
        "/accounts/{sub}/access",
        &[HttpMethod::Post],
        "Donner l'accès à Plbls : les rôles « Messagerie » et « Membre complet » d'un coup",
    ),
    (
        "/accounts/{sub}/copy",
        &[HttpMethod::Post],
        "Copier les droits d'un autre compte",
    ),
    (
        "/accounts/{sub}/grants",
        &[HttpMethod::Delete],
        "Retirer tous les droits d'un compte",
    ),
    (
        "/simulate",
        &[HttpMethod::Post],
        "Simuler une décision (compte, permission, ressource)",
    ),
    ("/roles", &[HttpMethod::Get, HttpMethod::Post], "Rôles"),
    (
        "/roles/{id}",
        &[HttpMethod::Get, HttpMethod::Put, HttpMethod::Delete],
        "Un rôle et ses règles",
    ),
    (
        "/groups",
        &[HttpMethod::Get, HttpMethod::Post],
        "Groupes de comptes",
    ),
    (
        "/groups/{id}",
        &[HttpMethod::Get, HttpMethod::Put, HttpMethod::Delete],
        "Un groupe",
    ),
    (
        "/groups/{id}/members/{sub}",
        &[HttpMethod::Put, HttpMethod::Delete],
        "Membre d'un groupe",
    ),
    (
        "/bindings",
        &[HttpMethod::Get, HttpMethod::Post],
        "Liaisons rôle → compte ou groupe",
    ),
    (
        "/bindings/{id}",
        &[HttpMethod::Delete],
        "Retirer une liaison",
    ),
    (
        "/rules",
        &[HttpMethod::Get, HttpMethod::Post],
        "Règles directes (accorder ou refuser)",
    ),
    (
        "/rules/{id}",
        &[HttpMethod::Put, HttpMethod::Delete],
        "Une règle directe",
    ),
    ("/audit", &[HttpMethod::Get], "Journal des modifications"),
];

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new();
    for (chemin, methodes, resume) in ROUTES {
        let complet = format!("{PREFIXE}{chemin}");
        routeur = routeur.route(&complet, any(relayer));
        for m in *methodes {
            let op = openapi::operation(
                "administration",
                &format!(
                    "{resume}. Relayé vers `/v1/admin{chemin}` d'aegis au nom de l'administrateur"
                ),
                REPONSES,
                &complet,
            );
            routeur = openapi::documenter(routeur, &complet, m.clone(), op);
        }
    }
    routeur
}

const REPONSES: &[(&str, &str)] = &[
    ("200", "Réponse d'aegis"),
    ("400", "Requête refusée par aegis"),
    ("401", "Non authentifié"),
    ("403", "Réservé à Tanière"),
    ("404", "Introuvable"),
    ("409", "Conflit"),
    ("502", "`permission_unavailable` : aegis injoignable"),
    ("503", "`permission_unavailable`"),
];

pub fn indisponible() -> Response {
    write_err(
        StatusCode::SERVICE_UNAVAILABLE,
        "permission_unavailable",
        "aegis injoignable",
    )
}

fn segment_valide(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.len() <= 200
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'@' | b'%')
        })
}

fn decrire(statut: StatusCode) -> &'static str {
    match statut.as_u16() {
        400 => "requête refusée par le gateway",
        401 => "session absente ou expirée",
        403 => "accès refusé par aegis",
        404 => "route /api/aegis introuvable sur le gateway",
        502 => "aegis injoignable",
        503 => "authentification indisponible",
        504 => "aegis ne répond pas",
        _ => "erreur d'aegis",
    }
}

fn code(statut: StatusCode) -> &'static str {
    match statut.as_u16() {
        400 => "bad_request",
        401 => "unauthorized",
        403 => "forbidden",
        404 => "not_found",
        409 => "conflict",
        502..=504 => "permission_unavailable",
        _ => "permission_error",
    }
}

async fn relayer(State(state): State<AppState>, Admin(idn): Admin, req: Request) -> Response {
    let (parts, corps) = req.into_parts();
    let reste = parts
        .uri
        .path()
        .strip_prefix(PREFIXE)
        .unwrap_or_default()
        .to_string();
    if reste.contains("%2") || reste.contains("%5") || !reste.split('/').skip(1).all(segment_valide)
    {
        return write_err(StatusCode::BAD_REQUEST, "bad_request", "chemin invalide");
    }
    let entetes = commun::taniere::entetes(
        &state.config().taniere_token,
        &commun::taniere::Admin {
            sub: idn.sub,
            nom: idn.username,
        },
    );
    let mut url = format!("{}/v1/admin{reste}", state.config().aegis.url);
    if let Some(q) = parts.uri.query() {
        url.push('?');
        url.push_str(q);
    }
    if parts.method != Method::GET || reste != "/accounts" {
        return transmettre(entetes, parts, corps, url).await;
    }
    let Ok(pool) = state.pool() else {
        return transmettre(entetes, parts, corps, url).await;
    };
    let q = Query::<HashMap<String, String>>::try_from_uri(&parts.uri)
        .ok()
        .and_then(|Query(mut q)| q.remove("q"))
        .unwrap_or_default();
    let subs = subs_par_pseudo(pool, q.trim()).await;
    if !subs.is_empty() {
        url.push_str(&format!(
            "&subs={}",
            utf8_percent_encode(&subs.join(","), NON_ALPHANUMERIC)
        ));
    }
    avec_pseudos(pool, transmettre(entetes, parts, corps, url).await).await
}

async fn subs_par_pseudo(pool: &PgPool, q: &str) -> Vec<String> {
    if q.is_empty() {
        return vec![];
    }
    sqlx::query_scalar(
        "SELECT keycloak_sub FROM users WHERE position(lower($1) in lower(pseudo)) > 0 ORDER BY pseudo LIMIT 50",
    )
    .bind(q)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

async fn avec_pseudos(pool: &PgPool, reponse: Response) -> Response {
    if reponse.status() != StatusCode::OK {
        return reponse;
    }
    let (parts, corps) = reponse.into_parts();
    let Ok(octets) = to_bytes(corps, REPONSE_MAX).await else {
        return indisponible();
    };
    let Ok(mut v) = serde_json::from_slice::<Value>(&octets) else {
        return Response::from_parts(parts, octets.into());
    };
    let comptes = v["accounts"].as_array_mut().map(Vec::as_mut_slice);
    let comptes = comptes.unwrap_or_default();
    let subs: Vec<String> = comptes
        .iter()
        .filter_map(|c| c["sub"].as_str().map(str::to_string))
        .collect();
    let connus: HashMap<String, (String, String)> = sqlx::query_as::<_, (String, String, String)>(
        "SELECT keycloak_sub, pseudo, id::text FROM users WHERE keycloak_sub = ANY($1)",
    )
    .bind(subs)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(sub, pseudo, id)| (sub, (pseudo, id)))
    .collect();
    for c in comptes {
        if let Some((pseudo, id)) = c["sub"].as_str().and_then(|s| connus.get(s)) {
            c["pseudo"] = pseudo.as_str().into();
            c["user_id"] = id.as_str().into();
        }
    }
    Response::from_parts(parts, v.to_string().into())
}

async fn transmettre(
    entetes: HeaderMap,
    parts: axum::http::request::Parts,
    corps: axum::body::Body,
    url: String,
) -> Response {
    let Ok(corps) = to_bytes(corps, CORPS_MAX).await else {
        return write_err(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "corps trop volumineux",
        );
    };
    let mut requete = CLIENT.request(parts.method, &url).headers(entetes);
    if !corps.is_empty() {
        requete = requete
            .header(header::CONTENT_TYPE, "application/json")
            .body(corps);
    }
    let Ok(mut reponse) = requete.send().await else {
        return indisponible();
    };
    let statut = StatusCode::from_u16(reponse.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut octets = Vec::new();
    loop {
        match reponse.chunk().await {
            Ok(Some(m)) => {
                octets.extend_from_slice(&m);
                if octets.len() > REPONSE_MAX {
                    return indisponible();
                }
            }
            Ok(None) => break,
            Err(_) => return indisponible(),
        }
    }
    if !statut.is_success() {
        let message = premier_objet(&octets)
            .and_then(|o| match champ(&o, "error") {
                Some(Value::String(m)) if !m.is_empty() => Some(m.clone()),
                _ => None,
            })
            .unwrap_or_else(|| decrire(statut).to_string());
        return write_err(statut, code(statut), &message);
    }
    if statut == StatusCode::NO_CONTENT || octets.is_empty() {
        return statut.into_response();
    }
    (
        statut,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        octets,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::segment_valide;

    #[test]
    fn segments() {
        for ok in ["accounts", "estompe:gifs.use", "a1b2-c3", "simulate"] {
            assert!(segment_valide(ok), "{ok}");
        }
        for ko in ["", ".", "..", "a b", "a?b", "a#b"] {
            assert!(!segment_valide(ko), "{ko}");
        }
    }
}
