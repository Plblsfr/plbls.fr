use std::{
    collections::HashSet,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use super::{Definition, FichierService};
use crate::moteur::{Montage, TypeMontage};

pub fn nom_fichier(f: &FichierService) -> String {
    let mut h = Sha256::new();
    h.update(f.cible.as_bytes());
    h.update([0]);
    h.update(f.mode().to_be_bytes());
    h.update([0]);
    h.update(f.contenu.as_bytes());
    h.finalize()
        .iter()
        .take(16)
        .map(|o| format!("{o:02x}"))
        .collect()
}

fn ecrire(dossier: &Path, nom: &str, f: &FichierService) -> std::io::Result<PathBuf> {
    let final_ = dossier.join(nom);
    if final_.is_file() {
        return Ok(final_);
    }
    let temp = dossier.join(format!(".{nom}.tmp"));
    let _ = std::fs::remove_file(&temp);
    let mut sortie = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    sortie.write_all(f.contenu.as_bytes())?;
    sortie.set_permissions(std::fs::Permissions::from_mode(f.mode()))?;
    sortie.sync_all()?;
    std::fs::rename(&temp, &final_)?;
    Ok(final_)
}

pub fn preparer(
    racine: &Path,
    service: &str,
    d: &Definition,
    gardes: Option<&HashSet<String>>,
) -> std::io::Result<Vec<Montage>> {
    let dossier = racine.join(service);
    if d.fichiers.is_empty() && !dossier.exists() {
        return Ok(vec![]);
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dossier)?;
    let mut montages = vec![];
    let mut noms = HashSet::new();
    for f in &d.fichiers {
        let nom = nom_fichier(f);
        let source = ecrire(&dossier, &nom, f)?;
        noms.insert(nom);
        montages.push(Montage {
            genre: TypeMontage::Hote,
            source: source.to_string_lossy().into_owned(),
            cible: f.cible.clone(),
            lecture_seule: true,
        });
    }
    if let Some(gardes) = gardes {
        for e in std::fs::read_dir(&dossier)? {
            let e = e?;
            let chemin = e.path();
            let garde = gardes.contains(chemin.to_string_lossy().as_ref());
            if !garde && !noms.contains(e.file_name().to_string_lossy().as_ref()) {
                std::fs::remove_file(chemin)?;
            }
        }
    }
    Ok(montages)
}

pub fn retirer(racine: &Path, service: &str) -> std::io::Result<()> {
    match std::fs::remove_dir_all(racine.join(service)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

pub async fn restaurer(state: &crate::etat::AppState) -> Result<usize, crate::http::Erreur> {
    let mut n = 0;
    for s in super::depot::lister(state.base()).await? {
        n += preparer(
            &state.config().dossier_fichiers,
            &s.nom,
            &s.definition,
            None,
        )
        .map_err(|e| {
            tracing::error!("fichiers de configuration de {} non écrits : {e}", s.nom);
            crate::http::Erreur::interne()
        })?
        .len();
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    fn fichier(cible: &str, contenu: &str, mode: Option<u32>) -> FichierService {
        FichierService {
            cible: cible.into(),
            contenu: contenu.into(),
            mode,
        }
    }

    #[test]
    fn ecrits_montes_et_nettoyes() {
        let racine = tempfile::tempdir().unwrap();
        let mut d = super::super::exemple();
        assert!(preparer(racine.path(), "web", &d, None).unwrap().is_empty());
        assert!(!racine.path().join("web").exists());
        d.fichiers = vec![
            fichier("/etc/livekit.yaml", "port: 7880\n", None),
            fichier("/etc/app/script.sh", "#!/bin/sh\n", Some(0o555)),
        ];
        let m = preparer(racine.path(), "web", &d, Some(&HashSet::new())).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].cible, "/etc/livekit.yaml");
        assert!(m[0].lecture_seule && m[0].genre == TypeMontage::Hote);
        let premier = PathBuf::from(&m[0].source);
        assert!(premier.starts_with(racine.path().join("web")));
        assert_eq!(std::fs::read_to_string(&premier).unwrap(), "port: 7880\n");
        assert_eq!(std::fs::metadata(&premier).unwrap().mode() & 0o777, 0o444);
        assert_eq!(
            std::fs::metadata(&m[1].source).unwrap().mode() & 0o777,
            0o555
        );
        assert_eq!(preparer(racine.path(), "web", &d, None).unwrap(), m);
        d.fichiers[0].contenu = "port: 7881\n".into();
        let gardes = HashSet::from([m[0].source.clone()]);
        let m2 = preparer(racine.path(), "web", &d, Some(&gardes)).unwrap();
        assert_ne!(m2[0].source, m[0].source);
        assert!(premier.exists());
        preparer(racine.path(), "web", &d, Some(&HashSet::new())).unwrap();
        assert!(!premier.exists());
        assert_eq!(
            std::fs::read_dir(racine.path().join("web"))
                .unwrap()
                .count(),
            2
        );
        retirer(racine.path(), "web").unwrap();
        assert!(!racine.path().join("web").exists());
        retirer(racine.path(), "web").unwrap();
    }
}
