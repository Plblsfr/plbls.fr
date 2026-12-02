use std::{
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

use chacha20poly1305::{
    XChaCha20Poly1305,
    aead::{Generate, Key},
};
use zeroize::{Zeroize, Zeroizing};

pub const TAILLE: usize = 32;

pub struct CleMaitresse(Zeroizing<[u8; TAILLE]>);

impl std::fmt::Debug for CleMaitresse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CleMaitresse(…)")
    }
}

impl CleMaitresse {
    pub fn depuis_octets(octets: [u8; TAILLE]) -> Self {
        Self(Zeroizing::new(octets))
    }

    pub fn octets(&self) -> &[u8; TAILLE] {
        &self.0
    }

    pub fn charger(chemin: &Path, par_systemd: bool) -> Result<Self, String> {
        let affiche = chemin.display();
        let meta = std::fs::metadata(chemin)
            .map_err(|e| format!("clé maîtresse {affiche} illisible : {e}"))?;
        if !meta.is_file() {
            return Err(format!("clé maîtresse {affiche} : fichier attendu"));
        }
        let (interdits, attendu) = if par_systemd {
            (0o037, "0400 ou 0440")
        } else {
            (0o077, "0400")
        };
        if meta.mode() & interdits != 0 {
            return Err(format!(
                "clé maîtresse {affiche} : accessible à d'autres que son propriétaire (mode {:o}, {attendu} attendu)",
                meta.mode() & 0o777
            ));
        }
        let octets = Zeroizing::new(
            std::fs::read(chemin)
                .map_err(|e| format!("clé maîtresse {affiche} illisible : {e}"))?,
        );
        let cle: [u8; TAILLE] = octets.as_slice().try_into().map_err(|_| {
            format!(
                "clé maîtresse {affiche} : {TAILLE} octets attendus, {} lus",
                octets.len()
            )
        })?;
        Ok(Self::depuis_octets(cle))
    }

    pub fn generer(chemin: &Path) -> Result<(), String> {
        let affiche = chemin.display();
        let mut alea = Key::<XChaCha20Poly1305>::generate();
        let cle = Zeroizing::new(alea.as_slice().to_vec());
        alea.as_mut_slice().zeroize();
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o400)
            .open(chemin)
            .map_err(|e| format!("{affiche} : {e}"))?;
        f.write_all(cle.as_slice())
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("{affiche} : {e}"))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn ecrire(chemin: &Path, octets: &[u8], mode: u32) {
        let _ = std::fs::remove_file(chemin);
        std::fs::write(chemin, octets).unwrap();
        std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn generee_en_0400_puis_chargee() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("master.key");
        CleMaitresse::generer(&chemin).unwrap();
        let meta = std::fs::metadata(&chemin).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o400);
        assert_eq!(meta.len(), 32);
        let a = CleMaitresse::charger(&chemin, false).unwrap();
        assert_ne!(a.octets(), &[0; 32]);
        assert!(CleMaitresse::generer(&chemin).is_err());
        assert_eq!(
            *CleMaitresse::charger(&chemin, false).unwrap().octets(),
            *a.octets()
        );
        assert_eq!(format!("{a:?}"), "CleMaitresse(…)");
    }

    #[test]
    fn refusee_si_lisible_par_d_autres_ou_de_mauvaise_taille() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("master.key");
        ecrire(&chemin, &[1; 32], 0o600);
        assert!(CleMaitresse::charger(&chemin, false).is_ok());
        for mode in [0o640, 0o604, 0o644, 0o440] {
            ecrire(&chemin, &[1; 32], mode);
            let e = CleMaitresse::charger(&chemin, false).unwrap_err();
            assert!(e.contains("propriétaire"), "{mode:o} : {e}");
        }
        for taille in [0, 31, 33, 44] {
            ecrire(&chemin, &vec![1; taille], 0o400);
            let e = CleMaitresse::charger(&chemin, false).unwrap_err();
            assert!(e.contains("32 octets"), "{taille} : {e}");
        }
        assert!(CleMaitresse::charger(&d.path().join("absente"), false).is_err());
        assert!(CleMaitresse::charger(d.path(), false).is_err());
    }

    #[test]
    fn credential_systemd_lisible_par_le_groupe_seulement() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("master.key");
        for mode in [0o400, 0o440, 0o600, 0o640] {
            ecrire(&chemin, &[1; 32], mode);
            assert!(CleMaitresse::charger(&chemin, true).is_ok(), "{mode:o}");
        }
        for mode in [0o460, 0o404, 0o444, 0o450, 0o470] {
            ecrire(&chemin, &[1; 32], mode);
            let e = CleMaitresse::charger(&chemin, true).unwrap_err();
            assert!(e.contains("0400 ou 0440"), "{mode:o} : {e}");
        }
    }
}
