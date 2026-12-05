use std::{path::Path, process::Stdio, time::Duration};

use tokio::process::Command;

use crate::config::Intro;

const ATTENTE: Duration = Duration::from_secs(900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outil {
    Ffmpeg,
    Fpcalc,
}

impl Outil {
    pub fn nom(self) -> &'static str {
        match self {
            Outil::Ffmpeg => "muxer chromaprint de ffmpeg",
            Outil::Fpcalc => "fpcalc",
        }
    }
}

pub fn muxer_present(sortie: &str) -> bool {
    sortie.lines().any(|l| {
        let mut mots = l.split_whitespace();
        mots.next().is_some_and(|d| d.contains('E')) && mots.next() == Some("chromaprint")
    })
}

async fn sortie_de(mut c: Command, attente: Duration) -> Result<Vec<u8>, String> {
    c.stdin(Stdio::null());
    executer(c, attente).await
}

async fn executer(mut c: Command, attente: Duration) -> Result<Vec<u8>, String> {
    c.stderr(Stdio::null()).kill_on_drop(true);
    let s = tokio::time::timeout(attente, c.output())
        .await
        .map_err(|_| "délai dépassé".to_string())?
        .map_err(|e| e.kind().to_string())?;
    if !s.status.success() {
        return Err("échec de la commande".into());
    }
    Ok(s.stdout)
}

pub async fn outil(ffmpeg: &str, fpcalc: &str) -> Option<Outil> {
    let mut c = Command::new(ffmpeg);
    c.args(["-hide_banner", "-muxers"]);
    if let Ok(s) = sortie_de(c, Duration::from_secs(20)).await
        && muxer_present(&String::from_utf8_lossy(&s))
    {
        return Some(Outil::Ffmpeg);
    }
    let mut c = Command::new(fpcalc);
    c.arg("-version");
    sortie_de(c, Duration::from_secs(20))
        .await
        .is_ok()
        .then_some(Outil::Fpcalc)
}

pub fn points_bruts(octets: &[u8]) -> Vec<u32> {
    octets
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_ne_bytes(*c))
        .collect()
}

pub fn points_fpcalc(sortie: &str) -> Option<Vec<u32>> {
    sortie
        .lines()
        .find_map(|l| l.trim().strip_prefix("FINGERPRINT="))?
        .split(',')
        .map(|p| p.trim().parse::<u32>().ok())
        .collect()
}

pub fn en_octets(points: &[u32]) -> Vec<u8> {
    points.iter().flat_map(|p| p.to_le_bytes()).collect()
}

pub fn depuis_octets(octets: &[u8]) -> Vec<u32> {
    octets
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

fn commande(programme: &str, nice: u8, avec_nice: bool) -> Command {
    if avec_nice && nice > 0 {
        let mut c = Command::new("nice");
        c.args(["-n", &nice.to_string(), programme]);
        c
    } else {
        Command::new(programme)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plage {
    pub debut: f64,
    pub duree: u32,
}

impl Plage {
    pub fn tete(duree: u32) -> Self {
        Plage { debut: 0.0, duree }
    }

    pub fn fin(duree_episode: f64, analyse: u32) -> Option<Self> {
        if !duree_episode.is_finite() || duree_episode <= 0.0 {
            return None;
        }
        let debut = (duree_episode - f64::from(analyse))
            .max(duree_episode / 2.0)
            .max(0.0);
        let debut = (debut * 1000.0).floor() / 1000.0;
        Some(Plage {
            debut,
            duree: (duree_episode - debut).ceil() as u32 + 1,
        })
    }

    fn depart(&self) -> Option<String> {
        (self.debut > 0.0).then(|| format!("{:.3}", self.debut))
    }
}

fn decodage(c: &mut Command, plage: Plage, chemin: &Path) {
    c.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-threads",
        "1",
    ]);
    if let Some(depart) = plage.depart() {
        c.args(["-ss", &depart]);
    }
    c.args(["-t", &plage.duree.to_string(), "-i"])
        .arg(chemin)
        .args([
            "-map", "0:a:0", "-vn", "-sn", "-dn", "-ac", "1", "-ar", "11025", "-threads", "1",
        ]);
}

fn arguments(c: &mut Command, outil: Outil, plage: Plage, chemin: &Path) {
    match outil {
        Outil::Ffmpeg => {
            decodage(c, plage, chemin);
            c.args([
                "-filter_threads",
                "1",
                "-f",
                "chromaprint",
                "-fp_format",
                "raw",
                "-",
            ]);
        }
        Outil::Fpcalc => {
            c.args(["-raw", "-length", &plage.duree.to_string()])
                .arg(chemin);
        }
    }
}

async fn par_tube(
    ffmpeg: &str,
    cfg: &Intro,
    plage: Plage,
    chemin: &Path,
    avec_nice: bool,
) -> Result<Vec<u8>, String> {
    let mut d = commande(ffmpeg, cfg.nice, avec_nice);
    decodage(&mut d, plage, chemin);
    d.args(["-f", "s16le", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut decodeur = d.spawn().map_err(|e| e.kind().to_string())?;
    let tube: Stdio = decodeur
        .stdout
        .take()
        .ok_or("sortie de ffmpeg indisponible")?
        .try_into()
        .map_err(|_| "sortie de ffmpeg indisponible".to_string())?;
    let mut c = commande(&cfg.fpcalc, cfg.nice, avec_nice);
    c.args([
        "-raw",
        "-format",
        "s16le",
        "-rate",
        "11025",
        "-channels",
        "1",
        "-length",
        &plage.duree.to_string(),
        "-",
    ])
    .stdin(tube);
    let r = executer(c, ATTENTE).await;
    let fin = tokio::time::timeout(Duration::from_secs(20), decodeur.wait()).await;
    match (r, fin) {
        (Ok(b), Ok(Ok(s))) if s.success() => Ok(b),
        (Err(e), _) => Err(e),
        _ => Err("échec du décodage par ffmpeg".into()),
    }
}

pub async fn extraire(
    ffmpeg: &str,
    cfg: &Intro,
    outil: Outil,
    chemin: &Path,
    plage: Plage,
) -> Result<Vec<u32>, String> {
    let programme = match outil {
        Outil::Ffmpeg => ffmpeg,
        Outil::Fpcalc => cfg.fpcalc.as_str(),
    };
    let tube = outil == Outil::Fpcalc && plage.depart().is_some();
    let lancer = async |avec_nice: bool| {
        if tube {
            return par_tube(ffmpeg, cfg, plage, chemin, avec_nice).await;
        }
        let mut c = commande(programme, cfg.nice, avec_nice);
        arguments(&mut c, outil, plage, chemin);
        sortie_de(c, ATTENTE).await
    };
    let brut = match lancer(true).await {
        Ok(b) => b,
        Err(_) if cfg.nice > 0 => lancer(false).await?,
        Err(e) => return Err(e),
    };
    let points = match outil {
        Outil::Ffmpeg => points_bruts(&brut),
        Outil::Fpcalc => points_fpcalc(&String::from_utf8_lossy(&brut))
            .ok_or_else(|| "sortie de fpcalc illisible".to_string())?,
    };
    if points.is_empty() {
        return Err("aucune piste audio exploitable".into());
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muxer_reconnu_dans_la_liste_de_ffmpeg() {
        let avec = " E caf             Apple CAF\n  E chromaprint     Chromaprint\n  E crc             CRC testing\n";
        assert!(muxer_present(avec));
        assert!(!muxer_present(
            "  E caf             Apple CAF\n D  chromaprint     x\n"
        ));
        assert!(!muxer_present(""));
    }

    #[test]
    fn sorties_lues() {
        assert_eq!(
            points_fpcalc("DURATION=600\nFINGERPRINT=1,2,4294967295\n"),
            Some(vec![1, 2, u32::MAX])
        );
        assert_eq!(points_fpcalc("DURATION=600\n"), None);
        assert_eq!(points_fpcalc("FINGERPRINT=1,x\n"), None);
        let points = vec![0, 7, u32::MAX, 123_456];
        assert_eq!(depuis_octets(&en_octets(&points)), points);
        assert_eq!(
            points_bruts(&[1u32.to_ne_bytes(), 9u32.to_ne_bytes()].concat()),
            vec![1, 9]
        );
        assert_eq!(points_bruts(&[1, 2, 3]), Vec::<u32>::new());
    }

    #[test]
    fn plage_de_fin() {
        assert_eq!(
            Plage::fin(2700.0, 420),
            Some(Plage {
                debut: 2280.0,
                duree: 421
            })
        );
        assert_eq!(
            Plage::fin(600.0, 420),
            Some(Plage {
                debut: 300.0,
                duree: 301
            })
        );
        assert_eq!(
            Plage::fin(31.5, 420),
            Some(Plage {
                debut: 15.75,
                duree: 17
            })
        );
        assert_eq!(Plage::fin(0.0, 420), None);
        assert_eq!(Plage::fin(f64::NAN, 420), None);
        assert_eq!(Plage::tete(600).depart(), None);
        assert_eq!(
            Plage::fin(2700.0, 420).unwrap().depart().as_deref(),
            Some("2280.000")
        );
    }
}
