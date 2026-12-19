use std::time::Instant;

use serde::Serialize;

#[derive(Serialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct Ressources {
    pub ram: Option<u64>,
    pub ram_totale: Option<u64>,
    pub vram: Option<u64>,
    pub vram_totale: Option<u64>,
    pub lecture: Option<u64>,
    pub ecriture: Option<u64>,
}

#[derive(Default)]
pub struct Mesureur {
    precedent: Option<(u32, Instant, u64, u64)>,
    #[cfg(windows)]
    pdh: Option<pdh::Requete>,
}

impl Mesureur {
    pub fn mesurer(&mut self, pid: Option<u32>) -> Ressources {
        let mut r = Ressources {
            ram_totale: super::materiel::ram(),
            ..Default::default()
        };
        let Some(pid) = pid else {
            self.precedent = None;
            #[cfg(windows)]
            {
                self.pdh = None;
            }
            return r;
        };
        self.processus(pid, &mut r);
        r
    }

    #[cfg(not(windows))]
    fn processus(&mut self, pid: u32, r: &mut Ressources) {
        r.ram = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .ok()
            .and_then(|t| lire_rss(&t));
        let Some((lus, ecrits)) = std::fs::read_to_string(format!("/proc/{pid}/io"))
            .ok()
            .and_then(|t| lire_io(&t))
        else {
            return;
        };
        let maintenant = Instant::now();
        if let Some((_, t, l, e)) = self.precedent.filter(|(p, ..)| *p == pid) {
            (r.lecture, r.ecriture) = debits(
                maintenant.duration_since(t).as_secs_f64(),
                lus.saturating_sub(l),
                ecrits.saturating_sub(e),
            );
        }
        self.precedent = Some((pid, maintenant, lus, ecrits));
    }

    #[cfg(windows)]
    fn processus(&mut self, pid: u32, r: &mut Ressources) {
        r.ram = pdh::memoire_processus(pid);
        if self.pdh.as_ref().map_or(true, |q| q.pid != pid) {
            self.pdh = pdh::Requete::ouvrir(pid);
        }
        if let Some(q) = self.pdh.as_mut() {
            (r.vram, r.lecture, r.ecriture) = q.lire();
        }
    }
}

#[cfg(any(not(windows), test))]
fn debits(secondes: f64, lus: u64, ecrits: u64) -> (Option<u64>, Option<u64>) {
    if secondes <= 0.0 {
        return (None, None);
    }
    (
        Some((lus as f64 / secondes) as u64),
        Some((ecrits as f64 / secondes) as u64),
    )
}

#[cfg(any(not(windows), test))]
fn lire_rss(texte: &str) -> Option<u64> {
    texte
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))?
        .trim()
        .strip_suffix("kB")?
        .trim()
        .parse::<u64>()
        .ok()
        .map(|k| k * 1024)
}

#[cfg(any(not(windows), test))]
fn lire_io(texte: &str) -> Option<(u64, u64)> {
    let champ = |nom: &str| {
        texte
            .lines()
            .find_map(|l| l.strip_prefix(nom))?
            .trim()
            .parse::<u64>()
            .ok()
    };
    Some((champ("read_bytes:")?, champ("write_bytes:")?))
}

#[cfg(windows)]
mod pdh {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE,
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_HCOUNTER, PDH_HQUERY,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    const PDH_FMT_LARGE: u32 = 0x0000_0400;
    const PDH_MORE_DATA: u32 = 0x8000_07D2;

    pub fn memoire_processus(pid: u32) -> Option<u64> {
        unsafe {
            let poignee = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if poignee.is_null() {
                return None;
            }
            let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let ok = GetProcessMemoryInfo(poignee, &mut c, c.cb) != 0;
            CloseHandle(poignee);
            ok.then_some(c.WorkingSetSize as u64)
        }
    }

    fn large(valeur: &PDH_FMT_COUNTERVALUE) -> Option<u64> {
        (valeur.CStatus <= 1).then(|| unsafe { valeur.Anonymous.largeValue }.max(0) as u64)
    }

    pub struct Requete {
        pub pid: u32,
        requete: PDH_HQUERY,
        vram: PDH_HCOUNTER,
        lecture: PDH_HCOUNTER,
        ecriture: PDH_HCOUNTER,
    }

    unsafe impl Send for Requete {}

    impl Requete {
        pub fn ouvrir(pid: u32) -> Option<Self> {
            unsafe {
                let mut requete: PDH_HQUERY = std::mem::zeroed();
                if PdhOpenQueryW(std::ptr::null(), 0, &mut requete) != 0 {
                    return None;
                }
                let compteur = |chemin: &str| {
                    let large: Vec<u16> = chemin.encode_utf16().chain([0]).collect();
                    let mut c: PDH_HCOUNTER = std::mem::zeroed();
                    (PdhAddEnglishCounterW(requete, large.as_ptr(), 0, &mut c) == 0).then_some(c)
                };
                let vram = compteur(&format!(
                    "\\GPU Process Memory(pid_{pid}_*)\\Dedicated Usage"
                ))
                .unwrap_or(std::mem::zeroed());
                let lecture = compteur("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec")
                    .unwrap_or(std::mem::zeroed());
                let ecriture = compteur("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec")
                    .unwrap_or(std::mem::zeroed());
                PdhCollectQueryData(requete);
                Some(Self {
                    pid,
                    requete,
                    vram,
                    lecture,
                    ecriture,
                })
            }
        }

        pub fn lire(&mut self) -> (Option<u64>, Option<u64>, Option<u64>) {
            unsafe {
                if PdhCollectQueryData(self.requete) != 0 {
                    return (None, None, None);
                }
                let simple = |c: PDH_HCOUNTER| {
                    let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
                    (PdhGetFormattedCounterValue(c, PDH_FMT_LARGE, std::ptr::null_mut(), &mut v)
                        == 0)
                        .then(|| large(&v))
                        .flatten()
                };
                (
                    self.somme_vram(),
                    simple(self.lecture),
                    simple(self.ecriture),
                )
            }
        }

        unsafe fn somme_vram(&self) -> Option<u64> {
            let (mut taille, mut nombre) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(
                self.vram,
                PDH_FMT_LARGE,
                &mut taille,
                &mut nombre,
                std::ptr::null_mut(),
            ) != PDH_MORE_DATA
                || taille == 0
            {
                return None;
            }
            let elements =
                (taille as usize).div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut tampon: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(elements);
            if PdhGetFormattedCounterArrayW(
                self.vram,
                PDH_FMT_LARGE,
                &mut taille,
                &mut nombre,
                tampon.as_mut_ptr(),
            ) != 0
            {
                return None;
            }
            tampon.set_len((nombre as usize).min(elements));
            Some(tampon.iter().filter_map(|e| large(&e.FmtValue)).sum())
        }
    }

    impl Drop for Requete {
        fn drop(&mut self) {
            unsafe { PdhCloseQuery(self.requete) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_la_memoire_et_les_entrees_sorties_de_proc() {
        assert_eq!(
            lire_rss("Name:\tllama-server\nVmRSS:\t  9437184 kB\nVmSwap:\t0 kB\n"),
            Some(9437184 * 1024)
        );
        assert_eq!(lire_rss("Name:\tx\n"), None);
        assert_eq!(
            lire_io("rchar: 10\nread_bytes: 4096\nwrite_bytes: 512\ncancelled_write_bytes: 0\n"),
            Some((4096, 512))
        );
        assert_eq!(lire_io("rchar: 10\n"), None);
    }

    #[test]
    fn debit_par_seconde() {
        assert_eq!(debits(2.0, 4000, 1000), (Some(2000), Some(500)));
        assert_eq!(debits(0.0, 4000, 1000), (None, None));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn mesure_le_processus_courant() {
        let mut m = Mesureur::default();
        assert!(m
            .mesurer(Some(std::process::id()))
            .ram
            .is_some_and(|r| r > 0));
        let r = m.mesurer(Some(std::process::id()));
        assert!(r.lecture.is_some() && r.ecriture.is_some());
        assert_eq!(m.mesurer(None).ram, None);
    }
}
