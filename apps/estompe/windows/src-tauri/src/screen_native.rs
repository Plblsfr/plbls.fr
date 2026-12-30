//! Partage d'écran natif (prototype EST-18) : la source choisie dans la liste Estompe est capturée ici, encodée en H.264
//! sur la carte graphique (`replay::diffusion`) ou, en repli, convertie en I420 par le processeur (`capture::run`), puis
//! publiée par un second participant LiveKit `<userId>#screen`, sans repasser par le webview. Windows (cible MSVC) et Mac (`screen_mac`), avec la
//! feature `livekit-native` ; ailleurs, les commandes renvoient une erreur et l'interface garde le partage du webview.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Drapeau d'arrêt du partage en cours.
#[derive(Default)]
#[cfg_attr(not(all(any(windows, target_os = "macos"), feature = "livekit-native")), allow(dead_code))] // lu seulement par le partage natif
pub struct ScreenNative(Mutex<Option<Arc<AtomicBool>>>);

#[cfg(all(any(windows, target_os = "macos"), feature = "livekit-native"))]
pub(crate) mod commun {
    use super::*;
    use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoding};
    use livekit::track::{LocalAudioTrack, LocalTrack, LocalVideoTrack, TrackSource};
    use livekit::webrtc::audio_source::native::NativeAudioSource;
    use livekit::webrtc::audio_source::{AudioSourceOptions, RtcAudioSource};
    use livekit::webrtc::prelude::{RtcVideoSource, VideoEncoderBackend};
    use livekit::webrtc::video_source::native::NativeVideoSource;
    use livekit::{Room, RoomOptions};
    use std::sync::atomic::Ordering;

    pub const RATE: u32 = 48_000;
    pub const CHANNELS: u32 = 2;
    pub const FRAME: usize = (RATE / 100) as usize; // 10 ms par canal : taille imposée à la source sans file d'attente

    pub async fn publier_image(url: &str, token: &str, source: NativeVideoSource, fps: u32, bitrate: u64, encodeur: VideoEncoderBackend) -> Result<Room, String> {
        let mut options = RoomOptions::default();
        options.auto_subscribe = false;
        let (room, _events) = Room::connect(url, token, options).await.map_err(|e| e.to_string())?;
        let track = LocalVideoTrack::create_video_track("écran", RtcVideoSource::Native(source));
        room.local_participant()
            .publish_track(LocalTrack::Video(track), TrackPublishOptions {
                    source: TrackSource::Screenshare,
                    video_codec: VideoCodec::H264,
                    simulcast: false,
                    video_encoding: Some(VideoEncoding { max_bitrate: bitrate, max_framerate: fps as f64 }),
                    video_encoder: encodeur,
                    ..Default::default()
                })
            .await
            .map_err(|e| e.to_string())?;
        Ok(room)
    }

    pub fn source_son() -> NativeAudioSource {
        NativeAudioSource::new(AudioSourceOptions::default(), RATE, CHANNELS, 0) // sans traitement : c'est du son d'application
    }

    pub async fn publier_son(room: &Room, source: NativeAudioSource) -> Result<(), String> {
        let track = LocalAudioTrack::create_audio_track("écran (son)", RtcAudioSource::Native(source));
        room.local_participant()
            .publish_track(LocalTrack::Audio(track), TrackPublishOptions { source: TrackSource::ScreenshareAudio, ..Default::default() })
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn fin_sans_demande(app: &tauri::AppHandle, flag: &Arc<AtomicBool>) {
        use tauri::{Emitter, Manager};
        let state = app.state::<ScreenNative>();
        let courant = state.0.lock().ok().is_some_and(|mut g| g.as_ref().is_some_and(|f| Arc::ptr_eq(f, flag)) && g.take().is_some());
        if courant {
            crate::debuglog::log("info", "natif/partage", "arrêt de la source");
            let _ = app.emit("partage-natif-fin", ());
        }
    }

    pub fn retenir(state: &ScreenNative, flag: Arc<AtomicBool>) -> Result<(), String> {
        *state.0.lock().map_err(|e| e.to_string())? = Some(flag);
        Ok(())
    }

    pub fn stop(state: &ScreenNative) {
        if let Some(flag) = state.0.lock().ok().and_then(|mut g| g.take()) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(all(target_os = "macos", feature = "livekit-native"))]
use crate::screen_mac as imp;

#[cfg(all(windows, feature = "livekit-native"))]
mod imp {
    pub use super::commun::stop;
    use super::commun::*;
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use livekit::webrtc::native::yuv_helper::abgr_to_i420;
    use livekit::webrtc::prelude::{I420Buffer, VideoEncoderBackend, VideoFrame, VideoResolution, VideoRotation};
    use livekit::webrtc::audio_frame::AudioFrame;
    use livekit::webrtc::audio_source::native::NativeAudioSource;
    use livekit::webrtc::video_source::native::NativeVideoSource;

    /// Image RGBA (octets R, G, B, A, soit « ABGR » pour libyuv) en I420, ramenée à `max_h` pixels de haut si besoin (0 = taille d'origine).
    fn to_i420(img: &image::RgbaImage, max_h: u32) -> I420Buffer {
        let (w, h) = img.dimensions();
        let mut buf = I420Buffer::new(w, h);
        let (sy, su, sv) = buf.strides();
        let (y, u, v) = buf.data_mut();
        abgr_to_i420(img.as_raw(), w * 4, y, sy, u, su, v, sv, w as i32, h as i32);
        if max_h > 0 && h > max_h {
            buf.scale((w as u64 * max_h as u64 / h as u64).max(2) as i32 & !1, max_h as i32 & !1)
        } else {
            buf
        }
    }

    /// Son du partage (EST-52) : « process loopback » WASAPI (`son_wasapi::capturer`), converti en trames de 10 ms (PCM 16 bits) pour `source`.
    /// Fenêtre : le son de son processus (et de ses enfants) seul. Écran : tout le système sauf le processus navigateur de WebView2
    /// (qui joue la voix des participants et n'est pas forcément un enfant d'Estompe), pour ne pas la renvoyer dans le partage (écho).
    /// `ready` reçoit le résultat de l'ouverture, puis la boucle tourne jusqu'à `stop`.
    fn capture_audio(pid: u32, include_tree: bool, source: NativeAudioSource, stop: Arc<AtomicBool>, ready: std::sync::mpsc::Sender<Result<(), String>>) {
        use crate::son_wasapi::{capturer, pcm16};
        let frame_bytes = FRAME * CHANNELS as usize * 4;
        capturer(
            || wasapi::AudioClient::new_application_loopback_client(pid, include_tree).map_err(|e| e.to_string()),
            CHANNELS as usize,
            &stop,
            |r| {
                let _ = ready.send(r);
            },
            |queue| {
                while queue.len() >= frame_bytes {
                    let bytes: Vec<u8> = queue.drain(..frame_bytes).collect();
                    let mut frame = AudioFrame::new(RATE, CHANNELS, FRAME as u32);
                    frame.data = pcm16(&bytes).into();
                    if tauri::async_runtime::block_on(source.capture_frame(&frame)).is_err() {
                        return false;
                    }
                }
                true
            },
        );
    }

    type Materiel = (NativeVideoSource, Box<dyn Send>, String);

    #[cfg(feature = "instant-replay")]
    fn materiel(app: &tauri::AppHandle, id: &str, fps: u32, height: u32, bitrate: u64, stop: &Arc<AtomicBool>) -> Result<Materiel, String> {
        use crate::replay::diffusion::{self, Cible, Reglage};
        use livekit::webrtc::video_frame::{EncodedFrameType, EncodedVideoCodec, EncodedVideoFrame};
        use std::time::{SystemTime, UNIX_EPOCH};
        use tauri::Manager;
        let (genre, n) = id.split_once(':').ok_or("source inconnue")?;
        let n: u32 = n.parse().map_err(|_| "source inconnue")?;
        let cible = match genre {
            "w" => Cible::Fenetre(n as i32 as isize),
            "m" => Cible::Ecran(n as i32 as isize),
            _ => return Err("source inconnue".into()),
        };
        let source = NativeVideoSource::new_encoded(VideoResolution { width: 1920, height: 1080 });
        let base = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as i64);
        let (envoi, demande, drapeau) = (source.clone(), source.clone(), stop.clone());
        let reglage = Reglage {
            cible,
            ips: fps,
            hauteur_max: height,
            debit_kbps: (bitrate / 1000).min(u32::MAX as u64) as u32,
            journaux: app.path().app_log_dir().ok(),
            version: app.package_info().version.to_string(),
        };
        let d = diffusion::demarrer(
            reglage,
            Box::new(move |donnees, pts, cle, (width, height)| {
                envoi.capture_encoded_frame(&EncodedVideoFrame {
                    codec: EncodedVideoCodec::H264,
                    payload: donnees,
                    timestamp_us: base + pts / 10,
                    frame_type: if cle { EncodedFrameType::Key } else { EncodedFrameType::Delta },
                    resolution: VideoResolution { width, height },
                    frame_metadata: None,
                })
            }),
            Box::new(move || (demande.take_keyframe_request(), demande.take_rate_control_request().map(|r| (r.target_bitrate_bps / 1000).min(u32::MAX as u64) as u32))),
            Box::new(move |_| drapeau.store(true, Ordering::Relaxed)),
        )?;
        let description = d.description.clone();
        Ok((source, Box::new(d), description))
    }

    #[cfg(not(feature = "instant-replay"))]
    fn materiel(_: &tauri::AppHandle, _: &str, _: u32, _: u32, _: u64, _: &Arc<AtomicBool>) -> Result<Materiel, String> {
        Err("chaîne matérielle absente de ce build (feature instant-replay)".into())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start(state: &ScreenNative, app: tauri::AppHandle, url: String, token: String, id: String, fps: u32, height: u32, bitrate: u64, audio: bool, motion: bool, voix: Option<u32>) -> Result<String, String> {
        stop(state);
        let appli = app.clone();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (materiel_id, drapeau) = (id.clone(), stop_flag.clone());
        let ouvert = tauri::async_runtime::spawn_blocking(move || materiel(&app, &materiel_id, fps, height, bitrate, &drapeau)).await.map_err(|e| e.to_string())?;
        let (source, chaine, mode) = match ouvert {
            Ok((source, chaine, description)) => (source, Some(chaine), format!("encodage matériel : {description}")),
            Err(e) => {
                crate::debuglog::log("warn", "natif/partage", &format!("chaîne matérielle indisponible, repli sur l'encodage logiciel : {e}"));
                let encodeurs = VideoEncoderBackend::list_available().into_iter().collect::<Vec<_>>();
                (NativeVideoSource::new(VideoResolution { width: 1920, height: 1080 }, !motion), None, format!("encodage logiciel ({e}), encodeurs {encodeurs:?}"))
            }
        };
        let encodeur = if chaine.is_some() { VideoEncoderBackend::PreEncoded } else { VideoEncoderBackend::Hardware };
        let room = publier_image(&url, &token, source.clone(), fps, bitrate, encodeur).await?;

        if audio {
            let (pid, include) = crate::capture::window_pid(&id).map_or((voix.unwrap_or_else(std::process::id), false), |p| (p, true));
            let source = source_son();
            let sortie = source.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let flag = stop_flag.clone();
            std::thread::spawn(move || capture_audio(pid, include, sortie, flag, tx));
            let opened = rx.recv().map_err(|e| e.to_string()).and_then(|r| r);
            if let Err(e) = opened {
                stop_flag.store(true, Ordering::Relaxed);
                let _ = room.close().await;
                return Err(format!("capture du son impossible (Windows 10 2004 ou plus requis) : {e}"));
            }
            publier_son(&room, source).await.inspect_err(|_| stop_flag.store(true, Ordering::Relaxed))?;
        }
        retenir(state, stop_flag.clone())?;
        if let Some(chaine) = chaine {
            tauri::async_runtime::spawn(async move {
                let drapeau = stop_flag.clone();
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    while !drapeau.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    drop(chaine);
                })
                .await;
                let _ = room.close().await;
                fin_sans_demande(&appli, &stop_flag);
            });
            return Ok(mode);
        }
        tauri::async_runtime::spawn(async move {
            let flag = stop_flag.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let interval = Duration::from_micros(1_000_000 / fps.clamp(1, 120) as u64);
                let mut next = Instant::now();
                // Mesures pour le mode debug (EST-50) : images reçues de la capture, publiées, et durée moyenne / max de conversion + envoi.
                let (mut t0, mut got, mut sent, mut sum, mut max) = (Instant::now(), 0u32, 0u32, Duration::ZERO, Duration::ZERO);
                crate::capture::run(&id, &flag, &AtomicU32::new(fps.clamp(1, 120)), |img| {
                    let now = Instant::now();
                    got += 1;
                    if now.duration_since(t0) >= Duration::from_secs(2) {
                        let s = now.duration_since(t0).as_secs_f64();
                        crate::debuglog::log("info", "natif/partage", &format!(
                            "mesures : capture {:.0} i/s ({}x{}), publié {:.0} i/s (cible {fps}), conversion+envoi moy. {:.1} ms, max {:.1} ms",
                            got as f64 / s, img.width(), img.height(), sent as f64 / s, sum.as_secs_f64() * 1000.0 / sent.max(1) as f64, max.as_secs_f64() * 1000.0));
                        (t0, got, sent, sum, max) = (now, 0, 0, Duration::ZERO, Duration::ZERO);
                    }
                    if now + interval / 4 < next {
                        return true;
                    }
                    next = (next + interval).max(now.checked_sub(interval).unwrap_or(now));
                    source.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, to_i420(&img, height)));
                    let d = now.elapsed();
                    sent += 1;
                    sum += d;
                    max = max.max(d);
                    true
                })
            })
            .await;
            let _ = room.close().await;
            fin_sans_demande(&appli, &stop_flag);
        });
        Ok(mode)
    }

    /// Processus navigateur de WebView2 : c'est lui (et ses processus audio) qui joue le son de l'appel.
    pub async fn processus_voix(fenetre: &tauri::WebviewWindow) -> Option<u32> {
        let (tx, rx) = std::sync::mpsc::channel();
        fenetre
            .with_webview(move |wv| unsafe {
                let mut pid = 0u32;
                let ok = wv.controller().CoreWebView2().and_then(|w| w.BrowserProcessId(&mut pid)).is_ok();
                let _ = tx.send((ok && pid != 0).then_some(pid));
            })
            .ok()?;
        tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(2)).ok().flatten()).await.ok().flatten()
    }
}

#[cfg(not(all(any(windows, target_os = "macos"), feature = "livekit-native")))]
mod imp {
    use super::*;
    #[allow(clippy::too_many_arguments)]
    pub async fn start(_: &ScreenNative, _: tauri::AppHandle, _: String, _: String, _: String, _: u32, _: u32, _: u64, _: bool, _: bool, _: Option<u32>) -> Result<String, String> {
        Err("partage d'écran natif indisponible : installeur compilé sans la feature livekit-native (variable de dépôt NATIVE_ALPHA=1 absente)".into())
    }
    pub async fn processus_voix(_: &tauri::WebviewWindow) -> Option<u32> {
        None
    }
    pub fn stop(_: &ScreenNative) {}
}

/// Publie la source `id` (écran `m:…` ou fenêtre `w:…`, voir `capture_sources`) avec le jeton du participant `#screen`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn screen_native_start(state: tauri::State<'_, ScreenNative>, fenetre: tauri::WebviewWindow, url: String, token: String, id: String, fps: u32, height: u32, bitrate: u64, audio: bool, motion: bool) -> Result<String, String> {
    use tauri::Manager;
    crate::debuglog::log("info", "natif/partage", &format!("démarrage : source {id}, {fps} i/s, {height} px, {bitrate} bit/s, son {audio}, fluidité {motion}"));
    let voix = if audio { imp::processus_voix(&fenetre).await } else { None };
    if audio {
        crate::debuglog::log("info", "natif/partage", &format!("son : processus exclu {}, Estompe {}", voix.map_or("inconnu".into(), |p| p.to_string()), std::process::id()));
    }
    let r = imp::start(&state, fenetre.app_handle().clone(), url, token, id, fps, height, bitrate, audio, motion, voix).await;
    match &r {
        Ok(mode) => crate::debuglog::log("info", "natif/partage", &format!("publié, {mode}")),
        Err(e) => crate::debuglog::log("error", "natif/partage", &format!("échec : {e}")),
    }
    r
}

#[tauri::command]
pub fn screen_native_stop(state: tauri::State<ScreenNative>) {
    crate::debuglog::log("info", "natif/partage", "arrêt");
    imp::stop(&state)
}
