use std::{
    io::Write,
    net::SocketAddr,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chacha20poly1305::{
    XChaCha20Poly1305,
    aead::{Generate, Key},
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{droits::Droits, http::erreur, identite::Identite};

pub const PREFIXE: &str = "qc_";
pub const SUB: &str = "console";
pub const NOM: &str = "console locale";

const PAGE: &str = include_str!("../../../web/quai-console/index.html");
const SCRIPT: &str = include_str!("../../../web/quai-console/app.js");
const STYLE: &str = include_str!("../../../web/quai-console/app.css");
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const EN_TETES_RELAIS: [&str; 4] = ["x-forwarded-for", "x-real-ip", "forwarded", "via"];

fn hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

fn empreinte(jeton: &str) -> String {
    hex(&Sha256::digest(jeton.as_bytes()))
}

fn egaux(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn generer(chemin: &Path) -> Result<String, String> {
    let affiche = chemin.display();
    let alea = Key::<XChaCha20Poly1305>::generate();
    let jeton = Zeroizing::new(format!("{PREFIXE}{}", hex(alea.as_slice())));
    let provisoire = chemin.with_extension("tmp");
    let _ = std::fs::remove_file(&provisoire);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&provisoire)
        .map_err(|e| format!("{} : {e}", provisoire.display()))?;
    f.write_all(format!("{}\n", empreinte(&jeton)).as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("{affiche} : {e}"))?;
    std::fs::rename(&provisoire, chemin).map_err(|e| format!("{affiche} : {e}"))?;
    Ok(jeton.to_string())
}

pub fn jeton_presente(entetes: &HeaderMap) -> Option<&str> {
    entetes
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|a| a.strip_prefix("Bearer "))
        .filter(|j| j.starts_with(PREFIXE))
}

fn refus(code: &str, message: &str) -> Response {
    erreur(StatusCode::UNAUTHORIZED, code, message)
}

pub fn acces_direct(entetes: &HeaderMap, pair: Option<SocketAddr>) -> bool {
    pair.is_some_and(|p| p.ip().is_loopback())
        && EN_TETES_RELAIS.iter().all(|h| !entetes.contains_key(*h))
}

pub fn verifier(
    fichier: Option<&PathBuf>,
    entetes: &HeaderMap,
    pair: Option<SocketAddr>,
    jeton: &str,
) -> Result<(Identite, Droits), Response> {
    let Some(fichier) = fichier else {
        return Err(refus(
            "console_disabled",
            "console locale désactivée (QUAI_CONSOLE_TOKEN_FILE=off)",
        ));
    };
    if !acces_direct(entetes, pair) {
        return Err(refus(
            "console_local_only",
            "jeton de console accepté seulement en accès direct à Quai (tunnel SSH vers 127.0.0.1:7420), jamais à travers un proxy",
        ));
    }
    let attendu = match std::fs::read_to_string(fichier) {
        Ok(t) => t.trim().to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(refus(
                "console_disabled",
                "console locale désactivée : aucun jeton créé (quai console jeton)",
            ));
        }
        Err(e) => {
            tracing::warn!("jeton de console {} illisible : {e}", fichier.display());
            return Err(refus(
                "console_disabled",
                "console locale indisponible : fichier du jeton illisible",
            ));
        }
    };
    if attendu.len() != 64 || !egaux(attendu.as_bytes(), empreinte(jeton).as_bytes()) {
        return Err(refus("unauthorized", "jeton de console invalide"));
    }
    Ok((
        Identite {
            sub: SUB.into(),
            nom: NOM.into(),
            email: String::new(),
        },
        Droits {
            read: true,
            operate: true,
            admin: true,
        },
    ))
}

fn fichier(type_: &'static str, corps: &'static str) -> Response {
    let mut r = (StatusCode::OK, corps).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(type_));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    r
}

pub async fn page() -> Response {
    fichier("text/html; charset=utf-8", PAGE)
}

pub async fn script() -> Response {
    fichier("text/javascript; charset=utf-8", SCRIPT)
}

pub async fn style() -> Response {
    fichier("text/css; charset=utf-8", STYLE)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn local() -> Option<SocketAddr> {
        Some("127.0.0.1:50000".parse().unwrap())
    }

    #[test]
    fn jeton_genere_puis_verifie() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("console.hash");
        let jeton = generer(&chemin).unwrap();
        assert!(jeton.starts_with(PREFIXE) && jeton.len() == PREFIXE.len() + 64);
        let contenu = std::fs::read_to_string(&chemin).unwrap();
        assert!(!contenu.contains(&jeton[PREFIXE.len()..]));
        assert_eq!(
            std::fs::metadata(&chemin).unwrap().permissions().mode() & 0o777,
            0o644
        );
        let h = HeaderMap::new();
        let (id, droits) = verifier(Some(&chemin), &h, local(), &jeton).unwrap();
        assert_eq!(id.sub, SUB);
        assert!(droits.read && droits.operate && droits.admin);
        let autre = generer(&chemin).unwrap();
        assert_ne!(autre, jeton);
        assert!(verifier(Some(&chemin), &h, local(), &jeton).is_err());
        assert!(verifier(Some(&chemin), &h, local(), &autre).is_ok());
    }

    #[test]
    fn refus_hors_acces_direct_ou_sans_fichier() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("console.hash");
        let jeton = generer(&chemin).unwrap();
        let statut = |r: Result<(Identite, Droits), Response>| r.unwrap_err().status();
        let h = HeaderMap::new();
        assert_eq!(
            statut(verifier(None, &h, local(), &jeton)),
            StatusCode::UNAUTHORIZED
        );
        assert!(verifier(Some(&chemin), &h, None, &jeton).is_err());
        assert!(
            verifier(
                Some(&chemin),
                &h,
                Some("203.0.113.5:4000".parse().unwrap()),
                &jeton
            )
            .is_err()
        );
        for relais in EN_TETES_RELAIS {
            let mut h = HeaderMap::new();
            h.insert(relais, "203.0.113.5".parse().unwrap());
            assert!(
                verifier(Some(&chemin), &h, local(), &jeton).is_err(),
                "{relais}"
            );
        }
        assert!(
            verifier(
                Some(&chemin),
                &h,
                Some("[::1]:4000".parse().unwrap()),
                &jeton
            )
            .is_ok()
        );
        std::fs::remove_file(&chemin).unwrap();
        assert!(verifier(Some(&chemin), &h, local(), &jeton).is_err());
    }

    #[test]
    fn jeton_reconnu_par_son_prefixe() {
        let mut h = HeaderMap::new();
        assert_eq!(jeton_presente(&h), None);
        h.insert(header::AUTHORIZATION, "Bearer abc".parse().unwrap());
        assert_eq!(jeton_presente(&h), None);
        h.insert(header::AUTHORIZATION, "Bearer qc_abc".parse().unwrap());
        assert_eq!(jeton_presente(&h), Some("qc_abc"));
    }
}
