use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Graphics::Capture::GraphicsCaptureItem;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dxgi::IDXGIAdapter1;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use super::capture::{self, Capture};
use super::encodeur::{self, Destination, Encodeur, Envoi, Parametres};
use super::gpu::{Appareil, Convertisseur};
use super::materiel::{self, texte};
use crate::debuglog;
use crate::replay::cadence::{encodeur_muet, Entree};
use crate::replay::direct::{dimensions, Rythme};
use crate::replay::garde::Garde;
use crate::replay::types::Codec;

const SOURCE: &str = "natif/partage";
const ATTENTE_ENCODEUR: Duration = Duration::from_secs(2);
const BILAN: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub enum Cible {
    Fenetre(isize),
    Ecran(isize),
}

pub struct Reglage {
    pub cible: Cible,
    pub ips: u32,
    pub hauteur_max: u32,
    pub debit_kbps: u32,
    pub journaux: Option<PathBuf>,
    pub version: String,
}

pub type Envoyer = Box<dyn FnMut(&[u8], i64, bool, (u32, u32)) -> bool + Send>;
pub type Demandes = Box<dyn FnMut() -> (bool, Option<u32>) + Send>;
pub type Fin = Box<dyn FnOnce(String) + Send>;

pub struct Diffusion {
    arret: Arc<AtomicBool>,
    reveil: SyncSender<()>,
    fil: Option<JoinHandle<()>>,
    pub description: String,
}

impl Drop for Diffusion {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        let _ = self.reveil.try_send(());
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

struct Signaux {
    reveil: SyncSender<()>,
    images: Arc<AtomicU64>,
    change: Arc<AtomicBool>,
    panne: Arc<Mutex<Option<String>>>,
}

struct Chaine {
    capture: Capture,
    convertisseur: Convertisseur,
    encodeur: Option<Encodeur>,
    termine: Receiver<()>,
    arret: Arc<AtomicBool>,
    taille: (u32, u32),
    entree: Entree,
    garde: Arc<Garde>,
}

impl Drop for Chaine {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        drop(self.encodeur.take());
        let _ = self.termine.recv_timeout(ATTENTE_ENCODEUR);
        if self.entree == Entree::Amf {
            self.garde.relacher();
        }
    }
}

struct Contexte {
    appareil: Appareil,
    adaptateur: IDXGIAdapter1,
    element: GraphicsCaptureItem,
    blanc: Option<f32>,
    cote_max: u32,
    amf: bool,
    garde: Arc<Garde>,
    envoyer: Arc<Mutex<Envoyer>>,
    ips: u32,
    hauteur_max: u32,
    debit_kbps: u32,
}

impl Contexte {
    fn ouvrir(&self, entree: Entree, s: &Signaux) -> Result<Chaine, String> {
        let (reveil, images) = (s.reveil.clone(), s.images.clone());
        let (change, reveil_change) = (s.change.clone(), s.reveil.clone());
        let arrivee = move || {
            images.fetch_add(1, Ordering::Relaxed);
            let _ = reveil.try_send(());
        };
        let changee = move || {
            change.store(true, Ordering::Relaxed);
            let _ = reveil_change.try_send(());
        };
        let capture = Capture::demarrer(&self.appareil, &self.element, true, self.blanc.is_some(), changee, arrivee)?;
        let taille = dimensions(capture.taille, self.hauteur_max, self.cote_max);
        let parametres = Parametres { codec: Codec::H264, largeur: taille.0, hauteur: taille.1, ips: self.ips, debit_kbps: self.debit_kbps, base: 0, temps_reel: true };
        let mut entree = if entree == Entree::Amf && !self.amf { Entree::Reserve } else { entree };
        loop {
            let convertisseur = Convertisseur::creer(&self.appareil, capture.taille, taille, self.ips, self.blanc, entree)?;
            let arret = Arc::new(AtomicBool::new(false));
            let envoyer = self.envoyer.clone();
            let flux: encodeur::Flux = Box::new(move |donnees, pts, cle| envoyer.lock().map(|mut e| e(donnees, pts, cle, taille)).unwrap_or(false));
            let (panne, reveil) = (s.panne.clone(), s.reveil.clone());
            let echec = move |e: String| {
                if let Ok(mut p) = panne.lock() {
                    *p = Some(e);
                }
                let _ = reveil.try_send(());
            };
            if entree == Entree::Amf {
                self.garde.debut();
            }
            match encodeur::demarrer(&self.appareil, &self.adaptateur, parametres, Destination::Flux(flux), arret.clone(), entree, echec) {
                Ok((encodeur, termine)) => {
                    debuglog::log("info", SOURCE, &format!(
                        "chaîne matérielle : encodeur {}, H.264 {}x{} à {} i/s (source {}x{}), {} kbit/s, entrée « {} »",
                        encodeur.nom, taille.0, taille.1, self.ips, capture.taille.0, capture.taille.1, self.debit_kbps, entree.nom()
                    ));
                    return Ok(Chaine { capture, convertisseur, encodeur: Some(encodeur), termine, arret, taille, entree, garde: self.garde.clone() });
                }
                Err(e) if entree == Entree::Amf => {
                    debuglog::log("info", SOURCE, &format!("AMF indisponible ({e}) : encodeur Media Foundation"));
                    self.garde.relacher();
                    entree = Entree::Reserve;
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn ecran(n: isize) -> HMONITOR {
    HMONITOR(n as *mut _)
}

fn ouverte(cible: Cible) -> bool {
    match cible {
        Cible::Fenetre(f) => unsafe { IsWindow(Some(HWND(f as *mut _))).as_bool() },
        Cible::Ecran(_) => true,
    }
}

pub fn demarrer(reglage: Reglage, envoyer: Envoyer, demandes: Demandes, fin: Fin) -> Result<Diffusion, String> {
    materiel::initialiser()?;
    let garde = Arc::new(Garde::charger(reglage.journaux.clone(), &reglage.version));
    let gpu = materiel::gpu(garde.permis())?;
    let h264 = gpu.h264.clone().ok_or("aucun encodeur H.264 matériel")?;
    let (element, blanc) = match reglage.cible {
        Cible::Fenetre(f) => (capture::element(f)?, materiel::blanc_hdr(f)),
        Cible::Ecran(e) => (capture::element_ecran(ecran(e))?, materiel::blanc_hdr_ecran(ecran(e))),
    };
    let appareil = Appareil::creer(&gpu.adaptateur)?;
    let contexte = Contexte {
        appareil,
        adaptateur: gpu.adaptateur.clone(),
        element,
        blanc,
        cote_max: h264.largeur_max.min(h264.hauteur_max),
        amf: gpu.amf.h264.is_some(),
        garde,
        envoyer: Arc::new(Mutex::new(envoyer)),
        ips: reglage.ips.clamp(1, 240),
        hauteur_max: reglage.hauteur_max,
        debit_kbps: reglage.debit_kbps.max(100),
    };
    let (reveil, attente) = sync_channel(1);
    let signaux = Signaux { reveil: reveil.clone(), images: Arc::default(), change: Arc::default(), panne: Arc::default() };
    let chaine = contexte.ouvrir(Entree::Amf, &signaux)?;
    let description = format!("{} (carte {}), H.264 {}x{}", chaine.encodeur.as_ref().map_or("", |e| e.nom.as_str()), gpu.nom, chaine.taille.0, chaine.taille.1);
    let arret = Arc::new(AtomicBool::new(false));
    let (drapeau, cible) = (arret.clone(), reglage.cible);
    let fil = Envoi((contexte, chaine));
    let fil = std::thread::spawn(move || {
        let _ = materiel::initialiser();
        let (contexte, chaine) = fil.prendre();
        let mut boucle = Boucle { contexte, chaine: Some(chaine), signaux, attente, arret: drapeau, demandes, cible };
        if let Err(e) = boucle.tourner() {
            debuglog::log("error", SOURCE, &format!("chaîne matérielle arrêtée : {e}"));
            fin(e);
        }
    });
    Ok(Diffusion { arret, reveil, fil: Some(fil), description })
}

struct Boucle {
    contexte: Contexte,
    chaine: Option<Chaine>,
    signaux: Signaux,
    attente: Receiver<()>,
    arret: Arc<AtomicBool>,
    demandes: Demandes,
    cible: Cible,
}

impl Boucle {
    fn rouvrir(&mut self, entree: Entree) -> Result<(), String> {
        self.chaine = None;
        self.chaine = Some(self.contexte.ouvrir(entree, &self.signaux)?);
        Ok(())
    }

    fn tourner(&mut self) -> Result<(), String> {
        let horloge = Instant::now();
        let ips = self.contexte.ips;
        let duree = 10_000_000 / ips as i64;
        let mut rythme = Rythme::nouveau(ips, horloge);
        let (mut vues, mut emises, mut premiere, mut validee) = (u64::MAX, 0u64, None, false);
        let (mut perdues, mut refus, mut releve, mut verifiee) = (0u64, None::<String>, (Instant::now(), 0u64, 0u64), Instant::now());
        while !self.arret.load(Ordering::Relaxed) {
            let Some(chaine) = self.chaine.as_ref() else { return Err("chaîne absente".into()) };
            let Some(encodeur) = chaine.encodeur.as_ref() else { return Err("encodeur absent".into()) };
            let (cle, debit) = (self.demandes)();
            if cle {
                encodeur.commande.demander_cle();
            }
            if let Some(kbps) = debit {
                encodeur.commande.regler_debit(kbps.min(self.contexte.debit_kbps));
            }
            let encodees = encodeur.encodees.load(Ordering::Relaxed);
            if encodees > 0 && !validee {
                validee = true;
                if chaine.entree == Entree::Amf {
                    chaine.garde.valider();
                }
            }
            let panne = self.signaux.panne.lock().ok().and_then(|mut p| p.take());
            let muet = encodeur_muet(ips, premiere, emises, encodees);
            if panne.is_some() || muet {
                let (entree, raison) = (chaine.entree, panne.unwrap_or_else(|| "aucune image encodée en 2 s".into()));
                match entree.suivante().filter(|_| encodees == 0) {
                    Some(suivante) => {
                        debuglog::log("warn", SOURCE, &format!("entrée « {} » écartée ({raison}) : nouvel essai avec « {} »", entree.nom(), suivante.nom()));
                        self.rouvrir(suivante)?;
                        (premiere, emises, validee, vues) = (None, 0, false, u64::MAX);
                        continue;
                    }
                    None => return Err(raison),
                }
            }
            if self.signaux.change.swap(false, Ordering::Relaxed) {
                debuglog::log("info", SOURCE, "taille de la source changée : chaîne rouverte");
                self.rouvrir(chaine.entree)?;
                (premiere, emises, validee, vues) = (None, 0, false, u64::MAX);
                continue;
            }
            if verifiee.elapsed() >= Duration::from_secs(1) {
                verifiee = Instant::now();
                if !ouverte(self.cible) {
                    return Err("la fenêtre partagée a été fermée".into());
                }
            }
            let t = Instant::now();
            let images = self.signaux.images.load(Ordering::Relaxed);
            let attendue = encodeur.commande.cle_demandee();
            if rythme.decider(t, images != vues, attendue) {
                if let Some(image) = chaine.capture.derniere() {
                    vues = images;
                    let pts = (t.duration_since(horloge).as_nanos() / 100) as i64;
                    let converti = chaine.convertisseur.convertir(&self.contexte.appareil, &image.texture).and_then(|e| unsafe {
                        e.SetSampleTime(pts)?;
                        e.SetSampleDuration(duree)?;
                        Ok(e)
                    });
                    match converti.map(|e| encodeur.envoyer(e)) {
                        Ok(Ok(true)) => {
                            chaine.convertisseur.envoyee();
                            emises += 1;
                            premiere.get_or_insert(emises);
                        }
                        Ok(Ok(false)) => perdues += 1,
                        Ok(Err(())) => return Err("l'encodeur matériel s'est arrêté".into()),
                        Err(e) => {
                            perdues += 1;
                            refus = Some(texte(e));
                        }
                    }
                }
            }
            if releve.0.elapsed() >= BILAN {
                let s = releve.0.elapsed().as_secs_f64();
                let detail = refus.take().map_or(String::new(), |e| format!(" (conversion : {e})"));
                debuglog::log("info", SOURCE, &format!(
                    "mesures : {:.0} i/s envoyées à l'encodeur, {:.0} i/s encodées, {perdues} perdue(s){detail}, sortie {}x{}",
                    emises.saturating_sub(releve.1) as f64 / s, encodees.saturating_sub(releve.2) as f64 / s, chaine.taille.0, chaine.taille.1
                ));
                (releve, perdues) = ((Instant::now(), emises, encodees), 0);
            }
            let attente = rythme.attente(Instant::now(), self.signaux.images.load(Ordering::Relaxed) != vues, encodeur.commande.cle_demandee());
            let _ = self.attente.recv_timeout(attente);
        }
        Ok(())
    }
}
