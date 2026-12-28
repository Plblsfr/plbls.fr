use std::fs;
use std::path::{Path, PathBuf};

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, Generate, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub type Cle = Zeroizing<[u8; 32]>;

const FICHIER: &str = "coffre.json";
const TEMOIN: &[u8] = b"estompe-ia";
const NONCE: usize = 24;

#[derive(Serialize, Deserialize)]
struct Entete {
    version: u32,
    sel: String,
    memoire: u32,
    passes: u32,
    temoin: String,
}

pub fn pin_valide(pin: &str) -> Result<(), String> {
    if (6..=12).contains(&pin.len()) && pin.bytes().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        Err("le code PIN doit compter de 6 à 12 chiffres".into())
    }
}

pub fn nom_valide(nom: &str) -> Result<(), String> {
    let ok = !nom.is_empty()
        && nom.len() <= 100
        && nom.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_' || c == b'.')
        && nom.as_bytes()[0].is_ascii_alphanumeric()
        && !nom.contains("..");
    if ok {
        Ok(())
    } else {
        Err(format!("nom de donnée invalide : {nom}"))
    }
}

fn deriver(pin: &str, sel: &[u8], memoire: u32, passes: u32) -> Result<Cle, String> {
    let params = Params::new(memoire, passes, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut cle = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(pin.as_bytes(), sel, cle.as_mut()).map_err(|e| e.to_string())?;
    Ok(cle)
}

pub fn chiffrer(cle: &Cle, nom: &str, clair: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = XNonce::generate();
    let chiffre = XChaCha20Poly1305::new((&**cle).into()).encrypt(&nonce, Payload { msg: clair, aad: nom.as_bytes() }).map_err(|_| "chiffrement impossible".to_string())?;
    let mut sortie = nonce.to_vec();
    sortie.extend(chiffre);
    Ok(sortie)
}

pub fn dechiffrer(cle: &Cle, nom: &str, donnees: &[u8]) -> Result<Vec<u8>, String> {
    if donnees.len() < NONCE {
        return Err("donnée tronquée".into());
    }
    let (nonce, chiffre) = donnees.split_at(NONCE);
    XChaCha20Poly1305::new((&**cle).into()).decrypt(&XNonce::try_from(nonce).map_err(|_| "donnée tronquée")?, Payload { msg: chiffre, aad: nom.as_bytes() }).map_err(|_| "donnée illisible : code incorrect ou fichier altéré".to_string())
}

pub fn configure(dossier: &Path) -> bool {
    dossier.join(FICHIER).is_file()
}

fn ecrire_atomique(chemin: &Path, contenu: &[u8]) -> Result<(), String> {
    let temporaire = chemin.with_extension("tmp");
    fs::write(&temporaire, contenu).map_err(|e| e.to_string())?;
    fs::rename(&temporaire, chemin).map_err(|e| e.to_string())
}

pub fn creer(dossier: &Path, pin: &str, memoire: u32, passes: u32) -> Result<Cle, String> {
    pin_valide(pin)?;
    if configure(dossier) {
        return Err("le coffre existe déjà".into());
    }
    fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
    let mut sel = [0u8; 16];
    getrandom(&mut sel)?;
    let cle = deriver(pin, &sel, memoire, passes)?;
    let entete = Entete { version: 1, sel: STANDARD.encode(sel), memoire, passes, temoin: STANDARD.encode(chiffrer(&cle, "temoin", TEMOIN)?) };
    ecrire_atomique(&dossier.join(FICHIER), &serde_json::to_vec(&entete).map_err(|e| e.to_string())?)?;
    Ok(cle)
}

pub fn ouvrir(dossier: &Path, pin: &str) -> Result<Cle, String> {
    let entete: Entete = serde_json::from_slice(&fs::read(dossier.join(FICHIER)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let sel = STANDARD.decode(entete.sel).map_err(|e| e.to_string())?;
    let cle = deriver(pin, &sel, entete.memoire, entete.passes)?;
    let temoin = STANDARD.decode(entete.temoin).map_err(|e| e.to_string())?;
    match dechiffrer(&cle, "temoin", &temoin) {
        Ok(t) if t == TEMOIN => Ok(cle),
        _ => Err("code PIN incorrect".into()),
    }
}

pub fn getrandom(tampon: &mut [u8]) -> Result<(), String> {
    for bloc in tampon.chunks_mut(32) {
        let alea = <[u8; 32]>::try_generate().map_err(|e| e.to_string())?;
        bloc.copy_from_slice(&alea[..bloc.len()]);
    }
    Ok(())
}

fn chemin_donnee(dossier: &Path, nom: &str) -> Result<PathBuf, String> {
    nom_valide(nom)?;
    Ok(dossier.join("donnees").join(format!("{nom}.bin")))
}

pub fn ecrire(dossier: &Path, cle: &Cle, nom: &str, clair: &[u8]) -> Result<(), String> {
    let chemin = chemin_donnee(dossier, nom)?;
    fs::create_dir_all(chemin.parent().unwrap_or(dossier)).map_err(|e| e.to_string())?;
    ecrire_atomique(&chemin, &chiffrer(cle, nom, clair)?)
}

pub fn lire(dossier: &Path, cle: &Cle, nom: &str) -> Result<Option<Vec<u8>>, String> {
    match fs::read(chemin_donnee(dossier, nom)?) {
        Ok(d) => dechiffrer(cle, nom, &d).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn supprimer(dossier: &Path, nom: &str) -> Result<(), String> {
    match fs::remove_file(chemin_donnee(dossier, nom)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn lister(dossier: &Path, prefixe: &str) -> Result<Vec<String>, String> {
    let entrees = match fs::read_dir(dossier.join("donnees")) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut noms: Vec<String> = entrees
        .filter_map(|e| e.ok()?.file_name().into_string().ok()?.strip_suffix(".bin").map(str::to_owned))
        .filter(|n| n.starts_with(prefixe) && nom_valide(n).is_ok())
        .collect();
    noms.sort();
    Ok(noms)
}

pub fn effacer(dossier: &Path) -> Result<(), String> {
    for chemin in [dossier.join("donnees"), dossier.join(FICHIER)] {
        let r = if chemin.is_dir() { fs::remove_dir_all(&chemin) } else { fs::remove_file(&chemin) };
        if let Err(e) = r {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.to_string());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("estompe-ia-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn pin_de_6_a_12_chiffres() {
        assert!(pin_valide("123456").is_ok());
        assert!(pin_valide("123456789012").is_ok());
        assert!(pin_valide("12345").is_err());
        assert!(pin_valide("1234567890123").is_err());
        assert!(pin_valide("12345a").is_err());
    }

    #[test]
    fn donnee_chiffree_par_les_anciennes_versions_toujours_lisible() {
        let cle = deriver("246810", &[7; 16], 1024, 1).unwrap();
        let hexa = "090909090909090909090909090909090909090909090909a4e2749b1f0e29a82bcc8ea5f46ba2cbcbf413df46ae05";
        let donnees: Vec<u8> = (0..hexa.len()).step_by(2).map(|i| u8::from_str_radix(&hexa[i..i + 2], 16).unwrap()).collect();
        assert_eq!(dechiffrer(&cle, "conv-1", &donnees).unwrap(), b"bonjour");
    }

    #[test]
    fn noms_sans_chemin() {
        assert!(nom_valide("conv-ab12").is_ok());
        assert!(nom_valide("image-1.png").is_ok());
        assert!(nom_valide("../coffre").is_err());
        assert!(nom_valide("a/b").is_err());
        assert!(nom_valide("A").is_err());
        assert!(nom_valide("").is_err());
        assert!(nom_valide(".cache").is_err());
    }

    #[test]
    fn coffre_ouvert_seulement_avec_le_bon_pin() {
        let d = dossier("pin");
        let cle = creer(&d, "246810", 1024, 1).unwrap();
        assert!(creer(&d, "246810", 1024, 1).is_err());
        ecrire(&d, &cle, "conv-1", b"bonjour").unwrap();
        assert_eq!(ouvrir(&d, "000000").unwrap_err(), "code PIN incorrect");
        let rouverte = ouvrir(&d, "246810").unwrap();
        assert_eq!(lire(&d, &rouverte, "conv-1").unwrap().as_deref(), Some(&b"bonjour"[..]));
        assert_eq!(lire(&d, &rouverte, "conv-2").unwrap(), None);
        assert_eq!(lister(&d, "conv-").unwrap(), vec!["conv-1"]);
        let brut = fs::read(d.join("donnees/conv-1.bin")).unwrap();
        assert!(!brut.windows(7).any(|w| w == b"bonjour"));
        supprimer(&d, "conv-1").unwrap();
        assert!(lister(&d, "").unwrap().is_empty());
        effacer(&d).unwrap();
        assert!(!configure(&d));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn donnee_deplacee_ou_alteree_refusee() {
        let d = dossier("alteree");
        let cle = creer(&d, "135791", 1024, 1).unwrap();
        ecrire(&d, &cle, "conv-a", b"secret").unwrap();
        fs::copy(d.join("donnees/conv-a.bin"), d.join("donnees/conv-b.bin")).unwrap();
        assert!(lire(&d, &cle, "conv-b").is_err());
        let mut brut = fs::read(d.join("donnees/conv-a.bin")).unwrap();
        let dernier = brut.len() - 1;
        brut[dernier] ^= 1;
        fs::write(d.join("donnees/conv-a.bin"), brut).unwrap();
        assert!(lire(&d, &cle, "conv-a").is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
