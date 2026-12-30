use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    #[default]
    Texte,
    Images,
    Loras,
    Videos,
}

pub struct Paquet {
    pub version: &'static str,
    pub dossier: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub executable: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn paquet(genre: Genre) -> Option<&'static Paquet> {
    const TEXTE: Paquet = Paquet {
        version: "b13435",
        dossier: "llama-b13435-vulkan",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13435/llama-b13435-bin-win-vulkan-x64.zip",
        sha256: "3944d9c22ea564b768eff65086dd701686912b9d4c4f88306dff6fe9c35fffc4",
        executable: "llama-server.exe",
    };
    const IMAGES: Paquet = Paquet {
        version: "master-1247-bb5af6a",
        dossier: "sd-master-1247-bb5af6a-vulkan",
        url: "https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1247-bb5af6a/sd-master-bb5af6a-bin-win-vulkan-x64.zip",
        sha256: "e7eb629d08ba95cb8352e4262e6c11f9151db61631c83619287dc916ca7cb59e",
        executable: "sd-server.exe",
    };
    match genre {
        Genre::Texte => Some(&TEXTE),
        Genre::Images | Genre::Videos => Some(&IMAGES),
        Genre::Loras => None,
    }
}

#[cfg(all(target_os = "android", target_arch = "aarch64"))]
pub fn paquet(genre: Genre) -> Option<&'static Paquet> {
    const TEXTE: Paquet = Paquet {
        version: "b13435",
        dossier: "llama-b13435-android",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13435/llama-b13435-bin-android-arm64.tar.gz",
        sha256: "90f4261a49060503b2873fdfef890f29c425c4cb8721104fe1f66ae84dd49c67",
        executable: "libllama.so",
    };
    (genre == Genre::Texte).then_some(&TEXTE)
}

#[cfg(not(any(all(windows, target_arch = "x86_64"), all(target_os = "android", target_arch = "aarch64"))))]
pub fn paquet(_genre: Genre) -> Option<&'static Paquet> {
    None
}

pub fn executable(racine: &Path, p: &Paquet) -> PathBuf {
    crate::bibliotheques_livrees().unwrap_or_else(|| racine.join("moteurs").join(p.dossier)).join(p.executable)
}

pub fn installe(racine: &Path, genre: Genre) -> bool {
    executable_actif(racine, genre).is_some_and(|e| e.is_file())
}

pub const PUBLICATION_LLAMA: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=30";
const TELECHARGEMENTS_LLAMA: &str = "https://github.com/ggml-org/llama.cpp/releases/download/";

#[cfg(all(windows, target_arch = "x86_64"))]
pub const ARCHIVE_MAJ: Option<&str> = Some("win-vulkan-x64.zip");
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub const ARCHIVE_MAJ: Option<&str> = None;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Publication {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub taille: Option<u64>,
}

fn version_valide(v: &str) -> bool {
    v.len() > 1 && v.len() <= 12 && v.starts_with('b') && v[1..].bytes().all(|o| o.is_ascii_digit())
}

pub fn lire_publication(json: &serde_json::Value, archive: &str) -> Result<Publication, String> {
    let version = json["tag_name"].as_str().filter(|v| version_valide(v)).ok_or("version de llama.cpp illisible")?;
    let nom = format!("llama-{version}-bin-{archive}");
    let fichier = json["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str() == Some(&nom)).ok_or_else(|| format!("{nom} absent de la publication"))?;
    let url = fichier["browser_download_url"].as_str().filter(|u| *u == format!("{TELECHARGEMENTS_LLAMA}{version}/{nom}")).ok_or("adresse de téléchargement inattendue")?;
    let sha256 = fichier["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|s| s.len() == 64 && s.bytes().all(|o| o.is_ascii_hexdigit())).ok_or("somme SHA-256 absente de la publication")?;
    Ok(Publication { version: version.into(), url: url.into(), sha256: sha256.to_ascii_lowercase(), taille: fichier["size"].as_u64() })
}

pub fn plus_recente(v: &str, reference: &str) -> bool {
    let n = |v: &str| v.strip_prefix('b').and_then(|n| n.parse::<u64>().ok());
    matches!((n(v), n(reference)), (Some(a), Some(b)) if a > b)
}

pub fn lire_publications(json: &serde_json::Value, archive: &str) -> Result<Publication, String> {
    let mut erreur = "aucune publication de llama.cpp".to_string();
    for r in json.as_array().into_iter().flatten().filter(|r| r["draft"] != true && r["prerelease"] != true) {
        match lire_publication(r, archive) {
            Ok(p) => return Ok(p),
            Err(e) => erreur = e,
        }
    }
    Err(erreur)
}

fn fichier_version(racine: &Path) -> PathBuf {
    racine.join("moteurs").join("texte.version")
}

fn dossier_maj(version: &str) -> String {
    format!("llama-{version}-maj")
}

pub fn version_maj(racine: &Path) -> Option<String> {
    ARCHIVE_MAJ?;
    let v = fs::read_to_string(fichier_version(racine)).ok()?.trim().to_string();
    let p = paquet(Genre::Texte)?;
    (version_valide(&v) && plus_recente(&v, p.version) && racine.join("moteurs").join(dossier_maj(&v)).join(p.executable).is_file()).then_some(v)
}

pub fn version_active(racine: &Path, genre: Genre) -> Option<String> {
    let p = paquet(genre)?;
    Some(if genre == Genre::Texte { version_maj(racine) } else { None }.unwrap_or_else(|| p.version.into()))
}

pub fn executable_actif(racine: &Path, genre: Genre) -> Option<PathBuf> {
    let p = paquet(genre)?;
    Some(match (genre, version_maj(racine)) {
        (Genre::Texte, Some(v)) => racine.join("moteurs").join(dossier_maj(&v)).join(p.executable),
        _ => executable(racine, p),
    })
}

pub fn installer_publication(racine: &Path, publication: &Publication, archive: &[u8]) -> Result<(), String> {
    let p = paquet(Genre::Texte).ok_or("moteur indisponible sur cette plateforme")?;
    if !version_valide(&publication.version) {
        return Err("version de llama.cpp invalide".into());
    }
    let ancienne = version_maj(racine);
    installer(racine, &dossier_maj(&publication.version), p.executable, &publication.sha256, archive)?;
    fs::write(fichier_version(racine), &publication.version).map_err(|e| e.to_string())?;
    if let Some(a) = ancienne.filter(|a| *a != publication.version) {
        let _ = fs::remove_dir_all(racine.join("moteurs").join(dossier_maj(&a)));
    }
    Ok(())
}

pub fn revenir_version_d_origine(racine: &Path) -> Result<(), String> {
    if let Some(v) = fs::read_to_string(fichier_version(racine)).ok().map(|v| v.trim().to_string()).filter(|v| version_valide(v)) {
        fs::remove_dir_all(racine.join("moteurs").join(dossier_maj(&v))).map_err(|e| e.to_string())?;
    }
    match fs::remove_file(fichier_version(racine)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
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
pub fn extraire(archive: &[u8], dossier: &Path) -> Result<(), String> {
    extraire_bibliotheques(archive, dossier)
}

#[cfg(any(target_os = "android", test))]
pub fn extraire_bibliotheques(archive: &[u8], dossier: &Path) -> Result<(), String> {
    let utile = |n: &str| n == "libllama.so" || n == "libmtmd.so" || n == "libggml.so" || n == "libggml-base.so" || n.starts_with("libggml-cpu-");
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entree in tar.entries().map_err(|e| e.to_string())? {
        let mut entree = entree.map_err(|e| e.to_string())?;
        if !entree.header().entry_type().is_file() {
            continue;
        }
        let chemin = entree.path().map_err(|e| e.to_string())?.into_owned();
        let Some(nom) = chemin.file_name().and_then(|n| n.to_str()).filter(|n| utile(n)).map(str::to_owned) else { continue };
        let cible = dossier.join(&nom);
        let mut contenu = Vec::new();
        entree.read_to_end(&mut contenu).map_err(|e| e.to_string())?;
        File::create(&cible).and_then(|mut f| f.write_all(&contenu)).map_err(|e| e.to_string())?;
        let mut droits = fs::metadata(&cible).map_err(|e| e.to_string())?.permissions();
        droits.set_readonly(true);
        fs::set_permissions(&cible, droits).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn installer_archive(racine: &Path, p: &Paquet, archive: &[u8]) -> Result<(), String> {
    installer(racine, p.dossier, p.executable, p.sha256, archive)?;
    retirer_anciennes_versions(racine, p);
    Ok(())
}

fn retirer_anciennes_versions(racine: &Path, p: &Paquet) {
    let Some((debut, fin)) = p.dossier.split_once(p.version) else { return };
    let Ok(entrees) = fs::read_dir(racine.join("moteurs")) else { return };
    for e in entrees.flatten() {
        let Ok(nom) = e.file_name().into_string() else { continue };
        if nom != p.dossier && nom.strip_prefix(debut).and_then(|n| n.strip_suffix(fin)).is_some_and(|v| !v.is_empty() && !v.contains(['/', '\\'])) && e.path().is_dir() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

fn installer(racine: &Path, dossier: &str, executable: &str, sha256: &str, archive: &[u8]) -> Result<(), String> {
    verifier(archive, sha256)?;
    let moteurs = racine.join("moteurs");
    let partiel = moteurs.join(format!("{dossier}.partiel"));
    let _ = fs::remove_dir_all(&partiel);
    fs::create_dir_all(&partiel).map_err(|e| e.to_string())?;
    extraire(archive, &partiel)?;
    if !partiel.join(executable).is_file() {
        return Err(format!("{executable} absent de l’archive"));
    }
    let final_ = moteurs.join(dossier);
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

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Config {
    pub genre: Genre,
    pub modele: PathBuf,
    pub projecteur: Option<PathBuf>,
    pub contexte: Option<u32>,
    pub vae: Option<PathBuf>,
    pub encodeur: Option<PathBuf>,
    pub vision: Option<PathBuf>,
    pub loras: Option<PathBuf>,
    pub t5xxl: Option<PathBuf>,
    pub bruit: Option<PathBuf>,
    pub emplacements: Option<PathBuf>,
    pub options: OptionsTexte,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct OptionsTexte {
    pub couches_gpu: Option<u32>,
    pub experts_cpu: Option<u32>,
    pub tous_experts_cpu: bool,
    pub tenseurs: Vec<String>,
    pub fils: Option<u32>,
    pub lot: Option<u32>,
    pub micro_lot: Option<u32>,
    pub flash: Option<String>,
    pub cache_k: Option<String>,
    pub cache_v: Option<String>,
    pub sans_mmap: bool,
    pub mlock: bool,
    pub supplementaires: String,
}

const TYPES_CACHE: [&str; 9] = ["f32", "f16", "bf16", "q8_0", "q4_0", "q4_1", "iq4_nl", "q5_0", "q5_1"];
const OPTIONS_INTERDITES: [&str; 33] = [
    "-m", "--model", "-mu", "--model-url", "-hf", "-hfr", "--hf-repo", "-hff", "--hf-file", "-hfv", "-hfrv", "--hf-repo-v", "-hffv", "--hf-file-v", "-hft", "--hf-token", "-dr", "--docker-repo", "--host",
    "--port", "--api-key", "--api-key-file", "--ssl-key-file", "--ssl-cert-file", "--path", "--api-prefix", "--mmproj", "--mmproj-url", "--offline", "--log-file", "--models-dir", "--models-preset", "--slot-save-path",
];

impl OptionsTexte {
    pub fn valider(&self) -> Result<(), String> {
        let plafond = |v: Option<u32>, max: u32, nom: &str| if v.is_some_and(|v| v > max) { Err(format!("{nom} : {max} au plus")) } else { Ok(()) };
        plafond(self.couches_gpu, 999, "couches sur la carte graphique")?;
        plafond(self.experts_cpu, 999, "couches d’experts sur le processeur")?;
        plafond(self.fils, 256, "fils de calcul")?;
        plafond(self.lot, 65536, "taille de lot")?;
        plafond(self.micro_lot, 65536, "taille de micro-lot")?;
        if self.flash.as_deref().is_some_and(|f| !["on", "off", "auto"].contains(&f)) {
            return Err("attention flash : on, off ou auto".into());
        }
        if [&self.cache_k, &self.cache_v].iter().any(|c| c.as_deref().is_some_and(|c| !TYPES_CACHE.contains(&c))) {
            return Err(format!("type de cache inconnu (accepté : {})", TYPES_CACHE.join(", ")));
        }
        if self.tenseurs.len() > 16 || self.tenseurs.iter().any(|t| t.is_empty() || t.len() > 200 || !t.contains('=') || t.contains(char::is_whitespace)) {
            return Err("règle de placement de tenseurs invalide (forme motif=CPU, 16 au plus)".into());
        }
        if self.supplementaires.len() > 2000 {
            return Err("options supplémentaires trop longues".into());
        }
        if let Some(o) = self.supplementaires.split_whitespace().find(|o| OPTIONS_INTERDITES.contains(&o.split('=').next().unwrap_or(o))) {
            return Err(format!("option réservée à Plbls : {o}"));
        }
        Ok(())
    }

    fn arguments(&self, a: &mut Vec<String>) {
        let mut ajouter = |option: &str, valeur: String| a.extend([option.to_string(), valeur]);
        for (option, valeur) in [("-ngl", self.couches_gpu), ("--n-cpu-moe", self.experts_cpu), ("-t", self.fils), ("-b", self.lot), ("-ub", self.micro_lot)] {
            if let Some(v) = valeur {
                ajouter(option, v.to_string());
            }
        }
        for (option, valeur) in [("-fa", &self.flash), ("-ctk", &self.cache_k), ("-ctv", &self.cache_v)] {
            if let Some(v) = valeur {
                ajouter(option, v.clone());
            }
        }
        for t in &self.tenseurs {
            ajouter("-ot", t.clone());
        }
        for (option, actif) in [("--cpu-moe", self.tous_experts_cpu), ("--no-mmap", self.sans_mmap), ("--mlock", self.mlock)] {
            if actif {
                a.push(option.into());
            }
        }
        a.extend(self.supplementaires.split_whitespace().map(str::to_owned));
    }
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
            if let Some(d) = &c.emplacements {
                a.extend(["--slot-save-path".into(), d.to_string_lossy().into_owned()]);
            }
            c.options.arguments(&mut a);
        }
        Genre::Images | Genre::Loras | Genre::Videos => {
            let seul = c.vae.is_none() && c.encodeur.is_none() && c.vision.is_none() && c.t5xxl.is_none();
            a.extend([if seul { "--model" } else { "--diffusion-model" }.into(), c.modele.to_string_lossy().into_owned(), "--listen-ip".into(), "127.0.0.1".into(), "--listen-port".into(), port.to_string()]);
            for (option, chemin) in [("--high-noise-diffusion-model", &c.bruit), ("--vae", &c.vae), ("--llm", &c.encodeur), ("--t5xxl", &c.t5xxl), ("--llm_vision", &c.vision), ("--lora-model-dir", &c.loras)] {
                if let Some(p) = chemin {
                    a.extend([option.into(), p.to_string_lossy().into_owned()]);
                }
            }
            if c.genre == Genre::Videos {
                a.push("--offload-to-cpu".into());
            }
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

    pub fn pid(&self) -> u32 {
        self.enfant.id()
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
        if let Some(t) = v.get("timings").filter(|t| t.is_object()) {
            let n = |c: &str| t[c].as_u64().unwrap_or(0);
            let stats = serde_json::json!({ "utilise": n("cache_n") + n("prompt_n") + n("predicted_n"), "vitesse": t["predicted_per_second"].as_f64().unwrap_or(0.0) });
            sortie.push(Morceau { genre: "stats", texte: stats.to_string() });
        }
        let delta = &v["choices"][0]["delta"];
        for appel in delta["tool_calls"].as_array().into_iter().flatten() {
            for (cle, genre) in [("name", "outil_nom"), ("arguments", "outil")] {
                if let Some(t) = appel["function"][cle].as_str().filter(|t| !t.is_empty()) {
                    sortie.push(Morceau { genre, texte: t.into() });
                }
            }
        }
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
    fn bibliotheques_android_seules_extraites_a_plat() {
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for nom in ["llama-b1/libllama.so", "llama-b1/libggml-cpu-android_armv8.0_1.so", "llama-b1/libllama-server-impl.so", "llama-b1/llama-cli"] {
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, nom, &b"elf"[..]).unwrap();
        }
        let archive = b.into_inner().unwrap().finish().unwrap();
        let dossier = std::env::temp_dir().join(format!("estompe-tar-{}", std::process::id()));
        fs::create_dir_all(&dossier).unwrap();
        extraire_bibliotheques(&archive, &dossier).unwrap();
        let mut noms: Vec<String> = fs::read_dir(&dossier).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        noms.sort();
        assert_eq!(noms, ["libggml-cpu-android_armv8.0_1.so", "libllama.so"]);
        assert!(fs::metadata(dossier.join("libllama.so")).unwrap().permissions().readonly());
        fs::remove_dir_all(&dossier).unwrap();
    }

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
        let p = Paquet { version: "b1", dossier: "test", url: "", sha256: somme, executable: "serveur.exe" };
        let faux = Paquet { sha256: "00", ..p };
        assert!(installer_archive(&racine, &faux, &archive).is_err());
        assert!(!executable(&racine, &faux).exists());
        let p = Paquet { version: "b1", dossier: "llama-b1-vulkan", url: "", sha256: somme, executable: "serveur.exe" };
        for ancien in ["llama-b0-vulkan", "llama-b0-maj", "sd-b0-vulkan"] {
            fs::create_dir_all(racine.join("moteurs").join(ancien)).unwrap();
        }
        installer_archive(&racine, &p, &archive).unwrap();
        assert_eq!(fs::read(executable(&racine, &p)).unwrap(), b"binaire");
        assert!(!racine.join("moteurs/llama-b0-vulkan").exists());
        assert!(racine.join("moteurs/llama-b0-maj").exists() && racine.join("moteurs/sd-b0-vulkan").exists());
        assert!(plus_recente("b13500", "b13435") && !plus_recente("b13304", "b13435") && !plus_recente("b13435", "b13435") && !plus_recente("x", "b1"));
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
        let c = Config { genre: Genre::Texte, modele: "m.gguf".into(), projecteur: Some("p.gguf".into()), contexte: Some(8192), emplacements: Some("cache".into()), ..Config::default() };
        let a = arguments(&c, 4000, "k").join(" ");
        assert_eq!(a, "-m m.gguf --host 127.0.0.1 --port 4000 --api-key k --offline --no-mmproj-auto --sleep-idle-seconds 600 -lv 2 --mmproj p.gguf -c 8192 --slot-save-path cache");
        let i = Config { genre: Genre::Images, modele: "sd.safetensors".into(), ..Config::default() };
        assert!(arguments(&i, 4001, "k").join(" ").starts_with("--model sd.safetensors --listen-ip 127.0.0.1 --listen-port 4001 --api-key k"));
        let z = Config { vae: Some("ae.safetensors".into()), encodeur: Some("qwen.gguf".into()), modele: "z.gguf".into(), ..i };
        assert!(arguments(&z, 4001, "k").join(" ").starts_with("--diffusion-model z.gguf --listen-ip 127.0.0.1 --listen-port 4001 --vae ae.safetensors --llm qwen.gguf --api-key k"));
        let q = Config { vision: Some("mmproj.gguf".into()), loras: Some("loras".into()), ..z };
        assert!(arguments(&q, 4001, "k").join(" ").contains("--llm qwen.gguf --llm_vision mmproj.gguf --lora-model-dir loras --api-key k"));
        let v = Config { genre: Genre::Videos, modele: "bas.gguf".into(), bruit: Some("haut.gguf".into()), vae: Some("wan_vae.safetensors".into()), t5xxl: Some("umt5.gguf".into()), ..Config::default() };
        let a = arguments(&v, 4002, "k").join(" ");
        assert!(a.starts_with("--diffusion-model bas.gguf --listen-ip 127.0.0.1 --listen-port 4002 --high-noise-diffusion-model haut.gguf --vae wan_vae.safetensors --t5xxl umt5.gguf --offload-to-cpu --api-key k"));
        assert!(!arguments(&q, 4001, "k").contains(&"--offload-to-cpu".to_string()));
    }

    #[test]
    fn options_du_moteur_de_texte() {
        let o = OptionsTexte {
            couches_gpu: Some(99),
            experts_cpu: Some(20),
            tenseurs: vec!["per_layer_token_embd=CPU".into()],
            flash: Some("on".into()),
            cache_k: Some("q8_0".into()),
            sans_mmap: true,
            supplementaires: " --spec-type draft-mtp  --spec-draft-n-max 2 ".into(),
            ..OptionsTexte::default()
        };
        assert!(o.valider().is_ok());
        let c = Config { genre: Genre::Texte, modele: "m.gguf".into(), options: o.clone(), ..Config::default() };
        assert!(arguments(&c, 4000, "k").join(" ").ends_with("-lv 2 -ngl 99 --n-cpu-moe 20 -fa on -ctk q8_0 -ot per_layer_token_embd=CPU --no-mmap --spec-type draft-mtp --spec-draft-n-max 2"));
        for refus in ["--host 0.0.0.0", "--port=80", "--api-key x", "-m autre.gguf", "--path C:\\"] {
            assert!(OptionsTexte { supplementaires: refus.into(), ..o.clone() }.valider().is_err(), "{refus}");
        }
        assert!(OptionsTexte { cache_v: Some("q3".into()), ..o.clone() }.valider().is_err());
        assert!(OptionsTexte { flash: Some("oui".into()), ..o.clone() }.valider().is_err());
        assert!(OptionsTexte { tenseurs: vec!["sans egal".into()], ..o.clone() }.valider().is_err());
        assert!(OptionsTexte { fils: Some(1000), ..o }.valider().is_err());
    }

    #[test]
    fn publication_de_llama_cpp() {
        let somme = "a".repeat(64);
        let json = |nom: &str, url: &str, digest: &str| {
            serde_json::json!({ "tag_name": "b14000", "assets": [
                { "name": "llama-b14000-bin-win-cpu-x64.zip", "browser_download_url": "x" },
                { "name": nom, "browser_download_url": url, "digest": digest, "size": 42 },
            ] })
        };
        let bonne = "https://github.com/ggml-org/llama.cpp/releases/download/b14000/llama-b14000-bin-win-vulkan-x64.zip";
        let p = lire_publication(&json("llama-b14000-bin-win-vulkan-x64.zip", bonne, &format!("sha256:{somme}")), "win-vulkan-x64.zip").unwrap();
        assert_eq!(p, Publication { version: "b14000".into(), url: bonne.into(), sha256: somme.clone(), taille: Some(42) });
        assert!(lire_publication(&json("llama-b14000-bin-win-vulkan-x64.zip", "https://ailleurs.example/x.zip", &format!("sha256:{somme}")), "win-vulkan-x64.zip").is_err());
        assert!(lire_publication(&json("llama-b14000-bin-win-vulkan-x64.zip", bonne, ""), "win-vulkan-x64.zip").is_err());
        assert!(lire_publication(&json("autre.zip", bonne, &format!("sha256:{somme}")), "win-vulkan-x64.zip").is_err());
        assert!(lire_publication(&serde_json::json!({ "tag_name": "../b1", "assets": [] }), "win-vulkan-x64.zip").is_err());
        let liste = serde_json::json!([{ "tag_name": "v1.2.0", "assets": [] }, { "tag_name": "b14001", "prerelease": true, "assets": [] }, json("llama-b14000-bin-win-vulkan-x64.zip", bonne, &format!("sha256:{somme}"))]);
        assert_eq!(lire_publications(&liste, "win-vulkan-x64.zip").unwrap().version, "b14000");
        assert!(lire_publications(&serde_json::json!([{ "tag_name": "v1.2.0", "assets": [] }]), "win-vulkan-x64.zip").is_err());
    }

    #[test]
    fn flux_sse_decoupe() {
        let mut t = String::new();
        assert!(lire_evenements(&mut t, "data: {\"choices\":[{\"delta\":{\"content\":\"Bon").is_empty());
        let m = lire_evenements(&mut t, "jour\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"reasoning_content\":\"je pense\"}}]}\ndata: [DONE]\n");
        assert_eq!(m, vec![Morceau { genre: "texte", texte: "Bonjour".into() }, Morceau { genre: "reflexion", texte: "je pense".into() }]);
        let s = lire_evenements(&mut t, "data: {\"choices\":[{\"delta\":{}}],\"timings\":{\"cache_n\":10,\"prompt_n\":5,\"predicted_n\":7,\"predicted_per_second\":31.5}}\n");
        assert_eq!(s, vec![Morceau { genre: "stats", texte: r#"{"utilise":22,"vitesse":31.5}"#.into() }]);
        let o = lire_evenements(&mut t, "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"name\":\"creer_image\",\"arguments\":\"{\\\"invite\"}}]}}]}\n");
        assert_eq!(o, vec![Morceau { genre: "outil_nom", texte: "creer_image".into() }, Morceau { genre: "outil", texte: "{\"invite".into() }]);
        let e = lire_evenements(&mut t, "data: {\"error\":{\"message\":\"contexte plein\"}}\n");
        assert_eq!(e, vec![Morceau { genre: "erreur", texte: "contexte plein".into() }]);
    }
}
