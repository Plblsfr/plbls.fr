pub mod analyse;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

pub struct Modele {
    pub fichier: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub taille: u64,
}

pub const MODELES: [Modele; 3] = [
    Modele {
        fichier: "clip-vit-b32-vision.onnx",
        url: "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/6b7c523703ae26e39be4b03774966f8571c7f523/onnx/vision_model.onnx",
        sha256: "fd6e1402a588279d1723c7534d4bcba5bc0b14b47dfab0e46f8c47b8270d7d40",
        taille: 351_685_709,
    },
    Modele {
        fichier: "yunet-2023mar.onnx",
        url: "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx",
        sha256: "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
        taille: 232_589,
    },
    Modele {
        fichier: "sface-2021dec.onnx",
        url: "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx",
        sha256: "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
        taille: 38_696_353,
    },
];

#[derive(Default)]
pub struct Vision {
    moteurs: Mutex<Option<Arc<analyse::Moteurs>>>,
    preparation: tokio::sync::Mutex<()>,
    progres: Mutex<(u64, Option<String>)>,
}

#[derive(Serialize)]
pub struct Etat {
    pret: bool,
    telecharge: u64,
    total: u64,
    erreur: Option<String>,
}

fn dossier(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("vision"))
}

fn empreinte(chemin: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(chemin).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn presents(d: &Path) -> bool {
    MODELES
        .iter()
        .all(|m| std::fs::metadata(d.join(m.fichier)).is_ok_and(|x| x.len() == m.taille))
}

#[tauri::command]
pub fn vision_etat(app: AppHandle, v: State<'_, Vision>) -> Result<Etat, String> {
    let d = dossier(&app)?;
    let (fait, erreur) = v.progres.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let total = MODELES.iter().map(|m| m.taille).sum();
    Ok(Etat {
        pret: v
            .moteurs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
            || presents(&d),
        telecharge: if presents(&d) { total } else { fait },
        total,
        erreur,
    })
}

async fn preparer(app: &AppHandle, v: &Vision) -> Result<Arc<analyse::Moteurs>, String> {
    if let Some(m) = v.moteurs.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Ok(m);
    }
    let _garde = v.preparation.lock().await;
    if let Some(m) = v.moteurs.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Ok(m);
    }
    let d = dossier(app)?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let client = crate::commands::client()?;
    let mut deja = 0u64;
    for m in &MODELES {
        let chemin = d.join(m.fichier);
        if std::fs::metadata(&chemin).is_ok_and(|x| x.len() == m.taille) {
            deja += m.taille;
            continue;
        }
        let annule = AtomicBool::new(false);
        let base = deja;
        crate::telechargements::telecharger_vers(&client, m.url, &chemin, &annule, |recu, _| {
            v.progres.lock().unwrap_or_else(|e| e.into_inner()).0 = base + recu;
        })
        .await
        .map_err(|e| format!("téléchargement de {} : {e}", m.fichier))?;
        let c = chemin.clone();
        let attendu = m.sha256;
        let ok = tauri::async_runtime::spawn_blocking(move || empreinte(&c))
            .await
            .map_err(|e| e.to_string())??
            == attendu;
        if !ok {
            let _ = std::fs::remove_file(&chemin);
            return Err(format!("{} : empreinte inattendue", m.fichier));
        }
        deja += m.taille;
    }
    let moteurs = tauri::async_runtime::spawn_blocking(move || analyse::Moteurs::charger(&d))
        .await
        .map_err(|e| e.to_string())??;
    let moteurs = Arc::new(moteurs);
    *v.moteurs.lock().unwrap_or_else(|e| e.into_inner()) = Some(moteurs.clone());
    Ok(moteurs)
}

#[tauri::command]
pub async fn vision_preparer(app: AppHandle, v: State<'_, Vision>) -> Result<(), String> {
    let r = preparer(&app, &v).await.map(|_| ());
    v.progres.lock().unwrap_or_else(|e| e.into_inner()).1 = r.as_ref().err().cloned();
    r
}

#[tauri::command]
pub async fn vision_analyser(
    app: AppHandle,
    v: State<'_, Vision>,
    request: tauri::ipc::Request<'_>,
) -> Result<analyse::Resultat, String> {
    let tauri::ipc::InvokeBody::Raw(octets) = request.body() else {
        return Err("image attendue en octets".into());
    };
    let octets = octets.clone();
    let moteurs = preparer(&app, &v).await?;
    tauri::async_runtime::spawn_blocking(move || moteurs.analyser(&octets))
        .await
        .map_err(|e| e.to_string())?
}
