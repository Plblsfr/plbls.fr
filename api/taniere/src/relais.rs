use axum::{
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    response::Response,
};
use futures_util::StreamExt;
use percent_encoding::percent_decode_str;

use crate::{
    entree::Entrant,
    etat::AppState,
    http::{erreur, introuvable, invalide},
};

const LECTURES: [(&str, &[&str]); 3] = [
    ("vigie", &["/api/status"]),
    ("grenier", &["/latest", "/history"]),
    ("sentinelle", &["/overview", "/flaws", "/logs"]),
];
const ALLER: [HeaderName; 3] = [header::CONTENT_TYPE, header::ACCEPT, header::RANGE];
const RETOUR: [HeaderName; 9] = [
    header::CONTENT_TYPE,
    header::CONTENT_LENGTH,
    header::CONTENT_DISPOSITION,
    header::CONTENT_RANGE,
    header::ACCEPT_RANGES,
    header::CACHE_CONTROL,
    header::ETAG,
    header::LAST_MODIFIED,
    header::RETRY_AFTER,
];

fn permis(service: &str, methode: &Method, chemin: &str) -> bool {
    let commence = |l: &[&str]| l.iter().any(|p| chemin.starts_with(p));
    let ecritures = match service {
        "vigie" => &["/api/monitors"][..],
        "aegis" => &["/v1/admin/"],
        "entracte" | "regie" => &["/admin/"],
        "sentinelle" => &["/bans"],
        _ => &[],
    };
    commence(ecritures)
        || (*methode == Method::GET && LECTURES.iter().any(|(s, l)| *s == service && commence(l)))
}

fn sur(chemin: &str) -> bool {
    chemin.split('/').skip(1).all(|s| {
        let clair = percent_decode_str(s).collect::<Vec<u8>>();
        !clair.is_empty()
            && clair != b"."
            && clair != b".."
            && !clair.iter().any(|b| matches!(b, b'/' | b'\\' | 0))
    })
}

pub async fn relayer(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    req: Request,
) -> Response {
    let (parts, corps) = req.into_parts();
    let Some((service, chemin)) = parts
        .uri
        .path()
        .strip_prefix("/api/")
        .and_then(|r| r.find('/').map(|i| r.split_at(i)))
    else {
        return introuvable();
    };
    let Some(base) = state.config().services.get(service) else {
        return introuvable();
    };
    if !sur(chemin) {
        return invalide("chemin invalide");
    }
    if !permis(service, &parts.method, chemin) {
        return introuvable();
    }
    let mut url = format!("{base}{chemin}");
    if let Some(q) = parts.uri.query() {
        url.push('?');
        url.push_str(q);
    }
    let mut entetes: HeaderMap = commun::taniere::entetes(&state.config().jeton, &admin);
    for nom in ALLER {
        if let Some(v) = parts.headers.get(&nom) {
            entetes.insert(nom, v.clone());
        }
    }
    let ecriture = parts.method != Method::GET;
    let mut demande = state
        .client_relais()
        .request(parts.method, url)
        .headers(entetes);
    if ecriture {
        if let Some(n) = parts.headers.get(header::CONTENT_LENGTH) {
            demande = demande.header(header::CONTENT_LENGTH, n.clone());
        }
        demande = demande.body(reqwest::Body::wrap_stream(corps.into_data_stream()));
    }
    let r = match demande.send().await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(service, "service injoignable : {e}");
            return erreur(
                StatusCode::BAD_GATEWAY,
                "service_unavailable",
                "ce service ne répond pas",
            );
        }
    };
    let (statut, recus) = (r.status(), r.headers().clone());
    let flux = r.bytes_stream().map(|m| m.map_err(axum::Error::new));
    let mut reponse = Response::new(Body::from_stream(flux));
    *reponse.status_mut() = if statut == StatusCode::UNAUTHORIZED {
        tracing::error!(service, "jeton de Tanière refusé par le service");
        StatusCode::BAD_GATEWAY
    } else {
        statut
    };
    let h = reponse.headers_mut();
    for nom in RETOUR {
        if let Some(v) = recus.get(&nom) {
            h.insert(nom, v.clone());
        }
    }
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    reponse
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_routes_d_administration_passent() {
        for (s, m, c) in [
            ("aegis", Method::DELETE, "/v1/admin/bindings/1"),
            ("aegis", Method::GET, "/v1/admin/roles"),
            ("entracte", Method::POST, "/admin/requests/1/accept"),
            ("regie", Method::POST, "/admin/deposits"),
            ("vigie", Method::PUT, "/api/monitors/3"),
            ("grenier", Method::GET, "/latest"),
            ("sentinelle", Method::DELETE, "/bans"),
        ] {
            assert!(permis(s, &m, c), "{m} {s} {c}");
        }
        for (s, m, c) in [
            ("aegis", Method::POST, "/v1/check"),
            ("aegis", Method::GET, "/v1/administrators"),
            ("entracte", Method::GET, "/requests/mine"),
            ("regie", Method::GET, "/me"),
            ("estompe", Method::GET, "/admin/users"),
            ("grenier", Method::POST, "/measurements"),
            ("sentinelle", Method::POST, "/internal/logs"),
        ] {
            assert!(!permis(s, &m, c), "{m} {s} {c}");
        }
    }

    #[test]
    fn chemins_qui_remontent_refuses() {
        assert!(sur("/v1/admin/accounts/a%40b/effective"));
        for c in [
            "/admin/../me",
            "/admin/%2e%2e/me",
            "/admin/.%2E/me",
            "/admin/a%2fb",
            "/admin//me",
            "/admin/a%5cb",
        ] {
            assert!(!sur(c), "{c}");
        }
    }
}
