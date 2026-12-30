use crate::capture_mac::{application, ouvrir, Rappels, Reglage};
pub use crate::screen_native::commun::stop;
use crate::screen_native::{commun::*, ScreenNative};
use crate::son_mac::{self, Cible};
use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::prelude::{VideoEncoderBackend, VideoFrame, VideoResolution, VideoRotation};
use livekit::webrtc::video_frame::native::NativeBuffer;
use livekit::webrtc::video_source::native::NativeVideoSource;
use objc2_core_foundation::CFRetained;
use objc2_core_video::{kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, CVImageBuffer};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REPETITION: Duration = Duration::from_millis(500);
const SUIVI_SON: Duration = Duration::from_secs(1);
const VEILLE: Duration = Duration::from_millis(100);

struct Derniere(CFRetained<CVImageBuffer>, Instant);
unsafe impl Send for Derniere {}

fn envoyer(source: &NativeVideoSource, image: CFRetained<CVImageBuffer>) {
    let tampon = unsafe { NativeBuffer::from_cv_pixel_buffer(CFRetained::into_raw(image).as_ptr().cast()) };
    source.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, tampon));
}

fn trames(file: &mut VecDeque<i16>, canaux: &[Vec<f32>]) -> Vec<Vec<i16>> {
    let n = canaux.iter().map(Vec::len).min().unwrap_or(0);
    for i in 0..n {
        file.extend((0..CHANNELS as usize).map(|c| (canaux[c.min(canaux.len() - 1)][i].clamp(-1.0, 1.0) * i16::MAX as f32) as i16));
    }
    let taille = FRAME * CHANNELS as usize;
    (0..file.len() / taille).map(|_| file.drain(..taille).collect()).collect()
}

fn publier_trames(source: &NativeAudioSource, trames: Vec<Vec<i16>>) {
    for t in trames {
        let mut trame = AudioFrame::new(RATE, CHANNELS, FRAME as u32);
        trame.data = t.into();
        let _ = tauri::async_runtime::block_on(source.capture_frame(&trame));
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn start(state: &ScreenNative, app: tauri::AppHandle, url: String, token: String, id: String, fps: u32, height: u32, bitrate: u64, audio: bool, motion: bool, _voix: Option<u32>) -> Result<String, String> {
    stop(state);
    let drapeau = Arc::new(AtomicBool::new(false));
    let fini = publier(&url, &token, id, fps, height, bitrate, audio, motion, drapeau.clone()).await?;
    retenir(state, drapeau.clone())?;
    tauri::async_runtime::spawn(async move {
        let _ = fini.await;
        fin_sans_demande(&app, &drapeau);
    });
    Ok(format!("ScreenCaptureKit, encodeurs {:?}", VideoEncoderBackend::list_available().into_iter().collect::<Vec<_>>()))
}

#[allow(clippy::too_many_arguments)]
async fn publier(url: &str, token: &str, id: String, fps: u32, height: u32, bitrate: u64, audio: bool, motion: bool, drapeau: Arc<AtomicBool>) -> Result<tauri::async_runtime::JoinHandle<()>, String> {
    let fps = fps.clamp(1, 120);
    let source = NativeVideoSource::new(VideoResolution { width: 1920, height: 1080 }, !motion);
    let son = audio.then(source_son);
    let derniere = Arc::new(Mutex::new(None::<Derniere>));
    let rappels = Rappels {
        image: Box::new({
            let (source, derniere) = (source.clone(), derniere.clone());
            move |m| {
                let Some(image) = (unsafe { m.image_buffer() }) else { return };
                if let Ok(mut d) = derniere.lock() {
                    *d = Some(Derniere(image.clone(), Instant::now()));
                }
                envoyer(&source, image);
            }
        }),
        fin: Box::new({
            let drapeau = drapeau.clone();
            move |e| {
                crate::debuglog::log("info", "natif/partage", &format!("flux arrêté par macOS : {e}"));
                drapeau.store(true, Ordering::Relaxed);
            }
        }),
    };
    let reglage = Reglage { ips: fps, hauteur_max: height, format_image: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange };
    let sortie = son.clone();
    let (flux, mut captation) = tauri::async_runtime::spawn_blocking(move || {
        let flux = ouvrir(&id, &reglage, rappels)?;
        let captation = sortie.map(|source| {
            let file = Mutex::new(VecDeque::new());
            son_mac::ouvrir(application(&id).map_or(Cible::ToutSaufPlbls, Cible::Application), RATE, move |canaux| {
                if let Ok(mut file) = file.lock() {
                    publier_trames(&source, trames(&mut file, canaux));
                }
            })
        });
        Ok::<_, String>((flux, captation.transpose()?))
    })
    .await
    .map_err(|e| e.to_string())??;
    let room = publier_image(url, token, source.clone(), fps, bitrate, VideoEncoderBackend::Hardware).await?;
    if let Some(son) = son {
        publier_son(&room, son).await?;
    }
    Ok(tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let mut suivi = Instant::now();
            while !drapeau.load(Ordering::Relaxed) {
                std::thread::sleep(VEILLE);
                if suivi.elapsed() >= SUIVI_SON {
                    suivi = Instant::now();
                    captation.iter_mut().for_each(son_mac::Son::suivre);
                }
                let image = derniere.lock().ok().and_then(|mut d| {
                    let d = d.as_mut().filter(|d| d.1.elapsed() >= REPETITION)?;
                    d.1 = Instant::now();
                    Some(Derniere(d.0.clone(), d.1))
                });
                if let Some(Derniere(image, _)) = image {
                    envoyer(&source, image);
                }
            }
            drop((flux, captation));
        })
        .await;
        let _ = room.close().await;
    }))
}

pub async fn processus_voix(_: &tauri::WebviewWindow) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn son_decoupe_en_trames_de_dix_millisecondes() {
        let mut file = VecDeque::new();
        assert!(trames(&mut file, &[vec![1.0; 300], vec![-1.0; 300]]).is_empty());
        let t = trames(&mut file, &[vec![1.0; 700], vec![-1.0; 700]]);
        assert_eq!(t.iter().map(Vec::len).collect::<Vec<_>>(), [960, 960]);
        assert_eq!(t[1][..2], [i16::MAX, -i16::MAX]);
        assert_eq!(file.len(), 80);
        assert_eq!(trames(&mut file, &[vec![0.5; 480]]).len(), 1);
    }

    #[test]
    #[ignore = "demande un Mac, un serveur LiveKit et PARTAGE_URL, PARTAGE_JETON, PARTAGE_JETON_SPECTATEUR"]
    fn partage_recu_par_un_spectateur() {
        use futures_util::StreamExt;
        use livekit::prelude::*;
        use livekit::webrtc::video_stream::native::NativeVideoStream;
        let env = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("{n} absente"));
        let sources = crate::capture_mac::sources().unwrap();
        for s in &sources {
            println!("{} {} « {} » {} × {}", s.id, s.app, s.title, s.width, s.height);
        }
        let ecran = sources.iter().find(|s| s.kind == "screen").unwrap();
        assert_eq!(crate::capture_mac::thumb(&ecran.id).unwrap()[..2], [0xff, 0xd8]);
        tauri::async_runtime::block_on(async {
            let (_spectateur, mut evenements) = Room::connect(&env("PARTAGE_URL"), &env("PARTAGE_JETON_SPECTATEUR"), RoomOptions::default()).await.unwrap();
            let drapeau = Arc::new(AtomicBool::new(false));
            let fini = publier(&env("PARTAGE_URL"), &env("PARTAGE_JETON"), ecran.id.clone(), 30, 720, 3_000_000, true, false, drapeau.clone()).await.unwrap();
            let (mut image, mut son) = (None, false);
            while image.is_none() || !son {
                let Some(RoomEvent::TrackSubscribed { track, .. }) = evenements.recv().await else { continue };
                match track {
                    RemoteTrack::Video(v) => image = NativeVideoStream::new(v.rtc_track()).next().await.map(|f| (f.buffer.width(), f.buffer.height())),
                    RemoteTrack::Audio(_) => son = true,
                }
            }
            println!("reçu : {image:?}");
            assert!(image.unwrap().1 <= 720);
            drapeau.store(true, Ordering::Relaxed);
            fini.await.unwrap();
            let fenetre = sources.iter().find(|s| s.app == "TextEdit").unwrap();
            let fini = publier(&env("PARTAGE_URL"), &env("PARTAGE_JETON"), fenetre.id.clone(), 30, 720, 3_000_000, true, false, Arc::new(AtomicBool::new(false))).await.unwrap();
            println!("reçu : fenêtre partagée");
            std::process::Command::new("pkill").arg("TextEdit").status().unwrap();
            fini.await.unwrap();
            println!("reçu : fin après la fermeture de la fenêtre");
        });
    }
}
