#![cfg_attr(not(all(windows, feature = "dictee")), allow(dead_code))]

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

pub const EVENEMENT: &str = "dictee";

#[derive(Default)]
pub struct Dictee {
    actif: Mutex<Option<Arc<AtomicBool>>>,
    suivant: AtomicU64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Evenement {
    #[serde(rename = "type")]
    pub genre: &'static str,
    pub texte: String,
    pub session: u64,
}

impl Evenement {
    pub fn partiel(texte: String) -> Self {
        Self { genre: "partiel", texte, session: 0 }
    }
    pub fn final_(texte: String) -> Self {
        Self { genre: "final", texte, session: 0 }
    }
    pub fn fin(erreur: &str) -> Self {
        Self { genre: "fin", texte: erreur.to_owned(), session: 0 }
    }
}

pub fn code_langue(langue: &str) -> Option<&'static str> {
    match langue.to_ascii_lowercase().as_str() {
        "fr-fr" | "fr" => Some("40C"),
        "fr-ca" => Some("C0C"),
        "fr-be" => Some("80C"),
        "fr-ch" => Some("100C"),
        "en-us" | "en" => Some("409"),
        "en-gb" => Some("809"),
        "de-de" | "de" => Some("407"),
        "es-es" | "es" => Some("C0A"),
        "it-it" | "it" => Some("410"),
        _ => None,
    }
}

pub fn critere(langue: &str) -> Option<String> {
    code_langue(langue).map(|c| format!("Language={c}"))
}

pub fn nettoyer(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[tauri::command]
pub async fn dictee_disponible(langue: String) -> bool {
    let Some(c) = critere(&langue) else { return false };
    std::thread::spawn(move || sapi::disponible(&c)).join().unwrap_or(false)
}

#[tauri::command]
pub async fn dictee_demarrer(app: AppHandle, etat: State<'_, Dictee>, langue: String) -> Result<u64, String> {
    let c = critere(&langue).ok_or_else(|| "Cette langue n’est pas prise en charge par la dictée.".to_owned())?;
    let session = etat.suivant.fetch_add(1, Ordering::SeqCst) + 1;
    let mut garde = etat.actif.lock().map_err(|_| "La dictée est indisponible.".to_owned())?;
    if let Some(ancien) = garde.take() {
        ancien.store(false, Ordering::SeqCst);
    }
    let actif = Arc::new(AtomicBool::new(true));
    *garde = Some(actif.clone());
    let (pret, attente) = std::sync::mpsc::channel();
    let emetteur = app.clone();
    std::thread::spawn(move || {
        let envoyer = |e: Evenement| {
            let _ = emetteur.emit(EVENEMENT, Evenement { session, ..e });
        };
        sapi::ecouter(&c, &actif, pret, &envoyer);
    });
    match attente.recv() {
        Ok(Ok(())) => Ok(session),
        Ok(Err(e)) => {
            garde.take();
            Err(e)
        }
        Err(_) => {
            garde.take();
            Err("La dictée n’a pas démarré.".to_owned())
        }
    }
}

#[tauri::command]
pub fn dictee_arreter(etat: State<'_, Dictee>) {
    if let Ok(mut garde) = etat.actif.lock() {
        if let Some(actif) = garde.take() {
            actif.store(false, Ordering::SeqCst);
        }
    }
}

#[cfg(all(windows, feature = "dictee"))]
mod sapi {
    use super::{nettoyer, Evenement};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use windows::core::{Interface, HSTRING, IUnknown, PCWSTR, PWSTR};
    use windows::Win32::Media::Speech::{
        IEnumSpObjectTokens, ISpObjectToken, ISpObjectTokenCategory, ISpRecoContext, ISpRecoGrammar, ISpRecoResult, ISpRecognizer, SpInprocRecognizer, SpObjectToken,
        SpObjectTokenCategory, SPCAT_AUDIOIN, SPCAT_RECOGNIZERS, SPET_LPARAM_IS_OBJECT, SPET_LPARAM_IS_POINTER, SPET_LPARAM_IS_STRING, SPET_LPARAM_IS_TOKEN, SPEI_HYPOTHESIS,
        SPEI_RECOGNITION, SPEI_RESERVED1, SPEI_RESERVED2, SPEVENT, SPLO_STATIC, SPRST_ACTIVE, SPRST_INACTIVE, SPRS_ACTIVE, SPRS_INACTIVE,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};

    const TOUT: u32 = u32::MAX;

    struct Com;
    impl Com {
        fn ouvrir() -> Option<Self> {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok().then_some(Com)
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    const fn bit(e: i32) -> u64 {
        1u64 << e
    }

    fn interet() -> u64 {
        bit(SPEI_RECOGNITION.0) | bit(SPEI_HYPOTHESIS.0) | bit(SPEI_RESERVED1.0) | bit(SPEI_RESERVED2.0)
    }

    fn reconnaisseur(critere: &str) -> windows::core::Result<Option<ISpObjectToken>> {
        unsafe {
            let categorie: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
            categorie.SetId(SPCAT_RECOGNIZERS, false)?;
            let requis = HSTRING::from(critere);
            let liste: IEnumSpObjectTokens = categorie.EnumTokens(&requis, PCWSTR::null())?;
            let mut jeton: Option<ISpObjectToken> = None;
            let mut lus = 0u32;
            liste.Next(1, &mut jeton, Some(&mut lus))?;
            Ok(if lus == 1 { jeton } else { None })
        }
    }

    fn micro() -> windows::core::Result<ISpObjectToken> {
        unsafe {
            let categorie: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
            categorie.SetId(SPCAT_AUDIOIN, false)?;
            let id = categorie.GetDefaultTokenId()?;
            let jeton: ISpObjectToken = CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL)?;
            let r = jeton.SetId(PCWSTR::null(), PCWSTR(id.0), false);
            CoTaskMemFree(Some(id.0 as *const _));
            r?;
            Ok(jeton)
        }
    }

    pub fn disponible(critere: &str) -> bool {
        let Some(_com) = Com::ouvrir() else { return false };
        matches!(reconnaisseur(critere), Ok(Some(_)))
    }

    struct Session {
        reco: ISpRecognizer,
        contexte: ISpRecoContext,
        grammaire: ISpRecoGrammar,
    }

    fn preparer(critere: &str) -> Result<Session, String> {
        let jeton = reconnaisseur(critere)
            .map_err(|e| format!("La reconnaissance vocale de Windows ne répond pas ({e})."))?
            .ok_or_else(|| "Aucune reconnaissance vocale française n’est installée sur ce PC : ajoute la langue « Français » avec la reconnaissance vocale dans les paramètres de Windows.".to_owned())?;
        unsafe {
            let reco: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL).map_err(|e| format!("Moteur de reconnaissance indisponible ({e})."))?;
            reco.SetRecognizer(&jeton).map_err(|e| format!("Moteur de reconnaissance indisponible ({e})."))?;
            let entree = micro().map_err(|_| "Aucun micro n’est disponible.".to_owned())?;
            reco.SetInput(&entree.cast::<IUnknown>().map_err(|e| e.to_string())?, true).map_err(|_| "Le micro n’est pas disponible.".to_owned())?;
            let contexte = reco.CreateRecoContext().map_err(|e| format!("Moteur de reconnaissance indisponible ({e})."))?;
            contexte.SetNotifyWin32Event().map_err(|e| e.to_string())?;
            contexte.SetInterest(interet(), interet()).map_err(|e| e.to_string())?;
            let grammaire = contexte.CreateGrammar(0).map_err(|e| e.to_string())?;
            grammaire.LoadDictation(PCWSTR::null(), SPLO_STATIC).map_err(|e| format!("La dictée n’est pas disponible pour cette langue ({e})."))?;
            grammaire.SetDictationState(SPRS_ACTIVE).map_err(|e| e.to_string())?;
            reco.SetRecoState(SPRST_ACTIVE).map_err(|_| "Le micro n’est pas disponible.".to_owned())?;
            Ok(Session { reco, contexte, grammaire })
        }
    }

    unsafe fn liberer(ev: &SPEVENT) -> Option<IUnknown> {
        let genre = (ev._bitfield >> 16) & 0xffff;
        let p = ev.lParam.0 as *mut core::ffi::c_void;
        if p.is_null() {
            return None;
        }
        if genre == SPET_LPARAM_IS_OBJECT.0 || genre == SPET_LPARAM_IS_TOKEN.0 {
            return Some(unsafe { IUnknown::from_raw(p) });
        }
        if genre == SPET_LPARAM_IS_POINTER.0 || genre == SPET_LPARAM_IS_STRING.0 {
            unsafe { CoTaskMemFree(Some(p as *const _)) };
        }
        None
    }

    fn texte(objet: &IUnknown) -> Option<String> {
        unsafe {
            let resultat: ISpRecoResult = objet.cast().ok()?;
            let mut t = PWSTR::null();
            resultat.GetText(TOUT, TOUT, true, &mut t, None).ok()?;
            if t.is_null() {
                return None;
            }
            let s = t.to_string().ok();
            CoTaskMemFree(Some(t.0 as *const _));
            s.map(|x| nettoyer(&x)).filter(|x| !x.is_empty())
        }
    }

    pub fn ecouter(critere: &str, actif: &AtomicBool, pret: Sender<Result<(), String>>, envoyer: &dyn Fn(Evenement)) {
        let Some(_com) = Com::ouvrir() else {
            let _ = pret.send(Err("La dictée n’a pas pu démarrer.".to_owned()));
            return;
        };
        let session = match preparer(critere) {
            Ok(s) => s,
            Err(e) => {
                let _ = pret.send(Err(e));
                return;
            }
        };
        let _ = pret.send(Ok(()));
        let mut erreur = String::new();
        while actif.load(Ordering::SeqCst) {
            if let Err(e) = unsafe { session.contexte.WaitForNotifyEvent(200) } {
                erreur = format!("La dictée s’est arrêtée ({e}).");
                break;
            }
            loop {
                let mut ev = SPEVENT::default();
                let mut lus = 0u32;
                if unsafe { session.contexte.GetEvents(1, &mut ev, &mut lus) }.is_err() || lus == 0 {
                    break;
                }
                let id = ev._bitfield & 0xffff;
                let objet = unsafe { liberer(&ev) };
                let Some(t) = objet.as_ref().and_then(texte) else { continue };
                if id == SPEI_HYPOTHESIS.0 {
                    envoyer(Evenement::partiel(t));
                } else if id == SPEI_RECOGNITION.0 {
                    envoyer(Evenement::final_(t));
                }
            }
        }
        unsafe {
            let _ = session.grammaire.SetDictationState(SPRS_INACTIVE);
            let _ = session.reco.SetRecoState(SPRST_INACTIVE);
        }
        drop(session);
        envoyer(Evenement::fin(&erreur));
    }
}

#[cfg(not(all(windows, feature = "dictee")))]
mod sapi {
    use super::Evenement;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::Sender;

    pub fn disponible(_critere: &str) -> bool {
        false
    }

    pub fn ecouter(_critere: &str, _actif: &AtomicBool, pret: Sender<Result<(), String>>, _envoyer: &dyn Fn(Evenement)) {
        let _ = pret.send(Err("La dictée n’est disponible que sur Windows.".to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduit_la_langue_en_critere_sapi() {
        assert_eq!(critere("fr-FR").as_deref(), Some("Language=40C"));
        assert_eq!(critere("FR-ca").as_deref(), Some("Language=C0C"));
        assert_eq!(critere("xx-YY"), None);
    }

    #[test]
    fn nettoie_les_espaces() {
        assert_eq!(nettoyer("  bonjour   à \n tous "), "bonjour à tous");
    }

    #[test]
    fn serialise_les_evenements_pour_la_page() {
        assert_eq!(serde_json::to_value(Evenement::partiel("bon".into())).unwrap(), serde_json::json!({ "type": "partiel", "texte": "bon", "session": 0 }));
        assert_eq!(serde_json::to_value(Evenement::fin("")).unwrap(), serde_json::json!({ "type": "fin", "texte": "", "session": 0 }));
    }

    #[test]
    fn hors_windows_refuse_de_demarrer() {
        if cfg!(all(windows, feature = "dictee")) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        sapi::ecouter("Language=40C", &AtomicBool::new(true), tx, &|_| {});
        assert!(rx.recv().unwrap().is_err());
        assert!(!sapi::disponible("Language=40C"));
    }
}
