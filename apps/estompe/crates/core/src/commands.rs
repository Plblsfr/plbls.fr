//! Connexion OAuth (boucle locale), requêtes natives vers Keycloak et le gateway, coffre de secrets.

use crate::callback;
use std::net::TcpListener;
use std::sync::Mutex;

use tauri::State;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::Manager;

/// Serveur loopback de la redirection OAuth (RFC 8252) : écoute sur 127.0.0.1, port choisi par l'OS.
#[derive(Default)]
pub struct OAuth(Mutex<Option<TcpListener>>);

/// Ouvre l'écoute et renvoie le port à mettre dans redirect_uri.
#[tauri::command]
pub fn oauth_start(state: State<OAuth>) -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    *state.0.lock().map_err(|e| e.to_string())? = Some(listener);
    Ok(port)
}

/// Attend la redirection de Keycloak et renvoie la query string (code, state ou error).
#[tauri::command]
pub async fn oauth_wait(#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(unused_variables))] app: tauri::AppHandle, state: State<'_, OAuth>) -> Result<String, String> {
    let listener = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or("connexion non démarrée")?;
    let query = tauri::async_runtime::spawn_blocking(move || callback::accept(listener))
        .await
        .map_err(|e| e.to_string())??;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    show_main(&app); // le navigateur a le focus : on ramène Estompe au premier plan
    Ok(query)
}

#[derive(serde::Serialize)]
pub struct NativeResponse {
    pub status: u16,
    pub body: String,
}

/// Adresses joignables par native_fetch (hôte, début du chemin), lues dans plbls.env au build : Keycloak, le gateway et le serveur de mises à jour. Rien d'autre.
fn adresses_natives() -> Vec<(String, String)> {
    [(env!("PLBLS_KEYCLOAK_ISSUER"), None), (env!("PLBLS_GATEWAY_URL"), Some("/")), (env!("PLBLS_WEB_PUBLIC_URL"), Some("/updates/"))]
        .into_iter()
        .filter_map(|(base, suite)| {
            let u = reqwest::Url::parse(base).ok()?;
            let chemin = suite.map_or("/".to_string(), |s| format!("{}{s}", u.path().trim_end_matches('/')));
            Some((u.host_str()?.to_string(), chemin))
        })
        .collect()
}
/// En-têtes que la webview peut poser (jamais Origin, Cookie ni Host : ils contourneraient les protections CSRF).
const NATIVE_HEADERS: [&str; 3] = ["authorization", "content-type", "accept"];

fn check_native(method: &str, u: &reqwest::Url, headers: &[(String, String)]) -> Result<(), &'static str> {
    if u.scheme() != "https" || !u.host_str().is_some_and(|h| adresses_natives().iter().any(|(hote, chemin)| h == hote && u.path().starts_with(chemin.as_str()))) || u.port().is_some() {
        return Err("adresse non autorisée");
    }
    if !matches!(method, "GET" | "POST") {
        return Err("méthode non autorisée");
    }
    if headers.iter().any(|(k, _)| !NATIVE_HEADERS.contains(&k.to_ascii_lowercase().as_str())) {
        return Err("en-tête non autorisé");
    }
    Ok(())
}

/// Requête vers Keycloak ou le gateway faite depuis Rust : le webview enverrait l'en-tête Origin (https://tauri.localhost), que Keycloak refuse.
#[tauri::command]
pub async fn native_fetch(method: String, url: String, headers: Vec<(String, String)>, body: Option<String>) -> Result<NativeResponse, String> {
    let u = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
    check_native(&method, &u, &headers)?;
    let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let mut req = client()?.request(m, u);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    if let Some(b) = body {
        req = req.body(b);
    }
    let res = req.send().await.map_err(|e| e.to_string())?;
    let status = res.status().as_u16();
    Ok(NativeResponse { status, body: res.text().await.map_err(|e| e.to_string())? })
}

#[cfg(any(target_os = "android", test))]
fn embedded_roots_builder() -> reqwest::ClientBuilder {
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().filter_map(|c| reqwest::Certificate::from_der(c).ok());
    reqwest::Client::builder().tls_certs_only(roots)
}

#[cfg(target_os = "android")]
pub(crate) fn builder() -> reqwest::ClientBuilder {
    embedded_roots_builder()
}

#[cfg(not(target_os = "android"))]
pub(crate) fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
}

pub(crate) fn client() -> Result<reqwest::Client, String> {
    builder().build().map_err(|e| e.to_string())
}

// Service = identifiant de l'app : le build de test (autre identifiant) a son propre coffre.
#[cfg(not(target_os = "android"))]
fn entry(app: &tauri::AppHandle, key: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(&app.config().identifier, key).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn secret_set(app: tauri::AppHandle, key: String, value: String) -> Result<(), String> {
    entry(&app, &key)?.set_password(&value).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn secret_get(app: tauri::AppHandle, key: String) -> Result<Option<String>, String> {
    match entry(&app, &key)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn secret_delete(app: tauri::AppHandle, key: String) -> Result<(), String> {
    match entry(&app, &key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        // Windows refuse parfois de donner le focus à une app en arrière-plan : passer brièvement « toujours au-dessus » le force
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
        let _ = w.set_always_on_top(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(method: &str, url: &str, headers: &[(&str, &str)]) -> Result<(), &'static str> {
        let h: Vec<_> = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        check_native(method, &reqwest::Url::parse(url).unwrap(), &h)
    }

    #[test]
    fn client_racines_embarquees() {
        assert!(webpki_root_certs::TLS_SERVER_ROOT_CERTS.len() > 100);
        assert!(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().all(|c| reqwest::Certificate::from_der(c).is_ok()));
        assert!(embedded_roots_builder().build().is_ok());
    }

    #[test]
    fn clients_http_par_builder() {
        let mut fichiers = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(f) = fichiers.pop() {
            if f.is_dir() {
                fichiers.extend(std::fs::read_dir(&f).unwrap().map(|e| e.unwrap().path()));
            } else if f.extension().is_some_and(|e| e == "rs") && !f.ends_with("commands.rs") {
                let code = std::fs::read_to_string(&f).unwrap();
                assert!(!code.contains("Client::builder("), "{} : passer par commands::builder (racines embarquées sur Android)", f.display());
            }
        }
    }

    #[test]
    fn native_fetch_liste_blanche() {
        assert!(check("POST", &format!("{}/protocol/openid-connect/token", env!("PLBLS_KEYCLOAK_ISSUER")), &[("Content-Type", "x")]).is_ok());
        assert!(check("GET", &format!("{}/auth/me", env!("PLBLS_GATEWAY_URL")), &[("Authorization", "Bearer x")]).is_ok());
        assert!(check("GET", &format!("{}/updates/android.json", env!("PLBLS_WEB_PUBLIC_URL")), &[]).is_ok());
        for url in ["https://evil.plbls.fr/", "https://chat.plbls.fr/", "https://plbls.fr/", "https://api.plbls.fr/entracte/titles", "https://api.plbls.fr/security/../entracte/x", "https://api.plbls.fr/security%2f..%2fentracte", "https://plbls.fr/updates/%2e%2e/x", "http://auth.plbls.fr/", "https://auth.plbls.fr:8443/", "https://auth.plbls.fr.evil.com/"] {
            assert!(check("GET", url, &[]).is_err(), "{url}");
        }
        assert!(check("DELETE", "https://auth.plbls.fr/", &[]).is_err());
        for h in ["Origin", "origin", "Cookie", "Host", "X-Autre"] {
            assert!(check("GET", "https://auth.plbls.fr/", &[(h, "x")]).is_err(), "{h}");
        }
    }
}
