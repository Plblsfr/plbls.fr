use axum::http::{HeaderMap, HeaderValue, header};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use subtle::ConstantTimeEq;

use crate::identite::decoder;

pub const SUB: &str = "x-taniere-sub";
pub const NOM: &str = "x-taniere-nom";
const VENUS_D_INTERNET: [&str; 2] = ["x-forwarded-for", "cf-connecting-ip"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admin {
    pub sub: String,
    pub nom: String,
}

pub fn admin(h: &HeaderMap, jeton: &str) -> Option<Admin> {
    let donne = h
        .get(header::AUTHORIZATION)?
        .as_bytes()
        .strip_prefix(b"Bearer ")?;
    if jeton.is_empty()
        || !bool::from(donne.ct_eq(jeton.as_bytes()))
        || VENUS_D_INTERNET.iter().any(|e| h.contains_key(*e))
    {
        return None;
    }
    let texte = |nom: &str| h.get(nom)?.to_str().ok().map(decoder);
    let sub = texte(SUB).filter(|s| !s.is_empty())?;
    crate::journal::personne(&sub);
    Some(Admin {
        sub,
        nom: texte(NOM).unwrap_or_default(),
    })
}

pub fn entetes(jeton: &str, a: &Admin) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (nom, valeur) in [
        (header::AUTHORIZATION.as_str(), format!("Bearer {jeton}")),
        (
            SUB,
            utf8_percent_encode(&a.sub, NON_ALPHANUMERIC).to_string(),
        ),
        (
            NOM,
            utf8_percent_encode(&a.nom, NON_ALPHANUMERIC).to_string(),
        ),
    ] {
        if let Ok(v) = HeaderValue::from_str(&valeur) {
            h.insert(nom.parse::<header::HeaderName>().expect("en-tête"), v);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_le_jeton_exact_ouvre() {
        let moi = Admin {
            sub: "a-1".into(),
            nom: "Zoé L".into(),
        };
        let h = entetes("jeton", &moi);
        assert_eq!(admin(&h, "jeton"), Some(moi.clone()));
        assert_eq!(admin(&h, "autre"), None);
        assert_eq!(admin(&entetes("", &moi), ""), None);
        assert_eq!(admin(&HeaderMap::new(), "jeton"), None);
        let mut sans_sub = h.clone();
        sans_sub.remove(SUB);
        assert_eq!(admin(&sans_sub, "jeton"), None);
        for e in VENUS_D_INTERNET {
            let mut dehors = h.clone();
            dehors.insert(e, HeaderValue::from_static("1.2.3.4"));
            assert_eq!(admin(&dehors, "jeton"), None, "{e}");
        }
    }
}
