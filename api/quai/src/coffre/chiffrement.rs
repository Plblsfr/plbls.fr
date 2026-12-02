use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Generate, Payload},
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::{
    cle::CleMaitresse,
    modele::{Injection, Valeur},
};

const VERSION: u8 = 1;
const SEL: &[u8] = b"quai:coffre:v1";
const TAILLE_NONCE: usize = 24;

#[derive(Debug, PartialEq, Eq)]
pub struct Indechiffrable;

impl std::fmt::Display for Indechiffrable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("donnée chiffrée illisible ou données associées différentes")
    }
}

pub fn entree(portee: &str, cle: &str) -> Vec<u8> {
    [portee.as_bytes(), b"\0", cle.as_bytes()].concat()
}

pub struct Coffre {
    racine: Hkdf<Sha256>,
}

impl std::fmt::Debug for Coffre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Coffre(…)")
    }
}

impl Coffre {
    pub fn new(cle: &CleMaitresse) -> Self {
        Self {
            racine: Hkdf::<Sha256>::new(Some(SEL), cle.octets()),
        }
    }

    #[cfg(test)]
    pub fn pour_tests() -> Self {
        Self::new(&CleMaitresse::depuis_octets([7; 32]))
    }

    fn chiffreur(&self, domaine: &[&[u8]]) -> XChaCha20Poly1305 {
        let mut cle = Zeroizing::new([0u8; 32]);
        self.racine
            .expand_multi_info(domaine, cle.as_mut_slice())
            .expect("32 octets dérivables par HKDF-SHA256");
        XChaCha20Poly1305::new_from_slice(cle.as_slice()).expect("clé de 32 octets")
    }

    pub fn cle_derivee(&self, domaine: &[u8]) -> Zeroizing<[u8; 32]> {
        let mut cle = Zeroizing::new([0u8; 32]);
        self.racine
            .expand_multi_info(&[domaine], cle.as_mut_slice())
            .expect("32 octets dérivables par HKDF-SHA256");
        cle
    }

    pub fn empreinte(&self, service: &str, valeurs: &[(String, Valeur, Injection)]) -> String {
        let cle = self.cle_derivee(b"quai:empreinte:v1");
        let mut m = Hmac::<Sha256>::new_from_slice(cle.as_slice()).expect("clé HMAC");
        m.update(service.as_bytes());
        for (k, v, i) in valeurs {
            for morceau in [k.as_bytes(), i.texte().as_bytes(), v.texte().as_bytes()] {
                m.update(&(morceau.len() as u64).to_be_bytes());
                m.update(morceau);
            }
        }
        m.finalize()
            .into_bytes()
            .iter()
            .take(16)
            .map(|o| format!("{o:02x}"))
            .collect()
    }

    pub fn sceller(&self, domaine: &[&[u8]], associees: &[u8], clair: &[u8]) -> Vec<u8> {
        let nonce = XNonce::generate();
        let chiffre = self
            .chiffreur(domaine)
            .encrypt(
                &nonce,
                Payload {
                    msg: clair,
                    aad: associees,
                },
            )
            .expect("chiffrement XChaCha20-Poly1305");
        let mut sortie = Vec::with_capacity(1 + TAILLE_NONCE + chiffre.len());
        sortie.push(VERSION);
        sortie.extend_from_slice(nonce.as_slice());
        sortie.extend_from_slice(&chiffre);
        sortie
    }

    pub fn ouvrir(
        &self,
        domaine: &[&[u8]],
        associees: &[u8],
        donnees: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Indechiffrable> {
        if donnees.len() < 1 + TAILLE_NONCE || donnees[0] != VERSION {
            return Err(Indechiffrable);
        }
        let nonce = XNonce::try_from(&donnees[1..=TAILLE_NONCE]).map_err(|_| Indechiffrable)?;
        self.chiffreur(domaine)
            .decrypt(
                &nonce,
                Payload {
                    msg: &donnees[1 + TAILLE_NONCE..],
                    aad: associees,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| Indechiffrable)
    }

    pub fn chiffrer_entree(&self, portee: &str, cle: &str, v: &Valeur) -> Vec<u8> {
        let id = entree(portee, cle);
        self.sceller(&[b"entree\0", &id], &id, v.texte().as_bytes())
    }

    pub fn dechiffrer_entree(
        &self,
        portee: &str,
        cle: &str,
        donnees: &[u8],
    ) -> Result<Valeur, Indechiffrable> {
        let id = entree(portee, cle);
        let clair = self.ouvrir(&[b"entree\0", &id], &id, donnees)?;
        Valeur::depuis_octets(clair).ok_or(Indechiffrable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empreinte_des_valeurs_sans_fuite() {
        let c = Coffre::pour_tests();
        let v = |x: &str| vec![("CLE".to_string(), Valeur::from(x), Injection::Env)];
        let e = c.empreinte("web", &v("s3cr3t"));
        assert_eq!(e.len(), 32);
        assert!(!e.contains("s3cr3t"));
        assert_eq!(e, c.empreinte("web", &v("s3cr3t")));
        assert_ne!(e, c.empreinte("web", &v("autre")));
        assert_ne!(e, c.empreinte("api", &v("s3cr3t")));
        let autre = Coffre::new(&CleMaitresse::depuis_octets([8; 32]));
        assert_ne!(e, autre.empreinte("web", &v("s3cr3t")));
    }

    #[test]
    fn aller_retour() {
        let c = Coffre::pour_tests();
        let v = Valeur::from("s3cr3t-é\nligne 2");
        let a = c.chiffrer_entree("estompe-api", "API_KEY", &v);
        let b = c.chiffrer_entree("estompe-api", "API_KEY", &v);
        assert_ne!(a, b);
        assert_eq!(a[0], VERSION);
        assert!(!a.windows(6).any(|w| w == b"s3cr3t"));
        assert_eq!(
            c.dechiffrer_entree("estompe-api", "API_KEY", &a).unwrap(),
            v
        );
        assert_eq!(
            c.dechiffrer_entree("estompe-api", "API_KEY", &b).unwrap(),
            v
        );
        let vide = c.chiffrer_entree("commun", "VIDE", &Valeur::from(""));
        assert_eq!(
            c.dechiffrer_entree("commun", "VIDE", &vide).unwrap(),
            Valeur::from("")
        );
    }

    #[test]
    fn refus_si_donnees_associees_differentes() {
        let c = Coffre::pour_tests();
        let a = c.chiffrer_entree("estompe-api", "API_KEY", &Valeur::from("x"));
        for (portee, cle) in [
            ("estompe-web", "API_KEY"),
            ("estompe-api", "API_KEY2"),
            ("commun", "API_KEY"),
            ("estompe-ap", "iAPI_KEY"),
        ] {
            assert_eq!(c.dechiffrer_entree(portee, cle, &a), Err(Indechiffrable));
        }
        let id = entree("estompe-api", "API_KEY");
        let autre_ad = c.ouvrir(&[b"entree\0", &id], b"autre", &a);
        assert_eq!(autre_ad, Err(Indechiffrable));
    }

    #[test]
    fn refus_si_altere_ou_autre_cle() {
        let c = Coffre::pour_tests();
        let a = c.chiffrer_entree("commun", "K", &Valeur::from("valeur"));
        for i in [0, 1, 24, 25, a.len() - 1] {
            let mut b = a.clone();
            b[i] ^= 1;
            assert_eq!(c.dechiffrer_entree("commun", "K", &b), Err(Indechiffrable));
        }
        assert_eq!(
            c.dechiffrer_entree("commun", "K", &a[..20]),
            Err(Indechiffrable)
        );
        let autre = Coffre::new(&CleMaitresse::depuis_octets([8; 32]));
        assert_eq!(
            autre.dechiffrer_entree("commun", "K", &a),
            Err(Indechiffrable)
        );
    }
}
