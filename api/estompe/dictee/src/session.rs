use std::{
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

const SILENCE_MAX: Duration = Duration::from_secs(20);

pub enum Son {
    Morceau(Vec<f32>),
    Fin,
}

pub trait Transcrire: Send {
    fn ajouter(&mut self, son: &[f32]) -> String;
    fn terminer(self: Box<Self>) -> String;
}

impl Transcrire for crate::moteur::Flux {
    fn ajouter(&mut self, son: &[f32]) -> String {
        Self::ajouter(self, son)
    }
    fn terminer(self: Box<Self>) -> String {
        Self::terminer(*self)
    }
}

pub fn transcrire(
    mut flux: Box<dyn Transcrire>,
    sons: &Receiver<Son>,
    dire: impl Fn(&str, bool) -> bool,
) {
    let mut dernier = String::new();
    loop {
        let son = match sons.recv_timeout(SILENCE_MAX) {
            Ok(son) => son,
            Err(RecvTimeoutError::Timeout) => Son::Fin,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let mut fin = false;
        let mut lot = Vec::new();
        for s in std::iter::once(son).chain(sons.try_iter()) {
            match s {
                Son::Morceau(m) => lot.extend(m),
                Son::Fin => fin = true,
            }
        }
        if !lot.is_empty() {
            let texte = flux.ajouter(&lot);
            if texte != dernier && !fin && !dire(&texte, false) {
                return;
            }
            dernier = texte;
        }
        if fin {
            dire(&flux.terminer(), true);
            return;
        }
    }
}
