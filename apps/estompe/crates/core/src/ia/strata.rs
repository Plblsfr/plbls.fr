use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use super::moteur::{self, Paquet};

pub const PREFIXE: &str = "strata:";
const VARIABLE_CLE: &str = "ESTOMPE_STRATA_CLE";
const PRET: &str = ".estompe-pret";

#[cfg(all(windows, target_arch = "x86_64"))]
pub const CONTROLE: Option<Paquet> = Some(Paquet {
    version: "0.1.85",
    dossier: "strata-0.1.85",
    url: "https://github.com/Niko1221/Strata/releases/download/v0.2.35/strata-control-0.1.85-windows-x86_64.zip",
    sha256: "f31c7dc6de6d907797736df7f40160b2a53d430ef9b95dd7ed3a5656678fd1e0",
    executable: "strata.py",
});
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub const CONTROLE: Option<Paquet> = None;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct ModeleStrata {
    pub famille: &'static str,
    pub modele: &'static str,
    pub nom: &'static str,
    pub taille: u64,
    pub memoire: &'static str,
}

const GO: u64 = 1_000_000_000;

pub const MODELES: &[ModeleStrata] = &[
    ModeleStrata { famille: "qwen4-35b-a3b", modele: "Compact", nom: "Qwen4-35B-A3B Compact", taille: 11_490_000_000, memoire: "carte graphique de 12 Go" },
    ModeleStrata { famille: "qwen4-35b-a3b", modele: "Balanced", nom: "Qwen4-35B-A3B Balanced", taille: 22_640_000_000, memoire: "carte graphique de 24 Go" },
    ModeleStrata { famille: "qwen4-35b-a3b", modele: "Ultra", nom: "Qwen4-35B-A3B Ultra", taille: 28_080_000_000, memoire: "carte graphique de 32 Go" },
    ModeleStrata { famille: "inkling-2-mini", modele: "SQ-10", nom: "Inkling 2 Mini SQ-10", taille: 10_470_000_000, memoire: "carte graphique de 12 Go" },
    ModeleStrata { famille: "inkling-2-mini", modele: "SQ-15", nom: "Inkling 2 Mini SQ-15", taille: 14_350_000_000, memoire: "carte graphique de 16 Go" },
    ModeleStrata { famille: "inkling-2-mini", modele: "SQ-20", nom: "Inkling 2 Mini SQ-20", taille: 19_370_000_000, memoire: "carte graphique de 24 Go" },
    ModeleStrata { famille: "qwen", modele: "Q2_0", nom: "Qwen3.8-Flash-Next Q2_0", taille: 37_600_000_000, memoire: "38 Go de mémoire vive et vidéo" },
    ModeleStrata { famille: "qwen", modele: "IQ2_XS", nom: "Qwen3.8-Flash-Next IQ2_XS", taille: 39_200_000_000, memoire: "40 Go de mémoire vive et vidéo" },
    ModeleStrata { famille: "qwen", modele: "IQ3_XXS", nom: "Qwen3.8-Flash-Next IQ3_XXS", taille: 47 * GO, memoire: "47 Go de mémoire vive et vidéo" },
];

impl ModeleStrata {
    pub fn id(&self) -> String {
        format!("{PREFIXE}{}/{}", self.famille, self.modele)
    }
}

pub fn trouver(id: &str) -> Result<&'static ModeleStrata, String> {
    MODELES.iter().find(|m| m.id() == id).ok_or_else(|| format!("modèle Strata inconnu : {id}"))
}

pub fn installe(racine: &Path) -> bool {
    CONTROLE.as_ref().is_some_and(|p| moteur::executable(racine, p).is_file())
}

pub fn donnees(racine: &Path, m: &ModeleStrata) -> PathBuf {
    racine.join("modeles").join("strata").join(format!("{}--{}", m.famille, m.modele))
}

pub fn prepare(racine: &Path, m: &ModeleStrata) -> bool {
    donnees(racine, m).join(PRET).is_file()
}

pub fn marquer_prepare(racine: &Path, m: &ModeleStrata) -> Result<(), String> {
    fs::write(donnees(racine, m).join(PRET), b"").map_err(|e| e.to_string())
}

pub fn supprimer(racine: &Path, m: &ModeleStrata) -> Result<(), String> {
    match fs::remove_dir_all(donnees(racine, m)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn arguments_lancement(m: &ModeleStrata, donnees: &Path, port: u16, contexte: Option<u32>) -> Vec<String> {
    let mut a: Vec<String> = ["launch", "--family", m.famille, "--model", m.modele].map(String::from).into();
    a.extend(["--data-dir".into(), donnees.to_string_lossy().into_owned()]);
    if let Some(c) = contexte {
        a.extend(["--context".into(), c.max(8192).to_string()]);
    }
    a.extend(["--access", "local", "--port"].map(String::from));
    a.push(port.to_string());
    a.extend(["--api-key-env", VARIABLE_CLE, "--yes", "--no-tui", "--restart"].map(String::from));
    a
}

fn commande(racine: &Path, args: &[String]) -> Result<Command, String> {
    let p = CONTROLE.as_ref().ok_or("Strata indisponible sur cette plateforme")?;
    let script = moteur::executable(racine, p);
    let dossier = script.parent().ok_or("Strata introuvable")?.to_path_buf();
    let mut c = Command::new(dossier.join("python").join("python.exe"));
    c.arg(&script)
        .args(args)
        .current_dir(&dossier)
        .env("STRATA_COMPONENTS_DIR", racine.join("moteurs").join("strata-composants"))
        .env("PYTHONNOUSERSITE", "1")
        .env("PYTHONUTF8", "1")
        .env("PYTHONUNBUFFERED", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    Ok(c)
}

pub fn lancer(racine: &Path, m: &ModeleStrata, port: u16, cle: &str, contexte: Option<u32>, annule: &AtomicBool, mut ligne: impl FnMut(String)) -> Result<(), String> {
    let dossier = donnees(racine, m);
    fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let mut c = commande(racine, &arguments_lancement(m, &dossier, port, contexte))?;
    let mut enfant = c.env(VARIABLE_CLE, cle).env("STRATA_EXIT_WITH_PARENT", "1").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("lancement de Strata impossible : {e}"))?;
    let erreurs = enfant.stderr.take().map(|e| std::thread::spawn(move || BufReader::new(e).lines().map_while(Result::ok).collect::<Vec<_>>()));
    let mut fin = Vec::new();
    if let Some(sortie) = enfant.stdout.take() {
        for l in BufReader::new(sortie).lines().map_while(Result::ok) {
            if moteur::arrete(annule) {
                let _ = enfant.kill();
                let _ = enfant.wait();
                arreter(racine);
                return Err("annulé".into());
            }
            let l = l.trim().to_owned();
            if !l.is_empty() {
                fin.push(l.clone());
                ligne(l);
            }
        }
    }
    let statut = enfant.wait().map_err(|e| e.to_string())?;
    if statut.success() {
        return Ok(());
    }
    fin.extend(erreurs.and_then(|t| t.join().ok()).unwrap_or_default());
    Err(format!("Strata s’est arrêté ({statut}) : {}", fin[fin.len().saturating_sub(6)..].join("\n")))
}

pub fn arreter(racine: &Path) {
    if let Ok(mut c) = commande(racine, &["launch".into(), "--stop".into()]) {
        let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants_uniques_et_retrouves() {
        for m in MODELES {
            assert_eq!(trouver(&m.id()), Ok(m));
            assert_eq!(MODELES.iter().filter(|x| x.id() == m.id()).count(), 1);
        }
        assert!(trouver("strata:qwen4-35b-a3b/Inconnu").is_err());
    }

    #[test]
    fn lancement_local_avec_cle_et_contexte() {
        let m = trouver("strata:qwen4-35b-a3b/Compact").unwrap();
        let a = arguments_lancement(m, Path::new("d"), 4321, Some(4096)).join(" ");
        assert_eq!(a, "launch --family qwen4-35b-a3b --model Compact --data-dir d --context 8192 --access local --port 4321 --api-key-env ESTOMPE_STRATA_CLE --yes --no-tui --restart");
        assert!(!arguments_lancement(m, Path::new("d"), 1, None).contains(&"--context".to_string()));
    }

    #[test]
    fn preparation_marquee_et_supprimee() {
        let r = std::env::temp_dir().join(format!("estompe-strata-{}", std::process::id()));
        let m = &MODELES[0];
        assert!(!prepare(&r, m));
        fs::create_dir_all(donnees(&r, m)).unwrap();
        marquer_prepare(&r, m).unwrap();
        assert!(prepare(&r, m));
        supprimer(&r, m).unwrap();
        assert!(!prepare(&r, m));
        supprimer(&r, m).unwrap();
        let _ = fs::remove_dir_all(&r);
    }
}
