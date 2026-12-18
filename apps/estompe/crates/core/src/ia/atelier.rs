use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use super::moteur::{self, Config, Genre, OptionsTexte, Paquet};
use super::{demarrer, modeles, racine, telecharger, Avancement, Ia};

pub const PI_PAQUET: &str = "@earendil-works/pi-coding-agent";
pub const PI_VERSION: &str = "1.10.0";
const FOURNISSEUR: &str = "estompe";
const VARIABLE_CLE: &str = "ESTOMPE_IA_CLE";
const ERREURS_GARDEES: usize = 4000;

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn node() -> Option<&'static Paquet> {
    const NODE: Paquet = Paquet {
        version: "24.24.0",
        dossier: "node-v24.24.0-win-x64",
        url: "https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip",
        sha256: "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc",
        executable: "node-v24.24.0-win-x64/node.exe",
    };
    Some(&NODE)
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn node() -> Option<&'static Paquet> {
    None
}

pub struct Session {
    enfant: Child,
    entree: Option<ChildStdin>,
}

pub type Sessions = Mutex<HashMap<String, Session>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Harnais {
    Pi,
    Claude,
}

fn dossier_pi(racine: &Path) -> PathBuf {
    racine.join("atelier").join(format!("pi-{PI_VERSION}"))
}

fn script_pi(racine: &Path) -> PathBuf {
    dossier_pi(racine).join("node_modules").join(PI_PAQUET).join("dist").join("bundle").join("cli.js")
}

fn exe_node(racine: &Path) -> Option<PathBuf> {
    node().map(|p| moteur::executable(racine, p))
}

pub fn pi_installe(racine: &Path) -> bool {
    exe_node(racine).is_some_and(|n| n.is_file()) && script_pi(racine).is_file()
}

fn sans_console(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

pub fn identifiant_valide(id: &str) -> Result<(), String> {
    if id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric) && id.len() <= 100 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
        Ok(())
    } else {
        Err("identifiant de session invalide".into())
    }
}

pub fn ligne_valide(ligne: &str) -> Result<(), String> {
    match serde_json::from_str::<serde_json::Value>(ligne) {
        Ok(serde_json::Value::Object(_)) => Ok(()),
        _ => Err("commande illisible : un objet JSON est attendu".into()),
    }
}

fn dossier_agent_pi() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("PI_CODING_AGENT_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".pi").join("agent"))
}

pub fn avec_fournisseur(existant: &str, url: &str, modele: &str, contexte: Option<u32>) -> Result<String, String> {
    let mut config: serde_json::Value = if existant.trim().is_empty() { serde_json::json!({}) } else { serde_json::from_str(existant).map_err(|e| format!("models.json de Pi illisible : {e}"))? };
    let racine = config.as_object_mut().ok_or("models.json de Pi : un objet est attendu")?;
    let fournisseurs = racine.entry("providers").or_insert_with(|| serde_json::json!({}));
    let fournisseurs = fournisseurs.as_object_mut().ok_or("models.json de Pi : « providers » doit être un objet")?;
    let mut entree = serde_json::json!({ "id": modele, "name": format!("{} (Estompe, local)", modele.trim_end_matches(".gguf")) });
    if let Some(c) = contexte {
        entree["contextWindow"] = c.into();
    }
    fournisseurs.insert(
        FOURNISSEUR.into(),
        serde_json::json!({ "baseUrl": format!("{url}/v1"), "apiKey": format!("${VARIABLE_CLE}"), "api": "openai-completions", "models": [entree] }),
    );
    serde_json::to_string_pretty(&config).map_err(|e| e.to_string())
}

fn declarer_modele(url: &str, modele: &str, contexte: Option<u32>) -> Result<(), String> {
    let dossier = dossier_agent_pi().ok_or("dossier de configuration de Pi introuvable")?;
    fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let fichier = dossier.join("models.json");
    let existant = fs::read_to_string(&fichier).unwrap_or_default();
    fs::write(&fichier, avec_fournisseur(&existant, url, modele, contexte)?).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct EtatAtelier {
    disponible: bool,
    pi: bool,
    pi_version: &'static str,
    claude: Option<String>,
}

fn version_claude() -> Option<String> {
    let sortie = sans_console(Command::new("claude").arg("--version")).stdin(Stdio::null()).output().ok().filter(|s| s.status.success())?;
    Some(String::from_utf8_lossy(&sortie.stdout).trim().to_string()).filter(|v| !v.is_empty())
}

#[tauri::command]
pub async fn atelier_etat(app: AppHandle, ia: State<'_, Ia>) -> Result<EtatAtelier, String> {
    ia.cle()?;
    let r = racine(&app)?;
    let claude = tauri::async_runtime::spawn_blocking(version_claude).await.map_err(|e| e.to_string())?;
    Ok(EtatAtelier { disponible: node().is_some(), pi: pi_installe(&r), pi_version: PI_VERSION, claude })
}

#[tauri::command]
pub async fn atelier_installer(app: AppHandle, ia: State<'_, Ia>, canal: Channel<Avancement>) -> Result<(), String> {
    ia.cle()?;
    let p = node().ok_or("l’Atelier n’est pas disponible sur cette plateforme")?;
    let r = racine(&app)?;
    let exe = moteur::executable(&r, p);
    if !exe.is_file() {
        let id = "atelier-node";
        let annule = ia.annulation(id);
        let mut archive = Vec::new();
        let resultat = telecharger(
            p.url,
            |m| {
                archive.extend_from_slice(m);
                Ok(())
            },
            &annule,
            &canal,
        )
        .await;
        ia.terminer(id);
        resultat?;
        let r2 = r.clone();
        tauri::async_runtime::spawn_blocking(move || moteur::installer_archive(&r2, p, &archive)).await.map_err(|e| e.to_string())??;
    }
    if script_pi(&r).is_file() {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || installer_pi(&r, &exe)).await.map_err(|e| e.to_string())?
}

fn installer_pi(racine: &Path, node: &Path) -> Result<(), String> {
    let npm = node.parent().ok_or("Node introuvable")?.join("node_modules").join("npm").join("bin").join("npm-cli.js");
    let final_ = dossier_pi(racine);
    let partiel = final_.with_extension("partiel");
    let _ = fs::remove_dir_all(&partiel);
    fs::create_dir_all(&partiel).map_err(|e| e.to_string())?;
    let sortie = sans_console(Command::new(node).arg(npm).args(["install", "--prefix"]).arg(&partiel).arg(format!("{PI_PAQUET}@{PI_VERSION}")).args(["--omit=dev", "--ignore-scripts", "--no-audit", "--no-fund"]))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("npm ne se lance pas : {e}"))?;
    if !sortie.status.success() {
        let _ = fs::remove_dir_all(&partiel);
        let erreurs = String::from_utf8_lossy(&sortie.stderr);
        let erreurs = erreurs.trim();
        let debut = erreurs.char_indices().rev().nth(ERREURS_GARDEES).map_or(0, |(i, _)| i);
        return Err(format!("installation de Pi échouée : {}", &erreurs[debut..]));
    }
    let _ = fs::remove_dir_all(&final_);
    fs::rename(&partiel, &final_).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct Ouverture {
    id: String,
    harnais: Harnais,
    dossier: String,
    reprise: Option<String>,
    modele: Option<String>,
    contexte: Option<u32>,
    #[serde(default)]
    options: OptionsTexte,
    #[serde(default)]
    tout_autoriser: bool,
}

#[tauri::command]
pub async fn atelier_ouvrir(app: AppHandle, ia: State<'_, Ia>, requete: Ouverture, canal: Channel<String>) -> Result<(), String> {
    ia.cle()?;
    identifiant_valide(&requete.id)?;
    if let Some(r) = &requete.reprise {
        identifiant_valide(r)?;
    }
    let dossier = PathBuf::from(&requete.dossier);
    if !dossier.is_absolute() || !dossier.is_dir() {
        return Err("dossier du projet introuvable".into());
    }
    fermer(&ia, &requete.id);
    let r = racine(&app)?;
    let mut commande = match requete.harnais {
        Harnais::Pi => {
            if !pi_installe(&r) {
                return Err("Pi n’est pas installé".into());
            }
            let mut c = Command::new(exe_node(&r).ok_or("l’Atelier n’est pas disponible sur cette plateforme")?);
            c.arg(script_pi(&r)).args(["--mode", "rpc"]);
            if let Some(s) = &requete.reprise {
                c.args(["--session", s]);
            }
            if let Some(m) = requete.modele.as_deref().filter(|m| !m.is_empty()) {
                requete.options.valider()?;
                let chemin = modeles::chemin(&r, Genre::Texte, m)?;
                let (url, cle) = demarrer(&app, &ia, Config { genre: Genre::Texte, modele: chemin, projecteur: None, contexte: requete.contexte, vae: None, encodeur: None, vision: None, loras: None, options: requete.options }).await?;
                declarer_modele(&url, m, requete.contexte)?;
                c.args(["--provider", FOURNISSEUR, "--model", m]).env(VARIABLE_CLE, cle);
            }
            c
        }
        Harnais::Claude => {
            let mut c = Command::new("claude");
            c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-mode"]);
            c.arg(if requete.tout_autoriser { "bypassPermissions" } else { "acceptEdits" });
            if let Some(s) = &requete.reprise {
                c.args(["--resume", s]);
            }
            c
        }
    };
    let mut enfant = sans_console(commande.current_dir(&dossier).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))
        .spawn()
        .map_err(|e| match requete.harnais {
            Harnais::Claude => format!("Claude Code ne se lance pas ({e}) : installe-le et connecte-toi avec la commande claude"),
            Harnais::Pi => format!("Pi ne se lance pas : {e}"),
        })?;
    let sortie = enfant.stdout.take().ok_or("sortie de la session indisponible")?;
    let erreurs = enfant.stderr.take().ok_or("sortie d’erreur de la session indisponible")?;
    let entree = enfant.stdin.take();
    ia.atelier.lock().unwrap_or_else(|e| e.into_inner()).insert(requete.id.clone(), Session { enfant, entree });
    let journal = Arc::new(Mutex::new(String::new()));
    let tampon = journal.clone();
    std::thread::spawn(move || garder_fin(erreurs, &tampon));
    let id = requete.id;
    std::thread::spawn(move || {
        relayer(sortie, &canal);
        let ia = app.state::<Ia>();
        let session = ia.atelier.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        let code = session.and_then(|mut s| s.enfant.wait().ok()).and_then(|s| s.code());
        std::thread::sleep(Duration::from_millis(100));
        let erreurs = journal.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let _ = canal.send(serde_json::json!({ "type": "estompe_fin", "code": code, "erreurs": erreurs }).to_string());
    });
    Ok(())
}

fn relayer(sortie: impl Read, canal: &Channel<String>) {
    let mut lecteur = BufReader::new(sortie);
    let mut ligne = Vec::new();
    loop {
        ligne.clear();
        match lecteur.read_until(b'\n', &mut ligne) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let texte = String::from_utf8_lossy(&ligne);
                let texte = texte.trim_end_matches(['\n', '\r']);
                if !texte.is_empty() && canal.send(texte.to_string()).is_err() {
                    return;
                }
            }
        }
    }
}

fn garder_fin(erreurs: impl Read, journal: &Mutex<String>) {
    for ligne in BufReader::new(erreurs).lines().map_while(Result::ok) {
        let mut j = journal.lock().unwrap_or_else(|e| e.into_inner());
        j.push_str(&ligne);
        j.push('\n');
        if j.len() > ERREURS_GARDEES {
            let coupe = j.len() - ERREURS_GARDEES;
            let coupe = (coupe..j.len()).find(|&i| j.is_char_boundary(i)).unwrap_or(j.len());
            j.drain(..coupe);
        }
    }
}

#[tauri::command]
pub fn atelier_envoyer(ia: State<'_, Ia>, id: String, ligne: String) -> Result<(), String> {
    ia.cle()?;
    ligne_valide(&ligne)?;
    let mut sessions = ia.atelier.lock().unwrap_or_else(|e| e.into_inner());
    let entree = sessions.get_mut(&id).and_then(|s| s.entree.as_mut()).ok_or("session arrêtée")?;
    entree.write_all(ligne.trim_end().as_bytes()).and_then(|_| entree.write_all(b"\n")).and_then(|_| entree.flush()).map_err(|e| format!("session injoignable : {e}"))
}

#[tauri::command]
pub async fn atelier_fermer(ia: State<'_, Ia>, id: String) -> Result<(), String> {
    fermer(&ia, &id);
    Ok(())
}

pub fn fermer(ia: &Ia, id: &str) {
    let session = ia.atelier.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
    if let Some(s) = session {
        arreter(s);
    }
}

pub fn fermer_tout(ia: &Ia) {
    let sessions: Vec<_> = ia.atelier.lock().unwrap_or_else(|e| e.into_inner()).drain().map(|(_, s)| s).collect();
    for s in sessions {
        arreter(s);
    }
}

fn arreter(mut s: Session) {
    drop(s.entree.take());
    std::thread::spawn(move || {
        let debut = Instant::now();
        while debut.elapsed() < Duration::from_secs(3) {
            if !matches!(s.enfant.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = s.enfant.kill();
        let _ = s.enfant.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fournisseur_ajoute_sans_toucher_aux_autres() {
        let existant = r#"{"providers":{"ollama":{"baseUrl":"http://localhost:11434/v1"}},"autre":1}"#;
        let v: serde_json::Value = serde_json::from_str(&avec_fournisseur(existant, "http://127.0.0.1:5000", "qwen.gguf", Some(8192)).unwrap()).unwrap();
        assert_eq!(v["autre"], 1);
        assert_eq!(v["providers"]["ollama"]["baseUrl"], "http://localhost:11434/v1");
        assert_eq!(v["providers"]["estompe"]["baseUrl"], "http://127.0.0.1:5000/v1");
        assert_eq!(v["providers"]["estompe"]["apiKey"], "$ESTOMPE_IA_CLE");
        assert_eq!(v["providers"]["estompe"]["models"][0]["id"], "qwen.gguf");
        assert_eq!(v["providers"]["estompe"]["models"][0]["contextWindow"], 8192);
        let neuf: serde_json::Value = serde_json::from_str(&avec_fournisseur("", "http://x", "m.gguf", None).unwrap()).unwrap();
        assert!(neuf["providers"]["estompe"]["models"][0].get("contextWindow").is_none());
        assert!(avec_fournisseur("[]", "http://x", "m", None).is_err());
        assert!(avec_fournisseur("{pas du json", "http://x", "m", None).is_err());
    }

    #[test]
    fn entrees_validees() {
        assert!(identifiant_valide("01a28928-545f-7199").is_ok());
        assert!(identifiant_valide("--resume").is_err());
        assert!(identifiant_valide("a b").is_err());
        assert!(identifiant_valide("").is_err());
        assert!(identifiant_valide("../x").is_err());
        assert!(ligne_valide(r#"{"type":"abort"}"#).is_ok());
        assert!(ligne_valide("[1]").is_err());
        assert!(ligne_valide("abort").is_err());
    }
}
