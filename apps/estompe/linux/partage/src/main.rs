mod flux;
mod kwin;
#[path = "../../../windows/src-tauri/src/publication.rs"]
mod publication;

use flux::{canal, lire, Image};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{resize, FilterType};
use image::{DynamicImage, ExtendedColorType, RgbaImage};
use kwin::Kwin;
use livekit::webrtc::native::yuv_helper::argb_to_i420;
use livekit::webrtc::prelude::{I420Buffer, VideoEncoderBackend, VideoFrame, VideoResolution, VideoRotation};
use livekit::webrtc::video_source::native::NativeVideoSource;
use serde::Deserialize;
use std::io::{BufRead, Read, Write};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const APERCU_HAUTEUR: u32 = 180;
const APERCU_QUALITE: u8 = 75;
const APERCU_IPS: u32 = 30;
const APERCU_DELAI: Duration = Duration::from_secs(10);
const REPETITION: Duration = Duration::from_millis(500);

#[derive(Deserialize)]
struct Demande {
    url: String,
    token: String,
    id: String,
    fps: u32,
    height: u32,
    bitrate: u64,
    motion: bool,
}

type Derniere = Arc<Mutex<Option<(VideoFrame<I420Buffer>, Instant)>>>;

fn taille_reduite(largeur: u32, hauteur: u32, max: u32) -> (u32, u32) {
    if max == 0 || hauteur <= max {
        return (largeur, hauteur);
    }
    ((largeur as u64 * max as u64 / hauteur as u64).max(2) as u32 & !1, max & !1)
}

fn en_i420(image: &Image, hauteur_max: u32) -> I420Buffer {
    let (l, h) = (image.largeur, image.hauteur);
    let mut tampon = I420Buffer::new(l, h);
    let (py, pu, pv) = tampon.strides();
    let (y, u, v) = tampon.data_mut();
    argb_to_i420(image.pixels, image.pas, y, py, u, pu, v, pv, l as i32, h as i32);
    match taille_reduite(l, h, hauteur_max) {
        t if t == (l, h) => tampon,
        (l, h) => tampon.scale(l as i32, h as i32),
    }
}

fn en_jpeg(image: &Image) -> Result<Vec<u8>, String> {
    let lignes = image.pixels.chunks(image.pas as usize).take(image.hauteur as usize);
    let rgba = lignes.flat_map(|l| l[..image.largeur as usize * 4].as_chunks::<4>().0).flat_map(|p| [p[2], p[1], p[0], u8::MAX]).collect();
    let entiere = RgbaImage::from_raw(image.largeur, image.hauteur, rgba).ok_or("image incomplète")?;
    let (l, h) = taille_reduite(image.largeur, image.hauteur, APERCU_HAUTEUR);
    let rvb = DynamicImage::ImageRgba8(resize(&entiere, l, h, FilterType::Triangle)).to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, APERCU_QUALITE).encode(rvb.as_raw(), l, h, ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok(jpeg)
}

fn apercu(id: &str) -> Result<Vec<u8>, String> {
    let mut kwin = Kwin::connecter()?;
    let noeud = kwin.ouvrir(id)?;
    let (envoi, reception) = mpsc::channel();
    let (_arret, ecoute) = canal();
    std::thread::spawn(move || {
        let rendu = envoi.clone();
        if let Err(e) = lire(noeud, APERCU_IPS, ecoute, move |image| {
            let _ = rendu.send(en_jpeg(&image));
            false
        }) {
            let _ = envoi.send(Err(e));
        }
    });
    reception.recv_timeout(APERCU_DELAI).map_err(|e| e.to_string())?
}

fn repeter(source: &NativeVideoSource, derniere: &Derniere) {
    loop {
        std::thread::sleep(REPETITION / 5);
        let Ok(mut garde) = derniere.lock() else { return };
        if let Some((trame, envoi)) = garde.as_mut().filter(|(_, envoi)| envoi.elapsed() >= REPETITION) {
            source.capture_frame(trame);
            *envoi = Instant::now();
        }
    }
}

async fn publier(demande: Demande, fin: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let ips = demande.fps.clamp(1, 120);
    let mut kwin = Kwin::connecter()?;
    let noeud = kwin.ouvrir(&demande.id)?;
    let source = NativeVideoSource::new(VideoResolution { width: 1920, height: 1080 }, !demande.motion);
    let derniere = Derniere::default();
    let (arret, ecoute) = canal();
    let capture = tokio::task::spawn_blocking({
        let (source, derniere) = (source.clone(), derniere.clone());
        move || {
            lire(noeud, ips, ecoute, move |image| {
                let trame = VideoFrame::new(VideoRotation::VideoRotation0, en_i420(&image, demande.height));
                let Ok(mut garde) = derniere.lock() else { return false };
                source.capture_frame(&trame);
                *garde = Some((trame, Instant::now()));
                true
            })
        }
    });
    let salon = publication::publier_image(&demande.url, &demande.token, source.clone(), ips, demande.bitrate, VideoEncoderBackend::Hardware).await?;
    std::thread::spawn(move || repeter(&source, &derniere));
    std::thread::spawn({
        let arret = arret.clone();
        move || {
            kwin.attendre_la_fin();
            let _ = arret.send(());
        }
    });
    std::thread::spawn(move || {
        fin();
        let _ = arret.send(());
    });
    println!("PipeWire, encodeurs {:?}", VideoEncoderBackend::list_available().into_iter().collect::<Vec<_>>());
    let resultat = capture.await.map_err(|e| e.to_string())?;
    let _ = salon.close().await;
    resultat
}

fn lancer() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let sortie = |octets: &[u8]| std::io::stdout().write_all(octets).map_err(|e| e.to_string());
    match (args.next().as_deref(), args.next()) {
        (Some("sources"), pid) => sortie(&serde_json::to_vec(&Kwin::connecter()?.sources(pid.and_then(|p| p.parse().ok()))).map_err(|e| e.to_string())?),
        (Some("apercu"), Some(id)) => sortie(&apercu(&id)?),
        (Some("publier"), None) => {
            let mut ligne = String::new();
            std::io::stdin().lock().read_line(&mut ligne).map_err(|e| e.to_string())?;
            let demande = serde_json::from_str(&ligne).map_err(|e| e.to_string())?;
            let fin = || drop(std::io::stdin().lock().read_to_end(&mut Vec::new()));
            tokio::runtime::Runtime::new().map_err(|e| e.to_string())?.block_on(publier(demande, fin))
        }
        _ => Err("usage : plbls-partage sources [pid] | apercu <id> | publier".into()),
    }
}

fn main() {
    if let Err(e) = lancer() {
        eprintln!("{e}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_reduite_paire_sans_agrandir() {
        assert_eq!(taille_reduite(3840, 2160, 1080), (1920, 1080));
        assert_eq!(taille_reduite(1000, 3001, 1001), (332, 1000));
        assert_eq!(taille_reduite(801, 601, 720), (801, 601));
        assert_eq!(taille_reduite(3840, 2160, 0), (3840, 2160));
    }

    #[test]
    fn apercu_en_jpeg_malgre_le_pas_de_ligne() {
        let pixels = [[0, 0, 255, 0], [0, 0, 255, 0], [9, 9, 9, 9]].concat().repeat(2);
        let jpeg = en_jpeg(&Image { largeur: 2, hauteur: 2, pas: 12, pixels: &pixels }).unwrap();
        assert_eq!(jpeg[..2], [0xff, 0xd8]);
        assert_eq!(en_i420(&Image { largeur: 2, hauteur: 2, pas: 12, pixels: &pixels }, 0).data().0[..2], [82, 82]);
    }
}
