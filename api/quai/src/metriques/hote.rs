use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cpu {
    pub total: u64,
    pub inactif: u64,
    pub coeurs: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Charge {
    pub une: f64,
    pub cinq: f64,
    pub quinze: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memoire {
    pub totale: u64,
    pub disponible: u64,
    pub swap_total: u64,
    pub swap_libre: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Disque {
    pub point: String,
    pub systeme: u64,
    pub total: u64,
    pub libre: u64,
    pub disponible: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reseau {
    pub rx: u64,
    pub tx: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompteursHote {
    pub cpu: Cpu,
    pub charge: Charge,
    pub memoire: Memoire,
    pub disques: Vec<Disque>,
    pub reseau: Reseau,
}

pub trait LecteurHote: Send + Sync {
    fn lire(&self, disques: &[String]) -> Result<CompteursHote, String>;
}

pub fn lire_stat(texte: &str) -> Option<Cpu> {
    let mut cpu = None;
    let mut coeurs = 0;
    for l in texte.lines() {
        let mut champs = l.split_whitespace();
        match champs.next() {
            Some("cpu") => {
                let v: Vec<u64> = champs.take(8).filter_map(|c| c.parse().ok()).collect();
                if v.len() < 4 {
                    return None;
                }
                let inactif = v[3] + v.get(4).copied().unwrap_or_default();
                cpu = Some((v.iter().sum::<u64>(), inactif));
            }
            Some(c) if c.starts_with("cpu") => coeurs += 1,
            _ => {}
        }
    }
    let (total, inactif) = cpu?;
    Some(Cpu {
        total,
        inactif,
        coeurs: coeurs.max(1),
    })
}

pub fn lire_loadavg(texte: &str) -> Option<Charge> {
    let mut c = texte.split_whitespace().map(|v| v.parse::<f64>().ok());
    Some(Charge {
        une: c.next()??,
        cinq: c.next()??,
        quinze: c.next()??,
    })
}

pub fn lire_meminfo(texte: &str) -> Option<Memoire> {
    let valeur = |cle: &str| {
        texte.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k == cle).then(|| v.split_whitespace().next()?.parse::<u64>().ok())?
        })
    };
    let totale = valeur("MemTotal")? * 1024;
    let disponible = match valeur("MemAvailable") {
        Some(d) => d,
        None => valeur("MemFree")? + valeur("Buffers").unwrap_or(0) + valeur("Cached").unwrap_or(0),
    } * 1024;
    Some(Memoire {
        totale,
        disponible: disponible.min(totale),
        swap_total: valeur("SwapTotal").unwrap_or(0) * 1024,
        swap_libre: valeur("SwapFree").unwrap_or(0) * 1024,
    })
}

pub fn interface_comptee(nom: &str) -> bool {
    nom != "lo" && !["veth", "docker", "br-"].iter().any(|p| nom.starts_with(p))
}

pub fn lire_net_dev(texte: &str) -> Reseau {
    let mut r = Reseau::default();
    for l in texte.lines() {
        let Some((nom, reste)) = l.split_once(':') else {
            continue;
        };
        if !interface_comptee(nom.trim()) {
            continue;
        }
        let v: Vec<u64> = reste
            .split_whitespace()
            .filter_map(|c| c.parse().ok())
            .collect();
        if v.len() >= 9 {
            r.rx += v[0];
            r.tx += v[8];
        }
    }
    r
}

pub fn sans_doublons(disques: Vec<Disque>) -> Vec<Disque> {
    let mut vus = std::collections::HashSet::new();
    disques
        .into_iter()
        .filter(|d| vus.insert((d.systeme, d.total)))
        .collect()
}

pub struct Linux;

#[allow(clippy::useless_conversion)]
fn statvfs(chemin: &str) -> Option<Disque> {
    let c = std::ffi::CString::new(chemin).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let bloc = u64::from(s.f_frsize).max(1);
    Some(Disque {
        point: chemin.to_string(),
        systeme: u64::from(s.f_fsid),
        total: u64::from(s.f_blocks).saturating_mul(bloc),
        libre: u64::from(s.f_bfree).saturating_mul(bloc),
        disponible: u64::from(s.f_bavail).saturating_mul(bloc),
    })
}

impl LecteurHote for Linux {
    fn lire(&self, disques: &[String]) -> Result<CompteursHote, String> {
        let lire = |f: &str| std::fs::read_to_string(f).map_err(|e| format!("{f} : {e}"));
        Ok(CompteursHote {
            cpu: lire_stat(&lire("/proc/stat")?).ok_or("/proc/stat illisible")?,
            charge: lire_loadavg(&lire("/proc/loadavg")?).ok_or("/proc/loadavg illisible")?,
            memoire: lire_meminfo(&lire("/proc/meminfo")?).ok_or("/proc/meminfo illisible")?,
            disques: sans_doublons(disques.iter().filter_map(|d| statvfs(d)).collect()),
            reseau: lire_net_dev(&lire("/proc/net/dev")?),
        })
    }
}

#[derive(Default)]
pub struct Simule(Mutex<Option<Result<CompteursHote, String>>>);

impl Simule {
    pub fn regler(&self, c: CompteursHote) {
        *self.0.lock().unwrap() = Some(Ok(c));
    }

    pub fn en_panne(&self) {
        *self.0.lock().unwrap() = Some(Err("hôte simulé illisible".into()));
    }
}

impl LecteurHote for Simule {
    fn lire(&self, disques: &[String]) -> Result<CompteursHote, String> {
        let mut c = self
            .0
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| Ok(CompteursHote::default()))?;
        c.disques.retain(|d| disques.contains(&d.point));
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat() {
        let t = "cpu  100 5 50 800 20 3 2 10 7 0\ncpu0 50 2 25 400 10 1 1 5 0 0\ncpu1 50 3 25 400 10 2 1 5 0 0\nintr 1 2\nctxt 9\n";
        assert_eq!(
            lire_stat(t),
            Some(Cpu {
                total: 990,
                inactif: 820,
                coeurs: 2
            })
        );
        assert_eq!(lire_stat("intr 1\n"), None);
    }

    #[test]
    fn proc_loadavg_et_meminfo() {
        assert_eq!(
            lire_loadavg("0.52 1.10 0.98 2/345 6789\n"),
            Some(Charge {
                une: 0.52,
                cinq: 1.10,
                quinze: 0.98
            })
        );
        assert_eq!(lire_loadavg("x"), None);
        let m = "MemTotal:        8000 kB\nMemFree:         1000 kB\nMemAvailable:    3000 kB\nBuffers:          200 kB\nCached:          1500 kB\nSwapTotal:       2048 kB\nSwapFree:        1024 kB\n";
        assert_eq!(
            lire_meminfo(m),
            Some(Memoire {
                totale: 8000 * 1024,
                disponible: 3000 * 1024,
                swap_total: 2048 * 1024,
                swap_libre: 1024 * 1024,
            })
        );
        let ancien = "MemTotal: 8000 kB\nMemFree: 1000 kB\nBuffers: 200 kB\nCached: 1500 kB\n";
        assert_eq!(lire_meminfo(ancien).unwrap().disponible, 2700 * 1024);
    }

    #[test]
    fn proc_net_dev_sans_lo_ni_interfaces_de_docker() {
        let t = "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n    lo: 999 1 0 0 0 0 0 0 999 1 0 0 0 0 0 0\n  eth0: 1000 10 0 0 0 0 0 0 2000 20 0 0 0 0 0 0\n  ens4: 1 1 0 0 0 0 0 0 2 1 0 0 0 0 0 0\ndocker0: 500 5 0 0 0 0 0 0 500 5 0 0 0 0 0 0\nveth12ab: 7 1 0 0 0 0 0 0 7 1 0 0 0 0 0 0\nbr-1a2b: 7 1 0 0 0 0 0 0 7 1 0 0 0 0 0 0\n";
        assert_eq!(lire_net_dev(t), Reseau { rx: 1001, tx: 2002 });
    }

    #[test]
    fn disques_dedoublonnes_par_systeme_de_fichiers() {
        let d = |p: &str, s| Disque {
            point: p.into(),
            systeme: s,
            total: 100,
            libre: 50,
            disponible: 40,
        };
        let r = sans_doublons(vec![
            d("/", 1),
            d("/var/lib/docker", 1),
            d("/var/lib/quai", 2),
        ]);
        assert_eq!(
            r.iter().map(|d| d.point.as_str()).collect::<Vec<_>>(),
            ["/", "/var/lib/quai"]
        );
    }

    #[test]
    fn linux_lit_le_disque_racine() {
        let d = statvfs("/").expect("statvfs de /");
        assert!(d.total > 0 && d.libre <= d.total);
        assert!(statvfs("/chemin/qui/n/existe/pas").is_none());
    }
}
