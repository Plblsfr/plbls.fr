#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(estompe_core::commands::OAuth::default())
        .manage(estompe_core::ia::Ia::default())
        .manage(estompe_core::dictee::Dictee::default())
        .manage(estompe_core::vision::Vision::default())
        .setup(|app| {
            use tauri::Manager as _;
            if let Ok(dir) = app.path().app_log_dir() {
                estompe_core::debuglog::init(dir);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            estompe_core::commands::oauth_start, estompe_core::commands::oauth_wait, estompe_core::commands::native_fetch,
            estompe_core::debuglog::debug_set, estompe_core::debuglog::debug_write, estompe_core::debuglog::debug_read, estompe_core::debuglog::debug_clear,
            estompe_core::vision::vision_etat, estompe_core::vision::vision_preparer, estompe_core::vision::vision_analyser,
            estompe_core::dictee::dictee_etat, estompe_core::dictee::dictee_installer, estompe_core::dictee::dictee_annuler, estompe_core::dictee::dictee_supprimer,
            estompe_core::dictee::dictee_commencer, estompe_core::dictee::dictee_ajouter, estompe_core::dictee::dictee_terminer, estompe_core::dictee::dictee_abandonner,
            estompe_core::ia::ia_etat, estompe_core::ia::ia_ressources, estompe_core::ia::ia_gabarit, estompe_core::ia::ia_creer, estompe_core::ia::ia_deverrouiller, estompe_core::ia::ia_verrouiller, estompe_core::ia::ia_effacer,
            estompe_core::ia::ia_lire, estompe_core::ia::ia_ecrire, estompe_core::ia::ia_supprimer, estompe_core::ia::ia_lister,
            estompe_core::ia::ia_moteur_installer, estompe_core::ia::ia_annuler, estompe_core::ia::ia_modeles, estompe_core::ia::ia_modele_supprimer,
            estompe_core::ia::ia_hf_chercher, estompe_core::ia::ia_web_chercher, estompe_core::ia::ia_hf_fichiers, estompe_core::ia::ia_hf_telecharger, estompe_core::ia::ia_hf_abandonner, estompe_core::ia::ia_discuter])
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Estompe");
}
