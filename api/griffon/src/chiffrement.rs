use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use uuid::Uuid;

const ETIQUETTE: &[u8] = b"griffon:fichiers:aead";
const VERSION: u8 = 1;

#[derive(Clone)]
pub struct Cle([u8; 32]);

impl Cle {
    pub fn depuis_base64(texte: &str) -> Result<Self, String> {
        let octets = STANDARD
            .decode(texte.trim())
            .map_err(|_| "GRIFFON_CHIFFREMENT_CLE : base64 illisible".to_string())?;
        let cle = octets
            .try_into()
            .map_err(|_| "GRIFFON_CHIFFREMENT_CLE : 32 octets attendus".to_string())?;
        Ok(Self(cle))
    }

    pub fn pour_tests() -> Self {
        Self([9; 32])
    }
}

impl std::fmt::Debug for Cle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cle(…)")
    }
}

pub struct Coffre {
    aead: LessSafeKey,
}

impl Coffre {
    pub fn new(cle: &Cle) -> Self {
        let racine = hmac::Key::new(hmac::HMAC_SHA256, &cle.0);
        let derivee = hmac::sign(&racine, ETIQUETTE);
        let aead =
            UnboundKey::new(&AES_256_GCM, derivee.as_ref()).expect("clé AES-256 de 32 octets");
        Self {
            aead: LessSafeKey::new(aead),
        }
    }

    pub fn chiffrer(&self, id: Uuid, clair: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .expect("aléa système disponible");
        let mut corps = clair.to_vec();
        self.aead
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(id.as_bytes()),
                &mut corps,
            )
            .expect("chiffrement AES-GCM");
        let mut sortie = Vec::with_capacity(1 + NONCE_LEN + corps.len());
        sortie.push(VERSION);
        sortie.extend_from_slice(&nonce);
        sortie.extend(corps);
        sortie
    }

    pub fn ouvrir(&self, id: Uuid, octets: &[u8]) -> Option<Vec<u8>> {
        let (version, reste) = octets.split_first()?;
        if *version != VERSION {
            return None;
        }
        let (nonce, corps) = reste.split_at_checked(NONCE_LEN)?;
        let nonce: [u8; NONCE_LEN] = nonce.try_into().ok()?;
        let mut tampon = corps.to_vec();
        let clair = self
            .aead
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(id.as_bytes()),
                &mut tampon,
            )
            .ok()?;
        Some(clair.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_lie_a_l_identifiant() {
        let c = Coffre::new(&Cle::pour_tests());
        let id = Uuid::new_v4();
        let chiffre = c.chiffrer(id, b"%PDF-1.7 contenu");
        assert!(!chiffre.windows(5).any(|w| w == b"%PDF-"));
        assert_eq!(
            c.ouvrir(id, &chiffre).as_deref(),
            Some(&b"%PDF-1.7 contenu"[..])
        );
        assert!(c.ouvrir(Uuid::new_v4(), &chiffre).is_none());
        let mut abime = chiffre.clone();
        *abime.last_mut().unwrap() ^= 1;
        assert!(c.ouvrir(id, &abime).is_none());
        assert!(Coffre::new(&Cle([1; 32])).ouvrir(id, &chiffre).is_none());
    }

    #[test]
    fn cle_en_base64() {
        assert!(Cle::depuis_base64(&STANDARD.encode([3u8; 32])).is_ok());
        assert!(
            Cle::depuis_base64(&STANDARD.encode([3u8; 16]))
                .unwrap_err()
                .contains("32 octets")
        );
        assert!(
            Cle::depuis_base64("pas du base64 !")
                .unwrap_err()
                .contains("base64")
        );
    }
}
