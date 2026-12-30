use crate::capture::{jpeg, Source};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGDataProvider, CGImage, CGMainDisplayID};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamOutput, SCStreamOutputType, SCWindow,
};
use std::sync::mpsc::channel;
use std::time::Duration;

const ATTENTE: Duration = Duration::from_secs(10);
const FENETRE_MIN: (f64, f64) = (120.0, 80.0);
const HAUTEUR_MINIATURE: u32 = 180;

struct Partageable<T>(T);
unsafe impl<T> Send for Partageable<T> {}

fn erreur(e: *mut NSError) -> String {
    unsafe { e.as_ref() }.map_or_else(|| "réponse vide de macOS".into(), |e| format!("{} ({})", e.localizedDescription(), e.code()))
}

fn contenu() -> Result<Retained<SCShareableContent>, String> {
    let (tx, rx) = channel();
    let bloc = RcBlock::new(move |c: *mut SCShareableContent, e: *mut NSError| {
        let _ = tx.send(unsafe { Retained::retain(c) }.map(Partageable).ok_or_else(|| erreur(e)));
    });
    unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(true, false, &bloc) };
    rx.recv_timeout(ATTENTE).map_err(|_| "macOS ne répond pas".to_string())?.map(|c| c.0)
}

fn filtre_fenetre(fenetre: &SCWindow) -> Retained<SCContentFilter> {
    unsafe { SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), fenetre) }
}

fn filtre(id: &str) -> Result<Retained<SCContentFilter>, String> {
    let (genre, n) = id.split_once(':').ok_or("source inconnue")?;
    let n: u32 = n.parse().map_err(|_| "source inconnue")?;
    let contenu = contenu()?;
    unsafe {
        if genre == "m" {
            let ecran = contenu.displays().iter().find(|e| e.displayID() == n).ok_or("écran introuvable")?;
            return Ok(SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &ecran, &NSArray::new()));
        }
        let fenetre = contenu.windows().iter().find(|f| f.windowID() == n).ok_or("fenêtre introuvable")?;
        Ok(filtre_fenetre(&fenetre))
    }
}

fn taille(filtre: &SCContentFilter) -> (u32, u32) {
    let (cadre, echelle) = unsafe { (filtre.contentRect().size, filtre.pointPixelScale() as f64) };
    ((cadre.width * echelle).round() as u32, (cadre.height * echelle).round() as u32)
}

fn ramener((l, h): (u32, u32), max_h: u32) -> (usize, usize) {
    let (l, h) = if max_h > 0 && h > max_h { ((l as u64 * max_h as u64 / h as u64) as u32, max_h) } else { (l, h) };
    ((l & !1).max(2) as usize, (h & !1).max(2) as usize)
}

fn configuration(filtre: &SCContentFilter, max_h: u32) -> Retained<SCStreamConfiguration> {
    let (l, h) = ramener(taille(filtre), max_h);
    unsafe {
        let c = SCStreamConfiguration::new();
        c.setWidth(l);
        c.setHeight(h);
        c
    }
}

pub fn sources() -> Result<Vec<Source>, String> {
    let contenu = contenu()?;
    let mut out = vec![];
    unsafe {
        let principal = CGMainDisplayID();
        let ecrans = contenu.displays();
        for (i, e) in ecrans.iter().enumerate() {
            let (width, height) = taille(&SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &e, &NSArray::new()));
            let title = format!("Écran {}{}", i + 1, if e.displayID() == principal { " (principal)" } else { "" });
            out.push(Source { id: format!("m:{}", e.displayID()), kind: "screen", title, app: String::new(), width, height });
        }
        for f in contenu.windows().iter() {
            let (Some(app), Some(title)) = (f.owningApplication(), f.title().map(|t| t.to_string())) else { continue };
            let cadre = f.frame().size;
            let plein_ecran = ecrans.iter().any(|e| e.frame().size.width == cadre.width);
            if f.windowLayer() != 0 || app.processID() as u32 == std::process::id() || title.trim().is_empty() || cadre.width < FENETRE_MIN.0 || cadre.height < FENETRE_MIN.1 || !(f.isOnScreen() || plein_ecran) {
                continue;
            }
            let (width, height) = taille(&filtre_fenetre(&f));
            out.push(Source { id: format!("w:{}", f.windowID()), kind: "window", title, app: app.applicationName().to_string(), width, height });
        }
    }
    Ok(out)
}

fn rgba(image: &CGImage) -> Option<image::RgbaImage> {
    let (l, h, ligne) = (CGImage::width(Some(image)), CGImage::height(Some(image)), CGImage::bytes_per_row(Some(image)));
    let donnees = CGDataProvider::data(CGImage::data_provider(Some(image)).as_deref())?.to_vec();
    if ligne == 0 {
        return None;
    }
    let pixels = donnees.chunks(ligne).take(h).flat_map(|r| r.iter().take(l * 4).copied().collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut img = image::RgbaImage::from_raw(l as u32, h as u32, pixels)?;
    img.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Some(img)
}

pub fn thumb(id: &str) -> Result<Vec<u8>, String> {
    let filtre = filtre(id)?;
    let (tx, rx) = channel();
    let bloc = RcBlock::new(move |i: *mut CGImage, e: *mut NSError| {
        let _ = tx.send(unsafe { i.as_ref() }.and_then(rgba).ok_or_else(|| erreur(e)));
    });
    unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(&filtre, &configuration(&filtre, HAUTEUR_MINIATURE), Some(&bloc)) };
    jpeg(rx.recv_timeout(ATTENTE).map_err(|_| "macOS ne répond pas".to_string())??, 0, 70)
}

pub fn own() -> Result<Vec<u8>, String> {
    Err("capture de la fenêtre de Plbls absente sur Mac".into())
}

pub struct Rappels {
    pub image: Box<dyn Fn(&CMSampleBuffer) + Send + Sync>,
    pub son: Box<dyn Fn(&CMSampleBuffer) + Send + Sync>,
    pub fin: Box<dyn Fn(String) + Send + Sync>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = AnyThread]
    #[ivars = Rappels]
    struct Recepteur;

    unsafe impl NSObjectProtocol for Recepteur {}

    unsafe impl SCStreamOutput for Recepteur {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        unsafe fn recu(&self, _flux: &SCStream, morceau: &CMSampleBuffer, genre: SCStreamOutputType) {
            match genre {
                SCStreamOutputType::Screen => (self.ivars().image)(morceau),
                SCStreamOutputType::Audio => (self.ivars().son)(morceau),
                _ => {}
            }
        }
    }

    unsafe impl SCStreamDelegate for Recepteur {
        #[unsafe(method(stream:didStopWithError:))]
        unsafe fn arrete(&self, _flux: &SCStream, e: &NSError) {
            (self.ivars().fin)(format!("{} ({})", e.localizedDescription(), e.code()));
        }
    }
);

pub struct Reglage {
    pub ips: u32,
    pub hauteur_max: u32,
    pub son: Option<(u32, u32)>,
    pub format_image: u32,
}

pub struct Flux(Partageable<(Retained<SCStream>, Retained<Recepteur>)>);

pub fn ouvrir(id: &str, r: &Reglage, rappels: Rappels) -> Result<Flux, String> {
    let filtre = filtre(id)?;
    let recepteur: Retained<Recepteur> = unsafe { msg_send![super(Recepteur::alloc().set_ivars(rappels)), init] };
    let (tx, rx) = channel();
    let flux = unsafe {
        let c = configuration(&filtre, r.hauteur_max);
        c.setMinimumFrameInterval(CMTime::new(1, r.ips as i32));
        c.setPixelFormat(r.format_image);
        c.setShowsCursor(true);
        c.setQueueDepth(6);
        if let Some((frequence, canaux)) = r.son {
            c.setCapturesAudio(true);
            c.setSampleRate(frequence as isize);
            c.setChannelCount(canaux as isize);
            c.setExcludesCurrentProcessAudio(true);
        }
        let flux = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filtre, &c, Some(ProtocolObject::from_ref(&*recepteur)));
        let sortie = ProtocolObject::from_ref(&*recepteur);
        let types = [Some(SCStreamOutputType::Screen), r.son.map(|_| SCStreamOutputType::Audio)];
        for (genre, nom) in types.into_iter().zip(["plbls.partage.image", "plbls.partage.son"]).filter_map(|(g, n)| Some((g?, n))) {
            let file = dispatch2::DispatchQueue::new(nom, None);
            flux.addStreamOutput_type_sampleHandlerQueue_error(sortie, genre, Some(&file)).map_err(|e| e.localizedDescription().to_string())?;
        }
        let bloc = RcBlock::new(move |e: *mut NSError| {
            let _ = tx.send(if e.is_null() { Ok(()) } else { Err(erreur(e)) });
        });
        flux.startCaptureWithCompletionHandler(Some(&bloc));
        flux
    };
    let flux = Flux(Partageable((flux, recepteur)));
    rx.recv_timeout(ATTENTE).map_err(|_| "macOS ne répond pas".to_string())??;
    Ok(flux)
}

impl Drop for Flux {
    fn drop(&mut self) {
        let (tx, rx) = channel();
        let bloc = RcBlock::new(move |_: *mut NSError| {
            let _ = tx.send(());
        });
        unsafe { self.0 .0 .0.stopCaptureWithCompletionHandler(Some(&bloc)) };
        let _ = rx.recv_timeout(ATTENTE);
    }
}

pub fn pcm(morceau: &CMSampleBuffer) -> Vec<Vec<f32>> {
    use objc2_core_audio_types::{AudioBuffer, AudioBufferList};
    #[repr(C)]
    struct Liste {
        liste: AudioBufferList,
        suite: [AudioBuffer; 7],
    }
    unsafe {
        let mut l: Liste = std::mem::zeroed();
        let mut bloc = std::ptr::null_mut();
        let r = morceau.audio_buffer_list_with_retained_block_buffer(std::ptr::null_mut(), &raw mut l.liste, size_of::<Liste>(), None, None, 0, &mut bloc);
        let _garde = std::ptr::NonNull::new(bloc).map(|b| CFRetained::from_raw(b));
        if r != 0 {
            return vec![];
        }
        let tampons = std::slice::from_raw_parts((&raw const l.liste.mBuffers).cast::<AudioBuffer>(), (l.liste.mNumberBuffers as usize).min(8));
        tampons.iter().filter(|t| !t.mData.is_null()).map(|t| std::slice::from_raw_parts(t.mData.cast::<f32>(), t.mDataByteSize as usize / 4).to_vec()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_ramenee_a_la_hauteur_demandee_et_paire() {
        assert_eq!(ramener((3024, 1964), 1080), (1662, 1080));
        assert_eq!(ramener((1281, 721), 1080), (1280, 720));
        assert_eq!(ramener((1281, 721), 0), (1280, 720));
    }
}
