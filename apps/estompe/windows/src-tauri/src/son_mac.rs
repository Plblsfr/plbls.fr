use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use std::ffi::{c_void, CStr};
use std::ptr::{null, NonNull};
use std::sync::atomic::{AtomicU32, Ordering};

extern "C-unwind" {
    fn AudioHardwareCreateProcessTap(description: *mut AnyObject, tap: *mut AudioObjectID) -> i32;
    fn AudioHardwareDestroyProcessTap(tap: AudioObjectID) -> i32;
    fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32;
}

static SERIE: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy)]
pub enum Cible {
    Application(i32),
    ToutSaufPlbls,
}

pub struct Son {
    cible: Cible,
    processus: Vec<AudioObjectID>,
    description: Retained<AnyObject>,
    captation: AudioObjectID,
    appareil: AudioObjectID,
    lecture: AudioDeviceIOProcID,
}
unsafe impl Send for Son {}

fn verifier(code: i32, quoi: &str) -> Result<(), String> {
    if code == 0 { Ok(()) } else { Err(format!("{quoi} : erreur {code} de Core Audio")) }
}

fn adresse(selecteur: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selecteur, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain }
}

fn lire<T: Copy + Default>(objet: AudioObjectID, selecteur: AudioObjectPropertySelector) -> Option<T> {
    let (mut valeur, mut taille) = (T::default(), size_of::<T>() as u32);
    let code = unsafe { AudioObjectGetPropertyData(objet, NonNull::from(&mut adresse(selecteur)), 0, null(), NonNull::from(&mut taille), NonNull::from(&mut valeur).cast()) };
    (code == 0).then_some(valeur)
}

fn ecrire<T>(objet: AudioObjectID, selecteur: AudioObjectPropertySelector, mut valeur: T) -> i32 {
    unsafe { AudioObjectSetPropertyData(objet, NonNull::from(&mut adresse(selecteur)), 0, null(), size_of::<T>() as u32, NonNull::from(&mut valeur).cast()) }
}

fn processus_audio() -> Vec<AudioObjectID> {
    let (systeme, mut a, mut taille) = (kAudioObjectSystemObject as AudioObjectID, adresse(kAudioHardwarePropertyProcessObjectList), 0u32);
    unsafe {
        if AudioObjectGetPropertyDataSize(systeme, NonNull::from(&mut a), 0, null(), NonNull::from(&mut taille)) != 0 {
            return vec![];
        }
        let mut liste = vec![0 as AudioObjectID; taille as usize / size_of::<AudioObjectID>()];
        let Some(debut) = NonNull::new(liste.as_mut_ptr()) else { return vec![] };
        if AudioObjectGetPropertyData(systeme, NonNull::from(&mut a), 0, null(), NonNull::from(&mut taille), debut.cast()) != 0 {
            return vec![];
        }
        liste.truncate(taille as usize / size_of::<AudioObjectID>());
        liste
    }
}

fn processus_de(cible: Cible) -> Vec<AudioObjectID> {
    let responsable = |pid| unsafe { responsibility_get_pid_responsible_for_pid(pid) };
    let voulu = responsable(match cible {
        Cible::Application(pid) => pid,
        Cible::ToutSaufPlbls => std::process::id() as i32,
    });
    processus_audio().into_iter().filter(|p| lire::<i32>(*p, kAudioProcessPropertyPID).is_some_and(|pid| responsable(pid) == voulu)).collect()
}

fn liste(processus: &[AudioObjectID]) -> Retained<NSArray<NSNumber>> {
    NSArray::from_retained_slice(&processus.iter().map(|p| NSNumber::new_u32(*p)).collect::<Vec<_>>())
}

fn cle(c: &CStr) -> Retained<NSString> {
    NSString::from_str(&c.to_string_lossy())
}

pub fn ouvrir(cible: Cible, frequence: u32, recevoir: impl Fn(&[Vec<f32>]) + Send + Sync + 'static) -> Result<Son, String> {
    let classe: &AnyClass = class!(CATapDescription);
    let processus = processus_de(cible);
    unsafe {
        let nouveau: Allocated<AnyObject> = msg_send![classe, alloc];
        let description: Retained<AnyObject> = match cible {
            Cible::Application(_) => msg_send![nouveau, initStereoMixdownOfProcesses: &*liste(&processus)],
            Cible::ToutSaufPlbls => msg_send![nouveau, initStereoGlobalTapButExcludeProcesses: &*liste(&processus)],
        };
        let _: () = msg_send![&*description, setPrivate: true];
        let mut son = Son { cible, processus, description, captation: 0, appareil: 0, lecture: None };
        verifier(AudioHardwareCreateProcessTap(Retained::as_ptr(&son.description).cast_mut(), &mut son.captation), "captation")?;
        let uuid: Retained<NSUUID> = msg_send![&*son.description, UUID];
        let captation = NSDictionary::<NSString, AnyObject>::from_slices(
            &[&*cle(kAudioSubTapUIDKey), &*cle(kAudioSubTapDriftCompensationKey)],
            &[&**uuid.UUIDString(), &**NSNumber::new_bool(true)],
        );
        let uid = NSString::from_str(&format!("plbls-partage-{}-{}", std::process::id(), SERIE.fetch_add(1, Ordering::Relaxed)));
        let reglages = NSDictionary::<NSString, AnyObject>::from_slices(
            &[&*cle(kAudioAggregateDeviceNameKey), &*cle(kAudioAggregateDeviceUIDKey), &*cle(kAudioAggregateDeviceIsPrivateKey), &*cle(kAudioAggregateDeviceTapListKey)],
            &[&**uid, &**uid, &**NSNumber::new_bool(true), &**NSArray::from_retained_slice(&[captation])],
        );
        let reglages = &*Retained::as_ptr(&reglages).cast::<CFDictionary>();
        verifier(AudioHardwareCreateAggregateDevice(reglages, NonNull::from(&mut son.appareil)), "appareil")?;
        verifier(ecrire(son.appareil, kAudioDevicePropertyNominalSampleRate, frequence as f64), "fréquence")?;
        let bloc = RcBlock::new(move |_: NonNull<AudioTimeStamp>, entree: NonNull<AudioBufferList>, _: NonNull<AudioTimeStamp>, _: NonNull<AudioBufferList>, _: NonNull<AudioTimeStamp>| {
            recevoir(&canaux(entree.as_ptr()));
        });
        let file = dispatch2::DispatchQueue::new("plbls.partage.son", None);
        verifier(AudioDeviceCreateIOProcIDWithBlock(NonNull::from(&mut son.lecture), son.appareil, Some(&file), RcBlock::as_ptr(&bloc)), "lecture")?;
        verifier(AudioDeviceStart(son.appareil, son.lecture), "démarrage")?;
        Ok(son)
    }
}

unsafe fn canaux(entree: *const AudioBufferList) -> Vec<Vec<f32>> {
    let tampons = std::slice::from_raw_parts((&raw const (*entree).mBuffers).cast::<AudioBuffer>(), (*entree).mNumberBuffers as usize);
    tampons
        .iter()
        .filter(|t| !t.mData.is_null() && t.mNumberChannels > 0)
        .flat_map(|t| {
            let (n, x) = (t.mNumberChannels as usize, std::slice::from_raw_parts(t.mData.cast::<f32>(), t.mDataByteSize as usize / 4));
            (0..n).map(move |c| x.iter().skip(c).step_by(n).copied().collect())
        })
        .collect()
}

impl Son {
    pub fn suivre(&mut self) {
        let processus = processus_de(self.cible);
        if processus == self.processus {
            return;
        }
        let code = unsafe {
            let _: () = msg_send![&*self.description, setProcesses: &*liste(&processus)];
            ecrire(self.captation, kAudioTapPropertyDescription, Retained::as_ptr(&self.description).cast::<c_void>())
        };
        if code == 0 {
            self.processus = processus;
        } else {
            crate::debuglog::log("warn", "natif/partage", &format!("son : liste des applications non mise à jour ({code})"));
        }
    }
}

impl Drop for Son {
    fn drop(&mut self) {
        unsafe {
            if self.lecture.is_some() {
                AudioDeviceStop(self.appareil, self.lecture);
                AudioDeviceDestroyIOProcID(self.appareil, self.lecture);
            }
            if self.appareil != 0 {
                AudioHardwareDestroyAggregateDevice(self.appareil);
            }
            if self.captation != 0 {
                AudioHardwareDestroyProcessTap(self.captation);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn niveau(cible: Cible) -> f32 {
        let max = Arc::new(Mutex::new(0f32));
        let recu = max.clone();
        let mut son = ouvrir(cible, 48_000, move |canaux| {
            let mut max = recu.lock().unwrap();
            *max = canaux.iter().flatten().fold(*max, |m, v| m.max(v.abs()));
        })
        .unwrap();
        son.suivre();
        std::thread::sleep(std::time::Duration::from_secs(1));
        *max.lock().unwrap() = 0.0;
        std::thread::sleep(std::time::Duration::from_secs(1));
        drop(son);
        let n = *max.lock().unwrap();
        n
    }

    #[test]
    #[ignore = "demande un Mac, une sortie audio et l'autorisation d'enregistrer le son"]
    fn son_de_plbls_absent_du_partage_de_l_ecran() {
        let (n, fichier) = (48_000u32 * 10, std::env::temp_dir().join("plbls-essai.wav"));
        let mut wav = [b"RIFF" as &[u8], &(36 + n * 2).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0], &48_000u32.to_le_bytes(), &96_000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &(n * 2).to_le_bytes()].concat();
        wav.extend((0..n).flat_map(|i| (if i / 50 % 2 == 0 { 12_000i16 } else { -12_000 }).to_le_bytes()));
        std::fs::write(&fichier, wav).unwrap();
        let mut lecteur = std::process::Command::new("afplay").arg(&fichier).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let (seul, sauf) = (niveau(Cible::Application(std::process::id() as i32)), niveau(Cible::ToutSaufPlbls));
        let _ = lecteur.kill().and_then(|_| lecteur.wait());
        assert!(seul > 0.1 && sauf < 0.01, "seul {seul}, tout sauf Plbls {sauf}");
    }
}
