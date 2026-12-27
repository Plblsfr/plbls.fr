use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::null,
    sync::{Arc, OnceLock},
};

use libloading::Library;

use crate::{LANGUE, TAUX};

#[cfg(windows)]
pub const BIBLIOTHEQUES: [&str; 2] = ["onnxruntime.dll", "sherpa-onnx-c-api.dll"];
#[cfg(not(windows))]
pub const BIBLIOTHEQUES: [&str; 2] = ["libonnxruntime.so", "libsherpa-onnx-c-api.so"];

pub const MODELE: [&str; 4] = [
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
];

type Texte = *const c_char;
type Reconnaisseur = *const c_void;
type FluxC = *const c_void;

#[repr(C)]
struct ConfigModele {
    encodeur: Texte,
    decodeur: Texte,
    jointure: Texte,
    paraformer: [Texte; 2],
    zipformer2_ctc: Texte,
    jetons: Texte,
    fils: i32,
    fournisseur: Texte,
    debug: i32,
    genre: Texte,
    unite: Texte,
    vocabulaire_bpe: Texte,
    jetons_memoire: Texte,
    jetons_memoire_taille: i32,
    nemo_ctc: Texte,
    t_one_ctc: Texte,
    kaldi: Texte,
}

#[repr(C)]
struct Config {
    taux: i32,
    dimension: i32,
    modele: ConfigModele,
    methode: Texte,
    chemins_max: i32,
    fin_de_phrase: i32,
    regle1: f32,
    regle2: f32,
    regle3: f32,
    mots: Texte,
    mots_poids: f32,
    graphe_ctc: Texte,
    graphe_ctc_max: i32,
    regles_fst: Texte,
    regles_far: Texte,
    penalite: f32,
    mots_memoire: Texte,
    mots_memoire_taille: i32,
    homophones: [Texte; 3],
}

struct Api {
    creer: unsafe extern "C" fn(*const Config) -> Reconnaisseur,
    detruire: unsafe extern "C" fn(Reconnaisseur),
    creer_flux: unsafe extern "C" fn(Reconnaisseur) -> FluxC,
    detruire_flux: unsafe extern "C" fn(FluxC),
    option: unsafe extern "C" fn(FluxC, Texte, Texte),
    recevoir: unsafe extern "C" fn(FluxC, i32, *const f32, i32),
    terminer: unsafe extern "C" fn(FluxC),
    pret: unsafe extern "C" fn(Reconnaisseur, FluxC) -> i32,
    decoder: unsafe extern "C" fn(Reconnaisseur, FluxC),
    resultat: unsafe extern "C" fn(Reconnaisseur, FluxC) -> Texte,
    liberer_resultat: unsafe extern "C" fn(Texte),
    _bibliotheques: Vec<Library>,
}

#[cfg(unix)]
unsafe fn ouvrir(chemin: &Path) -> Result<Library, libloading::Error> {
    use libloading::os::unix;
    unsafe { unix::Library::open(Some(chemin), unix::RTLD_NOW | unix::RTLD_GLOBAL) }
        .map(Library::from)
}

#[cfg(not(unix))]
unsafe fn ouvrir(chemin: &Path) -> Result<Library, libloading::Error> {
    unsafe { Library::new(chemin) }
}

unsafe fn symbole<T: Copy>(bibliotheque: &Library, nom: &CStr) -> Result<T, String> {
    unsafe { bibliotheque.get::<T>(nom.to_bytes_with_nul()) }
        .map(|s| *s)
        .map_err(|_| format!("fonction {} absente du moteur", nom.to_string_lossy()))
}

impl Api {
    unsafe fn charger(dossier: &Path) -> Result<Self, String> {
        let mut bibliotheques = Vec::new();
        for nom in BIBLIOTHEQUES {
            let chemin = dossier.join(nom);
            bibliotheques.push(
                unsafe { ouvrir(&chemin) }
                    .map_err(|e| format!("chargement de {} impossible : {e}", chemin.display()))?,
            );
        }
        let c = &bibliotheques[1];
        unsafe {
            Ok(Self {
                creer: symbole(c, c"SherpaOnnxCreateOnlineRecognizer")?,
                detruire: symbole(c, c"SherpaOnnxDestroyOnlineRecognizer")?,
                creer_flux: symbole(c, c"SherpaOnnxCreateOnlineStream")?,
                detruire_flux: symbole(c, c"SherpaOnnxDestroyOnlineStream")?,
                option: symbole(c, c"SherpaOnnxOnlineStreamSetOption")?,
                recevoir: symbole(c, c"SherpaOnnxOnlineStreamAcceptWaveform")?,
                terminer: symbole(c, c"SherpaOnnxOnlineStreamInputFinished")?,
                pret: symbole(c, c"SherpaOnnxIsOnlineStreamReady")?,
                decoder: symbole(c, c"SherpaOnnxDecodeOnlineStream")?,
                resultat: symbole(c, c"SherpaOnnxGetOnlineStreamResultAsJson")?,
                liberer_resultat: symbole(c, c"SherpaOnnxDestroyOnlineStreamResultJson")?,
                _bibliotheques: bibliotheques,
            })
        }
    }
}

static API: OnceLock<Api> = OnceLock::new();

fn api(dossier: &Path) -> Result<&'static Api, String> {
    if let Some(a) = API.get() {
        return Ok(a);
    }
    let a = unsafe { Api::charger(dossier) }?;
    Ok(API.get_or_init(|| a))
}

fn chaine(texte: &str) -> Result<CString, String> {
    CString::new(texte).map_err(|e| e.to_string())
}

pub struct Moteur {
    api: &'static Api,
    reconnaisseur: Reconnaisseur,
}

unsafe impl Send for Moteur {}
unsafe impl Sync for Moteur {}

impl Drop for Moteur {
    fn drop(&mut self) {
        unsafe { (self.api.detruire)(self.reconnaisseur) }
    }
}

impl Moteur {
    pub fn charger(bibliotheques: &Path, modele: &Path, fils: i32) -> Result<Arc<Self>, String> {
        if let Some(absent) = MODELE.iter().find(|f| !modele.join(f).is_file()) {
            return Err(format!("fichier {absent} du modèle absent"));
        }
        let api = api(bibliotheques)?;
        let mut fichiers = Vec::with_capacity(MODELE.len());
        for f in MODELE {
            fichiers.push(chaine(&modele.join(f).to_string_lossy())?);
        }
        let config = Config {
            taux: TAUX as i32,
            dimension: 80,
            modele: ConfigModele {
                encodeur: fichiers[0].as_ptr(),
                decodeur: fichiers[1].as_ptr(),
                jointure: fichiers[2].as_ptr(),
                paraformer: [null(); 2],
                zipformer2_ctc: null(),
                jetons: fichiers[3].as_ptr(),
                fils,
                fournisseur: c"cpu".as_ptr(),
                debug: 0,
                genre: null(),
                unite: null(),
                vocabulaire_bpe: null(),
                jetons_memoire: null(),
                jetons_memoire_taille: 0,
                nemo_ctc: null(),
                t_one_ctc: null(),
                kaldi: null(),
            },
            methode: c"greedy_search".as_ptr(),
            chemins_max: 0,
            fin_de_phrase: 0,
            regle1: 0.0,
            regle2: 0.0,
            regle3: 0.0,
            mots: null(),
            mots_poids: 0.0,
            graphe_ctc: null(),
            graphe_ctc_max: 0,
            regles_fst: null(),
            regles_far: null(),
            penalite: 0.0,
            mots_memoire: null(),
            mots_memoire_taille: 0,
            homophones: [null(); 3],
        };
        let reconnaisseur = unsafe { (api.creer)(&config) };
        if reconnaisseur.is_null() {
            return Err("le modèle de dictée est illisible".into());
        }
        Ok(Arc::new(Self { api, reconnaisseur }))
    }

    pub fn commencer(self: &Arc<Self>) -> Flux {
        let flux = unsafe { (self.api.creer_flux)(self.reconnaisseur) };
        unsafe { (self.api.option)(flux, c"language".as_ptr(), LANGUE.as_ptr()) };
        Flux {
            moteur: self.clone(),
            flux,
        }
    }
}

pub struct Flux {
    moteur: Arc<Moteur>,
    flux: FluxC,
}

unsafe impl Send for Flux {}

impl Drop for Flux {
    fn drop(&mut self) {
        unsafe { (self.moteur.api.detruire_flux)(self.flux) }
    }
}

impl Flux {
    pub fn ajouter(&mut self, son: &[f32]) -> String {
        self.recevoir(son);
        self.texte()
    }

    pub fn terminer(mut self) -> String {
        self.recevoir(&[0.0; TAUX]);
        unsafe { (self.moteur.api.terminer)(self.flux) };
        self.texte()
    }

    fn recevoir(&mut self, son: &[f32]) {
        unsafe {
            (self.moteur.api.recevoir)(self.flux, TAUX as i32, son.as_ptr(), son.len() as i32)
        }
    }

    fn texte(&mut self) -> String {
        let (api, reconnaisseur) = (self.moteur.api, self.moteur.reconnaisseur);
        unsafe {
            while (api.pret)(reconnaisseur, self.flux) != 0 {
                (api.decoder)(reconnaisseur, self.flux);
            }
            let brut = (api.resultat)(reconnaisseur, self.flux);
            if brut.is_null() {
                return String::new();
            }
            let texte = lire_texte(CStr::from_ptr(brut).to_bytes());
            (api.liberer_resultat)(brut);
            texte
        }
    }
}

fn lire_texte(json: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v["text"].as_str().map(|t| t.trim().to_string()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disposition_de_la_config_c() {
        assert_eq!(size_of::<ConfigModele>(), 144);
        assert_eq!(size_of::<Config>(), 280);
        assert_eq!(std::mem::offset_of!(Config, methode), 152);
        assert_eq!(std::mem::offset_of!(Config, homophones), 256);
    }

    #[test]
    fn texte_du_resultat() {
        assert_eq!(
            lire_texte(br#"{"text":" Bonjour. ","tokens":[]}"#),
            "Bonjour."
        );
        assert_eq!(lire_texte(b"rien"), "");
    }

    #[test]
    fn modele_absent_refuse() {
        let vide = std::env::temp_dir().join("dictee-modele-absent");
        assert!(Moteur::charger(&vide, &vide, 1).is_err_and(|e| e.contains("encoder")));
    }
}
