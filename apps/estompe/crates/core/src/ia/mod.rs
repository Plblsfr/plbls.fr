#[cfg(not(target_os = "android"))]
pub mod atelier;
#[cfg(any(target_os = "android", test))]
pub mod bibliotheque;
pub mod cache;
pub mod coffre;
pub mod materiel;
pub mod modeles;
pub mod moteur;
pub mod gabarit;
pub mod ressources;
#[cfg(not(target_os = "android"))]
pub mod strata;
pub mod web;

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};

use coffre::Cle;
use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, RANGE};
use reqwest::StatusCode;

use moteur::{Config, Genre, Morceau, Serveur};

const MEMOIRE_ARGON2: u32 = 64 * 1024;
const PASSES_ARGON2: u32 = 3;
const SILENCE_MAX: u32 = 30;
#[cfg(not(target_os = "android"))]
const INACTIVITE: Duration = Duration::from_secs(540);

#[cfg(not(target_os = "android"))]
pub struct Emplacement {
    conversation: String,
    pid: u32,
    depuis: Instant,
}

#[derive(Default)]
pub struct Ia {
    cle: Mutex<Option<Cle>>,
    texte: tokio::sync::Mutex<Option<Serveur>>,
    images: tokio::sync::Mutex<Option<Serveur>>,
    annulations: Mutex<HashMap<String, Arc<AtomicBool>>>,
    vram: Mutex<Option<(PathBuf, u64)>>,
    mesureur: Mutex<ressources::Mesureur>,
    #[cfg(not(target_os = "android"))]
    atelier: atelier::Sessions,
    #[cfg(not(target_os = "android"))]
    routeur: tokio::sync::Mutex<Option<atelier::Routeur>>,
    #[cfg(not(target_os = "android"))]
    emplacement: Arc<tokio::sync::Mutex<Option<Emplacement>>>,
    #[cfg(not(target_os = "android"))]
    strata: tokio::sync::Mutex<Option<StrataActif>>,
    #[cfg(target_os = "android")]
    local: Arc<Mutex<Option<bibliotheque::Moteur>>>,
}

impl Ia {
    fn serveur(&self, genre: Genre) -> &tokio::sync::Mutex<Option<Serveur>> {
        match genre {
            Genre::Texte => &self.texte,
            Genre::Images | Genre::Loras | Genre::Videos => &self.images,
        }
    }

    fn cle(&self) -> Result<Cle, String> {
        self.cle.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or_else(|| "espace IA verrouillé".to_string())
    }

    fn annulation(&self, id: &str) -> Arc<AtomicBool> {
        let drapeau = Arc::new(AtomicBool::new(false));
        self.annulations.lock().unwrap_or_else(|e| e.into_inner()).insert(id.into(), drapeau.clone());
        drapeau
    }

    fn terminer(&self, id: &str) {
        self.annulations.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
    }

    pub async fn arreter_moteurs(&self) {
        *self.texte.lock().await = None;
        *self.images.lock().await = None;
        #[cfg(not(target_os = "android"))]
        {
            *self.routeur.lock().await = None;
            if let Ok(mut s) = self.strata.try_lock() {
                *s = None;
            }
        }
        #[cfg(target_os = "android")]
        {
            *self.local.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

#[cfg(not(target_os = "android"))]
struct StrataActif {
    id: String,
    contexte: Option<u32>,
    url: String,
    cle: String,
    racine: PathBuf,
}

#[cfg(not(target_os = "android"))]
impl Drop for StrataActif {
    fn drop(&mut self) {
        strata::arreter(&self.racine);
    }
}

fn racine(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("ia"))
}

#[cfg(not(target_os = "android"))]
fn dossier_emplacements(racine: &Path) -> PathBuf {
    racine.join("moteurs").join("emplacements")
}

fn client() -> Result<reqwest::Client, String> {
    crate::commands::builder().connect_timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct Etat {
    configure: bool,
    deverrouille: bool,
    texte: Moteur,
    images: Moteur,
    strata: EtatStrata,
    outils: bool,
}

#[derive(Serialize)]
pub struct EtatStrata {
    disponible: bool,
    installe: bool,
    version: Option<&'static str>,
}

fn strata_etat(_racine: &Path) -> EtatStrata {
    #[cfg(not(target_os = "android"))]
    return EtatStrata { disponible: strata::CONTROLE.is_some(), installe: strata::installe(_racine), version: strata::CONTROLE.as_ref().map(|p| p.version) };
    #[cfg(target_os = "android")]
    EtatStrata { disponible: false, installe: false, version: None }
}

#[derive(Serialize)]
pub struct Moteur {
    disponible: bool,
    installe: bool,
    version: Option<String>,
    origine: Option<&'static str>,
    maj: bool,
}

fn moteur_etat(racine: &Path, genre: Genre) -> Moteur {
    Moteur {
        disponible: moteur::paquet(genre).is_some(),
        installe: moteur::installe(racine, genre),
        version: moteur::version_active(racine, genre),
        origine: moteur::paquet(genre).map(|p| p.version),
        maj: genre == Genre::Texte && moteur::ARCHIVE_MAJ.is_some(),
    }
}

#[tauri::command]
pub fn ia_etat(app: AppHandle, ia: State<'_, Ia>) -> Result<Etat, String> {
    let r = racine(&app)?;
    Ok(Etat {
        configure: coffre::configure(&r),
        deverrouille: ia.cle.lock().unwrap_or_else(|e| e.into_inner()).is_some(),
        texte: moteur_etat(&r, Genre::Texte),
        images: moteur_etat(&r, Genre::Images),
        strata: strata_etat(&r),
        outils: cfg!(not(target_os = "android")),
    })
}

#[tauri::command]
pub async fn ia_ressources(app: AppHandle, ia: State<'_, Ia>) -> Result<ressources::Ressources, String> {
    #[cfg(not(target_os = "android"))]
    let pid = ia.texte.lock().await.as_ref().map(Serveur::pid);
    #[cfg(target_os = "android")]
    let pid = ia.local.lock().unwrap_or_else(|e| e.into_inner()).is_some().then(std::process::id);
    let vram_totale = Some(vram(&ia, &racine(&app)?).await?).filter(|v| *v > 0);
    let mut r = ia.mesureur.lock().unwrap_or_else(|e| e.into_inner()).mesurer(pid);
    r.vram_totale = vram_totale;
    Ok(r)
}

#[tauri::command]
pub async fn ia_creer(app: AppHandle, ia: State<'_, Ia>, pin: String) -> Result<(), String> {
    let r = racine(&app)?;
    let cle = tauri::async_runtime::spawn_blocking(move || coffre::creer(&r, &pin, MEMOIRE_ARGON2, PASSES_ARGON2)).await.map_err(|e| e.to_string())??;
    *ia.cle.lock().unwrap_or_else(|e| e.into_inner()) = Some(cle);
    Ok(())
}

#[tauri::command]
pub async fn ia_deverrouiller(app: AppHandle, ia: State<'_, Ia>, pin: String) -> Result<(), String> {
    let r = racine(&app)?;
    let debut = Instant::now();
    #[cfg(not(target_os = "android"))]
    let _ = fs::remove_dir_all(dossier_emplacements(&r));
    let resultat = tauri::async_runtime::spawn_blocking(move || coffre::ouvrir(&r, &pin)).await.map_err(|e| e.to_string())?;
    match resultat {
        Ok(cle) => {
            *ia.cle.lock().unwrap_or_else(|e| e.into_inner()) = Some(cle);
            Ok(())
        }
        Err(e) => {
            tokio::time::sleep(Duration::from_secs(1).saturating_sub(debut.elapsed())).await;
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn ia_verrouiller(ia: State<'_, Ia>) -> Result<(), String> {
    ia.cle.lock().unwrap_or_else(|e| e.into_inner()).take();
    for drapeau in ia.annulations.lock().unwrap_or_else(|e| e.into_inner()).values() {
        drapeau.store(true, Ordering::Release);
    }
    #[cfg(not(target_os = "android"))]
    atelier::fermer_tout(&ia).await;
    ia.arreter_moteurs().await;
    Ok(())
}

#[tauri::command]
pub async fn ia_effacer(app: AppHandle, ia: State<'_, Ia>) -> Result<(), String> {
    ia_verrouiller(ia).await?;
    coffre::effacer(&racine(&app)?)
}

#[tauri::command]
pub fn ia_lire(app: AppHandle, ia: State<'_, Ia>, nom: String) -> Result<Response, String> {
    let cle = ia.cle()?;
    Ok(Response::new(coffre::lire(&racine(&app)?, &cle, &nom)?.unwrap_or_default()))
}

#[tauri::command]
pub fn ia_ecrire(app: AppHandle, ia: State<'_, Ia>, nom: String, texte: String) -> Result<(), String> {
    let cle = ia.cle()?;
    coffre::ecrire(&racine(&app)?, &cle, &nom, texte.as_bytes())
}

#[tauri::command]
pub fn ia_supprimer(app: AppHandle, ia: State<'_, Ia>, nom: String) -> Result<(), String> {
    ia.cle()?;
    let r = racine(&app)?;
    if let Some(conversation) = nom.strip_prefix("conv-") {
        coffre::supprimer(&r, &cache::nom(conversation)?)?;
    }
    coffre::supprimer(&r, &nom)
}

#[tauri::command]
pub fn ia_lister(app: AppHandle, ia: State<'_, Ia>, prefixe: String) -> Result<Vec<String>, String> {
    ia.cle()?;
    coffre::lister(&racine(&app)?, &prefixe)
}

#[derive(Serialize, Clone)]
pub struct Avancement {
    pub recu: u64,
    pub total: Option<u64>,
}

async fn telecharger(url: &str, ecrire: impl FnMut(&[u8]) -> Result<(), String>, annule: &AtomicBool, canal: &Channel<Avancement>) -> Result<(), String> {
    recevoir(client()?.get(url).send().await.map_err(|e| e.to_string())?, 0, ecrire, annule, |a| drop(canal.send(a))).await
}

async fn recevoir(mut reponse: reqwest::Response, depart: u64, mut ecrire: impl FnMut(&[u8]) -> Result<(), String>, annule: &AtomicBool, avancer: impl Fn(Avancement)) -> Result<(), String> {
    if !reponse.status().is_success() {
        return Err(format!("téléchargement refusé : HTTP {}", reponse.status()));
    }
    let total = reponse.content_length().map(|t| t + depart);
    let (mut recu, mut dernier, mut silence) = (depart, Instant::now(), 0);
    loop {
        let suite = tokio::time::timeout(Duration::from_secs(1), reponse.chunk()).await;
        if annule.load(Ordering::Acquire) {
            return Err(crate::telechargements::ANNULE.into());
        }
        let Ok(suite) = suite else {
            silence += 1;
            if silence >= SILENCE_MAX {
                return Err("connection timed out".into());
            }
            continue;
        };
        silence = 0;
        let Some(morceau) = suite.map_err(|e| e.to_string())? else { break };
        ecrire(&morceau)?;
        recu += morceau.len() as u64;
        if dernier.elapsed() > Duration::from_millis(250) {
            dernier = Instant::now();
            avancer(Avancement { recu, total });
        }
    }
    avancer(Avancement { recu, total: Some(recu) });
    Ok(())
}

fn oublier_partiel(cible: &Path) {
    let _ = fs::remove_file(cible.with_extension("partiel"));
    let _ = fs::remove_file(cible.with_extension("etag"));
}

pub(crate) async fn telecharger_fichier(url: &str, cible: &Path, annule: &AtomicBool, avancer: impl Fn(Avancement)) -> Result<(), String> {
    let (partiel, marque) = (cible.with_extension("partiel"), cible.with_extension("etag"));
    let deja = fs::metadata(&partiel).map(|m| m.len()).unwrap_or(0);
    let mut demande = client()?.get(url);
    if let (1.., Ok(etag)) = (deja, fs::read_to_string(&marque)) {
        demande = demande.header(RANGE, format!("bytes={deja}-")).header(IF_RANGE, etag);
    }
    let reponse = demande.send().await.map_err(|e| e.to_string())?;
    if reponse.status() == StatusCode::RANGE_NOT_SATISFIABLE && entete(&reponse, CONTENT_RANGE) == Some(&format!("bytes */{deja}")) {
        let _ = fs::remove_file(&marque);
        return fs::rename(&partiel, cible).map_err(|e| e.to_string());
    }
    if reponse.status() == StatusCode::RANGE_NOT_SATISFIABLE {
        oublier_partiel(cible);
    }
    let reprise = reponse.status() == StatusCode::PARTIAL_CONTENT;
    if !reponse.status().is_success() {
        return Err(format!("téléchargement refusé : HTTP {}", reponse.status()));
    }
    if !reprise {
        match entete(&reponse, ETAG) {
            Some(etag) => fs::write(&marque, etag).map_err(|e| e.to_string())?,
            None => drop(fs::remove_file(&marque)),
        }
    }
    let fichier = fs::OpenOptions::new().create(true).write(true).append(reprise).truncate(!reprise).open(&partiel).map_err(|e| e.to_string())?;
    let mut sortie = std::io::BufWriter::new(fichier);
    let recu = recevoir(reponse, if reprise { deja } else { 0 }, |m| sortie.write_all(m).map_err(|e| e.to_string()), annule, avancer).await;
    let ecrit = sortie.flush().map_err(|e| e.to_string());
    drop(sortie);
    recu.and(ecrit)?;
    let _ = fs::remove_file(&marque);
    fs::rename(&partiel, cible).map_err(|e| e.to_string())
}

fn entete(reponse: &reqwest::Response, nom: reqwest::header::HeaderName) -> Option<&str> {
    reponse.headers().get(nom)?.to_str().ok()
}

#[tauri::command]
pub async fn ia_moteur_installer(app: AppHandle, ia: State<'_, Ia>, genre: Genre, canal: Channel<Avancement>) -> Result<(), String> {
    ia.cle()?;
    if crate::bibliotheques_livrees().is_some() {
        return Err("le moteur est livré avec l’application".into());
    }
    let p = moteur::paquet(genre).ok_or("moteur indisponible sur cette plateforme")?;
    let id = if genre == Genre::Texte { "moteur-texte" } else { "moteur-images" };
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
    let r = racine(&app)?;
    tauri::async_runtime::spawn_blocking(move || moteur::installer_archive(&r, p, &archive)).await.map_err(|e| e.to_string())?
}

async fn publication() -> Result<moteur::Publication, String> {
    let archive = moteur::ARCHIVE_MAJ.ok_or("mise à jour du moteur indisponible sur cette plateforme")?;
    let r = client()?
        .get(moteur::PUBLICATION_LLAMA)
        .header("user-agent", "Estompe")
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub injoignable : {e}"))?;
    if !r.status().is_success() {
        return Err(format!("GitHub répond HTTP {}", r.status()));
    }
    let json: serde_json::Value = serde_json::from_slice(&r.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    moteur::lire_publications(&json, archive)
}

#[tauri::command]
pub async fn ia_moteur_verifier(ia: State<'_, Ia>) -> Result<moteur::Publication, String> {
    ia.cle()?;
    publication().await
}

#[tauri::command]
pub async fn ia_moteur_mettre_a_jour(app: AppHandle, ia: State<'_, Ia>, canal: Channel<Avancement>) -> Result<String, String> {
    ia.cle()?;
    let p = publication().await?;
    let id = "moteur-texte-maj";
    let annule = ia.annulation(id);
    let mut archive = Vec::new();
    let resultat = telecharger(
        &p.url,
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
    *ia.texte.lock().await = None;
    let r = racine(&app)?;
    let version = p.version.clone();
    tauri::async_runtime::spawn_blocking(move || moteur::installer_publication(&r, &p, &archive)).await.map_err(|e| e.to_string())??;
    Ok(version)
}

#[tauri::command]
pub async fn ia_moteur_revenir(app: AppHandle, ia: State<'_, Ia>) -> Result<(), String> {
    ia.cle()?;
    *ia.texte.lock().await = None;
    moteur::revenir_version_d_origine(&racine(&app)?)
}

#[tauri::command]
pub fn ia_annuler(ia: State<'_, Ia>, id: String) {
    if let Some(d) = ia.annulations.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        d.store(true, Ordering::Release);
    }
}

#[tauri::command]
pub fn ia_modeles(app: AppHandle, ia: State<'_, Ia>) -> Result<Vec<modeles::Modele>, String> {
    ia.cle()?;
    let r = racine(&app)?;
    #[allow(unused_mut)]
    let mut liste = modeles::lister(&r);
    #[cfg(not(target_os = "android"))]
    liste.extend(strata::prepares(&r).into_iter().map(|m| modeles::Modele { genre: Genre::Texte, fichier: m.id(), taille: m.taille, projecteur: false, manquantes: 0 }));
    Ok(liste)
}

#[tauri::command]
pub async fn ia_modele_supprimer(app: AppHandle, ia: State<'_, Ia>, genre: Genre, fichier: String) -> Result<(), String> {
    ia.cle()?;
    let r = racine(&app)?;
    #[cfg(not(target_os = "android"))]
    if fichier.starts_with(strata::PREFIXE) {
        let m = strata::trouver(&r, &fichier)?;
        let mut actif = ia.strata.lock().await;
        if actif.as_ref().is_some_and(|a| a.id == fichier) {
            *actif = None;
        }
        return strata::supprimer(&r, &m);
    }
    for f in modeles::parties(&fichier) {
        match fs::remove_file(modeles::chemin(&r, genre, &f)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(())
}

pub fn importer(app: &AppHandle, ia: &Ia, genre: Genre, source: &Path) -> Result<String, String> {
    ia.cle()?;
    modeles::importer(&racine(app)?, genre, source)
}

async fn json(url: &str) -> Result<serde_json::Value, String> {
    let r = client()?.get(url).send().await.map_err(|e| format!("Hugging Face injoignable : {e}"))?;
    if !r.status().is_success() {
        return Err(format!("Hugging Face répond HTTP {}", r.status()));
    }
    serde_json::from_slice(&r.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ia_hf_chercher(ia: State<'_, Ia>, genre: Genre, texte: String) -> Result<Vec<modeles::Depot>, String> {
    ia.cle()?;
    let mut listes = Vec::new();
    for url in modeles::urls_recherche(genre, texte.trim()) {
        listes.push(modeles::lire_depots(&json(&url).await?));
    }
    Ok(modeles::fusionner_depots(listes))
}

#[tauri::command]
pub async fn ia_web_chercher(ia: State<'_, Ia>, texte: String, pages: Option<bool>) -> Result<Vec<web::Resultat>, String> {
    ia.cle()?;
    let r = client()?.get(web::url_recherche(&texte)?).header("user-agent", "Estompe").send().await.map_err(|e| format!("DuckDuckGo injoignable : {e}"))?;
    if r.status() != reqwest::StatusCode::OK {
        return Err(format!("DuckDuckGo refuse la recherche (HTTP {}), réessaie plus tard", r.status().as_u16()));
    }
    let mut resultats = web::lire_resultats(&r.text().await.map_err(|e| e.to_string())?);
    if pages == Some(false) {
        return Ok(resultats);
    }
    let pages = crate::commands::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (compatible; Estompe)")
        .redirect(reqwest::redirect::Policy::custom(|a| if a.previous().len() >= 5 || !web::adresse_publique(a.url()) { a.stop() } else { a.follow() }))
        .build()
        .map_err(|e| e.to_string())?;
    let lectures: Vec<_> = resultats.iter().take(web::PAGES_LUES).map(|r| tauri::async_runtime::spawn(lire_page(pages.clone(), r.url.clone()))).collect();
    for (r, lecture) in resultats.iter_mut().zip(lectures) {
        r.contenu = lecture.await.ok().flatten().unwrap_or_default();
    }
    Ok(resultats)
}

async fn lire_page(client: reqwest::Client, url: String) -> Option<String> {
    let url = reqwest::Url::parse(&url).ok().filter(web::adresse_publique)?;
    let mut r = client.get(url).send().await.ok().filter(|r| r.status().is_success() && web::adresse_publique(r.url()))?;
    let genre = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let html = genre.contains("html");
    if !html && !genre.starts_with("text/plain") {
        return None;
    }
    let mut octets = Vec::new();
    while let Some(morceau) = r.chunk().await.ok()? {
        octets.extend_from_slice(&morceau);
        if octets.len() >= web::OCTETS_PAGE_MAX {
            break;
        }
    }
    let texte = String::from_utf8_lossy(&octets);
    Some(if html { web::texte_page(&texte, web::TAILLE_PAGE) } else { web::tronquer(&texte.split_whitespace().collect::<Vec<_>>().join(" "), web::TAILLE_PAGE) })
}

async fn vram(ia: &Ia, r: &Path) -> Result<u64, String> {
    let exe = moteur::executable_actif(r, Genre::Texte);
    if let Some(v) = ia.vram.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(e, _)| Some(e) == exe.as_ref()).map(|(_, v)| v) {
        return Ok(v);
    }
    let racine = r.to_path_buf();
    let v = tauri::async_runtime::spawn_blocking(move || materiel::vram(&racine)).await.map_err(|e| e.to_string())?;
    if let Some(exe) = exe.filter(|e| e.is_file()) {
        *ia.vram.lock().unwrap_or_else(|e| e.into_inner()) = Some((exe, v));
    }
    Ok(v)
}

#[derive(Serialize)]
pub struct Memoire {
    gabarit: gabarit::Gabarit,
    ram: Option<u64>,
    vram: Option<u64>,
}

#[tauri::command]
pub async fn ia_gabarit(app: AppHandle, ia: State<'_, Ia>, fichier: String) -> Result<Memoire, String> {
    ia.cle()?;
    let r = racine(&app)?;
    let chemin = modeles::chemin(&r, Genre::Texte, &fichier)?;
    let vram = vram(&ia, &r).await?;
    let (gabarit, ram) = tauri::async_runtime::spawn_blocking(move || (gabarit::lire_fichier(&chemin), materiel::ram())).await.map_err(|e| e.to_string())?;
    Ok(Memoire { gabarit: gabarit?, ram, vram: Some(vram).filter(|v| *v > 0) })
}

#[tauri::command]
pub async fn ia_hf_fichiers(app: AppHandle, ia: State<'_, Ia>, genre: Genre, depot: String) -> Result<Vec<modeles::FichierHf>, String> {
    ia.cle()?;
    modeles::depot_valide(&depot)?;
    let json = json(&format!("{}/api/models/{depot}?blobs=true", modeles::HF)).await?;
    let mut fichiers = modeles::lire_fichiers(genre, &json);
    if genre == Genre::Texte {
        let r = racine(&app)?;
        let arch = materiel::architecture(&json).map(str::to_string);
        let vram = vram(&ia, &r).await?;
        let (reconnue, ram) = tauri::async_runtime::spawn_blocking(move || {
            let reconnue = arch.zip(materiel::bibliotheque(&r)).and_then(|(a, b)| fs::read(b).ok().map(|d| materiel::architecture_reconnue(&d, &a)));
            (reconnue, materiel::ram())
        })
        .await
        .map_err(|e| e.to_string())?;
        for f in fichiers.iter_mut().filter(|f| !f.projecteur) {
            f.avis = materiel::avis(f.taille, reconnue, ram.map(|ram| materiel::Materiel { ram, vram }));
        }
    }
    Ok(fichiers)
}

#[tauri::command]
pub async fn ia_hf_telecharger(app: AppHandle, ia: State<'_, Ia>, genre: Genre, depot: String, chemin: String, id: Option<String>, canal: Channel<Avancement>) -> Result<String, String> {
    ia.cle()?;
    modeles::depot_valide(&depot)?;
    let fichier = modeles::nom_local(&depot, &chemin);
    let cible = modeles::chemin(&racine(&app)?, genre, &fichier)?;
    if cible.exists() {
        return Ok(fichier);
    }
    fs::create_dir_all(cible.parent().ok_or("dossier des modèles introuvable")?).map_err(|e| e.to_string())?;
    let id = id.unwrap_or_else(|| format!("hf-{fichier}"));
    let annule = ia.annulation(&id);
    let resultat = telecharger_fichier(&modeles::url_fichier(&depot, &chemin), &cible, &annule, |a| drop(canal.send(a))).await;
    ia.terminer(&id);
    if annule.load(Ordering::Acquire) && ia.cle().is_ok() {
        oublier_partiel(&cible);
    }
    resultat.map(|_| fichier)
}

#[tauri::command]
pub fn ia_hf_abandonner(app: AppHandle, ia: State<'_, Ia>, genre: Genre, depot: String, chemins: Vec<String>) -> Result<(), String> {
    ia.cle()?;
    modeles::depot_valide(&depot)?;
    let r = racine(&app)?;
    let cibles = chemins.iter().map(|c| modeles::chemin(&r, genre, &modeles::nom_local(&depot, c))).collect::<Result<Vec<_>, _>>()?;
    abandonner(&cibles);
    Ok(())
}

fn abandonner(cibles: &[PathBuf]) {
    let incomplet = cibles.iter().any(|c| !c.exists());
    for c in cibles {
        oublier_partiel(c);
        if incomplet {
            let _ = fs::remove_file(c);
        }
    }
}

async fn attendre(serveur: &mut Serveur, chemin: &str) -> Result<(), String> {
    let client = client()?;
    let debut = Instant::now();
    loop {
        serveur.vivant()?;
        if let Ok(r) = client.get(serveur.url(chemin)).bearer_auth(&serveur.cle).send().await {
            if r.status().is_success() {
                return Ok(());
            }
        }
        if moteur::delai_depasse(debut) {
            return Err("le moteur ne répond pas".into());
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
}

async fn demarrer(app: &AppHandle, ia: &Ia, config: Config) -> Result<(String, String), String> {
    let r = racine(app)?;
    let genre = config.genre;
    let mut verrou = ia.serveur(genre).lock().await;
    if let Some(s) = verrou.as_mut() {
        if s.config == config && s.vivant().is_ok() {
            return Ok((s.url(""), s.cle.clone()));
        }
    }
    *verrou = None;
    #[cfg(not(target_os = "android"))]
    if let Ok(mut s) = ia.strata.try_lock() {
        *s = None;
    }
    let autre = if genre == Genre::Texte { Genre::Images } else { Genre::Texte };
    if let Ok(mut s) = ia.serveur(autre).try_lock() {
        *s = None;
    }
    let exe = moteur::executable_actif(&r, genre).ok_or("moteur indisponible sur cette plateforme")?;
    if !exe.is_file() {
        return Err("moteur non installé".into());
    }
    let journal = r.join("moteurs").join(format!("{genre:?}.log").to_lowercase());
    let mut s = Serveur::lancer(&exe, config, journal)?;
    attendre(&mut s, if genre == Genre::Texte { "/health" } else { "/v1/models" }).await?;
    let acces = (s.url(""), s.cle.clone());
    *verrou = Some(s);
    Ok(acces)
}

#[derive(Deserialize)]
pub struct Discussion {
    id: String,
    modele: String,
    projecteur: Option<String>,
    contexte: Option<u32>,
    #[serde(default)]
    options: moteur::OptionsTexte,
    corps: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    conversation: Option<String>,
}

#[tauri::command]
pub async fn ia_discuter(app: AppHandle, ia: State<'_, Ia>, requete: Discussion, canal: Channel<Morceau>) -> Result<(), String> {
    let cle_coffre = ia.cle()?;
    requete.options.valider()?;
    if let Some(c) = &requete.conversation {
        cache::nom(c)?;
    }
    let r = racine(&app)?;
    #[cfg(not(target_os = "android"))]
    if requete.modele.starts_with(strata::PREFIXE) {
        let annule = ia.annulation(&requete.id);
        let resultat = async {
            let (url, cle) = demarrer_strata(&r, &ia, &requete.modele, requete.contexte, &annule, None).await?;
            diffuser(&url, &cle, requete.corps, &annule, &canal, false).await
        }
        .await;
        ia.terminer(&requete.id);
        return resultat;
    }
    let modele = modeles::chemin(&r, Genre::Texte, &requete.modele)?;
    let projecteur = requete.projecteur.as_deref().map(|p| modeles::chemin(&r, Genre::Texte, p)).transpose()?;
    let annule = ia.annulation(&requete.id);
    #[cfg(target_os = "android")]
    let resultat = discuter_local(&r, &ia, cle_coffre, requete.conversation, modele, projecteur, requete.contexte, requete.corps, annule, canal).await;
    #[cfg(not(target_os = "android"))]
    let resultat = async {
        let mut place = ia.emplacement.clone().lock_owned().await;
        let emplacements = dossier_emplacements(&r);
        fs::create_dir_all(&emplacements).map_err(|e| e.to_string())?;
        let config = Config { genre: Genre::Texte, modele, projecteur, contexte: requete.contexte, options: requete.options, emplacements: Some(emplacements), ..Config::default() };
        let signature = signature_texte(&config);
        let (url, cle) = demarrer(&app, &ia, config).await?;
        let pid = ia.texte.lock().await.as_ref().map(Serveur::pid);
        if let (Some(conversation), Some(pid)) = (&requete.conversation, pid) {
            if !place.as_ref().is_some_and(|e| e.conversation == *conversation && e.pid == pid && e.depuis.elapsed() < INACTIVITE) {
                let _ = restaurer(&r, cle_coffre.clone(), conversation, &signature, &url, &cle).await;
            }
        }
        *place = requete.conversation.zip(pid).map(|(conversation, pid)| Emplacement { conversation, pid, depuis: Instant::now() });
        let mut corps = requete.corps;
        corps.insert("id_slot".into(), 0.into());
        diffuser(&url, &cle, corps, &annule, &canal, true).await?;
        tauri::async_runtime::spawn(async move {
            if let Some(e) = place.as_mut() {
                let _ = sauver(&r, cle_coffre, &e.conversation, &signature, &url, &cle).await;
                e.depuis = Instant::now();
            }
        });
        Ok(())
    }
    .await;
    ia.terminer(&requete.id);
    resultat
}

#[cfg(not(target_os = "android"))]
fn signature_texte(c: &Config) -> String {
    let o = &c.options;
    format!("{}|{:?}|{:?}|{:?}|{:?}|{}", c.modele.display(), c.projecteur, o.flash, o.cache_k, o.cache_v, o.supplementaires)
}

#[cfg(not(target_os = "android"))]
async fn action_emplacement(url: &str, cle: &str, action: &str, fichier: &str) -> Result<(), String> {
    let reponse = client()?
        .post(format!("{url}/slots/0?action={action}"))
        .bearer_auth(cle)
        .header("content-type", "application/json")
        .body(serde_json::json!({ "filename": fichier }).to_string())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if reponse.status().is_success() {
        Ok(())
    } else {
        Err(reponse.text().await.unwrap_or_default())
    }
}

#[cfg(not(target_os = "android"))]
async fn restaurer(r: &Path, cle_coffre: Cle, conversation: &str, signature: &str, url: &str, cle: &str) -> Result<(), String> {
    let fichier = format!("{}.bin", moteur::jeton()?);
    let chemin = dossier_emplacements(r).join(&fichier);
    let (dossier, conversation, signature, c) = (r.to_path_buf(), conversation.to_owned(), signature.to_owned(), chemin.clone());
    let ecrit = tauri::async_runtime::spawn_blocking(move || cache::lire(&dossier, &cle_coffre, &conversation, &signature).is_some_and(|etat| fs::write(&c, etat).is_ok())).await.map_err(|e| e.to_string())?;
    if !ecrit {
        let _ = fs::remove_file(&chemin);
        return Ok(());
    }
    let resultat = action_emplacement(url, cle, "restore", &fichier).await;
    let _ = fs::remove_file(&chemin);
    resultat
}

#[cfg(not(target_os = "android"))]
async fn sauver(r: &Path, cle_coffre: Cle, conversation: &str, signature: &str, url: &str, cle: &str) -> Result<(), String> {
    let fichier = format!("{}.bin", moteur::jeton()?);
    let chemin = dossier_emplacements(r).join(&fichier);
    let resultat = action_emplacement(url, cle, "save", &fichier).await;
    let (dossier, conversation, signature) = (r.to_path_buf(), conversation.to_owned(), signature.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let etat = fs::read(&chemin);
        let _ = fs::remove_file(&chemin);
        resultat?;
        cache::ecrire(&dossier, &cle_coffre, &conversation, &signature, &etat.map_err(|e| e.to_string())?)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "android")]
#[allow(clippy::too_many_arguments)]
async fn discuter_local(
    r: &Path,
    ia: &Ia,
    cle_coffre: Cle,
    conversation: Option<String>,
    modele: PathBuf,
    projecteur: Option<PathBuf>,
    contexte: Option<u32>,
    corps: serde_json::Map<String, serde_json::Value>,
    annule: Arc<AtomicBool>,
    canal: Channel<Morceau>,
) -> Result<(), String> {
    let p = moteur::paquet(Genre::Texte).ok_or("moteur indisponible sur cette plateforme")?;
    if !moteur::installe(r, Genre::Texte) {
        return Err("moteur non installé".into());
    }
    let dossier = moteur::executable(r, p).parent().map(Path::to_path_buf).ok_or("moteur introuvable")?;
    let config = bibliotheque::Config { modele, projecteur, contexte: contexte.unwrap_or(4096) };
    let corps = serde_json::Value::Object(corps);
    let local = ia.local.clone();
    let (r, sauvegarde) = (r.to_path_buf(), local.clone());
    let resultat = tauri::async_runtime::spawn_blocking(move || {
        let mut verrou = local.lock().unwrap_or_else(|e| e.into_inner());
        if verrou.as_ref().map_or(true, |m| m.config != config) {
            *verrou = None;
            *verrou = Some(bibliotheque::Moteur::charger(&dossier, config)?);
        }
        let m = verrou.as_mut().ok_or("moteur absent")?;
        if let Some(c) = conversation.as_deref().filter(|c| m.conversation.as_deref() != Some(*c)) {
            if let Some(etat) = cache::lire(&r, &cle_coffre, c, &m.signature()) {
                m.importer(&etat);
            }
        }
        m.conversation = conversation;
        m.generer(&corps, &annule, |x| canal.send(x).map_err(|e| e.to_string())).map(|()| (r, cle_coffre, m.conversation.clone()))
    })
    .await
    .map_err(|e| e.to_string())?;
    let (r, cle_coffre, conversation) = resultat?;
    if let Some(c) = conversation {
        tauri::async_runtime::spawn_blocking(move || {
            let verrou = sauvegarde.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(m) = verrou.as_ref().filter(|m| m.conversation.as_deref() == Some(c.as_str())) {
                if let Some(etat) = m.exporter() {
                    let _ = cache::ecrire(&r, &cle_coffre, &c, &m.signature(), &etat);
                }
            }
        });
    }
    Ok(())
}

#[cfg(not(target_os = "android"))]
async fn diffuser(url: &str, cle: &str, mut corps: serde_json::Map<String, serde_json::Value>, annule: &AtomicBool, canal: &Channel<Morceau>, llama: bool) -> Result<(), String> {
    corps.insert("stream".into(), true.into());
    let mut reponse = client()?
        .post(format!("{url}/v1/chat/completions"))
        .bearer_auth(cle)
        .header("content-type", "application/json")
        .body(serde_json::to_vec(&corps).map_err(|e| e.to_string())?)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !reponse.status().is_success() {
        let texte = reponse.text().await.unwrap_or_default();
        let message = serde_json::from_str::<serde_json::Value>(&texte).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_owned)).unwrap_or(texte);
        return Err(format!("le moteur refuse la demande : {message}"));
    }
    let mut tampon = String::new();
    while let Some(octets) = reponse.chunk().await.map_err(|e| e.to_string())? {
        if moteur::arrete(annule) {
            break;
        }
        for mut m in moteur::lire_evenements(&mut tampon, &String::from_utf8_lossy(&octets)) {
            if m.genre == "erreur" {
                return Err(m.texte);
            }
            if m.genre == "stats" {
                m.texte = avec_contexte(&m.texte, if llama { contexte_serveur(url, cle).await } else { None });
            }
            canal.send(m).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(not(target_os = "android"))]
async fn demarrer_strata(r: &Path, ia: &Ia, id: &str, contexte: Option<u32>, annule: &Arc<AtomicBool>, journal: Option<Channel<String>>) -> Result<(String, String), String> {
    let m = strata::trouver(r, id)?;
    if !strata::installe(r) {
        return Err("Strata n’est pas installé : installe-le depuis les Paramètres de l’espace IA.".into());
    }
    if journal.is_none() && !strata::prepare(r, &m) {
        return Err(format!("{} n’est pas encore préparé : prépare-le depuis la page Modèles de l’espace IA.", m.nom));
    }
    let mut actif = ia.strata.lock().await;
    if let Some(a) = actif.as_ref().filter(|a| a.id == id && a.contexte == contexte) {
        return Ok((a.url.clone(), a.cle.clone()));
    }
    *actif = None;
    *ia.texte.lock().await = None;
    *ia.images.lock().await = None;
    *ia.routeur.lock().await = None;
    let (port, cle) = (moteur::port_libre()?, moteur::jeton()?);
    let (racine, cle_lancement, annule, lance) = (r.to_path_buf(), cle.clone(), annule.clone(), m.clone());
    tauri::async_runtime::spawn_blocking(move || {
        strata::lancer(&racine, &lance, port, &cle_lancement, contexte, &annule, |l| {
            if let Some(j) = &journal {
                let _ = j.send(l);
            }
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    let url = format!("http://127.0.0.1:{port}");
    *actif = Some(StrataActif { id: id.into(), contexte, url: url.clone(), cle: cle.clone(), racine: r.to_path_buf() });
    let client = client()?;
    let debut = Instant::now();
    while !client.get(format!("{url}/health")).bearer_auth(&cle).send().await.is_ok_and(|r| r.status().is_success()) {
        if debut.elapsed() > Duration::from_secs(120) {
            *actif = None;
            return Err("Strata ne répond pas".into());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    strata::marquer_prepare(r, &m)?;
    Ok((url, cle))
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn ia_strata_installer(app: AppHandle, ia: State<'_, Ia>, canal: Channel<Avancement>) -> Result<(), String> {
    ia.cle()?;
    let p = strata::CONTROLE.as_ref().ok_or("Strata indisponible sur cette plateforme")?;
    let id = format!("moteur-{}", p.dossier);
    let annule = ia.annulation(&id);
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
    ia.terminer(&id);
    resultat?;
    let r = racine(&app)?;
    tauri::async_runtime::spawn_blocking(move || moteur::installer_archive(&r, p, &archive)).await.map_err(|e| e.to_string())?
}

#[cfg(not(target_os = "android"))]
#[derive(Serialize)]
pub struct ChoixStrata {
    id: String,
    #[serde(flatten)]
    modele: strata::ModeleStrata,
    prepare: bool,
    actif: bool,
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn ia_strata_modeles(app: AppHandle, ia: State<'_, Ia>) -> Result<Vec<ChoixStrata>, String> {
    ia.cle()?;
    let r = racine(&app)?;
    let actif = ia.strata.lock().await.as_ref().map(|a| a.id.clone());
    let mut liste = match strata::catalogue_garde(&r) {
        l if l.is_empty() => {
            let racine = r.clone();
            tauri::async_runtime::spawn_blocking(move || strata::catalogue(&racine)).await.map_err(|e| e.to_string())??
        }
        l => l,
    };
    liste.extend(strata::prepares(&r).into_iter().filter(|p| !liste.iter().any(|m| m.id() == p.id())).collect::<Vec<_>>());
    Ok(liste.into_iter().map(|m| ChoixStrata { id: m.id(), prepare: strata::prepare(&r, &m), actif: actif.as_deref() == Some(&m.id()), modele: m }).collect())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn ia_strata_catalogue(app: AppHandle, ia: State<'_, Ia>) -> Result<(), String> {
    ia.cle()?;
    let r = racine(&app)?;
    tauri::async_runtime::spawn_blocking(move || strata::catalogue(&r)).await.map_err(|e| e.to_string())?.map(|_| ())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn ia_strata_preparer(app: AppHandle, ia: State<'_, Ia>, id: String, canal: Channel<String>) -> Result<(), String> {
    ia.cle()?;
    let r = racine(&app)?;
    let annule = ia.annulation(&id);
    let resultat = demarrer_strata(&r, &ia, &id, None, &annule, Some(canal)).await;
    ia.terminer(&id);
    resultat.map(|_| ())
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn ia_strata_arreter(ia: State<'_, Ia>) -> Result<(), String> {
    *ia.strata.lock().await = None;
    Ok(())
}

#[cfg(not(target_os = "android"))]
async fn contexte_serveur(url: &str, cle: &str) -> Option<u64> {
    let props: serde_json::Value = client().ok()?.get(format!("{url}/props")).bearer_auth(cle).send().await.ok()?.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok())?;
    props["default_generation_settings"]["n_ctx"].as_u64()
}

#[cfg(not(target_os = "android"))]
fn avec_contexte(stats: &str, contexte: Option<u64>) -> String {
    let mut v: serde_json::Value = serde_json::from_str(stats).unwrap_or_default();
    v["contexte"] = contexte.into();
    v.to_string()
}

#[derive(Deserialize)]
pub struct Generation {
    id: String,
    modele: String,
    invite: String,
    negatif: String,
    largeur: u32,
    hauteur: u32,
    etapes: u32,
    guidage: f32,
    graine: i64,
    vae: Option<String>,
    encodeur: Option<String>,
    vision: Option<String>,
    echantillonneur: Option<String>,
    planificateur: Option<String>,
    #[serde(default)]
    sources: Vec<String>,
    force: Option<f32>,
    #[serde(default)]
    loras: Vec<LoraDemande>,
    #[serde(default)]
    edition: bool,
}

#[derive(Deserialize)]
pub struct LoraDemande {
    fichier: String,
    poids: f32,
}

const LORAS_MAX: usize = 8;

fn avec_loras(r: &Path, invite: &str, loras: &[LoraDemande]) -> Result<String, String> {
    if loras.len() > LORAS_MAX {
        return Err(format!("{LORAS_MAX} LoRAs au plus"));
    }
    let mut sortie = invite.to_string();
    for l in loras {
        if !modeles::chemin(r, Genre::Loras, &l.fichier)?.is_file() || !(-4.0..=4.0).contains(&l.poids) {
            return Err(format!("LoRA introuvable ou poids hors limites : {}", l.fichier));
        }
        let nom = Path::new(&l.fichier).file_stem().and_then(|n| n.to_str()).ok_or("nom de LoRA illisible")?;
        sortie.push_str(&format!(" <lora:{nom}:{}>", l.poids));
    }
    Ok(sortie)
}

const SOURCES_MAX: usize = 4;

fn corps_sources(corps: &mut serde_json::Value, sources: &[&str], edition: bool, force: Option<f32>) -> &'static str {
    match sources.split_first() {
        None => "txt2img",
        Some(_) if edition => {
            corps["extra_images"] = serde_json::json!(sources);
            "txt2img"
        }
        Some((premiere, autres)) => {
            corps["init_images"] = serde_json::json!([premiere]);
            corps["extra_images"] = serde_json::json!(autres);
            corps["denoising_strength"] = force.unwrap_or(0.6).into();
            "img2img"
        }
    }
}
const TAILLE_MAX_SOURCE: usize = 32 * 1024 * 1024;

fn base64_source(source: &str) -> Result<&str, String> {
    let donnees = source.split_once(";base64,").map_or(source, |(_, d)| d);
    if donnees.len() > TAILLE_MAX_SOURCE || STANDARD.decode(donnees).is_err() {
        return Err("image source illisible ou trop grande".into());
    }
    Ok(donnees)
}

const ECHANTILLONNEURS: [&str; 6] = ["euler", "euler a", "heun", "dpm++ 2m", "dpm++ 2m sde", "res multistep"];
const PLANIFICATEURS: [&str; 5] = ["karras", "exponential", "simple", "sgm_uniform", "discrete"];

#[derive(Serialize, Clone)]
pub struct Progression {
    part: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    etape: Option<&'static str>,
}

#[tauri::command]
pub async fn ia_generer(app: AppHandle, ia: State<'_, Ia>, requete: Generation, canal: Channel<Progression>) -> Result<String, String> {
    let cle = ia.cle()?;
    let r = racine(&app)?;
    if !(64..=2048).contains(&requete.largeur) || !(64..=2048).contains(&requete.hauteur) || !(1..=150).contains(&requete.etapes) {
        return Err("dimensions ou nombre d’étapes hors limites".into());
    }
    if requete.echantillonneur.as_deref().is_some_and(|e| !ECHANTILLONNEURS.contains(&e)) || requete.planificateur.as_deref().is_some_and(|p| !PLANIFICATEURS.contains(&p)) {
        return Err("échantillonneur ou planificateur inconnu".into());
    }
    if requete.sources.len() > SOURCES_MAX || requete.force.is_some_and(|f| !(0.0..=1.0).contains(&f)) {
        return Err(format!("{SOURCES_MAX} images sources au plus, force entre 0 et 1"));
    }
    let sources = requete.sources.iter().map(|s| base64_source(s)).collect::<Result<Vec<_>, _>>()?;
    let invite = avec_loras(&r, &requete.invite, &requete.loras)?;
    let dossier_loras = modeles::dossier(&r, Genre::Loras);
    fs::create_dir_all(&dossier_loras).map_err(|e| e.to_string())?;
    let modele = modeles::chemin(&r, Genre::Images, &requete.modele)?;
    let composant = |f: &Option<String>| f.as_deref().filter(|f| !f.is_empty()).map(|f| modeles::chemin(&r, Genre::Images, f)).transpose();
    let (vae, encodeur, vision) = (composant(&requete.vae)?, composant(&requete.encodeur)?, composant(&requete.vision)?);
    let annule = ia.annulation(&requete.id);
    let resultat = async {
        let (url, jeton) = demarrer(&app, &ia, Config { genre: Genre::Images, modele, vae, encodeur, vision, loras: Some(dossier_loras), ..Config::default() }).await?;
        let client = client()?;
        let mut corps = serde_json::json!({
            "prompt": invite, "negative_prompt": requete.negatif, "width": requete.largeur, "height": requete.hauteur,
            "steps": requete.etapes, "cfg_scale": requete.guidage, "seed": requete.graine, "batch_size": 1, "id_task": requete.id,
        });
        if let Some(e) = &requete.echantillonneur {
            corps["sampler_name"] = e.as_str().into();
        }
        if let Some(p) = &requete.planificateur {
            corps["scheduler"] = p.as_str().into();
        }
        let chemin = corps_sources(&mut corps, &sources, requete.edition, requete.force);
        let envoi = client.post(format!("{url}/sdapi/v1/{chemin}")).bearer_auth(&jeton).header("content-type", "application/json").body(corps.to_string()).send();
        tokio::pin!(envoi);
        let reponse = loop {
            tokio::select! {
                r = &mut envoi => break r.map_err(|e| e.to_string())?,
                _ = tokio::time::sleep(Duration::from_millis(800)) => {
                    if moteur::arrete(&annule) {
                        return Err(crate::telechargements::ANNULE.to_string());
                    }
                    let suivi = client.get(format!("{url}/sdapi/v1/progress?skip_current_image=true&id_task={}", requete.id)).bearer_auth(&jeton).send().await;
                    if let Ok(s) = suivi {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&s.bytes().await.unwrap_or_default()) {
                            let _ = canal.send(Progression { part: v["progress"].as_f64().unwrap_or(0.0), etape: None });
                        }
                    }
                }
            }
        };
        let statut = reponse.status();
        let v: serde_json::Value = serde_json::from_slice(&reponse.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if !statut.is_success() {
            return Err(format!("le moteur refuse la demande : {}", v["error"].as_str().or(v["message"].as_str()).unwrap_or(statut.as_str())));
        }
        let png = STANDARD.decode(v["images"][0].as_str().ok_or("aucune image produite")?).map_err(|e| e.to_string())?;
        let nom = format!("image-{}", moteur::jeton()?.get(..16).unwrap_or_default());
        coffre::ecrire(&r, &cle, &nom, &png)?;
        Ok(nom)
    }
    .await;
    ia.terminer(&requete.id);
    resultat
}

#[derive(Deserialize)]
pub struct DemandeVideo {
    id: String,
    modele: String,
    bruit: Option<String>,
    vae: String,
    t5xxl: String,
    invite: String,
    negatif: String,
    largeur: u32,
    hauteur: u32,
    images: u32,
    ips: u32,
    etapes: u32,
    guidage: f32,
    decalage: Option<f32>,
    graine: i64,
    source: Option<String>,
    #[serde(default)]
    methode: Option<String>,
    #[serde(default)]
    sigmas: Vec<f32>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct VideoCreee {
    nom: String,
    format: String,
    images: u64,
    ips: u64,
}

impl DemandeVideo {
    fn valider(&self) -> Result<(), String> {
        let cote = |n: u32| (128..=1920).contains(&n) && n % 16 == 0;
        if !cote(self.largeur) || !cote(self.hauteur) {
            return Err("dimensions hors limites (128 à 1920, multiples de 16)".into());
        }
        if !(1..=241).contains(&self.images) || !(1..=60).contains(&self.ips) || !(1..=100).contains(&self.etapes) {
            return Err("nombre d’images, cadence ou étapes hors limites".into());
        }
        if !(0.0..=30.0).contains(&self.guidage) || self.decalage.is_some_and(|d| !(0.0..=20.0).contains(&d)) {
            return Err("guidage ou décalage hors limites".into());
        }
        if self.methode.as_deref().is_some_and(|m| m != "euler" && m != "lcm") {
            return Err("méthode d’échantillonnage inconnue".into());
        }
        let decroissants = self.sigmas.windows(2).all(|p| p[0] >= p[1]);
        if !self.sigmas.is_empty() && (self.sigmas.len() != self.etapes as usize + 1 || !decroissants || self.sigmas.iter().any(|s| !(0.0..=1.0).contains(s))) {
            return Err("sigmas invalides (une de plus que les étapes, décroissants, entre 0 et 1)".into());
        }
        Ok(())
    }

    fn corps(&self, source: Option<&str>) -> serde_json::Value {
        let mut echantillonnage = serde_json::json!({ "sample_method": self.methode.as_deref().unwrap_or("euler"), "sample_steps": self.etapes, "guidance": { "txt_cfg": self.guidage } });
        if let Some(d) = self.decalage.filter(|_| self.sigmas.is_empty()) {
            echantillonnage["flow_shift"] = d.into();
        }
        if !self.sigmas.is_empty() {
            echantillonnage["custom_sigmas"] = serde_json::json!(self.sigmas);
        }
        serde_json::json!({
            "prompt": self.invite, "negative_prompt": self.negatif, "width": self.largeur, "height": self.hauteur, "seed": self.graine,
            "video_frames": self.images, "fps": self.ips, "init_image": source, "sample_params": echantillonnage,
            "vae_tiling_params": { "enabled": true }, "output_format": "webm", "output_compression": 90,
        })
    }
}

fn etape_video(stage: &str) -> &'static str {
    match stage {
        "queued" | "waiting" | "preparing" => "preparation",
        "conditioning" | "vae_encode" => "lecture",
        "sampling" => "generation",
        "vae_decode" | "audio_decode" | "upscaling" => "decodage",
        _ => "encodage",
    }
}

fn lire_travail(v: &serde_json::Value) -> Result<Option<VideoBrute>, String> {
    match v["status"].as_str() {
        Some("completed") => {
            let r = &v["result"];
            let donnees = STANDARD.decode(r["b64_json"].as_str().ok_or("aucune vidéo produite")?).map_err(|e| e.to_string())?;
            let format = r["mime_type"].as_str().filter(|m| m.starts_with("video/") || *m == "image/webp").ok_or("format de vidéo inattendu")?;
            Ok(Some(VideoBrute { donnees, format: format.into(), images: r["frame_count"].as_u64().unwrap_or(0), ips: r["fps"].as_u64().unwrap_or(0) }))
        }
        Some("failed") | Some("cancelled") => Err(format!("le moteur n’a pas produit la vidéo : {}", v["error"]["message"].as_str().unwrap_or("erreur inconnue"))),
        _ => Ok(None),
    }
}

struct VideoBrute {
    donnees: Vec<u8>,
    format: String,
    images: u64,
    ips: u64,
}

#[tauri::command]
pub async fn ia_video(app: AppHandle, ia: State<'_, Ia>, requete: DemandeVideo, canal: Channel<Progression>) -> Result<VideoCreee, String> {
    let cle = ia.cle()?;
    let r = racine(&app)?;
    requete.valider()?;
    let source = requete.source.as_deref().filter(|s| !s.is_empty()).map(base64_source).transpose()?;
    let fichier = |f: &str| modeles::chemin(&r, Genre::Videos, f);
    let config = Config {
        genre: Genre::Videos,
        modele: fichier(&requete.modele)?,
        bruit: requete.bruit.as_deref().filter(|f| !f.is_empty()).map(fichier).transpose()?,
        vae: Some(fichier(&requete.vae)?),
        t5xxl: Some(fichier(&requete.t5xxl)?),
        ..Config::default()
    };
    let annule = ia.annulation(&requete.id);
    let resultat = async {
        let (url, jeton) = demarrer(&app, &ia, config).await?;
        let client = client()?;
        let envoi = client.post(format!("{url}/sdcpp/v1/vid_gen")).bearer_auth(&jeton).header("content-type", "application/json").body(requete.corps(source).to_string()).send().await.map_err(|e| e.to_string())?;
        let statut = envoi.status();
        let v: serde_json::Value = serde_json::from_slice(&envoi.bytes().await.map_err(|e| e.to_string())?).unwrap_or_default();
        let travail = v["id"].as_str().filter(|t| statut.is_success() && t.bytes().all(|o| o.is_ascii_alphanumeric() || o == b'_' || o == b'-')).ok_or_else(|| format!("le moteur refuse la demande : {}", v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or(statut.as_str())))?.to_string();
        let suivi = format!("{url}/sdcpp/v1/jobs/{travail}");
        let video = loop {
            tokio::time::sleep(Duration::from_millis(800)).await;
            if moteur::arrete(&annule) {
                let _ = client.post(format!("{suivi}/cancel")).bearer_auth(&jeton).send().await;
                return Err(crate::telechargements::ANNULE.to_string());
            }
            if let Some(s) = ia.serveur(Genre::Videos).lock().await.as_mut() {
                s.vivant()?;
            }
            let Ok(reponse) = client.get(&suivi).bearer_auth(&jeton).send().await else { continue };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&reponse.bytes().await.unwrap_or_default()) else { continue };
            if let Some(video) = lire_travail(&v)? {
                break video;
            }
            let p = &v["progress"];
            let part = match (p["completed"].as_f64(), p["total"].as_f64()) {
                (Some(c), Some(t)) if t > 0.0 => (c / t).clamp(0.0, 1.0),
                _ => 0.0,
            };
            let _ = canal.send(Progression { part, etape: Some(etape_video(p["stage"].as_str().unwrap_or(""))) });
        };
        let nom = format!("video-{}", moteur::jeton()?.get(..16).unwrap_or_default());
        coffre::ecrire(&r, &cle, &nom, &video.donnees)?;
        Ok(VideoCreee { nom, format: video.format, images: video.images, ips: video.ips })
    }
    .await;
    ia.terminer(&requete.id);
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modele_d_edition_recoit_les_images_en_reference() {
        let mut c = serde_json::json!({});
        assert_eq!(corps_sources(&mut c, &["a", "b"], true, None), "txt2img");
        assert_eq!(c, serde_json::json!({ "extra_images": ["a", "b"] }));
        let mut c = serde_json::json!({});
        assert_eq!(corps_sources(&mut c, &["a", "b"], false, Some(0.4)), "img2img");
        assert_eq!(c, serde_json::json!({ "init_images": ["a"], "extra_images": ["b"], "denoising_strength": 0.4f32 }));
        assert_eq!(corps_sources(&mut serde_json::json!({}), &[], true, None), "txt2img");
    }

    fn demande_video() -> DemandeVideo {
        DemandeVideo {
            id: "a".into(),
            modele: "m.gguf".into(),
            bruit: None,
            vae: "v.safetensors".into(),
            t5xxl: "t.gguf".into(),
            invite: "un loup court dans la neige".into(),
            negatif: String::new(),
            largeur: 1280,
            hauteur: 704,
            images: 121,
            ips: 24,
            etapes: 20,
            guidage: 5.0,
            decalage: Some(5.0),
            graine: -1,
            source: None,
            methode: None,
            sigmas: Vec::new(),
        }
    }

    #[test]
    fn demande_de_video_validee_et_traduite() {
        let d = demande_video();
        assert!(d.valider().is_ok());
        let c = d.corps(Some("aGk="));
        assert_eq!(c["video_frames"], 121);
        assert_eq!(c["init_image"], "aGk=");
        assert_eq!(c["sample_params"], serde_json::json!({ "sample_method": "euler", "sample_steps": 20, "flow_shift": 5.0, "guidance": { "txt_cfg": 5.0 } }));
        assert_eq!(c["output_format"], "webm");
        assert!(d.corps(None)["init_image"].is_null());
        assert!(DemandeVideo { largeur: 1000, ..demande_video() }.valider().is_err());
        assert!(DemandeVideo { images: 500, ..demande_video() }.valider().is_err());
        assert!(DemandeVideo { etapes: 101, ..demande_video() }.valider().is_err());
        assert!(DemandeVideo { decalage: Some(-1.0), ..demande_video() }.valider().is_err());
    }

    #[test]
    fn video_rapide_avec_sigmas() {
        let rapide = DemandeVideo { methode: Some("lcm".into()), sigmas: vec![1.0, 0.757, 0.522, 0.0], etapes: 3, guidage: 1.0, ..demande_video() };
        assert!(rapide.valider().is_ok());
        assert_eq!(rapide.corps(None)["sample_params"], serde_json::json!({ "sample_method": "lcm", "sample_steps": 3, "custom_sigmas": [1.0, 0.757f32, 0.522f32, 0.0], "guidance": { "txt_cfg": 1.0 } }));
        assert!(DemandeVideo { etapes: 4, ..rapide }.valider().is_err());
        assert!(DemandeVideo { sigmas: vec![0.5, 0.8, 0.2, 0.0], etapes: 3, ..demande_video() }.valider().is_err());
        assert!(DemandeVideo { methode: Some("dpm".into()), ..demande_video() }.valider().is_err());
    }

    #[test]
    fn travail_video_lu() {
        assert!(lire_travail(&serde_json::json!({ "status": "generating" })).unwrap().is_none());
        let fini = lire_travail(&serde_json::json!({ "status": "completed", "result": { "b64_json": "aGk=", "mime_type": "video/webm", "fps": 24, "frame_count": 121 } })).unwrap().unwrap();
        assert_eq!((fini.donnees.as_slice(), fini.format.as_str(), fini.images, fini.ips), (&b"hi"[..], "video/webm", 121, 24));
        assert!(lire_travail(&serde_json::json!({ "status": "completed", "result": { "b64_json": "aGk=", "mime_type": "text/html" } })).is_err());
        let echec = lire_travail(&serde_json::json!({ "status": "failed", "error": { "message": "mémoire insuffisante" } })).err().unwrap();
        assert!(echec.contains("mémoire insuffisante"));
        assert_eq!(etape_video("sampling"), "generation");
        assert_eq!(etape_video("vae_decode"), "decodage");
    }

    #[test]
    fn loras_ajoutees_a_la_description() {
        let r = std::env::temp_dir().join(format!("estompe-loras-{}", std::process::id()));
        fs::create_dir_all(modeles::dossier(&r, Genre::Loras)).unwrap();
        fs::write(modeles::dossier(&r, Genre::Loras).join("o__d--style.safetensors"), b"l").unwrap();
        let l = |fichier: &str, poids| LoraDemande { fichier: fichier.into(), poids };
        assert_eq!(avec_loras(&r, "un loup", &[l("o__d--style.safetensors", 0.8)]).unwrap(), "un loup <lora:o__d--style:0.8>");
        assert!(avec_loras(&r, "x", &[l("absent.safetensors", 1.0)]).is_err());
        assert!(avec_loras(&r, "x", &[l("o__d--style.safetensors", 9.0)]).is_err());
        assert!(avec_loras(&r, "x", &[l("../o__d--style.safetensors", 1.0)]).is_err());
        fs::remove_dir_all(&r).unwrap();
    }

    fn dossier_test(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ia-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn servir(reponses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::Read;
        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.gguf", ecoute.local_addr().unwrap());
        let fil = std::thread::spawn(move || {
            reponses
                .into_iter()
                .map(|r| {
                    let (mut s, _) = ecoute.accept().unwrap();
                    let (mut demande, mut o) = (Vec::new(), [0u8; 1]);
                    while !demande.ends_with(b"\r\n\r\n") && s.read(&mut o).unwrap() == 1 {
                        demande.push(o[0]);
                    }
                    s.write_all(r.as_bytes()).unwrap();
                    String::from_utf8(demande).unwrap().to_ascii_lowercase()
                })
                .collect()
        });
        (url, fil)
    }

    #[test]
    fn un_telechargement_coupe_reprend_ou_il_en_etait() {
        let cible = dossier_test("reprise").join("m.gguf");
        let (url, fil) = servir(vec![
            "HTTP/1.1 200 OK\r\netag: \"a\"\r\ncontent-length: 10\r\nconnection: close\r\n\r\nabcd".into(),
            "HTTP/1.1 206 Partial Content\r\ncontent-length: 6\r\nconnection: close\r\n\r\nefghij".into(),
        ]);
        let recu = Mutex::new(Vec::new());
        let lancer = || tauri::async_runtime::block_on(telecharger_fichier(&url, &cible, &AtomicBool::new(false), |a| recu.lock().unwrap().push((a.recu, a.total))));
        assert!(lancer().is_err());
        assert_eq!(fs::read(cible.with_extension("partiel")).unwrap(), b"abcd");
        lancer().unwrap();
        assert_eq!(fs::read(&cible).unwrap(), b"abcdefghij");
        assert_eq!(recu.lock().unwrap().last(), Some(&(10, Some(10))));
        assert!(!cible.with_extension("partiel").exists() && !cible.with_extension("etag").exists());
        let demandes = fil.join().unwrap();
        assert!(!demandes[0].contains("range:"));
        assert!(demandes[1].contains("range: bytes=4-") && demandes[1].contains("if-range: \"a\""));
    }

    #[test]
    fn un_fichier_change_en_ligne_repart_de_zero() {
        let cible = dossier_test("change").join("m.gguf");
        fs::write(cible.with_extension("partiel"), "vieux").unwrap();
        fs::write(cible.with_extension("etag"), "\"a\"").unwrap();
        let (url, fil) = servir(vec!["HTTP/1.1 200 OK\r\netag: \"b\"\r\ncontent-length: 3\r\nconnection: close\r\n\r\nnew".into()]);
        tauri::async_runtime::block_on(telecharger_fichier(&url, &cible, &AtomicBool::new(false), |_| ())).unwrap();
        fil.join().unwrap();
        assert_eq!(fs::read(&cible).unwrap(), b"new");
    }

    #[test]
    fn abandonner_efface_les_parties_d_un_modele_incomplet_seulement() {
        let d = dossier_test("abandon");
        let (a, b) = (d.join("m-1.gguf"), d.join("m-2.gguf"));
        fs::write(&a, "1").unwrap();
        fs::write(b.with_extension("partiel"), "2").unwrap();
        abandonner(&[a.clone(), b.clone()]);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
        fs::write(&a, "1").unwrap();
        abandonner(std::slice::from_ref(&a));
        assert!(a.exists());
    }
}
