use std::path::Path;

use super::coffre::{self, Cle};

pub const PREFIXE: &str = "cache-";

pub fn nom(conversation: &str) -> Result<String, String> {
    let nom = format!("{PREFIXE}{conversation}");
    coffre::nom_valide(&nom)?;
    Ok(nom)
}

pub fn emballer(signature: &str, etat: &[u8]) -> Vec<u8> {
    let mut sortie = Vec::with_capacity(4 + signature.len() + etat.len());
    sortie.extend((signature.len() as u32).to_le_bytes());
    sortie.extend(signature.as_bytes());
    sortie.extend(etat);
    sortie
}

pub fn deballer<'a>(signature: &str, donnees: &'a [u8]) -> Option<&'a [u8]> {
    let n = u32::from_le_bytes(donnees.get(..4)?.try_into().ok()?) as usize;
    (donnees.get(4..4 + n)? == signature.as_bytes()).then(|| &donnees[4 + n..])
}

pub fn lire(dossier: &Path, cle: &Cle, conversation: &str, signature: &str) -> Option<Vec<u8>> {
    let donnees = coffre::lire(dossier, cle, &nom(conversation).ok()?).ok()??;
    deballer(signature, &donnees).map(<[u8]>::to_vec)
}

pub fn ecrire(dossier: &Path, cle: &Cle, conversation: &str, signature: &str, etat: &[u8]) -> Result<(), String> {
    coffre::ecrire(dossier, cle, &nom(conversation)?, &emballer(signature, etat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_rendu_seulement_au_meme_moteur() {
        let d = std::env::temp_dir().join(format!("estompe-ia-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let cle = coffre::creer(&d, "246810", 1024, 1).unwrap();
        ecrire(&d, &cle, "ab12", "modele.gguf|q8_0", b"etat kv").unwrap();
        assert_eq!(lire(&d, &cle, "ab12", "modele.gguf|q8_0").as_deref(), Some(&b"etat kv"[..]));
        assert_eq!(lire(&d, &cle, "ab12", "autre.gguf|q8_0"), None);
        assert_eq!(lire(&d, &cle, "cd34", "modele.gguf|q8_0"), None);
        assert!(nom("../x").is_err());
        assert_eq!(deballer("s", &[9, 0, 0, 0, b's']), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
