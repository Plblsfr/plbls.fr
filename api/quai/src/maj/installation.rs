use std::{
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Essai {
    pub id: i64,
    pub de: String,
    pub vers: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Demarrage {
    Normal,
    Retour(Essai),
    Essai { essai: Essai, sans_retour: bool },
}

pub fn bin(installation: &Path) -> PathBuf {
    installation.join("bin")
}

fn essai(installation: &Path) -> PathBuf {
    installation.join("essai")
}

fn en_cours(installation: &Path) -> PathBuf {
    installation.join("essai.en-cours")
}

fn retour(installation: &Path) -> PathBuf {
    installation.join("retour")
}

pub fn precedent(bin: &Path, nom: &str) -> PathBuf {
    bin.join(format!("{nom}.prev"))
}

pub fn ecrire_essai(installation: &Path, e: &Essai) -> std::io::Result<()> {
    let provisoire = installation.join("essai.tmp");
    let mut f = std::fs::File::create(&provisoire)?;
    f.write_all(serde_json::to_string(e).unwrap_or_default().as_bytes())?;
    f.sync_all()?;
    std::fs::rename(provisoire, essai(installation))
}

pub fn effacer_essai(installation: &Path) {
    for c in [essai(installation), en_cours(installation)] {
        let _ = std::fs::remove_file(c);
    }
}

pub fn basculer(bin: &Path, nom: &str) -> std::io::Result<()> {
    let courant = bin.join(nom);
    let prev = precedent(bin, nom);
    let _ = std::fs::remove_file(&prev);
    if courant.exists() {
        std::fs::hard_link(&courant, &prev)?;
    }
    std::fs::rename(super::paquet::nouveau(bin, nom), courant)
}

pub fn restaurer(bin: &Path, nom: &str) -> std::io::Result<bool> {
    let prev = precedent(bin, nom);
    if !prev.exists() {
        return Ok(false);
    }
    std::fs::rename(prev, bin.join(nom))?;
    Ok(true)
}

fn lire(chemin: &Path) -> Option<Essai> {
    serde_json::from_slice(&std::fs::read(chemin).ok()?).ok()
}

pub fn au_demarrage(installation: &Path) -> Demarrage {
    let r = retour(installation);
    if r.exists() {
        let e = lire(&r);
        let _ = std::fs::remove_file(&r);
        effacer_essai(installation);
        if let Some(e) = e {
            return Demarrage::Retour(e);
        }
    }
    let c = en_cours(installation);
    if let Some(e) = lire(&c) {
        return Demarrage::Essai {
            essai: e,
            sans_retour: false,
        };
    }
    let a = essai(installation);
    if let Some(e) = lire(&a)
        && std::fs::rename(&a, &c).is_ok()
    {
        return Demarrage::Essai {
            essai: e,
            sans_retour: true,
        };
    }
    effacer_essai(installation);
    Demarrage::Normal
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Essai {
        Essai {
            id: 4,
            de: "0.1.0".into(),
            vers: "0.2.0".into(),
        }
    }

    const PRE: &str = "cd /opt/quai || exit 0; if [ -e essai.en-cours ]; then if [ -e bin/quai.prev ]; then mv -f bin/quai bin/quai.echec; mv -f bin/quai.prev bin/quai; fi; mv -f essai.en-cours retour; elif [ -e essai ]; then mv -f essai essai.en-cours; fi";

    fn pre_demarrage(installation: &Path) {
        let script = PRE.replace("/opt/quai", &installation.to_string_lossy());
        let ok = std::process::Command::new("/bin/sh")
            .args(["-c", &script])
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }

    #[test]
    fn unite_et_code_partagent_le_meme_pre_demarrage() {
        let unite = include_str!("../../../../deploy/quai/quai.service");
        let ligne = unite
            .lines()
            .find_map(|l| l.strip_prefix("ExecStartPre=/bin/sh -c '"))
            .expect("ExecStartPre dans quai.service")
            .trim_end_matches('\'');
        assert_eq!(ligne, PRE);
    }

    #[test]
    fn essai_reussi_puis_essai_echoue_et_retour() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path();
        let b = bin(i);
        std::fs::create_dir_all(&b).unwrap();
        assert_eq!(au_demarrage(i), Demarrage::Normal);
        std::fs::write(b.join("quai"), "ancien").unwrap();
        std::fs::write(super::super::paquet::nouveau(&b, "quai"), "nouveau").unwrap();
        basculer(&b, "quai").unwrap();
        assert_eq!(std::fs::read_to_string(b.join("quai")).unwrap(), "nouveau");
        assert_eq!(
            std::fs::read_to_string(precedent(&b, "quai")).unwrap(),
            "ancien"
        );
        ecrire_essai(i, &exemple()).unwrap();
        pre_demarrage(i);
        assert_eq!(
            au_demarrage(i),
            Demarrage::Essai {
                essai: exemple(),
                sans_retour: false
            }
        );
        pre_demarrage(i);
        assert_eq!(std::fs::read_to_string(b.join("quai")).unwrap(), "ancien");
        assert_eq!(
            std::fs::read_to_string(b.join("quai.echec")).unwrap(),
            "nouveau"
        );
        assert_eq!(au_demarrage(i), Demarrage::Retour(exemple()));
        assert_eq!(au_demarrage(i), Demarrage::Normal);
        pre_demarrage(i);
        assert_eq!(au_demarrage(i), Demarrage::Normal);
    }

    #[test]
    fn essai_confirme_ne_revient_pas_en_arriere() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path();
        std::fs::create_dir_all(bin(i)).unwrap();
        ecrire_essai(i, &exemple()).unwrap();
        pre_demarrage(i);
        assert!(matches!(au_demarrage(i), Demarrage::Essai { .. }));
        effacer_essai(i);
        pre_demarrage(i);
        assert_eq!(au_demarrage(i), Demarrage::Normal);
    }

    #[test]
    fn unite_sans_pre_demarrage() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path();
        ecrire_essai(i, &exemple()).unwrap();
        assert_eq!(
            au_demarrage(i),
            Demarrage::Essai {
                essai: exemple(),
                sans_retour: true
            }
        );
        assert!(en_cours(i).exists());
    }

    #[test]
    fn restauration_d_un_binaire() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path();
        assert!(!restaurer(b, "quai-proxy").unwrap());
        std::fs::write(b.join("quai-proxy"), "ancien").unwrap();
        std::fs::write(super::super::paquet::nouveau(b, "quai-proxy"), "nouveau").unwrap();
        basculer(b, "quai-proxy").unwrap();
        assert!(restaurer(b, "quai-proxy").unwrap());
        assert_eq!(
            std::fs::read_to_string(b.join("quai-proxy")).unwrap(),
            "ancien"
        );
    }
}
