use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use moteur_dictee::echantillons;
use moteur_dictee::moteur::{Moteur, BIBLIOTHEQUES, MODELE};
use moteur_dictee::session::{transcrire, Son};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::bibliotheques_livrees;
use crate::ia::{telecharger_fichier, Avancement};

const REPOS: Duration = Duration::from_secs(180);
const VERSION: &str = "nemotron-3.5-560ms-1";
const DEPOT: &str = "https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3";
const FICHIERS: [(u64, &str); 4] = [
    (657_601_403, "012e9321373af99021415e0b0eb3ec827b4be3153be6f30d9b448fe65e896e68"),
    (14_978_075, "19f9c98fc6d0a2c33a65a43b36fdb2e914c26c0aa9764be3aebc502a1e982fb0"),
    (9_504_438, "4101c7c679a0bc30483794b27a059e34e79232aa2068d78d51231a22c8b0d7ce"),
    (131_440, "729cc103155bafa785f9cd45746cd41cabe97eab7182fc04d594129587958f8a"),
];

struct Paquet {
    url: &'static str,
    taille: u64,
    sha256: &'static str,
    dossier: &'static str,
}

#[cfg(windows)]
const PAQUET: Paquet = Paquet {
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-no-tts-lib.tar.bz2",
    taille: 8_477_986,
    sha256: "cb82aa455d4058ab68b64ba0db79f35aabc407c93b679608116555ea1b6a18ae",
    dossier: "lib",
};
#[cfg(target_os = "android")]
const PAQUET: Paquet = Paquet {
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-android.tar.bz2",
    taille: 53_205_675,
    sha256: "f173fd0253aba5a2258816a72dc2789e34f9a7ac27d29994e347adb9bdfe7305",
    dossier: "arm64-v8a",
};
#[cfg(not(any(windows, target_os = "android")))]
const PAQUET: Paquet = Paquet {
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-linux-x64-shared-no-tts-lib.tar.bz2",
    taille: 10_496_079,
    sha256: "dcf27991f0c4becbc631087df6bb7459ebd9a87cbf7d92d5fbd4c77a7ba61293",
    dossier: "lib",
};

struct Charge {
    moteur: Arc<Moteur>,
    dernier: Instant,
}

#[derive(Default)]
pub struct Dictee {
    charge: Arc<Mutex<Option<Charge>>>,
    sessions: Arc<Mutex<HashMap<u64, Sender<Son>>>>,
    suivante: AtomicU64,
    installation: tokio::sync::Mutex<()>,
    annule: AtomicBool,
}

#[derive(Serialize)]
pub struct Etat {
    installe: bool,
    taille: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "lowercase", tag = "type", content = "texte")]
pub enum Evenement {
    Partiel(String),
    Final(String),
    Erreur(String),
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn racine(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("dictee"))
}

fn bibliotheques(dossier: &Path) -> PathBuf {
    bibliotheques_livrees().unwrap_or_else(|| dossier.to_path_buf())
}

fn installe(dossier: &Path) -> bool {
    let bibliotheques = bibliotheques(dossier);
    MODELE.iter().all(|f| dossier.join(f).is_file()) && BIBLIOTHEQUES.iter().all(|f| bibliotheques.join(f).is_file())
}

fn taille_totale() -> u64 {
    let moteur = if bibliotheques_livrees().is_some() { 0 } else { PAQUET.taille };
    moteur + FICHIERS.iter().map(|f| f.0).sum::<u64>()
}

fn verifier(chemin: &Path, sha256: &str) -> Result<(), String> {
    let mut fichier = File::open(chemin).map_err(|e| e.to_string())?;
    let mut somme = Sha256::new();
    let mut tampon = vec![0; 1 << 20];
    loop {
        match fichier.read(&mut tampon).map_err(|e| e.to_string())? {
            0 => break,
            n => somme.update(&tampon[..n]),
        }
    }
    drop(fichier);
    if somme.finalize().iter().map(|o| format!("{o:02x}")).collect::<String>() == sha256 {
        return Ok(());
    }
    let _ = fs::remove_file(chemin);
    Err("le fichier reçu est abîmé, réessaie".into())
}

fn extraire(archive: &Path, dossier: &Path) -> Result<(), String> {
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(File::open(archive).map_err(|e| e.to_string())?));
    for entree in tar.entries().map_err(|e| e.to_string())? {
        let mut entree = entree.map_err(|e| e.to_string())?;
        let chemin = entree.path().map_err(|e| e.to_string())?.into_owned();
        let voulu = chemin.parent().is_some_and(|p| p.ends_with(PAQUET.dossier));
        let Some(nom) = BIBLIOTHEQUES.into_iter().find(|n| voulu && chemin.file_name().is_some_and(|f| f == *n)) else { continue };
        let cible = dossier.join(nom);
        let mut sortie = File::create(&cible).map_err(|e| e.to_string())?;
        std::io::copy(&mut entree, &mut sortie).map_err(|e| e.to_string())?;
        drop(sortie);
        #[cfg(unix)]
        {
            let mut droits = fs::metadata(&cible).map_err(|e| e.to_string())?.permissions();
            droits.set_readonly(true);
            fs::set_permissions(&cible, droits).map_err(|e| e.to_string())?;
        }
    }
    match BIBLIOTHEQUES.into_iter().find(|n| !dossier.join(n).is_file()) {
        Some(absent) => Err(format!("{absent} absent de l’archive")),
        None => Ok(()),
    }
}

async fn installer(racine: &Path, annule: &AtomicBool, avancer: impl Fn(Avancement)) -> Result<(), String> {
    let partiel = racine.join(format!("{VERSION}.partiel"));
    fs::create_dir_all(&partiel).map_err(|e| e.to_string())?;
    let archive = partiel.join("moteur.tar.bz2");
    let livrees = bibliotheques_livrees().is_some();
    let mut a_prendre = Vec::new();
    if !livrees {
        a_prendre.push((archive.clone(), PAQUET.url.to_string(), PAQUET.taille, PAQUET.sha256));
    }
    a_prendre.extend(MODELE.iter().zip(FICHIERS).map(|(nom, (taille, sha256))| (partiel.join(nom), format!("{DEPOT}/{nom}"), taille, sha256)));
    let mut avant = 0;
    for (cible, url, taille, sha256) in a_prendre {
        if !cible.is_file() {
            telecharger_fichier(&url, &cible, annule, |a| avancer(Avancement { recu: avant + a.recu, total: Some(taille_totale()) })).await?;
        }
        tauri::async_runtime::spawn_blocking(move || verifier(&cible, sha256)).await.map_err(|e| e.to_string())??;
        avant += taille;
        avancer(Avancement { recu: avant, total: Some(taille_totale()) });
    }
    let racine = racine.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        if !livrees {
            extraire(&archive, &partiel)?;
            fs::remove_file(&archive).map_err(|e| e.to_string())?;
        }
        let version = racine.join(VERSION);
        fs::create_dir_all(&version).map_err(|e| e.to_string())?;
        let attendues: &[&str] = if livrees { &[] } else { &BIBLIOTHEQUES };
        for f in attendues.iter().chain(&MODELE).filter(|f| !version.join(f).is_file()) {
            fs::rename(partiel.join(f), version.join(f)).map_err(|e| e.to_string())?;
        }
        for ancien in fs::read_dir(&racine).map_err(|e| e.to_string())?.flatten().filter(|e| e.path() != version) {
            let _ = fs::remove_dir_all(ancien.path());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn moteur(charge: &Mutex<Option<Charge>>, dossier: &Path) -> Result<Arc<Moteur>, String> {
    let mut c = verrou(charge);
    if let Some(c) = c.as_mut() {
        c.dernier = Instant::now();
        return Ok(c.moteur.clone());
    }
    let coeurs = std::thread::available_parallelism().map_or(2, |n| n.get());
    let moteur = Moteur::charger(&bibliotheques(dossier), dossier, (coeurs / 2).clamp(2, 4) as i32)?;
    *c = Some(Charge { moteur: moteur.clone(), dernier: Instant::now() });
    Ok(moteur)
}

fn liberer(charge: &Mutex<Option<Charge>>, repos: Duration) {
    if let Some(c) = verrou(charge).as_mut() {
        c.dernier = Instant::now();
    }
    std::thread::sleep(repos);
    let mut c = verrou(charge);
    if c.as_ref().is_some_and(|c| c.dernier.elapsed() >= repos && Arc::strong_count(&c.moteur) == 1) {
        *c = None;
    }
}

impl Dictee {
    fn commencer(&self, dossier: PathBuf, dire: impl Fn(Evenement) -> bool + Send + 'static) -> u64 {
        let session = self.suivante.fetch_add(1, Ordering::Relaxed);
        let (sons, recus) = channel();
        verrou(&self.sessions).insert(session, sons);
        let (charge, sessions) = (self.charge.clone(), self.sessions.clone());
        std::thread::spawn(move || {
            match moteur(&charge, &dossier) {
                Ok(m) => transcrire(Box::new(m.commencer()), &recus, |texte, fin| {
                    dire(if fin { Evenement::Final(texte.into()) } else { Evenement::Partiel(texte.into()) })
                }),
                Err(e) => drop(dire(Evenement::Erreur(e))),
            }
            drop(dire);
            verrou(&sessions).remove(&session);
            liberer(&charge, REPOS);
        });
        session
    }

    fn envoyer(&self, session: u64, son: Son) -> Result<(), String> {
        let sessions = verrou(&self.sessions);
        sessions.get(&session).and_then(|s| s.send(son).ok()).ok_or_else(|| "dictée terminée".into())
    }
}

#[tauri::command]
pub fn dictee_etat(app: AppHandle) -> Result<Etat, String> {
    Ok(Etat { installe: installe(&racine(&app)?.join(VERSION)), taille: taille_totale() })
}

#[tauri::command]
pub async fn dictee_installer(app: AppHandle, dictee: State<'_, Dictee>, canal: Channel<Avancement>) -> Result<(), String> {
    let _seule = dictee.installation.try_lock().map_err(|_| "le téléchargement est déjà en cours")?;
    let racine = racine(&app)?;
    if installe(&racine.join(VERSION)) {
        return Ok(());
    }
    dictee.annule.store(false, Ordering::Release);
    installer(&racine, &dictee.annule, |a| drop(canal.send(a))).await
}

#[tauri::command]
pub fn dictee_annuler(dictee: State<'_, Dictee>) {
    dictee.annule.store(true, Ordering::Release);
}

#[tauri::command]
pub async fn dictee_supprimer(app: AppHandle, dictee: State<'_, Dictee>) -> Result<(), String> {
    let _seule = dictee.installation.try_lock().map_err(|_| "le téléchargement est en cours")?;
    if !verrou(&dictee.sessions).is_empty() {
        return Err("une dictée est en cours".into());
    }
    *verrou(&dictee.charge) = None;
    let racine = racine(&app)?;
    for f in MODELE.iter().map(|f| racine.join(VERSION).join(f)).filter(|f| f.is_file()) {
        fs::remove_file(f).map_err(|e| e.to_string())?;
    }
    let _ = fs::remove_dir_all(&racine);
    Ok(())
}

#[tauri::command]
pub fn dictee_commencer(app: AppHandle, dictee: State<'_, Dictee>, canal: Channel<Evenement>) -> Result<u64, String> {
    let dossier = racine(&app)?.join(VERSION);
    if !installe(&dossier) {
        return Err("le modèle de dictée n’est pas installé".into());
    }
    Ok(dictee.commencer(dossier, move |e| canal.send(e).is_ok()))
}

#[tauri::command]
pub fn dictee_ajouter(dictee: State<'_, Dictee>, session: u64, son: String) -> Result<(), String> {
    let octets = STANDARD.decode(son).map_err(|e| e.to_string())?;
    dictee.envoyer(session, Son::Morceau(echantillons(&octets)))
}

#[tauri::command]
pub fn dictee_terminer(dictee: State<'_, Dictee>, session: u64) -> Result<(), String> {
    dictee.envoyer(session, Son::Fin)
}

#[tauri::command]
pub fn dictee_abandonner(dictee: State<'_, Dictee>, session: u64) {
    verrou(&dictee.sessions).remove(&session);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("estompe-dictee-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn archive(chemin: &Path, noms: &[String]) {
        let mut tar = tar::Builder::new(bzip2::write::BzEncoder::new(File::create(chemin).unwrap(), bzip2::Compression::fast()));
        for n in noms {
            let mut entete = tar::Header::new_gnu();
            entete.set_size(2);
            entete.set_mode(0o644);
            tar.append_data(&mut entete, n, &b"ok"[..]).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn seules_les_bibliotheques_utiles_sont_extraites() {
        let d = dossier("extraire");
        let bonnes = BIBLIOTHEQUES.map(|n| format!("x/{}/{n}", PAQUET.dossier));
        let autres = [format!("x/ailleurs/{}", BIBLIOTHEQUES[0]), format!("x/{}/autre.so", PAQUET.dossier)];
        archive(&d.join("a.bz2"), &[&bonnes[..], &autres[..]].concat());
        extraire(&d.join("a.bz2"), &d).unwrap();
        assert_eq!(fs::read_dir(&d).unwrap().count(), 3);
        archive(&d.join("b.bz2"), &autres);
        let vide = dossier("extraire-vide");
        assert!(extraire(&d.join("b.bz2"), &vide).is_err());
    }

    #[test]
    fn fichier_abime_retire() {
        let f = dossier("somme").join("f");
        fs::write(&f, "ok").unwrap();
        verifier(&f, "2689367b205c16ce32ed4200942b8b8b1e262dfc70d9bc9fbc77c49699a4f1df").unwrap();
        assert!(f.is_file());
        assert!(verifier(&f, "00").is_err());
        assert!(!f.exists());
    }

    #[test]
    fn modele_illisible_signale_et_session_fermee() {
        let d = Dictee::default();
        let (tx, rx) = channel();
        let s = d.commencer(dossier("vide"), move |e| tx.send(e).is_ok());
        assert!(matches!(rx.recv().unwrap(), Evenement::Erreur(_)));
        for _ in 0..100 {
            if d.envoyer(s, Son::Fin).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("session encore ouverte");
    }

    #[test]
    fn evenement_lu_par_la_page() {
        assert_eq!(serde_json::to_value(Evenement::Partiel("bon".into())).unwrap(), serde_json::json!({ "type": "partiel", "texte": "bon" }));
    }

    #[test]
    #[ignore = "télécharge le vrai modèle (DICTEE_SON : fichier wav mono 16 kHz)"]
    fn installation_et_dictee_reelles() {
        let racine = std::env::temp_dir().join("estompe-dictee-reelle");
        if !installe(&racine.join(VERSION)) {
            tauri::async_runtime::block_on(installer(&racine, &AtomicBool::new(false), |_| {})).unwrap();
        }
        let son = fs::read(std::env::var("DICTEE_SON").unwrap()).unwrap();
        let d = Dictee::default();
        let (tx, rx) = channel();
        let s = d.commencer(racine.join(VERSION), move |e| tx.send(e).is_ok());
        for m in son[44..].chunks(3200) {
            d.envoyer(s, Son::Morceau(echantillons(m))).unwrap();
        }
        d.envoyer(s, Son::Fin).unwrap();
        let Some(Evenement::Final(texte)) = rx.iter().last() else { panic!("pas de texte final") };
        assert!(texte.starts_with("Ne vous demandez pas"), "{texte}");
        liberer(&d.charge, Duration::ZERO);
        assert!(verrou(&d.charge).is_none());
    }
}
