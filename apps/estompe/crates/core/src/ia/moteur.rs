use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Texte,
    Images,
}

pub struct Paquet {
    pub dossier: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub executable: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn paquet(genre: Genre) -> Option<&'static Paquet> {
    const TEXTE: Paquet = Paquet {
        dossier: "llama-b13304-vulkan",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13304/llama-b13304-bin-win-vulkan-x64.zip",
        sha256: "d1921e88a33f0d43b6a81cfd2703cecb46fa418c3a126834a6bcf7314f21f1ef",
        executable: "llama-server.exe",
    };
    const IMAGES: Paquet = Paquet {
        dossier: "sd-master-1247-bb5af6a-vulkan",
        url: "https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1247-bb5af6a/sd-master-bb5af6a-bin-win-vulkan-x64.zip",
        sha256: "e7eb629d08ba95cb8352e4262e6c11f9151db61631c83619287dc916ca7cb59e",
        executable: "sd-server.exe",
    };
    Some(match genre {
        Genre::Texte => &TEXTE,
        Genre::Images => &IMAGES,
    })
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn paquet(_genre: Genre) -> Option<&'static Paquet> {
    None
}

pub fn executable(racine: &Path, p: &Paquet) -> PathBuf {
    racine.join("moteurs").join(p.dossier).join(p.executable)
}

pub fn installe(racine: &Path, genre: Genre) -> bool {
    paquet(genre).is_some_and(|p| executable(racine, p).is_file())
}

pub fn verifier(donnees: &[u8], sha256: &str) -> Result<(), String> {
    let calcule: String = Sha256::digest(donnees).iter().map(|o| format!("{o:02x}")).collect();
    if calcule == sha256 {
        Ok(())
    } else {
        Err(format!("somme SHA-256 inattendue : {calcule}"))
    }
}

#[cfg(not(target_os = "android"))]
pub fn extraire(archive: &[u8], dossier: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entree = zip.by_index(i).map_err(|e| e.to_string())?;
        let relatif = entree.enclosed_name().ok_or("chemin d’archive refusé")?;
        let cible = dossier.join(relatif);
        if entree.is_dir() {
            fs::create_dir_all(&cible).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = cible.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut contenu = Vec::new();
        entree.read_to_end(&mut contenu).map_err(|e| e.to_string())?;
        File::create(&cible).and_then(|mut f| f.write_all(&contenu)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(target_os = "android")]
pub fn extraire(_archive: &[u8], _dossier: &Path) -> Result<(), String> {
    Err("installation du moteur indisponible sur Android".into())
}

pub fn installer_archive(racine: &Path, p: &Paquet, archive: &[u8]) -> Result<(), String> {
    verifier(archive, p.sha256)?;
    let moteurs = racine.join("moteurs");
    let partiel = moteurs.join(format!("{}.partiel", p.dossier));
    let _ = fs::remove_dir_all(&partiel);
    fs::create_dir_all(&partiel).map_err(|e| e.to_string())?;
    extraire(archive, &partiel)?;
    if !partiel.join(p.executable).is_file() {
        return Err(format!("{} absent de l’archive", p.executable));
    }
    let final_ = moteurs.join(p.dossier);
    let _ = fs::remove_dir_all(&final_);
    fs::rename(&partiel, &final_).map_err(|e| e.to_string())
}

pub fn port_libre() -> Result<u16, String> {
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    l.local_addr().map(|a| a.port()).map_err(|e| e.to_string())
}

pub fn jeton() -> Result<String, String> {
    let mut octets = [0u8; 24];
    super::coffre::getrandom(&mut octets)?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Config {
    pub genre: Genre,
    pub modele: PathBuf,
    pub projecteur: Option<PathBuf>,
    pub contexte: Option<u32>,
}

pub fn arguments(c: &Config, port: u16, cle: &str) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    match c.genre {
        Genre::Texte => {
            a.extend(["-m".into(), c.modele.to_string_lossy().into_owned(), "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string()]);
            a.extend(["--api-key".into(), cle.into(), "--offline".into(), "--no-mmproj-auto".into(), "--sleep-idle-seconds".into(), "600".into(), "-lv".into(), "2".into()]);
            if let Some(p) = &c.projecteur {
                a.extend(["--mmproj".into(), p.to_string_lossy().into_owned()]);
            }
            if let Some(n) = c.contexte {
                a.extend(["-c".into(), n.to_string()]);
            }
        }
        Genre::Images => {
            a.extend(["--model".into(), c.modele.to_string_lossy().into_owned(), "--listen-ip".into(), "127.0.0.1".into(), "--listen-port".into(), port.to_string()]);
            a.extend(["--api-key".into(), cle.into(), "--no-media-view".into(), "--weight-residency-ttl".into(), "600".into(), "--log-level".into(), "warn".into()]);
        }
    }
    a
}

pub struct Serveur {
    pub config: Config,
    pub port: u16,
    pub cle: String,
    enfant: Child,
    journal: PathBuf,
}

impl Serveur {
    pub fn lancer(exe: &Path, config: Config, journal: PathBuf) -> Result<Self, String> {
        let port = port_libre()?;
        let cle = jeton()?;
        let sortie = File::create(&journal).map_err(|e| e.to_string())?;
        let erreurs = sortie.try_clone().map_err(|e| e.to_string())?;
        let mut commande = Command::new(exe);
        commande.args(arguments(&config, port, &cle)).current_dir(exe.parent().unwrap_or(Path::new("."))).stdin(Stdio::null()).stdout(sortie).stderr(erreurs);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            commande.creation_flags(0x0800_0000 | 0x0000_4000);
        }
        let enfant = commande.spawn().map_err(|e| format!("lancement du moteur impossible : {e}"))?;
        Ok(Self { config, port, cle, enfant, journal })
    }

    pub fn url(&self, chemin: &str) -> String {
        format!("http://127.0.0.1:{}{chemin}", self.port)
    }

    pub fn vivant(&mut self) -> Result<(), String> {
        match self.enfant.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(statut)) => Err(format!("le moteur s’est arrêté ({statut}) : {}", fin_journal(&self.journal))),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn arreter(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

impl Drop for Serveur {
    fn drop(&mut self) {
        self.arreter();
    }
}

pub fn fin_journal(chemin: &Path) -> String {
    let texte = fs::read_to_string(chemin).unwrap_or_default();
    let lignes: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty()).collect();
    lignes[lignes.len().saturating_sub(6)..].join("\n")
}

pub const ATTENTE_MAX: Duration = Duration::from_secs(600);

pub fn delai_depasse(debut: Instant) -> bool {
    debut.elapsed() > ATTENTE_MAX
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Morceau {
    pub genre: &'static str,
    pub texte: String,
}

pub fn lire_evenements(tampon: &mut String, nouveau: &str) -> Vec<Morceau> {
    tampon.push_str(nouveau);
    let mut sortie = Vec::new();
    while let Some(fin) = tampon.find('\n') {
        let ligne: String = tampon.drain(..=fin).collect();
        let Some(donnee) = ligne.trim().strip_prefix("data:") else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(donnee.trim()) else { continue };
        if let Some(message) = v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
            sortie.push(Morceau { genre: "erreur", texte: message.into() });
        }
        let delta = &v["choices"][0]["delta"];
        for (cle, genre) in [("reasoning_content", "reflexion"), ("content", "texte")] {
            if let Some(t) = delta[cle].as_str().filter(|t| !t.is_empty()) {
                sortie.push(Morceau { genre, texte: t.into() });
            }
        }
    }
    sortie
}

pub fn arrete(drapeau: &AtomicBool) -> bool {
    drapeau.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somme_verifiee() {
        assert!(verifier(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(verifier(b"abd", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_err());
    }

    #[test]
    fn archive_installee_apres_verification() {
        let racine = std::env::temp_dir().join(format!("estompe-ia-moteur-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("serveur.exe", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"binaire").unwrap();
        let archive = zip.finish().unwrap().into_inner();
        let somme: String = Sha256::digest(&archive).iter().map(|o| format!("{o:02x}")).collect();
        let somme: &'static str = Box::leak(somme.into_boxed_str());
        let p = Paquet { dossier: "test", url: "", sha256: somme, executable: "serveur.exe" };
        let faux = Paquet { sha256: "00", ..p };
        assert!(installer_archive(&racine, &faux, &archive).is_err());
        assert!(!executable(&racine, &faux).exists());
        let p = Paquet { dossier: "test", url: "", sha256: somme, executable: "serveur.exe" };
        installer_archive(&racine, &p, &archive).unwrap();
        assert_eq!(fs::read(executable(&racine, &p)).unwrap(), b"binaire");
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn archive_hors_dossier_refusee() {
        let racine = std::env::temp_dir().join(format!("estompe-ia-glissement-{}", std::process::id()));
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("../evade.exe", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"x").unwrap();
        let archive = zip.finish().unwrap().into_inner();
        assert!(extraire(&archive, &racine).is_err());
        let _ = fs::remove_dir_all(&racine);
    }

    #[test]
    fn arguments_du_serveur_de_texte() {
        let c = Config { genre: Genre::Texte, modele: "m.gguf".into(), projecteur: Some("p.gguf".into()), contexte: Some(8192) };
        let a = arguments(&c, 4000, "k").join(" ");
        assert_eq!(a, "-m m.gguf --host 127.0.0.1 --port 4000 --api-key k --offline --no-mmproj-auto --sleep-idle-seconds 600 -lv 2 --mmproj p.gguf -c 8192");
        let i = Config { genre: Genre::Images, modele: "sd.safetensors".into(), projecteur: None, contexte: None };
        assert!(arguments(&i, 4001, "k").join(" ").starts_with("--model sd.safetensors --listen-ip 127.0.0.1 --listen-port 4001 --api-key k"));
    }

    #[test]
    fn flux_sse_decoupe() {
        let mut t = String::new();
        assert!(lire_evenements(&mut t, "data: {\"choices\":[{\"delta\":{\"content\":\"Bon").is_empty());
        let m = lire_evenements(&mut t, "jour\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"reasoning_content\":\"je pense\"}}]}\ndata: [DONE]\n");
        assert_eq!(m, vec![Morceau { genre: "texte", texte: "Bonjour".into() }, Morceau { genre: "reflexion", texte: "je pense".into() }]);
        let e = lire_evenements(&mut t, "data: {\"error\":{\"message\":\"contexte plein\"}}\n");
        assert_eq!(e, vec![Morceau { genre: "erreur", texte: "contexte plein".into() }]);
    }
}
