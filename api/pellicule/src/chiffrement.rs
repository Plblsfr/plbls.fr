use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use base64::{Engine, engine::general_purpose::STANDARD};

pub const BLOC: u64 = 1 << 20;
pub const TAG: u64 = 16;
const ETIQUETTE: &[u8] = b"pellicule:objets:aead";

#[derive(Clone)]
pub struct Cle([u8; 32]);

impl Cle {
    pub fn depuis_base64(texte: &str) -> Result<Self, String> {
        let octets = STANDARD
            .decode(texte.trim())
            .map_err(|_| "PELLICULE_CHIFFREMENT_CLE : base64 illisible".to_string())?;
        let cle = octets
            .try_into()
            .map_err(|_| "PELLICULE_CHIFFREMENT_CLE : 32 octets attendus".to_string())?;
        Ok(Self(cle))
    }
}

impl std::fmt::Debug for Cle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cle(…)")
    }
}

pub fn sel() -> Vec<u8> {
    let mut s = vec![0u8; 16];
    SystemRandom::new()
        .fill(&mut s)
        .expect("aléa système disponible");
    s
}

pub fn blocs(taille: u64) -> u64 {
    taille.div_ceil(BLOC).max(1)
}

pub fn taille_chiffree(taille: u64) -> u64 {
    taille + blocs(taille) * TAG
}

pub struct Plage {
    pub premier_bloc: u64,
    pub debut: u64,
    pub fin: u64,
}

pub fn plage_chiffree(taille: u64, debut: u64, fin: u64) -> Plage {
    let premier = debut / BLOC;
    let dernier = fin / BLOC;
    let fin_dernier = (dernier * BLOC + BLOC).min(taille);
    Plage {
        premier_bloc: premier,
        debut: premier * (BLOC + TAG),
        fin: dernier * (BLOC + TAG) + (fin_dernier - dernier * BLOC) + TAG - 1,
    }
}

pub struct Coffre {
    racine: hmac::Key,
}

impl Coffre {
    pub fn new(cle: &Cle) -> Self {
        let maitre = hmac::Key::new(hmac::HMAC_SHA256, &cle.0);
        let racine = hmac::sign(&maitre, ETIQUETTE);
        Self {
            racine: hmac::Key::new(hmac::HMAC_SHA256, racine.as_ref()),
        }
    }

    pub fn objet(&self, sel: &[u8], nom: &str) -> Objet {
        let mut ctx = hmac::Context::with_key(&self.racine);
        ctx.update(&(sel.len() as u64).to_be_bytes());
        ctx.update(sel);
        ctx.update(nom.as_bytes());
        let derivee = ctx.sign();
        let aead =
            UnboundKey::new(&AES_256_GCM, derivee.as_ref()).expect("clé AES-256 de 32 octets");
        Objet {
            aead: LessSafeKey::new(aead),
        }
    }
}

impl Coffre {
    fn signature_billet(&self, id: uuid::Uuid, fin: i64) -> hmac::Tag {
        let mut ctx = hmac::Context::with_key(&self.racine);
        ctx.update(b"pellicule:billet:video");
        ctx.update(id.as_bytes());
        ctx.update(&fin.to_be_bytes());
        ctx.sign()
    }

    pub fn billet(&self, id: uuid::Uuid, fin: i64) -> String {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        format!(
            "{fin}.{}",
            URL_SAFE_NO_PAD.encode(self.signature_billet(id, fin).as_ref())
        )
    }

    pub fn billet_valide(&self, id: uuid::Uuid, billet: &str, maintenant: i64) -> bool {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let Some((fin, sig)) = billet.split_once('.') else {
            return false;
        };
        let (Ok(fin), Ok(sig)) = (fin.parse::<i64>(), URL_SAFE_NO_PAD.decode(sig)) else {
            return false;
        };
        fin >= maintenant
            && aws_lc_rs::constant_time::verify_slices_are_equal(
                self.signature_billet(id, fin).as_ref(),
                &sig,
            )
            .is_ok()
    }
}

pub struct Objet {
    aead: LessSafeKey,
}

fn nonce(index: u64) -> Nonce {
    let mut n = [0u8; NONCE_LEN];
    n[NONCE_LEN - 8..].copy_from_slice(&index.to_be_bytes());
    Nonce::assume_unique_for_key(n)
}

impl Objet {
    pub fn sceller(&self, index: u64, dernier: bool, bloc: &mut Vec<u8>) {
        self.aead
            .seal_in_place_append_tag(nonce(index), Aad::from([u8::from(dernier)]), bloc)
            .expect("chiffrement AES-GCM");
    }

    pub fn ouvrir_suite(
        &self,
        taille: u64,
        premier_bloc: u64,
        mut chiffre: Vec<u8>,
    ) -> Option<Vec<u8>> {
        let dernier = blocs(taille) - 1;
        let mut clair = Vec::with_capacity(chiffre.len());
        for (index, morceau) in (premier_bloc..).zip(chiffre.chunks_mut((BLOC + TAG) as usize)) {
            if index > dernier {
                return None;
            }
            let ouvert = self
                .aead
                .open_in_place(
                    nonce(index),
                    Aad::from([u8::from(index == dernier)]),
                    morceau,
                )
                .ok()?;
            clair.extend_from_slice(ouvert);
        }
        chiffre.clear();
        Some(clair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn billet_lie_au_media_et_a_l_echeance() {
        let c = Coffre::new(&Cle([7; 32]));
        let id = uuid::Uuid::new_v4();
        let b = c.billet(id, 1000);
        assert!(c.billet_valide(id, &b, 999));
        assert!(!c.billet_valide(id, &b, 1001));
        assert!(!c.billet_valide(uuid::Uuid::new_v4(), &b, 999));
        assert!(!c.billet_valide(id, &b.replace("1000.", "2000."), 999));
        assert!(!c.billet_valide(id, "n'importe quoi", 0));
    }

    fn chiffrer(o: &Objet, clair: &[u8]) -> Vec<u8> {
        let n = blocs(clair.len() as u64);
        let mut sortie = Vec::new();
        for i in 0..n {
            let debut = (i * BLOC) as usize;
            let fin = (debut + BLOC as usize).min(clair.len());
            let mut b = clair[debut..fin].to_vec();
            o.sceller(i, i == n - 1, &mut b);
            sortie.extend(b);
        }
        sortie
    }

    #[test]
    fn plage_lue_au_milieu_d_un_objet_de_plusieurs_blocs() {
        let c = Coffre::new(&Cle([9; 32]));
        let sel = sel();
        let o = c.objet(&sel, "m/1/o");
        let clair: Vec<u8> = (0..(BLOC * 2 + 1234)).map(|i| (i % 251) as u8).collect();
        let chiffre = chiffrer(&o, &clair);
        let taille = clair.len() as u64;
        assert_eq!(chiffre.len() as u64, taille_chiffree(taille));
        for (a, b) in [
            (0, 9),
            (BLOC - 3, BLOC + 3),
            (BLOC * 2 + 5, taille - 1),
            (0, taille - 1),
        ] {
            let p = plage_chiffree(taille, a, b);
            let lu = o
                .ouvrir_suite(
                    taille,
                    p.premier_bloc,
                    chiffre[p.debut as usize..=p.fin as usize].to_vec(),
                )
                .unwrap();
            let decalage = (a - p.premier_bloc * BLOC) as usize;
            assert_eq!(
                &lu[decalage..decalage + (b - a + 1) as usize],
                &clair[a as usize..=b as usize]
            );
        }
        let autre = c.objet(&sel, "m/1/p");
        assert!(autre.ouvrir_suite(taille, 0, chiffre.clone()).is_none());
        let tronque = chiffre[..(BLOC + TAG) as usize].to_vec();
        assert!(o.ouvrir_suite(BLOC, 0, tronque.clone()).is_none());
        assert!(o.ouvrir_suite(taille, 1, tronque).is_none());
        let mut abime = chiffre;
        abime[10] ^= 1;
        assert!(o.ouvrir_suite(taille, 0, abime).is_none());
    }

    #[test]
    fn objet_vide_et_contenu_masque() {
        let o = Coffre::new(&Cle([1; 32])).objet(b"s", "m/2/o");
        let chiffre = chiffrer(&o, b"");
        assert_eq!(chiffre.len() as u64, taille_chiffree(0));
        assert_eq!(o.ouvrir_suite(0, 0, chiffre).unwrap(), b"");
        let chiffre = chiffrer(&o, b"\xff\xd8\xff JPEG");
        assert!(!chiffre.windows(4).any(|w| w == b"JPEG"));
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
