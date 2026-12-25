use std::path::{Path, PathBuf};

use serde::Serialize;

use super::moteur::{self, Genre};

const GIO: u64 = 1024 * 1024 * 1024;
const MIO: u64 = 1024 * 1024;
const RESERVE_SYSTEME: u64 = 4 * GIO;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Avis {
    Fluide,
    Lent,
    TropGros,
    MoteurAncien,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Materiel {
    pub ram: u64,
    pub vram: u64,
}

pub fn avis(taille: Option<u64>, reconnue: Option<bool>, m: Option<Materiel>) -> Option<Avis> {
    if reconnue == Some(false) {
        return Some(Avis::MoteurAncien);
    }
    let (taille, m) = (taille?, m?);
    let besoin = taille + taille / 10 + GIO;
    Some(if besoin <= m.vram {
        Avis::Fluide
    } else if besoin <= m.vram + m.ram.saturating_sub(RESERVE_SYSTEME) {
        Avis::Lent
    } else {
        Avis::TropGros
    })
}

pub fn architecture(json: &serde_json::Value) -> Option<&str> {
    json["gguf"]["architecture"].as_str().filter(|a| !a.is_empty() && a.len() <= 64 && a.bytes().all(|o| o.is_ascii_alphanumeric() || b"-_.".contains(&o)))
}

pub fn architecture_reconnue(bibliotheque: &[u8], arch: &str) -> bool {
    let cherche = [arch.as_bytes(), b"\0"].concat();
    bibliotheque.windows(cherche.len()).enumerate().any(|(i, f)| f == cherche && i > 0 && matches!(bibliotheque[i - 1], 0 | b'-'))
}

pub fn bibliotheque(racine: &Path) -> Option<PathBuf> {
    let exe = moteur::executable_actif(racine, Genre::Texte)?;
    let chemin = if exe.extension().is_some_and(|e| e == "so") { exe } else { exe.with_file_name("llama.dll") };
    chemin.is_file().then_some(chemin)
}

pub fn lire_appareils(sortie: &str) -> u64 {
    sortie.lines().filter_map(|l| l.rsplit_once(" (")?.1.split_once(" MiB")?.0.trim().parse::<u64>().ok()).max().unwrap_or(0) * MIO
}

#[cfg(not(target_os = "android"))]
pub fn vram(racine: &Path) -> u64 {
    let Some(exe) = moteur::executable_actif(racine, Genre::Texte).filter(|e| e.is_file()) else { return vram_systeme() };
    let mut commande = std::process::Command::new(&exe);
    commande.arg("--list-devices").current_dir(exe.parent().unwrap_or(Path::new("."))).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        commande.creation_flags(0x0800_0000);
    }
    commande.output().map(|s| lire_appareils(&String::from_utf8_lossy(&s.stdout))).unwrap_or(0)
}

#[cfg(windows)]
fn vram_systeme() -> u64 {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_QWORD};
    let large = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let valeur = large("HardwareInformation.qwMemorySize");
    (0..10)
        .filter_map(|n| {
            let cle = large(&format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{n:04}"));
            let (mut octets, mut taille) = (0u64, 8u32);
            let lu = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, cle.as_ptr(), valeur.as_ptr(), RRF_RT_REG_QWORD, std::ptr::null_mut(), (&mut octets as *mut u64).cast(), &mut taille) };
            (lu == 0).then_some(octets)
        })
        .max()
        .unwrap_or(0)
}

#[cfg(not(any(windows, target_os = "android")))]
fn vram_systeme() -> u64 {
    0
}

#[cfg(target_os = "android")]
pub fn vram(_racine: &Path) -> u64 {
    0
}

#[cfg(windows)]
pub fn ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.ullTotalPhys)
}

#[cfg(not(windows))]
pub fn ram() -> Option<u64> {
    lire_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

#[cfg(any(not(windows), test))]
pub fn lire_meminfo(texte: &str) -> Option<u64> {
    texte.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok().map(|k| k * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avis_selon_la_memoire() {
        let m = Some(Materiel { ram: 32 * GIO, vram: 16 * GIO });
        assert_eq!(avis(Some(5 * GIO), Some(true), m), Some(Avis::Fluide));
        assert_eq!(avis(Some(20 * GIO), None, m), Some(Avis::Lent));
        assert_eq!(avis(Some(57 * GIO), Some(true), m), Some(Avis::TropGros));
        assert_eq!(avis(Some(GIO), Some(false), m), Some(Avis::MoteurAncien));
        assert_eq!(avis(None, Some(true), m), None);
        assert_eq!(avis(Some(GIO), Some(true), None), None);
        assert_eq!(avis(Some(2 * GIO), None, Some(Materiel { ram: 8 * GIO, vram: 0 })), Some(Avis::Lent));
        assert_eq!(avis(Some(2 * GIO), None, Some(Materiel { ram: 2 * GIO, vram: 0 })), Some(Avis::TropGros));
    }

    #[test]
    fn architectures_du_moteur() {
        let dll = b"\x00llama\x00qwen3moe\x00modern-bert\x00_ZTS20llama_model_gemma4\x00";
        assert!(architecture_reconnue(dll, "llama"));
        assert!(architecture_reconnue(dll, "qwen3moe"));
        assert!(architecture_reconnue(dll, "bert"));
        assert!(architecture_reconnue(dll, "modern-bert"));
        assert!(!architecture_reconnue(dll, "gemma4"));
        assert!(!architecture_reconnue(dll, "nemochonk"));
        assert!(!architecture_reconnue(dll, "qwen3"));
        let json = serde_json::json!({ "gguf": { "architecture": "nemochonk", "total": 98 } });
        assert_eq!(architecture(&json), Some("nemochonk"));
        assert_eq!(architecture(&serde_json::json!({ "gguf": { "architecture": "a\0b" } })), None);
        assert_eq!(architecture(&serde_json::json!({})), None);
    }

    #[test]
    fn memoire_des_appareils() {
        let sortie = "Available devices:\n  Vulkan0: AMD Radeon RX 7800 XT (16368 MiB, 15912 MiB free)\n  Vulkan1: AMD Radeon(TM) Graphics (8192 MiB, 8000 MiB free)\n";
        assert_eq!(lire_appareils(sortie), 16368 * MIO);
        assert_eq!(lire_appareils("Available devices:\n  (none)\n"), 0);
        assert_eq!(lire_meminfo("MemTotal:       32768000 kB\nMemFree: 1 kB\n"), Some(32768000 * 1024));
        assert_eq!(lire_meminfo("rien"), None);
    }
}
