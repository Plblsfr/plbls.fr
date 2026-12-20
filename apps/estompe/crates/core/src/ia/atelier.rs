use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use super::moteur::{self, Genre, OptionsTexte, Paquet};
use super::{client, modeles, racine, telecharger, Avancement, Ia};

pub const PI_PAQUET: &str = "@earendil-works/pi-coding-agent";
pub const PI_VERSION: &str = "1.10.0";
pub const RENFORT_PAQUET: &str = "pi-little-coder";
pub const RENFORT_VERSION: &str = "1.20.0";
const RENFORTS: [&str; 9] = ["output-parser", "quality-monitor", "thinking-budget", "context-watchdog", "read-guard", "read-guard-edit", "write-guard", "skill-inject", "knowledge-inject"];
const ERREURS_GARDEES: usize = 4000;
const CONTEXTE_DEFAUT: u32 = 32768;
const ORCHESTRE: &str = include_str!("orchestre.mjs");
const TOURS_DEFAUT: u8 = 2;
const DUREE_OUTIL_MS: &str = "14400000";
const LOCAL: &str = "llama.cpp/";
const PROMPT_OPUS: &str = "Mode orchestré d’Estompe. Tu es le chef de projet : tu gères et tu valides, tu n’écris jamais de code toi-même.
- Une demande qui n’est pas du développement (question, recherche, rapport) : réponds toi-même, sans découpage.
- Pour du code : appelle d’abord l’outil modeles, puis découpe le travail en très petites tâches autonomes (une fonction, un fichier, un test) qui tiennent dans le budget annoncé. Chaque consigne se suffit à elle-même : le modèle ne voit rien d’autre. Choisis pour chaque tâche un dev local, ou claude/haiku si elle est trop difficile pour un local.
- Présente le plan (identifiant, consigne résumée, fichiers, modèle) puis arrête-toi : attends que l’utilisateur le valide avant tout appel à developper.
- Travaille par lots : developper avec toutes les tâches du lot, puis relire avec toutes, chacune par un relecteur d’un autre éditeur que son dev. Verdict a_corriger ou illisible : corriger, puis relire. Quand corriger refuse (tours épuisés), tranche : redécoupe en nouvelles tâches, confie à claude/haiku, ou abandonne la tâche.
- Les tâches d’un lot validées, confie l’assemblage à l’agent integrateur en lui donnant les branches à fusionner ; il te rend un rapport.
- Appelle ensuite controler. Chaque échec devient une nouvelle petite tâche (developper, relire, integrateur), jusqu’à ce que tout passe.
- Pour finir, fais ta code review du diff de la session (git diff <base>..HEAD). Ne corrige rien toi-même : chaque problème devient une petite tâche qui repasse par le même circuit. Jamais de grosse tâche, jamais de correction confiée à l’integrateur.
- Tout validé : appelle terminer, puis résume la branche de session, ce qui a été fait et ce qui reste.";
const PROMPT_INTEGRATEUR: &str = "Tu es l’intégrateur. On te donne des branches de tâches déjà relues. Fusionne-les une par une dans la branche courante avec git merge --no-ff, résous les conflits et répare les jointures entre les morceaux (imports, signatures, noms, appels) par des changements minimes. Ne réécris pas le travail des tâches et ne lance ni build ni tests : un autre modèle s’en charge. Commite tout. Rends un rapport court : branches fusionnées, conflits et jointures réparés, points douteux pour le chef de projet.";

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

pub struct Routeur {
    enfant: Child,
    port: u16,
    cle: String,
    presets: String,
}

impl Routeur {
    fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn vivant(&mut self) -> bool {
        matches!(self.enfant.try_wait(), Ok(None))
    }
}

impl Drop for Routeur {
    fn drop(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Harnais {
    Pi,
    Claude,
    Orchestre,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct RoleModele {
    modele: String,
    editeur: String,
}

#[derive(Deserialize, Serialize, Default, Debug)]
pub struct Roles {
    #[serde(default)]
    dev: Vec<RoleModele>,
    #[serde(default)]
    review: Vec<RoleModele>,
    #[serde(default)]
    controle: Vec<RoleModele>,
}

#[derive(Deserialize)]
pub struct ModeleLocal {
    fichier: String,
    projecteur: Option<String>,
    #[serde(default)]
    options: OptionsTexte,
}

#[derive(Deserialize, Default)]
pub struct Environnement {
    #[serde(default)]
    modeles: Vec<ModeleLocal>,
    contexte: Option<u32>,
    #[serde(default)]
    cles: HashMap<String, String>,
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

fn renforts(racine: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    RENFORTS.iter().map(move |e| dossier_pi(racine).join("node_modules").join(RENFORT_PAQUET).join("extensions").join(e).join("index.ts"))
}

pub fn pi_installe(racine: &Path) -> bool {
    exe_node(racine).is_some_and(|n| n.is_file()) && script_pi(racine).is_file() && renforts(racine).all(|f| f.is_file())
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

pub fn modele_claude_valide(m: &str) -> Result<(), String> {
    if m.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric) && m.len() <= 80 && m.bytes().all(|c| c.is_ascii_alphanumeric() || b"-._[]".contains(&c)) {
        Ok(())
    } else {
        Err("modèle Claude invalide".into())
    }
}

pub fn ligne_valide(ligne: &str) -> Result<(), String> {
    match serde_json::from_str::<serde_json::Value>(ligne) {
        Ok(serde_json::Value::Object(_)) => Ok(()),
        _ => Err("commande illisible : un objet JSON est attendu".into()),
    }
}

pub fn cles_valides(cles: &HashMap<String, String>) -> Result<(), String> {
    for (nom, valeur) in cles {
        let nom_ok = nom.len() <= 64 && nom.ends_with("_API_KEY") && nom.as_bytes().first().is_some_and(u8::is_ascii_uppercase) && nom.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_');
        if !nom_ok || valeur.len() > 4096 || valeur.chars().any(char::is_control) {
            return Err(format!("clé de fournisseur refusée : {nom}"));
        }
    }
    Ok(())
}

pub fn nom_routeur(fichier: &str) -> &str {
    fichier.strip_suffix(".gguf").unwrap_or(fichier)
}

fn valeur_ini(v: &str) -> Result<&str, String> {
    if v.is_empty() || v.chars().any(|c| c.is_control() || c == '[' || c == ']') {
        Err(format!("valeur refusée dans les préréglages : {v}"))
    } else {
        Ok(v)
    }
}

pub fn presets(racine: &Path, modeles: &[ModeleLocal], contexte: u32) -> Result<String, String> {
    let mut ini = String::new();
    for m in modeles {
        m.options.valider()?;
        let chemin = modeles::chemin(racine, Genre::Texte, &m.fichier)?;
        ini.push_str(&format!("[{}]\nmodel = {}\nctx-size = {contexte}\n", valeur_ini(nom_routeur(&m.fichier))?, valeur_ini(&chemin.to_string_lossy())?));
        if let Some(p) = m.projecteur.as_deref().filter(|p| !p.is_empty()) {
            ini.push_str(&format!("mmproj = {}\n", valeur_ini(&modeles::chemin(racine, Genre::Texte, p)?.to_string_lossy())?));
        }
        let o = &m.options;
        for (cle, v) in [("n-gpu-layers", o.couches_gpu), ("n-cpu-moe", o.experts_cpu), ("threads", o.fils), ("batch-size", o.lot), ("ubatch-size", o.micro_lot)] {
            if let Some(v) = v {
                ini.push_str(&format!("{cle} = {v}\n"));
            }
        }
        for (cle, v) in [("flash-attn", &o.flash), ("cache-type-k", &o.cache_k), ("cache-type-v", &o.cache_v)] {
            if let Some(v) = v {
                ini.push_str(&format!("{cle} = {}\n", valeur_ini(v)?));
            }
        }
        if !o.tenseurs.is_empty() {
            let t = o.tenseurs.iter().map(|t| valeur_ini(t)).collect::<Result<Vec<_>, _>>()?.join(",");
            ini.push_str(&format!("override-tensor = {t}\n"));
        }
        if o.tous_experts_cpu {
            ini.push_str("cpu-moe = 1\n");
        }
        ini.push('\n');
    }
    Ok(ini)
}

async fn routeur(app: &AppHandle, ia: &Ia, env: &Environnement) -> Result<Option<(String, String)>, String> {
    if env.modeles.is_empty() {
        return Ok(None);
    }
    let r = racine(app)?;
    let contenu = presets(&r, &env.modeles, env.contexte.unwrap_or(CONTEXTE_DEFAUT).clamp(2048, 1 << 20))?;
    let mut verrou = ia.routeur.lock().await;
    if let Some(actuel) = verrou.as_mut() {
        if actuel.presets == contenu && actuel.vivant() {
            return Ok(Some((actuel.url(), actuel.cle.clone())));
        }
    }
    *verrou = None;
    *ia.texte.lock().await = None;
    *ia.images.lock().await = None;
    let exe = moteur::executable_actif(&r, Genre::Texte).filter(|e| e.is_file()).ok_or("moteur de texte non installé : installe-le depuis la page Modèles")?;
    let dossier = r.join("atelier");
    fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let fichier = dossier.join("presets.ini");
    fs::write(&fichier, &contenu).map_err(|e| e.to_string())?;
    let journal = r.join("moteurs").join("routeur.log");
    let sortie = File::create(&journal).map_err(|e| e.to_string())?;
    let erreurs = sortie.try_clone().map_err(|e| e.to_string())?;
    let (port, cle) = (moteur::port_libre()?, moteur::jeton()?);
    let mut commande = Command::new(&exe);
    commande
        .arg("--models-preset")
        .arg(&fichier)
        .args(["--host", "127.0.0.1", "--port", &port.to_string(), "--api-key", &cle, "--models-max", "1", "--offline", "--no-mmproj-auto", "--sleep-idle-seconds", "600"])
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(sortie)
        .stderr(erreurs);
    let enfant = sans_console(&mut commande).spawn().map_err(|e| format!("le routeur de modèles ne se lance pas : {e}"))?;
    let mut routeur = Routeur { enfant, port, cle, presets: contenu };
    let http = client()?;
    let debut = Instant::now();
    loop {
        if !routeur.vivant() {
            return Err(format!("le routeur de modèles s’est arrêté : {}", moteur::fin_journal(&journal)));
        }
        if http.get(format!("{}/v1/models", routeur.url())).bearer_auth(&routeur.cle).send().await.is_ok_and(|r| r.status().is_success()) {
            break;
        }
        if debut.elapsed() > Duration::from_secs(60) {
            return Err("le routeur de modèles ne répond pas".into());
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let acces = (routeur.url(), routeur.cle.clone());
    *verrou = Some(routeur);
    Ok(Some(acces))
}

fn commande_pi(r: &Path, acces: Option<(String, String)>, cles: &HashMap<String, String>, renfort: bool) -> Result<Command, String> {
    if !pi_installe(r) {
        return Err("Pi n’est pas installé".into());
    }
    let mut c = Command::new(exe_node(r).ok_or("l’Atelier n’est pas disponible sur cette plateforme")?);
    c.arg(script_pi(r)).args(["--mode", "rpc"]).envs(cles);
    if renfort {
        for f in renforts(r) {
            c.arg("--extension").arg(f);
        }
    }
    if let Some((url, cle)) = acces {
        c.env("LLAMA_BASE_URL", url).env("LLAMA_API_KEY", cle);
    }
    Ok(c)
}

#[derive(Serialize)]
pub struct EtatAtelier {
    disponible: bool,
    pi: bool,
    pi_version: &'static str,
    renfort_version: &'static str,
    claude: Option<String>,
    moteur_texte: bool,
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
    Ok(EtatAtelier { disponible: node().is_some(), pi: pi_installe(&r), pi_version: PI_VERSION, renfort_version: RENFORT_VERSION, claude, moteur_texte: moteur::installe(&r, Genre::Texte) })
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
    if pi_installe(&r) {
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
    let sortie = sans_console(Command::new(node).arg(npm).args(["install", "--prefix"]).arg(&partiel).arg(format!("{PI_PAQUET}@{PI_VERSION}")).arg(format!("{RENFORT_PAQUET}@{RENFORT_VERSION}")).args(["--omit=dev", "--ignore-scripts", "--no-audit", "--no-fund", "--legacy-peer-deps"]))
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

#[tauri::command]
pub async fn atelier_modeles(app: AppHandle, ia: State<'_, Ia>, env: Environnement) -> Result<Vec<serde_json::Value>, String> {
    ia.cle()?;
    cles_valides(&env.cles)?;
    let r = racine(&app)?;
    let acces = routeur(&app, &ia, &env).await?;
    let attente = if acces.is_some() { Duration::from_secs(3) } else { Duration::from_millis(500) };
    let dossier = r.join("atelier");
    fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let mut commande = commande_pi(&r, acces, &env.cles, false)?;
    commande.arg("--no-session").current_dir(&dossier);
    tauri::async_runtime::spawn_blocking(move || sonder(commande, attente)).await.map_err(|e| e.to_string())?
}

fn sonder(mut commande: Command, attente: Duration) -> Result<Vec<serde_json::Value>, String> {
    let mut enfant = sans_console(commande.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())).spawn().map_err(|e| format!("Pi ne se lance pas : {e}"))?;
    let sortie = enfant.stdout.take().ok_or("sortie de Pi indisponible")?;
    let (envoi, reception) = mpsc::channel();
    std::thread::spawn(move || {
        for ligne in BufReader::new(sortie).lines().map_while(Result::ok) {
            if envoi.send(ligne).is_err() {
                return;
            }
        }
    });
    std::thread::sleep(attente);
    let resultat = (|| {
        let entree = enfant.stdin.as_mut().ok_or("entrée de Pi indisponible")?;
        entree.write_all(b"{\"id\":\"modeles\",\"type\":\"get_available_models\"}\n").and_then(|_| entree.flush()).map_err(|e| e.to_string())?;
        let debut = Instant::now();
        while let Some(reste) = Duration::from_secs(15).checked_sub(debut.elapsed()) {
            let ligne = reception.recv_timeout(reste).map_err(|_| "Pi ne répond pas".to_string())?;
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&ligne) else { continue };
            if v["id"] == "modeles" {
                return Ok(v["data"]["models"].as_array().cloned().unwrap_or_default());
            }
        }
        Err("Pi ne répond pas".to_string())
    })();
    let _ = enfant.kill();
    let _ = enfant.wait();
    resultat
}

#[derive(Deserialize)]
pub struct Ouverture {
    id: String,
    harnais: Harnais,
    dossier: String,
    reprise: Option<String>,
    modele_claude: Option<String>,
    #[serde(default)]
    tout_autoriser: bool,
    #[serde(default)]
    sans_renfort: bool,
    #[serde(default)]
    env: Environnement,
    #[serde(default)]
    roles: Roles,
    tours: Option<u8>,
}

pub fn roles_valides(roles: &Roles, modeles: &[ModeleLocal]) -> Result<(), String> {
    let locaux: Vec<&str> = modeles.iter().map(|m| nom_routeur(&m.fichier)).collect();
    for (nom, liste) in [("dev", &roles.dev), ("review", &roles.review), ("contrôle", &roles.controle)] {
        if liste.is_empty() {
            return Err(format!("mode orchestré : aucun modèle local pour le rôle {nom}, à choisir dans les réglages de l’Atelier"));
        }
        for m in liste {
            if !m.modele.strip_prefix(LOCAL).is_some_and(|n| locaux.contains(&n)) {
                return Err(format!("mode orchestré : modèle local inconnu {}", m.modele));
            }
            let e = m.editeur.trim();
            if e.is_empty() || e.chars().count() > 40 || e.chars().any(char::is_control) {
                return Err(format!("mode orchestré : éditeur invalide pour {}", m.modele));
            }
        }
    }
    let relit = |editeur: &str| roles.review.iter().any(|r| !r.editeur.trim().eq_ignore_ascii_case(editeur.trim()));
    if let Some(d) = roles.dev.iter().find(|d| !relit(&d.editeur)) {
        return Err(format!("mode orchestré : aucun relecteur d’un autre éditeur que {} pour {}", d.editeur.trim(), d.modele));
    }
    Ok(())
}

fn git<S: AsRef<std::ffi::OsStr>>(dossier: &Path, args: &[S]) -> Result<String, String> {
    let sortie = sans_console(Command::new("git").arg("-C").arg(dossier).args(args)).stdin(Stdio::null()).output().map_err(|e| format!("git ne se lance pas : {e}"))?;
    if !sortie.status.success() {
        return Err(String::from_utf8_lossy(&sortie.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&sortie.stdout).trim().to_string())
}

pub fn branche_session(projet: &Path, session: &Path, id: &str) -> Result<(PathBuf, String), String> {
    let principal = session.join("principal");
    let fichier_base = session.join("base");
    if principal.join(".git").exists() {
        if let Ok(base) = fs::read_to_string(&fichier_base) {
            return Ok((principal, base.trim().to_string()));
        }
    }
    git(projet, &["rev-parse", "--show-toplevel"]).map_err(|_| "le mode orchestré demande un projet suivi par git".to_string())?;
    fs::create_dir_all(session).map_err(|e| e.to_string())?;
    let _ = git(projet, &["worktree", "prune"]);
    let branche = format!("atelier/{id}");
    let chemin = principal.to_string_lossy().into_owned();
    if git(projet, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branche}")]).is_ok() {
        git(projet, &["worktree", "add", &chemin, &branche])?;
    } else {
        git(projet, &["worktree", "add", "-b", &branche, &chemin, "HEAD"])?;
    }
    let base = match fs::read_to_string(&fichier_base) {
        Ok(b) => b.trim().to_string(),
        Err(_) => {
            let b = git(&principal, &["rev-parse", "HEAD"])?;
            fs::write(&fichier_base, &b).map_err(|e| e.to_string())?;
            b
        }
    };
    Ok((principal, base))
}

fn config_orchestre(r: &Path, principal: &Path, session: &Path, requete: &Ouverture) -> Result<serde_json::Value, String> {
    let nettoyer = |l: &[RoleModele]| l.iter().map(|m| RoleModele { modele: m.modele.clone(), editeur: m.editeur.trim().to_string() }).collect::<Vec<_>>();
    let roles = Roles { dev: nettoyer(&requete.roles.dev), review: nettoyer(&requete.roles.review), controle: nettoyer(&requete.roles.controle) };
    Ok(serde_json::json!({
        "node": exe_node(r).ok_or("l’Atelier n’est pas disponible sur cette plateforme")?,
        "pi": script_pi(r),
        "renforts": if requete.sans_renfort { Vec::new() } else { renforts(r).collect() },
        "projet": principal,
        "dossierTaches": session,
        "branche": format!("atelier/{}", requete.id),
        "contexte": requete.env.contexte.unwrap_or(CONTEXTE_DEFAUT).clamp(2048, 1 << 20),
        "tours": requete.tours.unwrap_or(TOURS_DEFAUT).clamp(1, 9),
        "roles": roles,
    }))
}

fn commande_claude(tout_autoriser: bool, modele: Option<&str>, reprise: Option<&str>) -> Result<Command, String> {
    let mut c = Command::new("claude");
    c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-mode"]);
    c.arg(if tout_autoriser { "bypassPermissions" } else { "acceptEdits" });
    if let Some(m) = modele.filter(|m| !m.is_empty()) {
        modele_claude_valide(m)?;
        c.args(["--model", m]);
    }
    if let Some(s) = reprise {
        c.args(["--resume", s]);
    }
    Ok(c)
}

#[tauri::command]
pub async fn atelier_ouvrir(app: AppHandle, ia: State<'_, Ia>, requete: Ouverture, canal: Channel<String>) -> Result<(), String> {
    ia.cle()?;
    identifiant_valide(&requete.id)?;
    cles_valides(&requete.env.cles)?;
    if let Some(r) = &requete.reprise {
        identifiant_valide(r)?;
    }
    let dossier = PathBuf::from(&requete.dossier);
    if !dossier.is_absolute() || !dossier.is_dir() {
        return Err("dossier du projet introuvable".into());
    }
    fermer(&ia, &requete.id);
    let r = racine(&app)?;
    let mut dossier = dossier;
    let mut commande = match requete.harnais {
        Harnais::Pi => {
            let acces = routeur(&app, &ia, &requete.env).await?;
            let mut c = commande_pi(&r, acces, &requete.env.cles, !requete.sans_renfort)?;
            if let Some(s) = &requete.reprise {
                c.args(["--session", s]);
            }
            c
        }
        Harnais::Claude => commande_claude(requete.tout_autoriser, requete.modele_claude.as_deref(), requete.reprise.as_deref())?,
        Harnais::Orchestre => {
            if !pi_installe(&r) {
                return Err("Pi n’est pas installé : le mode orchestré l’utilise pour les modèles locaux".into());
            }
            roles_valides(&requete.roles, &requete.env.modeles)?;
            let (url, cle) = routeur(&app, &ia, &requete.env).await?.ok_or("aucun modèle local installé")?;
            let session = r.join("atelier").join("orchestre").join(&requete.id);
            let (projet, s2, id) = (dossier.clone(), session.clone(), requete.id.clone());
            let (principal, base) = tauri::async_runtime::spawn_blocking(move || branche_session(&projet, &s2, &id)).await.map_err(|e| e.to_string())??;
            let script = r.join("atelier").join("orchestre.mjs");
            fs::write(&script, ORCHESTRE).map_err(|e| e.to_string())?;
            let fichier_config = session.join("config.json");
            fs::write(&fichier_config, config_orchestre(&r, &principal, &session, &requete)?.to_string()).map_err(|e| e.to_string())?;
            let node = exe_node(&r).ok_or("l’Atelier n’est pas disponible sur cette plateforme")?;
            let mcp = serde_json::json!({ "mcpServers": { "estompe": { "type": "stdio", "command": node, "args": [script, fichier_config], "env": { "LLAMA_BASE_URL": url, "LLAMA_API_KEY": cle } } } });
            let agents = serde_json::json!({ "integrateur": { "description": "Fusionne les branches de tâches relues et répare les jointures, sans build ni tests. Lui donner la liste des branches.", "prompt": PROMPT_INTEGRATEUR, "model": "sonnet" } });
            let mut c = commande_claude(requete.tout_autoriser, Some("opus"), requete.reprise.as_deref())?;
            c.arg("--mcp-config").arg(mcp.to_string()).arg("--agents").arg(agents.to_string());
            c.args(["--allowedTools", "mcp__estompe", "Bash(git:*)", "--append-system-prompt"]);
            c.arg(format!("{PROMPT_OPUS}\nBranche de session : atelier/{} ; base de la session : {base}.", requete.id));
            c.env("MCP_TOOL_TIMEOUT", DUREE_OUTIL_MS);
            dossier = principal;
            c
        }
    };
    let mut enfant = sans_console(commande.current_dir(&dossier).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))
        .spawn()
        .map_err(|e| match requete.harnais {
            Harnais::Claude | Harnais::Orchestre => format!("Claude Code ne se lance pas ({e}) : installe-le et connecte-toi avec la commande claude"),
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
pub async fn atelier_orchestre_etat(app: AppHandle, ia: State<'_, Ia>, id: String) -> Result<Option<serde_json::Value>, String> {
    ia.cle()?;
    identifiant_valide(&id)?;
    let fichier = racine(&app)?.join("atelier").join("orchestre").join(&id).join("etat.json");
    match fs::read_to_string(&fichier) {
        Ok(texte) => serde_json::from_str(&texte).map(Some).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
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

pub async fn fermer_tout(ia: &Ia) {
    let sessions: Vec<_> = ia.atelier.lock().unwrap_or_else(|e| e.into_inner()).drain().map(|(_, s)| s).collect();
    for s in sessions {
        arreter(s);
    }
    *ia.routeur.lock().await = None;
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

    fn modele(fichier: &str, options: OptionsTexte) -> ModeleLocal {
        ModeleLocal { fichier: fichier.into(), projecteur: None, options }
    }

    #[test]
    fn preset_par_modele_avec_ses_reglages() {
        let r = std::env::temp_dir().join("estompe-atelier-presets");
        let options = OptionsTexte { couches_gpu: Some(99), flash: Some("on".into()), tenseurs: vec!["exps=CPU".into(), "blk.1=CPU".into()], tous_experts_cpu: true, ..Default::default() };
        let mut avec_proj = modele("qwen.Q8_0.gguf", options);
        avec_proj.projecteur = Some("qwen.mmproj.gguf".into());
        let ini = presets(&r, &[avec_proj, modele("autre.gguf", OptionsTexte::default())], 32768).unwrap();
        let dossier = modeles::dossier(&r, Genre::Texte);
        assert!(ini.starts_with(&format!("[qwen.Q8_0]\nmodel = {}\nctx-size = 32768\nmmproj = {}\n", dossier.join("qwen.Q8_0.gguf").display(), dossier.join("qwen.mmproj.gguf").display())));
        assert!(ini.contains("n-gpu-layers = 99\nflash-attn = on\noverride-tensor = exps=CPU,blk.1=CPU\ncpu-moe = 1\n"));
        assert!(ini.contains("\n[autre]\n"));
        let piege = OptionsTexte { tenseurs: vec!["x=CPU\n[pirate]".into()], ..Default::default() };
        assert!(presets(&r, &[modele("m.gguf", piege)], 4096).is_err());
        assert!(presets(&r, &[modele("../m.gguf", OptionsTexte::default())], 4096).is_err());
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
        assert!(modele_claude_valide("opus").is_ok());
        assert!(modele_claude_valide("claude-opus-5-5[1m]").is_ok());
        assert!(modele_claude_valide("--dangerously").is_err());
        assert!(modele_claude_valide("a b").is_err());
        let cles = |n: &str, v: &str| HashMap::from([(n.to_string(), v.to_string())]);
        assert!(cles_valides(&cles("ANTHROPIC_API_KEY", "sk-ant-x")).is_ok());
        assert!(cles_valides(&cles("PATH", "x")).is_err());
        assert!(cles_valides(&cles("NODE_OPTIONS_API_KEY", "a\nb")).is_err());
        assert!(cles_valides(&cles("anthropic_api_key", "x")).is_err());
        assert_eq!(nom_routeur("a-00001-of-00002.gguf"), "a-00001-of-00002");
    }

    #[test]
    fn roles_orchestres_verifies() {
        let m = |modele: &str, editeur: &str| RoleModele { modele: modele.into(), editeur: editeur.into() };
        let locaux = [modele("qwen.gguf", OptionsTexte::default()), modele("gemma.gguf", OptionsTexte::default())];
        let roles = |dev, review, controle| Roles { dev, review, controle };
        let bon = roles(vec![m("llama.cpp/qwen", "Qwen")], vec![m("llama.cpp/gemma", "Google")], vec![m("llama.cpp/gemma", "Google")]);
        assert!(roles_valides(&bon, &locaux).is_ok());
        let meme_editeur = roles(vec![m("llama.cpp/qwen", "Qwen")], vec![m("llama.cpp/gemma", " qwen ")], vec![m("llama.cpp/gemma", "Google")]);
        assert!(roles_valides(&meme_editeur, &locaux).unwrap_err().contains("aucun relecteur"));
        let sans_controle = roles(vec![m("llama.cpp/qwen", "Qwen")], vec![m("llama.cpp/gemma", "Google")], vec![]);
        assert!(roles_valides(&sans_controle, &locaux).unwrap_err().contains("contrôle"));
        let inconnu = roles(vec![m("llama.cpp/autre", "Qwen")], vec![m("llama.cpp/gemma", "Google")], vec![m("llama.cpp/gemma", "Google")]);
        assert!(roles_valides(&inconnu, &locaux).is_err());
        let en_ligne = roles(vec![m("openai/gpt", "OpenAI")], vec![m("llama.cpp/gemma", "Google")], vec![m("llama.cpp/gemma", "Google")]);
        assert!(roles_valides(&en_ligne, &locaux).is_err());
        let editeur_vide = roles(vec![m("llama.cpp/qwen", " ")], vec![m("llama.cpp/gemma", "Google")], vec![m("llama.cpp/gemma", "Google")]);
        assert!(roles_valides(&editeur_vide, &locaux).is_err());
    }

    #[test]
    fn branche_de_session_creee_puis_reprise() {
        let tmp = std::env::temp_dir().join(format!("estompe-orchestre-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let projet = tmp.join("projet");
        fs::create_dir_all(&projet).unwrap();
        assert!(branche_session(&projet, &tmp.join("s"), "x").unwrap_err().contains("git"));
        for args in [&["init", "-q"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"], &["commit", "-q", "--allow-empty", "-m", "a"]] {
            git(&projet, args).unwrap();
        }
        let tete = git(&projet, &["rev-parse", "HEAD"]).unwrap();
        let (principal, base) = branche_session(&projet, &tmp.join("s"), "abc").unwrap();
        assert_eq!(base, tete);
        assert_eq!(git(&principal, &["branch", "--show-current"]).unwrap(), "atelier/abc");
        git(&principal, &["commit", "-q", "--allow-empty", "-m", "b"]).unwrap();
        assert_eq!(branche_session(&projet, &tmp.join("s"), "abc").unwrap().1, tete);
        fs::remove_dir_all(principal).unwrap();
        let (principal, base) = branche_session(&projet, &tmp.join("s"), "abc").unwrap();
        assert_eq!(base, tete);
        assert_eq!(git(&principal, &["log", "-1", "--format=%s"]).unwrap(), "b");
        let _ = fs::remove_dir_all(&tmp);
    }
}
