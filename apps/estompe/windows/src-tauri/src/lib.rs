mod foreground;
mod jeux;
mod mesures;
mod replay;
mod capture;
#[cfg(target_os = "macos")]
mod capture_mac;
mod cles;
mod capture_fenetre;
#[cfg(all(any(windows, target_os = "macos"), feature = "livekit-native"))]
mod publication;
#[cfg(all(target_os = "macos", feature = "livekit-native"))]
mod screen_mac;
#[cfg(all(target_os = "macos", feature = "livekit-native"))]
mod son_mac;
mod screen_native;
mod telechargements;
#[cfg(all(windows, any(feature = "livekit-native", feature = "instant-replay")))]
mod son_wasapi;
mod toast;
mod video;
mod webview2_options;
mod webview_data;

pub(crate) use estompe_core::{commands::show_main, debuglog};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::WindowEvent;
use std::sync::atomic::{AtomicBool, Ordering};

static MEMOIRE_BASSE: AtomicBool = AtomicBool::new(false);

fn memoire_basse(w: &tauri::Window, bas: bool) {
    use tauri::Manager as _;
    if w.label() != "main" || MEMOIRE_BASSE.swap(bas, Ordering::AcqRel) == bas {
        return;
    }
    if let Some(f) = w.app_handle().get_webview_window("main") {
        webview2_options::niveau_memoire(&f, bas);
    }
}

#[tauri::command]
fn relancer(app: tauri::AppHandle) {
    app.restart();
}

pub fn run() {
    #[cfg(all(feature = "instant-replay", windows))]
    if let Some(code) = replay::essai_encodeur(std::env::args().skip(1)) {
        std::process::exit(code);
    }
    let contexte = tauri::generate_context!();
    let dossier = webview_data::dossier_donnees(&contexte.config().identifier);
    if let Some(dossier) = &dossier {
        webview_data::purger_si_nouvelle_version(dossier, env!("CARGO_PKG_VERSION"));
    }
    webview2_options::appliquer(dossier.as_deref());
    let builder = tauri::Builder::default();
    // Doit être le premier plugin : la seconde instance transmet ses arguments à la première, puis quitte
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        debuglog::log("info", "instance", &format!("second lancement refusé, arguments transmis : {args:?}"));
        show_main(app);
    }));
    let builder = builder
        // Micro : sans réponse explicite, WebView2 refuse silencieusement getUserMedia. La page est notre propre bundle (CSP restrictive).
        .on_permission_request(|_, kind| match kind {
            tauri::webview::PermissionKind::Microphone => tauri::webview::PermissionResponse::Allow,
            _ => tauri::webview::PermissionResponse::Default,
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(estompe_core::commands::OAuth::default())
        .manage(estompe_core::telechargements::Telechargements::default())
        .manage(screen_native::ScreenNative::default())
        .manage(mesures::Mesures::default())
        .manage(replay::Replay::default())
        .manage(estompe_core::dictee::Dictee::default())
        .manage(estompe_core::ia::Ia::default())
        .manage(estompe_core::vision::Vision::default())
        .setup(|#[allow(unused_variables)] app| {
            {
                use tauri::Manager as _;
                if let Ok(dir) = app.path().app_log_dir() {
                    debuglog::init(dir);
                }
                let options = std::env::var(webview2_options::VARIABLE).unwrap_or_else(|_| "défaut de Tauri".into());
                debuglog::log("info", "webview2", &format!("options : {options}"));
            }
            // Raccourci global du push-to-talk : enregistré par le front uniquement en salon vocal et fenêtre hors focus.
            app.handle().plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
            // Les mises à jour ne sont actives que si la configuration de build contient `plugins.updater` (clé publique et adresse).
            if app.config().plugins.0.contains_key("updater") {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            {
                // Icône dans la zone de notification : la fenêtre se masque au lieu de se fermer (vocal et notifications restent
                // actifs) et WebView2 cesse de dessiner tant qu'elle est cachée, donc aucun coût dans un jeu.
                let ouvrir = MenuItem::with_id(app, "ouvrir", "Ouvrir Plbls", true, None::<&str>)?;
                let quitter = MenuItem::with_id(app, "quitter", "Quitter", true, None::<&str>)?;
                TrayIconBuilder::new()
                    .icon(app.default_window_icon().cloned().ok_or("icône absente")?)
                    .tooltip("Plbls")
                    .menu(&Menu::with_items(app, &[&ouvrir, &quitter])?)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, e| match e.id.as_ref() {
                        "ouvrir" => show_main(app),
                        _ => app.exit(0),
                    })
                    .on_tray_icon_event(|tray, e| {
                        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                            show_main(tray.app_handle());
                        }
                    })
                    .build(app)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![relancer, video::video_to_h264, estompe_core::commands::oauth_start, estompe_core::commands::oauth_wait, estompe_core::commands::native_fetch, estompe_core::commands::secret_set, estompe_core::commands::secret_get, estompe_core::commands::secret_delete,
            estompe_core::telechargements::telechargement_lancer, estompe_core::telechargements::telechargement_ecrire, estompe_core::telechargements::telechargement_annuler,
            telechargements::telechargement_destination, telechargements::telechargement_choisir_dossier,
            foreground::foreground_info, capture::capture_sources, capture::capture_thumb, capture::capture_self,
            cles::cle_creer, toast::toast_show, screen_native::screen_native_start, screen_native::screen_native_stop,
            mesures::mesures_demarrer, mesures::mesures_arreter, mesures::mesures_systeme, webview2_options::webview2_options_get, webview2_options::webview2_options_set,
            replay::replay_disponible, replay::replay_options, replay::replay_configurer, replay::replay_etat, replay::replay_sauvegarder, replay::replay_partage,
            replay::replay_clips, replay::replay_renommer, replay::replay_supprimer, replay::replay_ouvrir_dossier, replay::replay_stockage, replay::replay_vers_h264,
            replay::replay_choisir_executable, replay::replay_choisir_dossier, replay::replay_fenetres,
            replay::montage_ouvrir, replay::montage_clip, replay::montage_projets, replay::montage_renommer, replay::montage_supprimer,
            replay::montage_enregistrer, replay::montage_exporter, replay::montage_annuler, replay::montage_exports,
            estompe_core::dictee::dictee_etat, estompe_core::dictee::dictee_installer, estompe_core::dictee::dictee_annuler, estompe_core::dictee::dictee_supprimer,
            estompe_core::dictee::dictee_commencer, estompe_core::dictee::dictee_ajouter, estompe_core::dictee::dictee_terminer, estompe_core::dictee::dictee_abandonner,
            estompe_core::vision::vision_etat, estompe_core::vision::vision_preparer, estompe_core::vision::vision_analyser,
            estompe_core::ia::ia_etat, estompe_core::ia::ia_ressources, estompe_core::ia::ia_gabarit, estompe_core::ia::ia_creer, estompe_core::ia::ia_deverrouiller, estompe_core::ia::ia_verrouiller, estompe_core::ia::ia_effacer,
            estompe_core::ia::ia_lire, estompe_core::ia::ia_ecrire, estompe_core::ia::ia_supprimer, estompe_core::ia::ia_lister,
            estompe_core::ia::ia_moteur_installer, estompe_core::ia::ia_moteur_verifier, estompe_core::ia::ia_moteur_mettre_a_jour, estompe_core::ia::ia_moteur_revenir, estompe_core::ia::ia_annuler, estompe_core::ia::ia_modeles, estompe_core::ia::ia_modele_supprimer, estompe_core::ia::ia_strata_installer, estompe_core::ia::ia_strata_modeles, estompe_core::ia::ia_strata_catalogue, estompe_core::ia::ia_strata_preparer, estompe_core::ia::ia_strata_arreter,
            estompe_core::ia::ia_hf_chercher, estompe_core::ia::ia_web_chercher, estompe_core::ia::ia_hf_fichiers, estompe_core::ia::ia_hf_telecharger, estompe_core::ia::ia_hf_abandonner, estompe_core::ia::ia_discuter, estompe_core::ia::ia_generer, estompe_core::ia::ia_video,
            telechargements::ia_importer,
            estompe_core::ia::atelier::atelier_etat, estompe_core::ia::atelier::atelier_installer, estompe_core::ia::atelier::atelier_modeles, estompe_core::ia::atelier::atelier_ouvrir, estompe_core::ia::atelier::atelier_orchestre_etat, estompe_core::ia::atelier::atelier_envoyer, estompe_core::ia::atelier::atelier_fermer,
            estompe_core::debuglog::debug_set, estompe_core::debuglog::debug_write, estompe_core::debuglog::debug_read, estompe_core::debuglog::debug_clear]);
    // La fenêtre se masque au lieu de se fermer (bureau uniquement : sur mobile, c'est le système qui gère l'app).
    let builder = builder.on_window_event(|w, e| match e {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = w.hide();
            memoire_basse(w, true);
        }
        WindowEvent::Resized(_) => memoire_basse(w, w.is_minimized().unwrap_or(false)),
        WindowEvent::Focused(true) => memoire_basse(w, false),
        _ => {}
    });
    builder
        .build(contexte)
        .expect("erreur au lancement de Plbls")
        .run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                use tauri::Manager as _;
                tauri::async_runtime::block_on(app.state::<estompe_core::ia::Ia>().arreter_moteurs());
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = e {
                show_main(app);
            }
        });
}
