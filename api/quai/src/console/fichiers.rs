use axum::{
    extract::Path,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

include!(concat!(env!("OUT_DIR"), "/console.rs"));

pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
pub const IMMUABLE: &str = "public, max-age=31536000, immutable";

pub fn type_mime(nom: &str) -> &'static str {
    let ext = nom.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("webmanifest") => "application/manifest+json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn trouver(nom: &str) -> Option<&'static [u8]> {
    FICHIERS.iter().find(|(n, _)| *n == nom).map(|(_, c)| *c)
}

fn servir(nom: &str, corps: &'static [u8]) -> Response {
    let mut r = (StatusCode::OK, corps).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(type_mime(nom)),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    let cache = if nom.starts_with("assets/") && ORIGINE == "construite" {
        IMMUABLE
    } else {
        "no-cache"
    };
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    r
}

fn accueil() -> Response {
    match trouver("index.html") {
        Some(c) => servir("index.html", c),
        None => crate::http::introuvable(),
    }
}

pub async fn page() -> Response {
    accueil()
}

pub async fn fichier(Path(chemin): Path<String>) -> Response {
    if let Some(c) = trouver(&chemin) {
        return servir(&chemin, c);
    }
    let dernier = chemin.rsplit('/').next().unwrap_or_default();
    if chemin.starts_with("assets/") || dernier.contains('.') {
        return crate::http::introuvable();
    }
    accueil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_mime_des_fichiers_d_un_build() {
        assert!(type_mime("index.html").starts_with("text/html"));
        assert!(type_mime("assets/index-4f2a.js").starts_with("text/javascript"));
        assert!(type_mime("assets/index-4f2a.CSS").starts_with("text/css"));
        assert_eq!(type_mime("assets/inter-latin.woff2"), "font/woff2");
        assert_eq!(type_mime("favicon.svg"), "image/svg+xml");
        assert_eq!(type_mime("LICENSE"), "application/octet-stream");
    }

    #[test]
    fn build_embarque_complet_sans_code_en_ligne() {
        if std::env::var_os("QUAI_CONSOLE_REQUISE").is_some_and(|v| v == "1") {
            assert_eq!(ORIGINE, "construite");
        }
        if ORIGINE != "construite" {
            return;
        }
        let index = std::str::from_utf8(trouver("index.html").unwrap()).unwrap();
        let liens: Vec<&str> = index
            .split("/console/")
            .skip(1)
            .filter_map(|r| r.split('"').next())
            .collect();
        assert!(liens.iter().any(|l| l.ends_with(".js")), "{index}");
        assert!(liens.iter().any(|l| l.ends_with(".css")), "{index}");
        for l in &liens {
            assert!(
                trouver(l).is_some(),
                "{l} référencé par index.html mais non embarqué"
            );
        }
        assert_eq!(
            index.matches("<script").count(),
            index
                .matches("<script type=\"module\" crossorigin src=")
                .count(),
            "{index}"
        );
        assert!(
            !index.contains("<style") && !index.contains(" style="),
            "{index}"
        );
        assert!(
            !index.contains("http://") && !index.contains("https://"),
            "{index}"
        );
    }

    #[test]
    fn index_toujours_embarque() {
        assert!(trouver("index.html").is_some());
        assert!(matches!(ORIGINE, "construite" | "absente"));
        let noms: std::collections::HashSet<_> = FICHIERS.iter().map(|(n, _)| *n).collect();
        assert_eq!(noms.len(), FICHIERS.len());
        assert!(
            FICHIERS
                .iter()
                .all(|(n, _)| !n.starts_with('/') && !n.contains(".."))
        );
    }
}
