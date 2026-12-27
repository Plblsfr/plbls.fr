use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

use rustix::process::{Pid, Signal, kill_process};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    task::JoinHandle,
};

use crate::config::ModeMateriel;

pub const PLAYLIST: &str = "index.m3u8";
pub const INIT: &str = "init.mp4";
pub const PAS_GRILLE: f64 = 4.0;
const DECALAGE_HORODATAGE: &str = "10";
const MARGE_PARTAGE: f64 = 8.0;
const MARGE_FIN: f64 = 0.5;
const RAFALE_INITIALE: &str = "30";
pub const MAX_RECOPIES: usize = 20;
const AVANCE_MAX: f64 = 300.0;
const AVANCE_REPRISE: f64 = 180.0;
const AVANCE_REPRISE_REENCODAGE: f64 = 290.0;
const MARGE_ARRIERE: f64 = 300.0;
const ERREURS_OCTETS: usize = 4096;
const ERREURS_LIGNES: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Parametres {
    pub source: PathBuf,
    pub index_video: i64,
    pub index_audio: Option<i64>,
    pub hauteur: Option<i64>,
    pub copie_video: bool,
    pub codec_video: String,
    pub debut: f64,
    pub origine: f64,
    pub mode: ModeMateriel,
    pub peripherique: String,
    pub vitesse: f64,
    pub threads: u32,
}

impl Parametres {
    pub fn sur_grille(&self) -> bool {
        !self.copie_video && self.mode == ModeMateriel::Cpu
    }

    pub fn fmp4(&self) -> bool {
        self.copie_video && self.codec_video != "h264"
    }

    pub fn meme_sortie(&self, autre: &Parametres) -> bool {
        self.source == autre.source
            && self.index_video == autre.index_video
            && self.index_audio == autre.index_audio
            && self.hauteur == autre.hauteur
            && self.copie_video == autre.copie_video
            && self.mode == autre.mode
    }

    pub fn serie(&self) -> String {
        if self.sur_grille() {
            "g2".into()
        } else {
            format!("d{}", (self.origine * 1000.0).round() as i64)
        }
    }
}

pub fn depart_de_grille(position: f64) -> f64 {
    (position / PAS_GRILLE).floor().max(0.0) * PAS_GRILLE
}

pub fn debit(hauteur: Option<i64>) -> u32 {
    match hauteur {
        None => 12_000,
        Some(h) if h >= 1080 => 8_000,
        Some(h) if h >= 720 => 4_000,
        Some(_) => 1_500,
    }
}

pub fn entree_materielle(mode: ModeMateriel, peripherique: &str) -> Vec<String> {
    let v: Vec<&str> = match mode {
        ModeMateriel::Cpu => vec![],
        ModeMateriel::Vaapi => vec![
            "-hwaccel",
            "vaapi",
            "-hwaccel_device",
            peripherique,
            "-hwaccel_output_format",
            "vaapi",
        ],
        ModeMateriel::Qsv => vec![
            "-hwaccel",
            "qsv",
            "-qsv_device",
            peripherique,
            "-hwaccel_output_format",
            "qsv",
        ],
        ModeMateriel::Nvenc => vec!["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"],
    };
    v.into_iter().map(String::from).collect()
}

pub fn encodeur(mode: ModeMateriel, hauteur: Option<i64>, grille: bool) -> Vec<String> {
    let (filtre, codec): (String, &[&str]) = match (mode, hauteur) {
        (ModeMateriel::Cpu, Some(h)) => (
            format!("scale=-2:{h},format=yuv420p"),
            &[
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-profile:v",
                "high",
            ],
        ),
        (ModeMateriel::Cpu, None) => (
            "format=yuv420p".into(),
            &[
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-profile:v",
                "high",
            ],
        ),
        (ModeMateriel::Vaapi, Some(h)) => (
            format!("scale_vaapi=w=-2:h={h}:format=nv12"),
            &["-c:v", "h264_vaapi"],
        ),
        (ModeMateriel::Vaapi, None) => ("scale_vaapi=format=nv12".into(), &["-c:v", "h264_vaapi"]),
        (ModeMateriel::Qsv, Some(h)) => (
            format!("scale_qsv=w=-2:h={h}"),
            &["-c:v", "h264_qsv", "-preset", "veryfast"],
        ),
        (ModeMateriel::Qsv, None) => (
            "scale_qsv=format=nv12".into(),
            &["-c:v", "h264_qsv", "-preset", "veryfast"],
        ),
        (ModeMateriel::Nvenc, Some(h)) => (
            format!("scale_cuda=-2:{h}:format=yuv420p"),
            &["-c:v", "h264_nvenc", "-preset", "p4"],
        ),
        (ModeMateriel::Nvenc, None) => (
            "scale_cuda=format=yuv420p".into(),
            &["-c:v", "h264_nvenc", "-preset", "p4"],
        ),
    };
    let b = debit(hauteur);
    let grande = mode == ModeMateriel::Cpu && hauteur.is_none_or(|h| h >= 1080);
    let mut v = vec!["-vf".to_string(), filtre];
    v.extend(codec.iter().map(|s| match *s {
        "veryfast" if grande => "superfast".to_string(),
        s => s.to_string(),
    }));
    if grande {
        v.extend(["-crf".into(), "20".into()]);
    } else {
        v.extend(["-b:v".into(), format!("{b}k")]);
    }
    v.extend([
        "-maxrate".into(),
        format!("{b}k"),
        "-bufsize".into(),
        format!("{}k", b * 2),
    ]);
    if grille {
        v.extend(
            [
                "-g",
                "600",
                "-keyint_min",
                "600",
                "-sc_threshold",
                "0",
                "-force_key_frames",
                "expr:gte(t,n_forced*4)",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
    } else {
        v.extend(["-g".into(), "48".into()]);
    }
    v
}

pub fn arguments(p: &Parametres, dossier: &Path) -> Vec<String> {
    let grille = p.sur_grille();
    let mut a: Vec<String> = ["-nostdin", "-hide_banner", "-loglevel", "error"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if !p.copie_video {
        a.extend(entree_materielle(p.mode, &p.peripherique));
    }
    if grille {
        a.extend(["-ss".into(), format!("{:.6}", p.debut), "-copyts".into()]);
    } else if p.debut > 0.0 {
        if p.copie_video {
            a.push("-noaccurate_seek".into());
        }
        a.extend(["-ss".into(), format!("{:.6}", p.debut)]);
    }
    if !p.copie_video && p.vitesse > 0.0 {
        a.extend([
            "-readrate".into(),
            format!("{}", p.vitesse),
            "-readrate_initial_burst".into(),
            RAFALE_INITIALE.into(),
        ]);
    }
    a.extend(["-i".into(), p.source.to_string_lossy().to_string()]);
    a.extend(["-map".into(), format!("0:{}", p.index_video)]);
    if let Some(i) = p.index_audio {
        a.extend(["-map".into(), format!("0:{i}")]);
    }
    if p.copie_video {
        a.extend(["-c:v".into(), "copy".into()]);
        if p.codec_video == "hevc" {
            a.extend(["-tag:v".into(), "hvc1".into()]);
        }
    } else {
        a.extend(encodeur(p.mode, p.hauteur, grille));
        if p.mode == ModeMateriel::Cpu && p.threads > 0 {
            a.extend(["-threads".into(), p.threads.to_string()]);
        }
    }
    if p.index_audio.is_some() {
        a.extend(
            ["-c:a", "aac", "-ac", "2", "-b:a", "160k"]
                .iter()
                .map(|s| s.to_string()),
        );
    }
    a.extend(
        ["-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1"]
            .iter()
            .map(|s| s.to_string()),
    );
    if grille {
        a.extend(["-output_ts_offset".into(), DECALAGE_HORODATAGE.into()]);
    }
    a.extend(
        [
            "-f",
            "hls",
            "-hls_time",
            if grille { "3" } else { "4" },
            "-hls_list_size",
            "0",
            "-hls_playlist_type",
            "event",
            "-hls_flags",
            "independent_segments+temp_file",
            "-hls_segment_type",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    let extension = if p.fmp4() {
        a.extend(["fmp4".into(), "-hls_fmp4_init_filename".into(), INIT.into()]);
        "m4s"
    } else {
        a.push("mpegts".into());
        "ts"
    };
    if grille {
        a.extend([
            "-start_number".into(),
            format!("{}", (p.debut / PAS_GRILLE).round() as i64),
        ]);
    }
    a.extend([
        "-hls_segment_filename".into(),
        dossier
            .join(format!("seg%05d.{extension}"))
            .to_string_lossy()
            .to_string(),
        dossier.join(PLAYLIST).to_string_lossy().to_string(),
    ]);
    a
}

pub fn type_de_segment(nom: &str) -> Option<&'static str> {
    if nom == INIT {
        return Some("video/mp4");
    }
    let (corps, mime) = if let Some(c) = nom.strip_suffix(".ts") {
        (c, "video/mp2t")
    } else {
        (nom.strip_suffix(".m4s")?, "video/mp4")
    };
    let chiffres = corps.strip_prefix("seg")?;
    (chiffres.len() == 5 && chiffres.bytes().all(|b| b.is_ascii_digit())).then_some(mime)
}

pub fn segment_valide(nom: &str) -> bool {
    type_de_segment(nom).is_some()
}

pub fn indice_de_segment(nom: &str) -> Option<i64> {
    type_de_segment(nom)?;
    nom.get(3..8)?.parse().ok()
}

pub fn playlist_de_grille(premier: i64, duree: f64) -> String {
    let dernier = (((duree - MARGE_FIN) / PAS_GRILLE).floor() as i64).max(premier);
    let mut texte = format!(
        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:5\n#EXT-X-MEDIA-SEQUENCE:{premier}\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-INDEPENDENT-SEGMENTS\n"
    );
    for n in premier..=dernier {
        let longueur = if n == dernier {
            (duree - n as f64 * PAS_GRILLE).clamp(0.1, PAS_GRILLE)
        } else {
            PAS_GRILLE
        };
        texte.push_str(&format!("#EXTINF:{longueur:.6},\nseg{n:05}.ts\n"));
    }
    texte.push_str("#EXT-X-ENDLIST\n");
    texte
}

pub fn duree_playlist(texte: &str) -> (f64, bool) {
    let duree = texte
        .lines()
        .filter_map(|l| l.strip_prefix("#EXTINF:"))
        .filter_map(|l| l.split(',').next()?.trim().parse::<f64>().ok())
        .sum();
    (duree, texte.contains("#EXT-X-ENDLIST"))
}

pub fn segments_de(texte: &str) -> Vec<(String, f64)> {
    let mut liste = Vec::new();
    let (mut fin, mut duree) = (0.0, None);
    for l in texte.lines() {
        if let Some(d) = l.strip_prefix("#EXTINF:") {
            duree = d
                .split(',')
                .next()
                .and_then(|d| d.trim().parse::<f64>().ok());
        } else if !l.starts_with('#')
            && let Some(d) = duree.take()
        {
            fin += d;
            let nom = l.trim_end().rsplit('/').next().unwrap_or_default();
            liste.push((nom.to_string(), fin));
        }
    }
    liste
}

async fn dernieres_lignes(mut sortie: impl AsyncRead + Unpin) -> String {
    let mut fin: Vec<u8> = Vec::new();
    let mut morceau = [0u8; ERREURS_OCTETS];
    while let Ok(n) = sortie.read(&mut morceau).await {
        if n == 0 {
            break;
        }
        fin.extend_from_slice(&morceau[..n]);
        fin.drain(..fin.len().saturating_sub(ERREURS_OCTETS));
    }
    let texte = String::from_utf8_lossy(&fin);
    let lignes: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty()).collect();
    lignes[lignes.len().saturating_sub(ERREURS_LIGNES)..].join(" | ")
}

struct Tache {
    rang: u64,
    processus: tokio::process::Child,
    erreurs: Option<JoinHandle<String>>,
    reprise: Option<i64>,
    efface: Option<(i64, f64)>,
    dossier: PathBuf,
    parametres: Parametres,
    depuis: SystemTime,
    lecteurs: usize,
    sommet: usize,
}

impl Tache {
    fn statut(&mut self) -> Etat {
        match self.processus.try_wait() {
            Ok(None) => Etat::EnCours,
            Ok(Some(s)) if s.success() => Etat::Termine,
            _ => {
                if let Some(erreurs) = self.erreurs.take() {
                    let (rang, nature) = (self.rang, nature(&self.parametres));
                    tokio::spawn(async move {
                        let lignes = erreurs.await.unwrap_or_default();
                        tracing::warn!("transcodage t{rang} en échec : {nature} : {lignes}");
                    });
                }
                Etat::Echec
            }
        }
    }

    fn signaler(&self, signal: Signal) -> bool {
        self.processus
            .id()
            .and_then(|p| Pid::from_raw(p as i32))
            .is_some_and(|p| kill_process(p, signal).is_ok())
    }

    fn reprendre(&mut self) {
        if self.reprise.is_some() && self.signaler(Signal::CONT) {
            self.reprise = None;
        }
    }

    fn debut_disponible(&self) -> f64 {
        self.efface.map_or(self.parametres.origine, |(_, d)| d)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Abonnement {
    pub avance: f64,
    pub premier: i64,
    pub duree: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum Couverture {
    Par(u64, f64),
    Aucune,
    ApresLaFin,
}

struct Abonne {
    tache: u64,
    abonnement: Abonnement,
    lu: Option<i64>,
}

impl Abonne {
    fn lu_jusqu_a(&self, segments: &[(String, f64)]) -> Option<f64> {
        let lu = self.lu?;
        segments
            .iter()
            .rev()
            .find(|(nom, _)| indice_de_segment(nom).is_some_and(|i| i <= lu))
            .map(|(_, fin)| *fin)
    }

    fn depart(&self, p: &Parametres) -> f64 {
        let a = &self.abonnement;
        if p.sur_grille() {
            a.premier as f64 * PAS_GRILLE + a.avance - p.origine
        } else {
            a.avance
        }
    }
}

#[derive(Default)]
struct Registre {
    taches: HashMap<u64, Tache>,
    flux: HashMap<String, Abonne>,
}

impl Registre {
    fn tache(&mut self, flux: &str) -> Option<&mut Tache> {
        let rang = self.flux.get(flux)?.tache;
        self.taches.get_mut(&rang)
    }

    fn en_cours(&mut self, copie: bool, sauf: Option<u64>) -> usize {
        self.taches
            .iter_mut()
            .filter(|(rang, t)| Some(**rang) != sauf && t.parametres.copie_video == copie)
            .filter_map(|(_, t)| (t.statut() == Etat::EnCours).then_some(()))
            .count()
    }

    fn complet(&mut self, p: &Parametres, max: usize, sauf: Option<u64>) -> bool {
        let max = if p.copie_video { MAX_RECOPIES } else { max };
        self.en_cours(p.copie_video, sauf) >= max
    }

    fn lecteurs_de(&self, rang: u64) -> impl Iterator<Item = &Abonne> {
        self.flux.values().filter(move |a| a.tache == rang)
    }

    fn detacher(&mut self, flux: &str) -> Option<(u64, Tache)> {
        let rang = self.flux.remove(flux)?.tache;
        let t = self.taches.get_mut(&rang)?;
        t.lecteurs = t.lecteurs.saturating_sub(1);
        if t.lecteurs > 0 {
            return None;
        }
        self.taches.remove(&rang).map(|t| (rang, t))
    }

    fn retirer(&mut self, rang: u64) -> Option<(Tache, Vec<String>)> {
        let lecteurs: Vec<String> = self
            .flux
            .iter()
            .filter(|(_, a)| a.tache == rang)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &lecteurs {
            self.flux.remove(id);
        }
        self.taches.remove(&rang).map(|t| (t, lecteurs))
    }

    fn attacher(&mut self, flux: &str, rang: u64, abonnement: Abonnement) -> bool {
        let Some(t) = self.taches.get_mut(&rang) else {
            return false;
        };
        t.lecteurs += 1;
        t.sommet = t.sommet.max(t.lecteurs);
        self.flux.insert(
            flux.to_string(),
            Abonne {
                tache: rang,
                abonnement,
                lu: None,
            },
        );
        true
    }
}

pub struct Transcodeur {
    racine: PathBuf,
    registre: Mutex<Registre>,
    rangs: AtomicU64,
    sauts: tokio::sync::Mutex<()>,
}

#[derive(Clone, Debug)]
pub struct Instantane {
    pub rang: u64,
    pub pid: Option<u32>,
    pub parametres: Parametres,
    pub dossier: PathBuf,
    pub depuis: SystemTime,
    pub flux: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Etat {
    EnCours,
    Termine,
    Echec,
    Absent,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refus {
    Charge,
    Erreur(String),
}

pub fn nature(p: &Parametres) -> String {
    let palier = p
        .hauteur
        .map_or("originale".to_string(), |h| format!("{h}p"));
    if p.copie_video {
        format!("source {}, recopie, {palier}", p.codec_video)
    } else {
        format!(
            "source {}, réencodage {}, {palier}",
            p.codec_video,
            p.mode.code()
        )
    }
}

fn lancer(
    ffmpeg: &str,
    p: &Parametres,
    dossier: &Path,
) -> Result<(tokio::process::Child, Option<JoinHandle<String>>), String> {
    let mut processus = tokio::process::Command::new(ffmpeg)
        .args(arguments(p, dossier))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("ffmpeg : {e}"))?;
    let erreurs = processus
        .stderr
        .take()
        .map(|sortie| tokio::spawn(dernieres_lignes(sortie)));
    Ok((processus, erreurs))
}

async fn taille_de(dossier: &Path) -> u64 {
    let mut total = 0;
    if let Ok(mut f) = tokio::fs::read_dir(dossier).await {
        while let Ok(Some(e)) = f.next_entry().await {
            total += e.metadata().await.map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

impl Transcodeur {
    pub fn nouveau(racine: PathBuf) -> Self {
        Self {
            racine,
            registre: Mutex::default(),
            rangs: AtomicU64::new(0),
            sauts: tokio::sync::Mutex::default(),
        }
    }

    fn verrou(&self) -> MutexGuard<'_, Registre> {
        self.registre.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub async fn preparer(&self) {
        let _ = tokio::fs::remove_dir_all(&self.racine).await;
        if let Err(e) = tokio::fs::create_dir_all(&self.racine).await {
            tracing::error!("dossier de transcodage {} : {e}", self.racine.display());
        }
    }

    async fn finir(&self, rang: u64, mut t: Tache) {
        t.statut();
        let _ = t.processus.start_kill();
        let _ = t.processus.wait().await;
        let playlist = t.dossier.join(PLAYLIST);
        let (produit, _) = tokio::fs::read_to_string(&playlist)
            .await
            .map(|texte| duree_playlist(&texte))
            .unwrap_or_default();
        let ecoule = tokio::fs::metadata(&playlist)
            .await
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.duration_since(t.depuis).ok())
            .map_or(0.0, |d| d.as_secs_f64());
        let vitesse = if ecoule > 0.0 { produit / ecoule } else { 0.0 };
        tracing::info!(
            "transcodage t{rang} arrêté : {}, {produit:.0} s produites en {ecoule:.0} s (x{vitesse:.1}), {} lecteur(s) au plus",
            nature(&t.parametres),
            t.sommet
        );
        let _ = tokio::fs::remove_dir_all(&t.dossier).await;
    }

    pub fn sauts(&self) -> &tokio::sync::Mutex<()> {
        &self.sauts
    }

    pub async fn couverture(&self, p: &Parametres, position: f64) -> Couverture {
        let mut candidats: Vec<(u64, PathBuf, f64, f64, bool)> = {
            let mut r = self.verrou();
            r.taches
                .iter_mut()
                .filter(|(_, t)| t.parametres.meme_sortie(p))
                .filter_map(|(rang, t)| {
                    let fini = match t.statut() {
                        Etat::EnCours => false,
                        Etat::Termine => true,
                        _ => return None,
                    };
                    Some((
                        *rang,
                        t.dossier.clone(),
                        t.parametres.origine,
                        t.debut_disponible(),
                        fini,
                    ))
                })
                .collect()
        };
        candidats.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut apres_la_fin = false;
        for (rang, dossier, origine, disponible, fini) in candidats {
            let (duree, _) = tokio::fs::read_to_string(dossier.join(PLAYLIST))
                .await
                .map(|texte| duree_playlist(&texte))
                .unwrap_or_default();
            let couvert = origine + duree;
            if fini && position >= couvert {
                apres_la_fin = true;
                continue;
            }
            if disponible <= position + 0.001 && (fini || position <= couvert + MARGE_PARTAGE) {
                return Couverture::Par(rang, origine);
            }
        }
        if apres_la_fin {
            Couverture::ApresLaFin
        } else {
            Couverture::Aucune
        }
    }

    pub async fn partageable(&self, p: &Parametres, position: f64) -> Option<(u64, f64)> {
        match self.couverture(p, position).await {
            Couverture::Par(rang, origine) => Some((rang, origine)),
            _ => None,
        }
    }

    pub async fn rejoindre(&self, flux: &str, rang: u64, abonnement: Abonnement) -> bool {
        let (orpheline, ok) = {
            let mut r = self.verrou();
            if !r.taches.contains_key(&rang) {
                return false;
            }
            if let Some(a) = r.flux.get_mut(flux)
                && a.tache == rang
            {
                a.abonnement = abonnement;
                return true;
            }
            let orpheline = r.detacher(flux);
            let ok = r.attacher(flux, rang, abonnement);
            if ok && let Some(t) = r.taches.get(&rang) {
                tracing::info!("transcodage t{rang} partagé : {} lecteur(s)", t.lecteurs);
            }
            (orpheline, ok)
        };
        if let Some((r, t)) = orpheline {
            self.finir(r, t).await;
        }
        ok
    }

    pub async fn demarrer(
        &self,
        ffmpeg: &str,
        flux: &str,
        p: &Parametres,
        abonnement: Abonnement,
        max: usize,
    ) -> Result<PathBuf, Refus> {
        let rang = self.rangs.fetch_add(1, Ordering::SeqCst);
        let dossier = self.racine.join(format!("t{rang}"));
        tokio::fs::create_dir_all(&dossier)
            .await
            .map_err(|e| Refus::Erreur(format!("dossier temporaire : {e}")))?;
        let (resultat, orpheline) = {
            let mut r = self.verrou();
            let liberee = r.tache(flux).filter(|t| t.lecteurs == 1).map(|t| t.rang);
            if r.complet(p, max, liberee) {
                (Err(Refus::Charge), None)
            } else {
                let orpheline = r.detacher(flux);
                let resultat = lancer(ffmpeg, p, &dossier)
                    .map(|(processus, erreurs)| {
                        r.taches.insert(
                            rang,
                            Tache {
                                rang,
                                processus,
                                erreurs,
                                reprise: None,
                                efface: None,
                                dossier: dossier.clone(),
                                parametres: p.clone(),
                                depuis: SystemTime::now(),
                                lecteurs: 0,
                                sommet: 0,
                            },
                        );
                        r.attacher(flux, rang, abonnement);
                    })
                    .map_err(Refus::Erreur);
                (resultat, orpheline)
            }
        };
        if let Some((r, t)) = orpheline {
            self.finir(r, t).await;
        }
        match resultat {
            Ok(()) => {
                tracing::info!(
                    "transcodage t{rang} démarré : {}, depuis {:.1} s",
                    nature(p),
                    p.origine
                );
                Ok(dossier)
            }
            Err(e) => {
                let _ = tokio::fs::remove_dir_all(&dossier).await;
                Err(e)
            }
        }
    }

    pub fn relancer(
        &self,
        ffmpeg: &str,
        flux: &str,
        p: &Parametres,
        max: usize,
    ) -> Result<(), Refus> {
        let mut r = self.verrou();
        let rang = r.tache(flux).map(|t| t.rang);
        if r.complet(p, max, rang) {
            return Err(Refus::Charge);
        }
        let absent = || Refus::Erreur("transcodage absent".into());
        let t = r.tache(flux).ok_or_else(absent)?;
        t.statut();
        let _ = t.processus.start_kill();
        let _ = std::fs::remove_file(t.dossier.join(PLAYLIST));
        (t.processus, t.erreurs) = lancer(ffmpeg, p, &t.dossier).map_err(Refus::Erreur)?;
        (t.reprise, t.efface) = (None, None);
        t.parametres = p.clone();
        t.depuis = SystemTime::now();
        Ok(())
    }

    pub async fn arreter(&self, flux: &str) {
        let orpheline = self.verrou().detacher(flux);
        if let Some((rang, t)) = orpheline {
            self.finir(rang, t).await;
        }
    }

    pub fn etat(&self, flux: &str) -> Etat {
        let mut r = self.verrou();
        let Some(t) = r.tache(flux) else {
            return Etat::Absent;
        };
        t.statut()
    }

    pub fn noter_lecture(&self, flux: &str, nom: &str) {
        let Some(indice) = indice_de_segment(nom) else {
            return;
        };
        let mut r = self.verrou();
        if let Some(a) = r.flux.get_mut(flux) {
            a.lu = Some(indice);
        }
        if let Some(t) = r.tache(flux)
            && t.reprise.is_some_and(|i| indice >= i)
        {
            t.reprendre();
        }
    }

    pub fn reprendre(&self, flux: &str) {
        if let Some(t) = self.verrou().tache(flux) {
            t.reprendre();
        }
    }

    pub fn recopie_effacee(&self, flux: &str, nom: &str) -> bool {
        let mut r = self.verrou();
        let Some(t) = r.tache(flux).filter(|t| !t.parametres.sur_grille()) else {
            return false;
        };
        t.efface
            .zip(indice_de_segment(nom))
            .is_some_and(|((premier, _), i)| i < premier)
    }

    pub async fn freiner(&self) {
        let candidates: Vec<(u64, PathBuf, SystemTime)> = self
            .verrou()
            .taches
            .iter_mut()
            .filter(|(_, t)| t.reprise.is_none())
            .filter_map(|(rang, t)| {
                (t.statut() == Etat::EnCours).then(|| (*rang, t.dossier.clone(), t.depuis))
            })
            .collect();
        for (rang, dossier, depuis) in candidates {
            let Ok(texte) = tokio::fs::read_to_string(dossier.join(PLAYLIST)).await else {
                continue;
            };
            let segments = segments_de(&texte);
            let total = segments.last().map_or(0.0, |(_, fin)| *fin);
            let mut r = self.verrou();
            let Some(t) = r.taches.get(&rang).filter(|t| t.depuis == depuis) else {
                continue;
            };
            let lu = r
                .lecteurs_de(rang)
                .map(|a| {
                    a.lu_jusqu_a(&segments)
                        .unwrap_or_else(|| a.depart(&t.parametres))
                })
                .fold(0.0, f64::max);
            if total - lu < AVANCE_MAX {
                continue;
            }
            let avance_reprise = if t.parametres.copie_video {
                AVANCE_REPRISE
            } else {
                AVANCE_REPRISE_REENCODAGE
            };
            let reprise = segments
                .iter()
                .find(|(_, fin)| total - fin < avance_reprise)
                .and_then(|(nom, _)| indice_de_segment(nom));
            if reprise.is_some()
                && let Some(t) = r.taches.get_mut(&rang)
                && t.signaler(Signal::STOP)
            {
                t.reprise = reprise;
            }
        }
    }

    pub async fn effacer_lus(&self) {
        let taches: Vec<(u64, PathBuf, SystemTime)> = self
            .verrou()
            .taches
            .iter()
            .map(|(rang, t)| (*rang, t.dossier.clone(), t.depuis))
            .collect();
        for (rang, dossier, depuis) in taches {
            let Ok(texte) = tokio::fs::read_to_string(dossier.join(PLAYLIST)).await else {
                continue;
            };
            let segments = segments_de(&texte);
            let perimes = {
                let mut r = self.verrou();
                let limite = r
                    .lecteurs_de(rang)
                    .map(|a| a.lu_jusqu_a(&segments).unwrap_or(0.0))
                    .fold(f64::INFINITY, f64::min)
                    - MARGE_ARRIERE;
                let n = segments.partition_point(|(_, fin)| *fin <= limite);
                let Some(t) = r.taches.get_mut(&rang).filter(|t| t.depuis == depuis) else {
                    continue;
                };
                let efface = n
                    .checked_sub(1)
                    .and_then(|i| Some((indice_de_segment(&segments[i].0)? + 1, segments[i].1)))
                    .map(|(i, fin)| (i, t.parametres.origine + fin));
                if efface <= t.efface {
                    continue;
                }
                t.efface = efface;
                &segments[..n]
            };
            for (nom, _) in perimes {
                let _ = tokio::fs::remove_file(dossier.join(nom)).await;
            }
        }
    }

    pub fn dossier(&self, flux: &str) -> Option<PathBuf> {
        self.verrou().tache(flux).map(|t| t.dossier.clone())
    }

    pub fn parametres(&self, flux: &str) -> Option<Parametres> {
        self.verrou().tache(flux).map(|t| t.parametres.clone())
    }

    pub fn abonnement(&self, flux: &str) -> Option<Abonnement> {
        self.verrou().flux.get(flux).map(|a| a.abonnement)
    }

    pub fn rang(&self, flux: &str) -> Option<u64> {
        self.verrou().flux.get(flux).map(|a| a.tache)
    }

    pub fn lecteurs(&self, flux: &str) -> usize {
        self.verrou().tache(flux).map_or(0, |t| t.lecteurs)
    }

    pub fn identifiants(&self) -> Vec<String> {
        self.verrou().flux.keys().cloned().collect()
    }

    pub fn nombre(&self) -> usize {
        self.verrou().taches.len()
    }

    pub fn pid(&self, flux: &str) -> Option<u32> {
        self.verrou().tache(flux).and_then(|t| t.processus.id())
    }

    pub fn instantanes(&self) -> Vec<Instantane> {
        let r = self.verrou();
        let mut liste: Vec<Instantane> = r
            .taches
            .iter()
            .map(|(rang, t)| {
                let mut flux: Vec<String> = r
                    .flux
                    .iter()
                    .filter(|(_, a)| a.tache == *rang)
                    .map(|(id, _)| id.clone())
                    .collect();
                flux.sort();
                Instantane {
                    rang: *rang,
                    pid: t.processus.id(),
                    parametres: t.parametres.clone(),
                    dossier: t.dossier.clone(),
                    depuis: t.depuis,
                    flux,
                }
            })
            .collect();
        liste.sort_by_key(|i| i.rang);
        liste
    }

    pub async fn arreter_tache(&self, rang: u64) -> Option<Vec<String>> {
        let retiree = self.verrou().retirer(rang);
        let (t, mut lecteurs) = retiree?;
        self.finir(rang, t).await;
        lecteurs.sort();
        Some(lecteurs)
    }

    pub async fn taille(&self) -> u64 {
        let mut total = 0;
        let Ok(mut l) = tokio::fs::read_dir(&self.racine).await else {
            return 0;
        };
        while let Ok(Some(d)) = l.next_entry().await {
            total += taille_de(&d.path()).await;
        }
        total
    }

    pub async fn plafonner(&self, max: u64, recents: &HashSet<String>) -> Vec<String> {
        let mut arretes = Vec::new();
        while self.taille().await > max {
            let mut choix = None;
            for i in self.instantanes() {
                let suivie = i.flux.iter().any(|f| recents.contains(f));
                choix = choix.max(Some((!suivie, taille_de(&i.dossier).await, i.rang)));
            }
            let Some((_, _, rang)) = choix else {
                break;
            };
            arretes.extend(self.arreter_tache(rang).await.unwrap_or_default());
        }
        arretes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(mode: ModeMateriel, hauteur: Option<i64>) -> Parametres {
        Parametres {
            source: PathBuf::from("/medias/Film.mkv"),
            index_video: 0,
            index_audio: Some(2),
            hauteur,
            copie_video: false,
            codec_video: "h264".into(),
            debut: 124.0,
            origine: 124.0,
            mode,
            peripherique: "/dev/dri/renderD128".into(),
            vitesse: 0.0,
            threads: 0,
        }
    }

    fn abo(avance: f64) -> Abonnement {
        Abonnement {
            avance,
            ..Abonnement::default()
        }
    }

    fn ligne(p: &Parametres) -> String {
        arguments(p, Path::new("/tmp/e/f1")).join(" ")
    }

    #[test]
    fn vitesse_et_threads() {
        let mut p = params(ModeMateriel::Cpu, Some(720));
        let l = ligne(&p);
        assert!(!l.contains("-readrate") && !l.contains("-threads"), "{l}");
        p.vitesse = 2.0;
        p.threads = 4;
        let l = ligne(&p);
        assert!(
            l.contains("-copyts -readrate 2 -readrate_initial_burst 30 -i /medias/Film.mkv"),
            "{l}"
        );
        assert!(
            l.contains("-force_key_frames expr:gte(t,n_forced*4) -threads 4 "),
            "{l}"
        );
        p.mode = ModeMateriel::Vaapi;
        let l = ligne(&p);
        assert!(l.contains("-readrate 2") && !l.contains("-threads"), "{l}");
        p.copie_video = true;
        assert!(!ligne(&p).contains("-readrate"));
    }

    #[test]
    fn ligne_cpu() {
        let l = ligne(&params(ModeMateriel::Cpu, Some(720)));
        assert!(l.starts_with("-nostdin -hide_banner -loglevel error -ss 124.000000 -copyts -i /medias/Film.mkv -map 0:0 -map 0:2 "), "{l}");
        assert!(l.contains("-vf scale=-2:720,format=yuv420p -c:v libx264 -preset veryfast -profile:v high -b:v 4000k -maxrate 4000k -bufsize 8000k -g 600 -keyint_min 600 -sc_threshold 0 -force_key_frames expr:gte(t,n_forced*4)"), "{l}");
        assert!(
            l.contains("-output_ts_offset 10 -f hls -hls_time 3 ")
                && l.contains("-hls_segment_type mpegts -start_number 31 "),
            "{l}"
        );
        assert!(l.contains("-c:a aac -ac 2 -b:a 160k"), "{l}");
        assert!(
            l.ends_with("-hls_segment_filename /tmp/e/f1/seg%05d.ts /tmp/e/f1/index.m3u8"),
            "{l}"
        );
        assert!(!l.contains("hwaccel"), "{l}");
    }

    #[test]
    fn ligne_cpu_grande_image() {
        for (hauteur, plafond) in [(None, "12000k"), (Some(1080), "8000k")] {
            let l = ligne(&params(ModeMateriel::Cpu, hauteur));
            assert!(
                l.contains(&format!(
                    "-preset superfast -profile:v high -crf 20 -maxrate {plafond} "
                )),
                "{l}"
            );
            assert!(!l.contains("-b:v"), "{l}");
        }
    }

    #[test]
    fn ligne_vaapi() {
        let l = ligne(&params(ModeMateriel::Vaapi, Some(1080)));
        assert!(l.contains("-hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi -ss"), "{l}");
        assert!(
            l.contains("-vf scale_vaapi=w=-2:h=1080:format=nv12 -c:v h264_vaapi -b:v 8000k"),
            "{l}"
        );
        let l = ligne(&params(ModeMateriel::Vaapi, None));
        assert!(
            l.contains("-vf scale_vaapi=format=nv12 -c:v h264_vaapi -b:v 12000k"),
            "{l}"
        );
    }

    #[test]
    fn ligne_qsv() {
        let l = ligne(&params(ModeMateriel::Qsv, Some(480)));
        assert!(
            l.contains("-hwaccel qsv -qsv_device /dev/dri/renderD128 -hwaccel_output_format qsv"),
            "{l}"
        );
        assert!(
            l.contains("-vf scale_qsv=w=-2:h=480 -c:v h264_qsv -preset veryfast -b:v 1500k"),
            "{l}"
        );
    }

    #[test]
    fn ligne_nvenc() {
        let l = ligne(&params(ModeMateriel::Nvenc, Some(720)));
        assert!(
            l.contains("-hwaccel cuda -hwaccel_output_format cuda"),
            "{l}"
        );
        assert!(!l.contains("renderD128"), "{l}");
        assert!(
            l.contains(
                "-vf scale_cuda=-2:720:format=yuv420p -c:v h264_nvenc -preset p4 -b:v 4000k"
            ),
            "{l}"
        );
    }

    #[test]
    fn ligne_copie_sans_audio_ni_debut() {
        let mut p = params(ModeMateriel::Vaapi, None);
        p.copie_video = true;
        p.index_audio = None;
        p.debut = 0.0;
        let l = ligne(&p);
        assert!(
            l.contains("-i /medias/Film.mkv -map 0:0 -c:v copy -sn"),
            "{l}"
        );
        assert!(
            !l.contains("hwaccel") && !l.contains("-ss") && !l.contains("-c:a"),
            "{l}"
        );
        assert!(
            l.contains("-hls_time 4 ") && l.ends_with("-hls_segment_type mpegts -hls_segment_filename /tmp/e/f1/seg%05d.ts /tmp/e/f1/index.m3u8"),
            "{l}"
        );
    }

    #[test]
    fn ligne_materielle_hors_grille() {
        let l = ligne(&params(ModeMateriel::Nvenc, Some(720)));
        assert!(
            l.contains("-ss 124.000000 -i ") && l.contains(" -g 48 ") && l.contains("-hls_time 4 "),
            "{l}"
        );
        assert!(
            !l.contains("-noaccurate_seek")
                && !l.contains("-copyts")
                && !l.contains("-start_number")
                && !l.contains("force_key_frames"),
            "{l}"
        );
    }

    #[test]
    fn ligne_copie_hevc_en_fmp4() {
        let mut p = params(ModeMateriel::Cpu, None);
        p.copie_video = true;
        p.codec_video = "hevc".into();
        p.debut = 61.5;
        let l = ligne(&p);
        assert!(
            l.contains("-noaccurate_seek -ss 61.500000 -i /medias/Film.mkv -map 0:0 -map 0:2 -c:v copy -tag:v hvc1 -c:a aac -ac 2 -b:a 160k"),
            "{l}"
        );
        assert!(
            l.ends_with("-hls_segment_type fmp4 -hls_fmp4_init_filename init.mp4 -hls_segment_filename /tmp/e/f1/seg%05d.m4s /tmp/e/f1/index.m3u8"),
            "{l}"
        );
        assert!(!l.contains("-copyts") && !l.contains("libx264"), "{l}");
        assert!(p.fmp4() && !p.sur_grille());
        assert_eq!(p.serie(), "d124000");
        assert_eq!(params(ModeMateriel::Cpu, Some(720)).serie(), "g2");
    }

    #[test]
    fn liste_complete_d_un_reencodage() {
        assert_eq!(
            playlist_de_grille(1, 10.2),
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:5\n#EXT-X-MEDIA-SEQUENCE:1\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXTINF:4.000000,\nseg00001.ts\n#EXTINF:2.200000,\nseg00002.ts\n#EXT-X-ENDLIST\n"
        );
        let segments =
            |premier, duree| playlist_de_grille(premier, duree).matches("EXTINF").count();
        assert_eq!(segments(0, 8.0), 2);
        assert_eq!(segments(0, 8.3), 2);
        assert_eq!(segments(0, 8.6), 3);
        assert_eq!(segments(5, 8.0), 1);
        assert_eq!(indice_de_segment("seg00012.ts"), Some(12));
        assert_eq!(indice_de_segment("init.mp4"), None);
        assert_eq!(indice_de_segment("seg0001x.ts"), None);
    }

    #[test]
    fn grille_de_depart() {
        assert_eq!(depart_de_grille(0.0), 0.0);
        assert_eq!(depart_de_grille(3.99), 0.0);
        assert_eq!(depart_de_grille(125.5), 124.0);
        assert_eq!(depart_de_grille(-2.0), 0.0);
    }

    fn faux_ffmpeg(dossier: &Path) -> String {
        use std::os::unix::fs::PermissionsExt;
        let chemin = dossier.join("faux-ffmpeg");
        std::fs::write(&chemin, "#!/bin/sh\nexec sleep 60\n").unwrap();
        std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o755)).unwrap();
        chemin.to_string_lossy().to_string()
    }

    #[tokio::test]
    async fn un_seul_transcodage_pour_des_flux_identiques() {
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = faux_ffmpeg(outils.path());
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        let p = params(ModeMateriel::Cpu, Some(720));
        let dossier = t.demarrer(&ffmpeg, "a", &p, abo(1.5), 1).await.unwrap();
        let (rang, origine) = t.partageable(&p, 125.5).await.unwrap();
        assert_eq!(origine, 124.0);
        assert!(t.rejoindre("b", rang, abo(1.5)).await);
        assert_eq!((t.nombre(), t.lecteurs("a"), t.lecteurs("b")), (1, 2, 2));
        assert_eq!(t.pid("a"), t.pid("b"));
        assert_eq!(t.dossier("b"), Some(dossier.clone()));
        assert_eq!(t.abonnement("b"), Some(abo(1.5)));

        let mut autre_palier = p.clone();
        autre_palier.hauteur = Some(480);
        let mut autre_piste = p.clone();
        autre_piste.index_audio = Some(3);
        for autre in [&autre_palier, &autre_piste] {
            assert_eq!(t.partageable(autre, 125.5).await, None);
            assert_eq!(
                t.demarrer(&ffmpeg, "c", autre, abo(0.0), 1).await,
                Err(Refus::Charge)
            );
        }
        let autre = t
            .demarrer(&ffmpeg, "c", &autre_palier, abo(0.0), 2)
            .await
            .unwrap();
        assert_eq!((t.nombre(), t.lecteurs("c")), (2, 1));
        assert_ne!(autre, dossier);
        t.arreter("c").await;
        assert!(!autre.exists());

        t.arreter("a").await;
        assert_eq!((t.nombre(), t.lecteurs("b")), (1, 1));
        assert_eq!(t.etat("b"), Etat::EnCours);
        assert!(dossier.exists());
        assert_eq!(t.etat("a"), Etat::Absent);
        t.arreter("b").await;
        assert_eq!(t.nombre(), 0);
        assert!(!dossier.exists());
        assert!(!t.rejoindre("d", rang, abo(0.0)).await);
    }

    #[tokio::test]
    async fn partage_selon_la_position_demandee() {
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = faux_ffmpeg(outils.path());
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        let p = params(ModeMateriel::Cpu, Some(720));
        let dossier = t.demarrer(&ffmpeg, "a", &p, abo(0.0), 4).await.unwrap();
        assert!(t.partageable(&p, 123.0).await.is_none());
        assert!(t.partageable(&p, 124.0).await.is_some());
        assert!(t.partageable(&p, 132.0).await.is_some());
        assert!(t.partageable(&p, 133.0).await.is_none());
        std::fs::write(
            dossier.join(PLAYLIST),
            "#EXTM3U\n#EXTINF:4.004,\nseg00031.ts\n#EXTINF:96.0,\nseg00032.ts\n",
        )
        .unwrap();
        assert!(t.partageable(&p, 232.0).await.is_some());
        assert!(t.partageable(&p, 233.0).await.is_none());
        assert_eq!(t.couverture(&p, 233.0).await, Couverture::Aucune);

        let mut plus_loin = p.clone();
        plus_loin.debut = 200.0;
        plus_loin.origine = 200.0;
        t.demarrer(&ffmpeg, "b", &plus_loin, abo(0.0), 4)
            .await
            .unwrap();
        let (rang, origine) = t.partageable(&p, 201.0).await.unwrap();
        assert_eq!(origine, 200.0);
        assert!(t.rejoindre("a", rang, abo(1.0)).await);
        assert_eq!((t.nombre(), t.lecteurs("a")), (1, 2));
        assert!(!dossier.exists());

        let fini = t
            .demarrer(
                "true",
                "c",
                &{
                    let mut q = p.clone();
                    q.hauteur = Some(480);
                    q
                },
                abo(0.0),
                4,
            )
            .await
            .unwrap();
        let mut q = p.clone();
        q.hauteur = Some(480);
        std::fs::write(
            fini.join(PLAYLIST),
            "#EXTM3U\n#EXTINF:10.0,\nseg00031.ts\n#EXT-X-ENDLIST\n",
        )
        .unwrap();
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while t.etat("c") == Etat::EnCours {
            assert!(std::time::Instant::now() < limite);
            tokio::task::yield_now().await;
        }
        assert!(t.partageable(&q, 133.0).await.is_some());
        assert_eq!(t.couverture(&q, 134.0).await, Couverture::ApresLaFin);
        assert_eq!(t.couverture(&q, 100.0).await, Couverture::Aucune);

        let echec = t
            .demarrer(
                "false",
                "d",
                &{
                    let mut q = p.clone();
                    q.hauteur = Some(1080);
                    q
                },
                abo(0.0),
                4,
            )
            .await
            .unwrap();
        assert!(echec.exists());
        let mut q = p.clone();
        q.hauteur = Some(1080);
        while t.etat("d") == Etat::EnCours {
            assert!(std::time::Instant::now() < limite);
            tokio::task::yield_now().await;
        }
        assert!(t.partageable(&q, 124.0).await.is_none());
    }

    #[tokio::test]
    async fn plafond_depasse_arrete_le_plus_lourd_sans_lecteur_recent() {
        let racine = tempfile::tempdir().unwrap();
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        let p = params(ModeMateriel::Cpu, None);
        let mut dossiers = Vec::new();
        for (flux, octets) in [("suivi", 900), ("leger", 100), ("lourd", 500)] {
            let d = t.demarrer("true", flux, &p, abo(0.0), 9).await.unwrap();
            std::fs::write(d.join("seg00000.ts"), vec![0u8; octets]).unwrap();
            dossiers.push(d);
        }
        assert!(t.rejoindre("lourd2", 2, abo(0.0)).await);
        let recents = HashSet::from(["suivi".to_string()]);
        assert!(t.plafonner(1500, &recents).await.is_empty());
        assert_eq!(
            t.plafonner(1000, &recents).await,
            vec!["lourd".to_string(), "lourd2".to_string()]
        );
        assert!(!dossiers[2].exists() && dossiers[0].exists());
        assert_eq!(t.taille().await, 1000);
        assert_eq!(t.plafonner(950, &recents).await, vec!["leger".to_string()]);
        assert_eq!(t.plafonner(0, &recents).await, vec!["suivi".to_string()]);
        assert_eq!(t.nombre(), 0);
    }

    fn recopie() -> Parametres {
        Parametres {
            copie_video: true,
            debut: 0.0,
            origine: 0.0,
            ..params(ModeMateriel::Cpu, None)
        }
    }

    fn ecrire_segments(dossier: &Path, premier: usize, nombre: usize, duree: f64) {
        let mut texte = "#EXTM3U\n".to_string();
        for n in premier..premier + nombre {
            texte.push_str(&format!("#EXTINF:{duree:.6},\nseg{n:05}.ts\n"));
            std::fs::write(dossier.join(format!("seg{n:05}.ts")), [0u8; 10]).unwrap();
        }
        std::fs::write(dossier.join(PLAYLIST), texte).unwrap();
    }

    fn suspendu(t: &Transcodeur, flux: &str) -> bool {
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let voulu = t.verrou().tache(flux).unwrap().reprise.is_some();
        let pid = t.pid(flux).unwrap();
        loop {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            if stat.contains(") T ") == voulu {
                return voulu;
            }
            assert!(std::time::Instant::now() < limite, "{stat}");
            std::thread::yield_now();
        }
    }

    #[tokio::test]
    async fn les_recopies_et_les_ffmpeg_finis_ne_prennent_pas_de_place() {
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = faux_ffmpeg(outils.path());
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        let p = params(ModeMateriel::Cpu, Some(720));
        for n in 0..MAX_RECOPIES {
            t.demarrer(&ffmpeg, &format!("copie{n}"), &recopie(), abo(0.0), 1)
                .await
                .unwrap();
        }
        assert_eq!(
            t.demarrer(&ffmpeg, "trop", &recopie(), abo(0.0), 1).await,
            Err(Refus::Charge)
        );
        t.demarrer("true", "fini", &p, abo(0.0), 1).await.unwrap();
        while t.etat("fini") == Etat::EnCours {
            tokio::task::yield_now().await;
        }
        t.demarrer(&ffmpeg, "actif", &p, abo(0.0), 1).await.unwrap();
        assert_eq!(
            t.demarrer(&ffmpeg, "fini", &p, abo(0.0), 1).await,
            Err(Refus::Charge),
            "un saut qui relance ffmpeg respecte la limite"
        );
        assert_eq!(t.etat("fini"), Etat::Termine, "la lecture reste en place");
        assert_eq!(t.relancer(&ffmpeg, "fini", &p, 1), Err(Refus::Charge));
        t.relancer(&ffmpeg, "actif", &p, 1).unwrap();
        t.demarrer(&ffmpeg, "actif", &p, abo(0.0), 1).await.unwrap();
    }

    #[tokio::test]
    async fn recopie_suspendue_puis_reprise_avec_la_lecture() {
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = faux_ffmpeg(outils.path());
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        let d = t
            .demarrer(&ffmpeg, "a", &recopie(), abo(0.0), 1)
            .await
            .unwrap();
        ecrire_segments(&d, 0, 29, 10.0);
        t.freiner().await;
        assert!(!suspendu(&t, "a"), "290 s d'avance");
        ecrire_segments(&d, 0, 40, 10.0);
        t.freiner().await;
        assert!(suspendu(&t, "a"), "400 s d'avance");
        assert_eq!(t.etat("a"), Etat::EnCours);
        t.noter_lecture("a", "init.mp4");
        t.noter_lecture("a", "seg00021.ts");
        assert!(suspendu(&t, "a"));
        t.noter_lecture("a", "seg00022.ts");
        assert!(!suspendu(&t, "a"), "moins de 180 s d'avance");
        t.freiner().await;
        assert!(!suspendu(&t, "a"));

        t.noter_lecture("a", "seg00000.ts");
        t.freiner().await;
        assert!(suspendu(&t, "a"));
        t.reprendre("a");
        assert!(!suspendu(&t, "a"), "un segment attendu relance ffmpeg");
        t.freiner().await;
        assert!(suspendu(&t, "a"));
        assert!(t.rejoindre("b", 0, abo(350.0)).await);
        t.reprendre("b");
        t.freiner().await;
        assert!(!suspendu(&t, "a"), "le lecteur le plus avancé compte");
        t.arreter("b").await;
        t.freiner().await;
        assert!(suspendu(&t, "a"));
        let pid = t.pid("a").unwrap();
        t.arreter("a").await;
        assert!(!Path::new(&format!("/proc/{pid}")).exists() && !d.exists());

        let p = params(ModeMateriel::Cpu, Some(720));
        let d = t
            .demarrer(
                &ffmpeg,
                "c",
                &p,
                Abonnement {
                    premier: 31,
                    ..abo(0.0)
                },
                1,
            )
            .await
            .unwrap();
        ecrire_segments(&d, 31, 100, 4.0);
        t.freiner().await;
        assert!(suspendu(&t, "c"), "un réencodage a la même avance au plus");
        t.noter_lecture("c", "seg00057.ts");
        assert!(suspendu(&t, "c"), "292 s d'avance");
        t.noter_lecture("c", "seg00058.ts");
        assert!(!suspendu(&t, "c"), "moins de 290 s d'avance");
        t.noter_lecture("c", "seg00031.ts");
        t.freiner().await;
        assert!(suspendu(&t, "c"));
        assert_eq!(
            t.demarrer(&ffmpeg, "e", &p, abo(0.0), 1).await,
            Err(Refus::Charge),
            "un réencodage suspendu garde sa place"
        );
    }

    #[tokio::test]
    async fn segments_lus_par_tous_effaces_quand_la_place_manque() {
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = faux_ffmpeg(outils.path());
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        for (p, premier) in [
            (recopie(), 0),
            (params(ModeMateriel::Cpu, Some(720)), 31usize),
        ] {
            let nom = |n: usize| format!("seg{:05}.ts", premier + n);
            let d = t.demarrer(&ffmpeg, "a", &p, abo(0.0), 9).await.unwrap();
            let rang = t.rang("a").unwrap();
            assert!(t.rejoindre("b", rang, abo(0.0)).await);
            ecrire_segments(&d, premier, 200, 4.0);
            t.noter_lecture("a", &nom(149));
            t.effacer_lus().await;
            assert!(d.join(nom(0)).exists(), "un lecteur n'a encore rien lu");
            t.noter_lecture("b", &nom(99));
            t.effacer_lus().await;
            assert!(!d.join(nom(24)).exists() && d.join(nom(25)).exists());
            assert_eq!(t.recopie_effacee("a", &nom(24)), p.copie_video);
            assert!(!t.recopie_effacee("a", &nom(25)));
            assert_eq!(
                t.couverture(&p, p.origine + 99.0).await,
                Couverture::Aucune,
                "un retour dans la partie effacée relance un transcodage"
            );
            assert_eq!(
                t.couverture(&p, p.origine + 100.0).await,
                Couverture::Par(rang, p.origine)
            );
            t.noter_lecture("b", &nom(80));
            t.effacer_lus().await;
            assert!(t.recopie_effacee("a", &nom(24)) || p.sur_grille());
            t.arreter("a").await;
            t.arreter("b").await;
        }
    }

    #[derive(Clone, Default)]
    struct Journal(std::sync::Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Journal {
        fn write(&mut self, octets: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(octets);
            Ok(octets.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn dernieres_erreurs_de_ffmpeg_journalisees() {
        use std::os::unix::fs::PermissionsExt;
        let racine = tempfile::tempdir().unwrap();
        let outils = tempfile::tempdir().unwrap();
        let ffmpeg = outils.path().join("ffmpeg-bavard");
        std::fs::write(
            &ffmpeg,
            "#!/bin/sh\ni=0\nwhile [ $i -lt 20000 ]; do echo \"ligne $i\" >&2; i=$((i+1)); done\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&ffmpeg, std::fs::Permissions::from_mode(0o755)).unwrap();
        let journal = Journal::default();
        let copie = journal.clone();
        let _garde = tracing::subscriber::set_default(
            tracing_subscriber::fmt()
                .with_ansi(false)
                .with_writer(move || copie.clone())
                .finish(),
        );
        let t = Transcodeur::nouveau(racine.path().to_path_buf());
        t.preparer().await;
        t.demarrer(&ffmpeg.to_string_lossy(), "a", &recopie(), abo(0.0), 1)
            .await
            .unwrap();
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let texte = loop {
            t.freiner().await;
            let texte = String::from_utf8(journal.0.lock().unwrap().clone()).unwrap();
            if texte.contains("en échec") {
                break texte;
            }
            assert!(std::time::Instant::now() < limite, "{texte}");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        };
        assert_eq!(t.etat("a"), Etat::Echec);
        assert!(texte.contains("ligne 19990 | ") && texte.contains(" | ligne 19999"));
        assert!(!texte.contains("ligne 19989"), "{texte}");
        assert_eq!(texte.matches("en échec").count(), 1);
    }

    #[test]
    fn noms_de_segment() {
        assert_eq!(type_de_segment("seg00012.ts"), Some("video/mp2t"));
        assert_eq!(type_de_segment("seg00012.m4s"), Some("video/mp4"));
        assert_eq!(type_de_segment("init.mp4"), Some("video/mp4"));
        for n in [
            "init.mp4.tmp",
            "seg00012.mp4",
            "seg0001.m4s",
            "seg1.ts",
            "../seg00001.ts",
            "seg0001a.ts",
            "index.m3u8",
            "seg00001.ts.tmp",
        ] {
            assert!(!segment_valide(n), "{n}");
        }
    }
}
