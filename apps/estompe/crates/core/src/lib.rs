//! Commandes Tauri communes à Windows et Android. Les commandes sont dans des sous-modules : à la racine, leurs macros `__cmd__*` entreraient en conflit.

pub mod callback;
pub mod commands;
pub mod debuglog;
pub mod dictee;
pub mod ia;
pub mod telechargements;
pub mod vision;

pub(crate) fn bibliotheques_livrees() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "android") { std::env::var_os("PLBLS_BIBLIOTHEQUES").map(Into::into) } else { None }
}
