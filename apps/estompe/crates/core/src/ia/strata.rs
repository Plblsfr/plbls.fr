use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use super::modeles;
use super::moteur::{self, Genre, Paquet};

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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ModeleStrata {
    pub famille: String,
    pub modele: String,
    pub nom: String,
    pub taille: u64,
    pub memoire: String,
}

pub const FICHIER: &str = "fichier";
pub const ARCHITECTURES: &[&str] = &["qwen35moe", "qwen4exp", "inkling2", "inkling2_loop", "hy_v4_flash", "nemochonk"];
const CATALOGUE: &str = "catalogue.json";
const CARTE: &str = "carte";

impl ModeleStrata {
    pub fn id(&self) -> String {
        format!("{PREFIXE}{}/{}", self.famille, self.modele)
    }

    fn local(&self) -> bool {
        self.famille == FICHIER
    }
}

fn dossier_strata(racine: &Path) -> PathBuf {
    racine.join("modeles").join("strata")
}

fn decouper(id: &str) -> Result<(&str, &str), String> {
    let (famille, modele) = id.strip_prefix(PREFIXE).and_then(|r| r.split_once('/')).ok_or_else(|| format!("modèle Strata inconnu : {id}"))?;
    let valide = |t: &str| !t.is_empty() && t.len() <= 255 && !t.contains(['/', '\\', ':', '<', '>']) && !t.starts_with('.');
    if valide(famille) && valide(modele) {
        Ok((famille, modele))
    } else {
        Err(format!("modèle Strata inconnu : {id}"))
    }
}

pub fn depuis_fichier(racine: &Path, fichier: &str) -> Result<ModeleStrata, String> {
    let taille = modeles::parties(fichier).iter().map(|f| modeles::chemin(racine, Genre::Texte, f).ok().and_then(|c| fs::metadata(c).ok()).map_or(0, |m| m.len())).sum();
    if taille == 0 {
        return Err(format!("modèle introuvable : {fichier}"));
    }
    Ok(ModeleStrata { famille: FICHIER.into(), modele: fichier.into(), nom: fichier.into(), taille, memoire: "fichier de cet appareil".into() })
}

pub fn trouver(racine: &Path, id: &str) -> Result<ModeleStrata, String> {
    let (famille, modele) = decouper(id)?;
    if famille == FICHIER {
        return depuis_fichier(racine, modele);
    }
    lire_meta(racine, famille, modele)
        .or_else(|| catalogue_garde(racine).into_iter().find(|m| m.famille == famille && m.modele == modele))
        .ok_or_else(|| format!("modèle Strata inconnu : {id}"))
}

pub fn installe(racine: &Path) -> bool {
    CONTROLE.as_ref().is_some_and(|p| moteur::executable(racine, p).is_file())
}

pub fn donnees(racine: &Path, m: &ModeleStrata) -> PathBuf {
    dossier_strata(racine).join(format!("{}--{}", m.famille, m.modele))
}

fn lire_meta(racine: &Path, famille: &str, modele: &str) -> Option<ModeleStrata> {
    let texte = fs::read(dossier_strata(racine).join(format!("{famille}--{modele}")).join(PRET)).ok()?;
    serde_json::from_slice::<ModeleStrata>(&texte).ok().filter(|m| m.famille == famille && m.modele == modele)
}

pub fn prepare(racine: &Path, m: &ModeleStrata) -> bool {
    donnees(racine, m).join(PRET).is_file()
}

pub fn prepares(racine: &Path) -> Vec<ModeleStrata> {
    let mut liste: Vec<ModeleStrata> = fs::read_dir(dossier_strata(racine))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.split_once("--").and_then(|(f, m)| lire_meta(racine, f, m)))
        .collect();
    liste.sort_by(|a, b| a.nom.cmp(&b.nom));
    liste
}

pub fn marquer_prepare(racine: &Path, m: &ModeleStrata) -> Result<(), String> {
    fs::write(donnees(racine, m).join(PRET), serde_json::to_vec(m).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn supprimer(racine: &Path, m: &ModeleStrata) -> Result<(), String> {
    match fs::remove_dir_all(donnees(racine, m)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn catalogue_garde(racine: &Path) -> Vec<ModeleStrata> {
    fs::read(dossier_strata(racine).join(CATALOGUE)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn verdict(v: Option<&str>) -> &'static str {
    match v {
        Some("fits") => " · tient sur ce PC",
        Some("may run slower") => " · plus lent sur ce PC",
        _ => "",
    }
}

pub fn lire_catalogue(reponse: &serde_json::Value) -> Result<(Vec<ModeleStrata>, Option<u64>), String> {
    let resultat = &reponse["result"];
    let texte = resultat["content"][0]["text"].as_str().ok_or("réponse de Strata illisible")?;
    let donnees: serde_json::Value = serde_json::from_str(texte).map_err(|e| e.to_string())?;
    if resultat["isError"].as_bool() == Some(true) {
        return Err(format!("Strata : {}", donnees["error"].as_str().unwrap_or(texte)));
    }
    let mut liste = Vec::new();
    for f in donnees["families"].as_array().ok_or("catalogue de Strata vide")? {
        let (Some(famille), Some(titre)) = (f["family"].as_str(), f["title"].as_str()) else { continue };
        if f["available"].as_bool() == Some(false) || famille == FICHIER {
            continue;
        }
        for t in f["sizes"].as_array().into_iter().flatten() {
            let Some(modele) = t["model"].as_str() else { continue };
            if t["offered"].as_bool() == Some(false) || decouper(&format!("{PREFIXE}{famille}/{modele}")).is_err() {
                continue;
            }
            let go = t["download_gb"].as_f64().unwrap_or(0.0);
            let memoire = t["ram_needed_gb"].as_f64().map_or("mémoire inconnue".to_string(), |r| format!("{} Go de mémoire vive et vidéo", (r * 10.0).round() / 10.0));
            liste.push(ModeleStrata { famille: famille.into(), modele: modele.into(), nom: format!("{titre} {modele}"), taille: (go * 1e9) as u64, memoire: format!("{memoire}{}", verdict(t["on_this_pc"].as_str())) });
        }
    }
    let carte = donnees["this_pc"]["gpus"].as_array().into_iter().flatten().filter(|g| g["usable"].as_bool() != Some(false)).max_by(|a, b| a["vram_gb"].as_f64().unwrap_or(0.0).total_cmp(&b["vram_gb"].as_f64().unwrap_or(0.0))).and_then(|g| g["index"].as_u64());
    Ok((liste, carte))
}

fn carte(racine: &Path) -> Option<u64> {
    let _ = catalogue(racine);
    fs::read_to_string(dossier_strata(racine).join(CARTE)).ok()?.trim().parse().ok()
}

const MAUVAISE_CARTE: &str = "is not an architecture this Strata engine was compiled for";

fn carte_refusee(erreur: &str) -> Option<u64> {
    let avant = &erreur[..erreur.find(MAUVAISE_CARTE)?];
    avant.rsplit_once("GPU ")?.1.split_whitespace().next()?.parse().ok()
}

pub fn catalogue(racine: &Path) -> Result<Vec<ModeleStrata>, String> {
    let (mut c, dossier) = python(racine)?;
    let etat = racine.join("moteurs").join("strata-catalogue");
    fs::create_dir_all(&etat).map_err(|e| e.to_string())?;
    let mut enfant = c
        .arg(dossier.join("tools").join("strata_mcp.py"))
        .arg("--root")
        .arg(&etat)
        .arg("--src")
        .arg(&dossier)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("lancement de Strata impossible : {e}"))?;
    let resultat = (|| {
        let mut entree = enfant.stdin.take().ok_or("Strata injoignable")?;
        for m in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"estompe","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"strata_models","arguments":{}}}"#,
        ] {
            writeln!(entree, "{m}").map_err(|e| e.to_string())?;
        }
        let sortie = enfant.stdout.take().ok_or("Strata injoignable")?;
        for l in BufReader::new(sortie).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
            if v["id"].as_i64() == Some(2) {
                return lire_catalogue(&v);
            }
        }
        Err("Strata s’est arrêté sans donner son catalogue".to_string())
    })();
    let _ = enfant.kill();
    let _ = enfant.wait();
    let (liste, carte) = resultat?;
    fs::create_dir_all(dossier_strata(racine)).map_err(|e| e.to_string())?;
    match carte {
        Some(c) => fs::write(dossier_strata(racine).join(CARTE), c.to_string()).map_err(|e| e.to_string())?,
        None => {
            let _ = fs::remove_file(dossier_strata(racine).join(CARTE));
        }
    }
    fs::write(dossier_strata(racine).join(CATALOGUE), serde_json::to_vec(&liste).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(liste)
}

pub fn arguments_lancement(m: &ModeleStrata, fichier: Option<&Path>, carte: Option<u64>, donnees: &Path, port: u16, contexte: Option<u32>) -> Vec<String> {
    let mut a: Vec<String> = match fichier {
        Some(f) => vec!["launch".into(), "--model-path".into(), f.to_string_lossy().into_owned(), "--custom-label".into(), m.modele.clone()],
        None => vec!["launch".into(), "--family".into(), m.famille.clone(), "--model".into(), m.modele.clone()],
    };
    a.extend(["--data-dir".into(), donnees.to_string_lossy().into_owned()]);
    if let Some(c) = carte {
        a.extend(["--gpu".into(), c.to_string()]);
    }
    if let Some(c) = contexte {
        a.extend(["--context".into(), c.max(8192).to_string()]);
    }
    a.extend(["--access", "local", "--port"].map(String::from));
    a.push(port.to_string());
    a.extend(["--api-key-env", VARIABLE_CLE, "--yes", "--no-tui", "--restart"].map(String::from));
    a
}

fn python(racine: &Path) -> Result<(Command, PathBuf), String> {
    let p = CONTROLE.as_ref().ok_or("Strata indisponible sur cette plateforme")?;
    let script = moteur::executable(racine, p);
    let dossier = script.parent().ok_or("Strata introuvable")?.to_path_buf();
    let mut c = Command::new(dossier.join("python").join("python.exe"));
    c.current_dir(&dossier)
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
    Ok((c, dossier))
}

fn commande(racine: &Path, args: &[String]) -> Result<Command, String> {
    let (mut c, dossier) = python(racine)?;
    c.arg(dossier.join(CONTROLE.as_ref().map_or("strata.py", |p| p.executable))).args(args);
    Ok(c)
}

pub fn lancer(racine: &Path, m: &ModeleStrata, port: u16, cle: &str, contexte: Option<u32>, annule: &AtomicBool, mut ligne: impl FnMut(String)) -> Result<(), String> {
    let dossier = donnees(racine, m);
    let fichier = if m.local() { Some(modeles::chemin(racine, Genre::Texte, &m.modele)?) } else { None };
    if let Some(f) = &fichier {
        let architecture = super::gabarit::lire_fichier(f)?.architecture;
        if !ARCHITECTURES.contains(&architecture.as_str()) {
            return Err(format!("Strata ne fait pas tourner ce modèle (architecture {architecture}) : seuls Qwen3.6, Ornith, Qwen3.8-Flash-Next, Inkling 2 Mini, Hy4-Flash et NemoChonk au format GGUF sont pris en charge."));
        }
    }
    fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let premiere = carte(racine);
    let resultat = essayer(racine, &arguments_lancement(m, fichier.as_deref(), premiere, &dossier, port, contexte), cle, annule, &mut ligne);
    let Err(e) = resultat else { return Ok(()) };
    let Some(refusee) = carte_refusee(&e) else { return Err(e) };
    let suivante = carte(racine).filter(|c| *c != refusee && Some(*c) != premiere);
    let Some(c) = suivante else { return Err(e) };
    ligne(format!("Nouvel essai sur la carte graphique {c}"));
    essayer(racine, &arguments_lancement(m, fichier.as_deref(), Some(c), &dossier, port, contexte), cle, annule, &mut ligne)
}

fn essayer(racine: &Path, arguments: &[String], cle: &str, annule: &AtomicBool, ligne: &mut impl FnMut(String)) -> Result<(), String> {
    let mut c = commande(racine, arguments)?;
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

    fn exemple() -> ModeleStrata {
        ModeleStrata { famille: "qwen4-35b-a3b".into(), modele: "Compact".into(), nom: "Qwen4-35B-A3B Compact".into(), taille: 11_490_000_000, memoire: "12 Go".into() }
    }

    #[test]
    fn identifiants_valides() {
        assert_eq!(decouper("strata:qwen/IQ3_XXS"), Ok(("qwen", "IQ3_XXS")));
        assert!(decouper("strata:qwen").is_err());
        assert!(decouper("strata:../x").is_err());
        assert!(decouper("strata:qwen/..\\x").is_err());
        assert!(decouper("qwen/Q2_0").is_err());
    }

    #[test]
    fn catalogue_lu_depuis_la_reponse_mcp() {
        let donnees = serde_json::json!({"families": [
            {"family": "qwen", "title": "Qwen3.8-Flash-Next", "sizes": [
                {"model": "Q2_0", "download_gb": 66.4, "ram_needed_gb": 48, "on_this_pc": "fits"},
                {"model": "IQ1_M", "download_gb": 30.0, "ram_needed_gb": 32, "offered": false}]},
            {"family": "hy4-flash", "title": "Hy4-Flash", "available": false, "sizes": [{"model": "SQ-64", "download_gb": 70.0}]},
            {"family": "inkling-2-mini", "title": "Inkling 2 Mini", "sizes": [{"model": "SQ-10", "download_gb": 10.47, "ram_needed_gb": 11, "on_this_pc": "may run slower"}]}],
            "this_pc": {"gpus": [{"index": 0, "name": "AMD Radeon(TM) Graphics", "vram_gb": 0.5, "usable": false}, {"index": 1, "name": "AMD Radeon RX 7800 XT", "vram_gb": 16.0, "usable": true}]}});
        let reponse = serde_json::json!({"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": donnees.to_string()}], "isError": false}});
        let (liste, carte) = lire_catalogue(&reponse).unwrap();
        assert_eq!(carte, Some(1));
        assert_eq!(liste.iter().map(|m| m.id()).collect::<Vec<_>>(), ["strata:qwen/Q2_0", "strata:inkling-2-mini/SQ-10"]);
        assert_eq!(liste[0].nom, "Qwen3.8-Flash-Next Q2_0");
        assert_eq!(liste[0].taille, 66_400_000_000);
        assert_eq!(liste[0].memoire, "48 Go de mémoire vive et vidéo · tient sur ce PC");
        assert!(liste[1].memoire.ends_with("plus lent sur ce PC"));
        let erreur = serde_json::json!({"result": {"content": [{"type": "text", "text": "{\"error\": \"no setup\"}"}], "isError": true}});
        assert_eq!(lire_catalogue(&erreur), Err("Strata : no setup".into()));
        let sans_carte = serde_json::json!({"result": {"content": [{"type": "text", "text": "{\"families\": []}"}]}});
        assert_eq!(lire_catalogue(&sans_carte), Ok((vec![], None)));
    }

    #[test]
    fn carte_refusee_lue_dans_l_erreur() {
        let e = "strata: The engine stopped while it was loading the model (exit code 1): strata generate: GPU 0 (AMD Radeon(TM) Graphics, gfx1036) is not an architecture this Strata engine was compiled for (gfx1100,gfx1101)";
        assert_eq!(carte_refusee(e), Some(0));
        assert_eq!(carte_refusee("GPU 1 (x) out of memory"), None);
    }

    #[test]
    fn lancement_local_avec_cle_et_contexte() {
        let m = exemple();
        let a = arguments_lancement(&m, None, Some(1), Path::new("d"), 4321, Some(4096)).join(" ");
        assert_eq!(a, "launch --family qwen4-35b-a3b --model Compact --data-dir d --gpu 1 --context 8192 --access local --port 4321 --api-key-env ESTOMPE_STRATA_CLE --yes --no-tui --restart");
        assert!(!arguments_lancement(&m, None, None, Path::new("d"), 1, None).contains(&"--context".to_string()));
        let f = ModeleStrata { famille: FICHIER.into(), modele: "a.gguf".into(), ..m };
        assert!(arguments_lancement(&f, Some(Path::new("m/a.gguf")), None, Path::new("d"), 1, None).join(" ").starts_with("launch --model-path m/a.gguf --custom-label a.gguf --data-dir d"));
    }

    #[test]
    fn preparation_catalogue_et_fichier() {
        let r = std::env::temp_dir().join(format!("estompe-strata-{}", std::process::id()));
        let m = exemple();
        assert!(!prepare(&r, &m));
        assert!(trouver(&r, &m.id()).is_err());
        fs::create_dir_all(dossier_strata(&r)).unwrap();
        fs::write(dossier_strata(&r).join(CATALOGUE), serde_json::to_vec(&vec![m.clone()]).unwrap()).unwrap();
        assert_eq!(trouver(&r, &m.id()), Ok(m.clone()));
        fs::create_dir_all(donnees(&r, &m)).unwrap();
        marquer_prepare(&r, &m).unwrap();
        fs::remove_file(dossier_strata(&r).join(CATALOGUE)).unwrap();
        assert!(prepare(&r, &m));
        assert_eq!(prepares(&r), vec![m.clone()]);
        assert_eq!(trouver(&r, &m.id()), Ok(m.clone()));
        supprimer(&r, &m).unwrap();
        assert!(prepares(&r).is_empty());
        supprimer(&r, &m).unwrap();
        assert!(trouver(&r, "strata:fichier/absent.gguf").is_err());
        fs::create_dir_all(modeles::dossier(&r, Genre::Texte)).unwrap();
        fs::write(modeles::dossier(&r, Genre::Texte).join("a.gguf"), b"1234").unwrap();
        let f = trouver(&r, "strata:fichier/a.gguf").unwrap();
        assert_eq!((f.taille, f.local()), (4, true));
        let refus = lancer(&r, &f, 1, "", None, &AtomicBool::new(false), |_| {});
        assert!(refus.is_err());
        assert!(!donnees(&r, &f).exists());
        let _ = fs::remove_dir_all(&r);
    }
}
