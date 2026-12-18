use std::path::{Path, PathBuf};

use estompe_core::telechargements::{chemin_libre, nom_propre, Destination, Telechargements};
use tauri::{AppHandle, Manager, State};

#[cfg(all(windows, feature = "telechargements"))]
mod dialogue {
    use std::path::PathBuf;

    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};

    unsafe fn montrer(dialogue: &IFileDialog, fenetre: isize) -> windows::core::Result<Option<PathBuf>> {
        match dialogue.Show(Some(HWND(fenetre as *mut _))) {
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            autre => autre?,
        }
        let chemin = dialogue.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let lu = chemin.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(chemin.0 as *const _));
        Ok(lu)
    }

    unsafe fn enregistrer_sous(nom: &str, fenetre: isize) -> windows::core::Result<Option<PathBuf>> {
        let dialogue: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dialogue.SetOptions(dialogue.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)?;
        let extension = nom.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty() && !e.contains(' '));
        let (libelle, motif) = match extension {
            Some(e) => (HSTRING::from(format!("Fichier {}", e.to_uppercase())), HSTRING::from(format!("*.{e}"))),
            None => (HSTRING::from("Tous les fichiers"), HSTRING::from("*.*")),
        };
        let (tous, etoile) = (HSTRING::from("Tous les fichiers"), HSTRING::from("*.*"));
        let filtres = [COMDLG_FILTERSPEC { pszName: PCWSTR(libelle.as_ptr()), pszSpec: PCWSTR(motif.as_ptr()) }, COMDLG_FILTERSPEC { pszName: PCWSTR(tous.as_ptr()), pszSpec: PCWSTR(etoile.as_ptr()) }];
        dialogue.SetFileTypes(if extension.is_some() { &filtres } else { &filtres[..1] })?;
        if let Some(e) = extension {
            dialogue.SetDefaultExtension(&HSTRING::from(e))?;
        }
        dialogue.SetFileName(&HSTRING::from(nom))?;
        montrer(&dialogue.into(), fenetre)
    }

    unsafe fn choisir_dossier(fenetre: isize) -> windows::core::Result<Option<PathBuf>> {
        let dialogue: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialogue.SetOptions(dialogue.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS)?;
        montrer(&dialogue.into(), fenetre)
    }

    unsafe fn ouvrir(libelle: &str, motifs: &str, fenetre: isize) -> windows::core::Result<Option<PathBuf>> {
        let dialogue: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialogue.SetOptions(dialogue.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        let (libelle, motifs) = (HSTRING::from(libelle), HSTRING::from(motifs));
        dialogue.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(libelle.as_ptr()), pszSpec: PCWSTR(motifs.as_ptr()) }])?;
        montrer(&dialogue.into(), fenetre)
    }

    fn sur_un_fil(f: impl FnOnce() -> windows::core::Result<Option<PathBuf>> + Send + 'static) -> Result<Option<PathBuf>, String> {
        let fil = std::thread::spawn(move || unsafe {
            let initialise = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let resultat = f().map_err(|e| e.message().to_string());
            if initialise {
                CoUninitialize();
            }
            resultat
        });
        fil.join().map_err(|_| "fenêtre de sélection interrompue".to_string())?
    }

    pub fn fichier(nom: String, fenetre: isize) -> Result<Option<PathBuf>, String> {
        sur_un_fil(move || unsafe { enregistrer_sous(&nom, fenetre) })
    }

    pub fn dossier(fenetre: isize) -> Result<Option<PathBuf>, String> {
        sur_un_fil(move || unsafe { choisir_dossier(fenetre) })
    }

    pub fn ouvrir_fichier(libelle: &'static str, motifs: &'static str, fenetre: isize) -> Result<Option<PathBuf>, String> {
        sur_un_fil(move || unsafe { ouvrir(libelle, motifs, fenetre) })
    }
}

#[cfg(not(all(windows, feature = "telechargements")))]
mod dialogue {
    use std::path::PathBuf;

    pub fn fichier(_nom: String, _fenetre: isize) -> Result<Option<PathBuf>, String> {
        Err("fenêtre d’enregistrement indisponible sur ce système".into())
    }

    pub fn dossier(_fenetre: isize) -> Result<Option<PathBuf>, String> {
        Err("fenêtre de choix du dossier indisponible sur ce système".into())
    }

    pub fn ouvrir_fichier(_libelle: &'static str, _motifs: &'static str, _fenetre: isize) -> Result<Option<PathBuf>, String> {
        Err("fenêtre de choix du fichier indisponible sur ce système".into())
    }
}

fn fenetre(app: &AppHandle) -> isize {
    #[cfg(windows)]
    {
        app.get_webview_window("main").and_then(|f| f.hwnd().ok()).map_or(0, |h| h.0 as isize)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        0
    }
}

fn dossier_systeme(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().download_dir().map_err(|e| e.to_string())
}

pub fn dossier_effectif(choisi: Option<&str>, systeme: impl FnOnce() -> Result<PathBuf, String>) -> Result<PathBuf, String> {
    match choisi.map(Path::new).filter(|d| d.is_dir()) {
        Some(d) => Ok(d.to_path_buf()),
        None => systeme(),
    }
}

#[tauri::command(async)]
pub fn telechargement_destination(app: AppHandle, state: State<'_, Telechargements>, nom: String, demander: bool, dossier: Option<String>) -> Result<Option<Destination>, String> {
    let nom = nom_propre(&nom);
    let chemin = if demander {
        match dialogue::fichier(nom, fenetre(&app))? {
            Some(c) => c,
            None => return Ok(None),
        }
    } else {
        chemin_libre(&dossier_effectif(dossier.as_deref(), || dossier_systeme(&app))?, &nom)
    };
    Ok(Some(state.reserver(chemin)))
}

#[tauri::command(async)]
pub fn telechargement_choisir_dossier(app: AppHandle) -> Result<Option<String>, String> {
    Ok(dialogue::dossier(fenetre(&app))?.map(|d| d.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn ia_importer(app: AppHandle, ia: State<'_, estompe_core::ia::Ia>, genre: estompe_core::ia::moteur::Genre) -> Result<Option<String>, String> {
    use estompe_core::ia::moteur::Genre;
    let (libelle, motifs) = match genre {
        Genre::Texte => ("Modèle GGUF", "*.gguf"),
        Genre::Images => ("Modèle d’images", "*.safetensors;*.gguf;*.ckpt"),
        Genre::Loras => ("LoRA", "*.safetensors;*.ckpt"),
        Genre::Videos => ("Modèle de vidéos", "*.safetensors;*.gguf"),
    };
    match dialogue::ouvrir_fichier(libelle, motifs, fenetre(&app))? {
        Some(source) => estompe_core::ia::importer(&app, &ia, genre, &source).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dossier_choisi_s_il_existe_sinon_celui_du_systeme() {
        let existant = std::env::temp_dir();
        let systeme = || Ok(PathBuf::from("/telechargements"));
        assert_eq!(dossier_effectif(existant.to_str(), systeme), Ok(existant.clone()));
        assert_eq!(dossier_effectif(Some("/dossier/absent/estompe"), systeme), Ok(PathBuf::from("/telechargements")));
        assert_eq!(dossier_effectif(None, systeme), Ok(PathBuf::from("/telechargements")));
    }
}
