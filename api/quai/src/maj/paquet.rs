use std::{
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use super::version::Version;

pub const SOMMES: &str = "SHA256SUMS";
pub const TAILLE_BINAIRE_MAX: u64 = 128 * 1024 * 1024;
pub const BINAIRES: [&str; 2] = ["quai", "quai-proxy"];
const CLE_COMPILEE: Option<&str> = option_env!("QUAI_MINISIGN_PUB");

pub fn archive(version: Version, cible: &str) -> String {
    format!("quai-{version}-{cible}.tar.gz")
}

pub fn commentaire_attendu(version: Version) -> String {
    format!("{} {SOMMES}", version.tag())
}

pub fn nouveau(bin: &Path, nom: &str) -> PathBuf {
    bin.join(format!("{nom}.new"))
}

pub fn cle_publique(fichier: &Path) -> Result<PublicKey, String> {
    if let Some(cle) = CLE_COMPILEE.map(str::trim).filter(|c| !c.is_empty()) {
        return PublicKey::from_base64(cle)
            .map_err(|e| format!("clé publique compilée dans Quai illisible : {e}"));
    }
    let texte = std::fs::read_to_string(fichier).map_err(|e| {
        format!(
            "clé publique minisign {} introuvable ou illisible ({e}) : la copier depuis deploy/quai/minisign.pub",
            fichier.display()
        )
    })?;
    PublicKey::decode(&texte).map_err(|e| {
        format!(
            "clé publique minisign {} illisible : {e}",
            fichier.display()
        )
    })
}

pub fn verifier_sommes(
    cle: &PublicKey,
    sommes: &[u8],
    signature: &str,
    version: Version,
) -> Result<(), String> {
    let sig = Signature::decode(signature).map_err(|e| format!("signature illisible : {e}"))?;
    cle.verify(sommes, &sig, false)
        .map_err(|e| format!("signature de {SOMMES} invalide : {e}"))?;
    let attendu = commentaire_attendu(version);
    if sig.trusted_comment() != attendu {
        return Err(format!(
            "signature de {SOMMES} pour « {} », « {attendu} » attendu",
            sig.trusted_comment()
        ));
    }
    Ok(())
}

pub fn empreinte_attendue(sommes: &str, fichier: &str) -> Option<String> {
    sommes.lines().find_map(|l| {
        let (h, nom) = l.split_once(char::is_whitespace)?;
        let nom = nom.trim_start().trim_start_matches('*');
        (nom == fichier && h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
            .then(|| h.to_ascii_lowercase())
    })
}

pub fn verifier_archive(octets: &[u8], attendue: &str) -> Result<(), String> {
    let calculee: String = Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect();
    if calculee != attendue {
        return Err(format!(
            "empreinte de l'archive {calculee}, {attendue} attendue"
        ));
    }
    Ok(())
}

pub fn extraire(octets: &[u8], version: Version, cible: &str, bin: &Path) -> Result<(), String> {
    let racine = format!("quai-{version}-{cible}");
    let mut trouves = Vec::new();
    let mut a = tar::Archive::new(flate2::read::GzDecoder::new(octets));
    let entrees = a
        .entries()
        .map_err(|e| format!("archive illisible : {e}"))?;
    for entree in entrees {
        let mut entree = entree.map_err(|e| format!("archive illisible : {e}"))?;
        let chemin = entree
            .path()
            .map_err(|e| format!("archive illisible : {e}"))?
            .to_string_lossy()
            .into_owned();
        let Some(nom) = chemin
            .strip_prefix(&racine)
            .and_then(|r| r.strip_prefix('/'))
            .filter(|n| BINAIRES.contains(n))
        else {
            continue;
        };
        if !entree.header().entry_type().is_file() {
            return Err(format!("{chemin} n'est pas un fichier ordinaire"));
        }
        let taille = entree.header().size().map_err(|e| e.to_string())?;
        if taille > TAILLE_BINAIRE_MAX {
            return Err(format!("{chemin} trop gros ({taille} octets)"));
        }
        let dest = nouveau(bin, nom);
        let _ = std::fs::remove_file(&dest);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o755)
            .open(&dest)
            .map_err(|e| format!("{} : {e}", dest.display()))?;
        let mut tampon = Vec::with_capacity(usize::try_from(taille).unwrap_or_default());
        (&mut entree)
            .take(TAILLE_BINAIRE_MAX)
            .read_to_end(&mut tampon)
            .map_err(|e| format!("{chemin} : {e}"))?;
        f.write_all(&tampon)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("{} : {e}", dest.display()))?;
        trouves.push(nom.to_string());
    }
    for nom in BINAIRES {
        if !trouves.iter().any(|t| t == nom) {
            return Err(format!("{racine}/{nom} absent de l'archive"));
        }
    }
    Ok(())
}

pub fn effacer_nouveaux(bin: &Path) {
    for nom in BINAIRES {
        let _ = std::fs::remove_file(nouveau(bin, nom));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const CLE: &str = include_str!("exemples/minisign.pub");
    pub const SOMMES_SIGNEES: &[u8] = include_bytes!("exemples/SHA256SUMS");
    pub const SIGNATURE: &str = include_str!("exemples/SHA256SUMS.minisig");
    pub const ARCHIVE: &[u8] =
        include_bytes!("exemples/quai-9.9.9-x86_64-unknown-linux-musl.tar.gz");
    pub const CIBLE: &str = "x86_64-unknown-linux-musl";
    pub const V: Version = Version(9, 9, 9);

    fn cle() -> PublicKey {
        PublicKey::decode(CLE).unwrap()
    }

    #[test]
    fn signature_des_sommes_et_commentaire_de_confiance() {
        verifier_sommes(&cle(), SOMMES_SIGNEES, SIGNATURE, V).unwrap();
        let e = verifier_sommes(&cle(), SOMMES_SIGNEES, SIGNATURE, Version(9, 9, 8)).unwrap_err();
        assert!(e.contains("quai-v9.9.8 SHA256SUMS"), "{e}");
        let mut altere = SOMMES_SIGNEES.to_vec();
        altere[0] ^= 1;
        assert!(verifier_sommes(&cle(), &altere, SIGNATURE, V).is_err());
        assert!(verifier_sommes(&cle(), SOMMES_SIGNEES, "pas une signature", V).is_err());
    }

    #[test]
    fn cle_publique_lue_dans_le_fichier() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("minisign.pub");
        assert!(cle_publique(&f).unwrap_err().contains("introuvable"));
        std::fs::write(&f, "n'importe quoi").unwrap();
        assert!(cle_publique(&f).is_err());
        std::fs::write(&f, CLE).unwrap();
        cle_publique(&f).unwrap();
    }

    #[test]
    fn empreinte_puis_archive() {
        let sommes = std::str::from_utf8(SOMMES_SIGNEES).unwrap();
        let attendue = empreinte_attendue(sommes, &archive(V, CIBLE)).unwrap();
        verifier_archive(ARCHIVE, &attendue).unwrap();
        assert!(verifier_archive(&ARCHIVE[1..], &attendue).is_err());
        assert_eq!(empreinte_attendue(sommes, "absent.tar.gz"), None);
        let h = "a".repeat(64);
        assert_eq!(
            empreinte_attendue(&format!("{h} *f.tar.gz\n"), "f.tar.gz"),
            Some(h.clone())
        );
        assert_eq!(empreinte_attendue("abc  f.tar.gz", "f.tar.gz"), None);
    }

    #[test]
    fn extraction_des_deux_binaires_seulement() {
        let d = tempfile::tempdir().unwrap();
        extraire(ARCHIVE, V, CIBLE, d.path()).unwrap();
        for nom in BINAIRES {
            let f = nouveau(d.path(), nom);
            let meta = std::fs::metadata(&f).unwrap();
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(meta.permissions().mode() & 0o777, 0o755, "{nom}");
        }
        assert!(!d.path().join("quai.service.new").exists());
        let e = extraire(ARCHIVE, Version(9, 9, 8), CIBLE, d.path()).unwrap_err();
        assert!(e.contains("absent"), "{e}");
        assert!(extraire(b"pas une archive", V, CIBLE, d.path()).is_err());
        effacer_nouveaux(d.path());
        assert!(!nouveau(d.path(), "quai").exists());
    }
}
