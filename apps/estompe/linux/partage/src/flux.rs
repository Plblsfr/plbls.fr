use pipewire as pw;
use pw::spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::param::ParamType;
use pw::spa::pod::{object, property, serialize::PodSerializer, Pod, Value};
use pw::spa::utils::{Direction, Fraction, Rectangle, SpaTypes};
use pw::stream::{StreamBox, StreamFlags, StreamState};
use std::cell::RefCell;
use std::rc::Rc;

extern "C" {
    #[link_name = "_ZN6webrtc18InitializePipeWireEv"]
    fn charger_pipewire_de_webrtc() -> bool;
}

const COTE_MAX: u32 = 16_384;

pub struct Image<'a> {
    pub largeur: u32,
    pub hauteur: u32,
    pub pas: u32,
    pub pixels: &'a [u8],
}

pub type Arret = pw::channel::Sender<()>;

fn format(ips: u32) -> Result<Vec<u8>, String> {
    let objet = object!(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        property!(FormatProperties::MediaType, Id, MediaType::Video),
        property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        property!(FormatProperties::VideoFormat, Choice, Enum, Id, VideoFormat::BGRx, VideoFormat::BGRx, VideoFormat::BGRA),
        property!(FormatProperties::VideoSize, Choice, Range, Rectangle, Rectangle { width: 1920, height: 1080 }, Rectangle { width: 1, height: 1 }, Rectangle { width: COTE_MAX, height: COTE_MAX }),
        property!(FormatProperties::VideoFramerate, Choice, Range, Fraction, Fraction { num: 0, denom: 1 }, Fraction { num: 0, denom: 1 }, Fraction { num: ips, denom: 1 }),
        property!(FormatProperties::VideoMaxFramerate, Choice, Range, Fraction, Fraction { num: ips, denom: 1 }, Fraction { num: 1, denom: 1 }, Fraction { num: ips, denom: 1 }),
    );
    PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &Value::Object(objet)).map(|(c, _)| c.into_inner()).map_err(|e| format!("{e:?}"))
}

pub fn canal() -> (Arret, pw::channel::Receiver<()>) {
    pw::channel::channel()
}

pub fn lire(noeud: u32, ips: u32, arret: pw::channel::Receiver<()>, mut image: impl FnMut(Image) -> bool + 'static) -> Result<(), String> {
    let texte = |e: pw::Error| e.to_string();
    if !unsafe { charger_pipewire_de_webrtc() } {
        return Err("PipeWire absent".into());
    }
    pw::init();
    let boucle = pw::main_loop::MainLoopRc::new(None).map_err(texte)?;
    let contexte = pw::context::ContextRc::new(&boucle, None).map_err(texte)?;
    let coeur = contexte.connect_rc(None).map_err(texte)?;
    let _arret = arret.attach(boucle.loop_(), {
        let boucle = boucle.clone();
        move |()| boucle.quit()
    });
    let erreur = Rc::new(RefCell::new(None));
    let flux = StreamBox::new(&coeur, "plbls-partage", pw::properties::properties! { *pw::keys::MEDIA_TYPE => "Video", *pw::keys::MEDIA_CATEGORY => "Capture", *pw::keys::MEDIA_ROLE => "Screen" }).map_err(texte)?;
    let _ecoute = flux
        .add_local_listener_with_user_data(VideoInfoRaw::default())
        .state_changed({
            let (boucle, erreur) = (boucle.clone(), erreur.clone());
            move |_, _, avant, apres| match apres {
                StreamState::Error(e) => {
                    *erreur.borrow_mut() = Some(e);
                    boucle.quit();
                }
                StreamState::Unconnected if avant != StreamState::Unconnected => boucle.quit(),
                _ => {}
            }
        })
        .param_changed(|_, info, id, param| {
            if let Some(param) = param.filter(|_| id == ParamType::Format.as_raw()) {
                let _ = info.parse(param);
            }
        })
        .process({
            let boucle = boucle.clone();
            move |flux, info| {
                let mut dernier = flux.dequeue_buffer();
                while let Some(suivant) = flux.dequeue_buffer() {
                    dernier = Some(suivant);
                }
                let Some(donnees) = dernier.as_mut().and_then(|t| t.datas_mut().first_mut()) else { return };
                let (debut, taille, pas) = (donnees.chunk().offset() as usize, donnees.chunk().size() as usize, donnees.chunk().stride());
                let Rectangle { width: largeur, height: hauteur } = info.size();
                let Ok(pas) = u32::try_from(pas) else { return };
                let Some(pixels) = donnees.data().and_then(|d| d.get(debut..debut.checked_add(taille)?)) else { return };
                if largeur < 2 || hauteur < 2 || pas < largeur * 4 || pixels.len() < pas as usize * hauteur as usize {
                    return;
                }
                if !image(Image { largeur, hauteur, pas, pixels }) {
                    boucle.quit();
                }
            }
        })
        .register()
        .map_err(texte)?;
    let format = format(ips)?;
    let format = Pod::from_bytes(&format).ok_or("format PipeWire invalide")?;
    flux.connect(Direction::Input, Some(noeud), StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS, &mut [format]).map_err(texte)?;
    boucle.run();
    let fin = erreur.borrow_mut().take();
    fin.map_or(Ok(()), Err)
}
