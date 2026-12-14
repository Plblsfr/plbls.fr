use std::time::{Duration, Instant};

pub const REPETITION: Duration = Duration::from_millis(500);
pub const ATTENTE_MAX: Duration = Duration::from_millis(50);

fn pair(v: u64) -> u32 {
    (v.max(2) as u32) & !1
}

pub fn dimensions(source: (u32, u32), hauteur_max: u32, cote_max: u32) -> (u32, u32) {
    let (l, h) = (source.0.max(2) as u64, source.1.max(2) as u64);
    let mut echelle = (1u64, 1u64);
    if hauteur_max > 0 && h > hauteur_max as u64 {
        echelle = (hauteur_max as u64, h);
    }
    let plus_grand = l.max(h) * echelle.0 / echelle.1;
    if cote_max > 0 && plus_grand > cote_max as u64 {
        echelle = (cote_max as u64, l.max(h));
    }
    (pair(l * echelle.0 / echelle.1), pair(h * echelle.0 / echelle.1))
}

#[derive(Debug)]
pub struct Rythme {
    intervalle: Duration,
    prochaine: Instant,
    dernier: Option<Instant>,
}

impl Rythme {
    pub fn nouveau(ips: u32, depart: Instant) -> Self {
        Self { intervalle: Duration::from_micros(1_000_000 / ips.clamp(1, 240) as u64), prochaine: depart, dernier: None }
    }

    fn seuil(&self) -> Instant {
        self.prochaine.checked_sub(self.intervalle / 4).unwrap_or(self.prochaine)
    }

    fn voulue(&self, t: Instant, neuve: bool, cle: bool) -> bool {
        neuve || cle || self.dernier.map_or(true, |d| t.saturating_duration_since(d) >= REPETITION)
    }

    pub fn decider(&mut self, t: Instant, neuve: bool, cle: bool) -> bool {
        if t < self.seuil() || !self.voulue(t, neuve, cle) {
            return false;
        }
        self.prochaine = (self.prochaine + self.intervalle).max(t.checked_sub(self.intervalle).unwrap_or(t));
        self.dernier = Some(t);
        true
    }

    pub fn attente(&self, t: Instant, neuve: bool, cle: bool) -> Duration {
        let echeance = if neuve || cle { self.seuil() } else { self.dernier.map_or(t, |d| d + REPETITION).max(self.seuil()) };
        echeance.saturating_duration_since(t).min(ATTENTE_MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_de_sortie_paire_et_proportionnee() {
        assert_eq!(dimensions((2560, 1440), 1080, 4096), (1920, 1080));
        assert_eq!(dimensions((1920, 1080), 1080, 4096), (1920, 1080));
        assert_eq!(dimensions((1280, 720), 1080, 4096), (1280, 720));
        assert_eq!(dimensions((1001, 701), 0, 4096), (1000, 700));
        assert_eq!(dimensions((7680, 2160), 2160, 4096), (4096, 1152));
        assert_eq!(dimensions((3440, 1440), 720, 4096), (1720, 720));
        assert_eq!(dimensions((0, 0), 1080, 4096), (2, 2));
    }

    #[test]
    fn une_image_neuve_par_intervalle_au_plus() {
        let depart = Instant::now();
        let mut r = Rythme::nouveau(30, depart);
        let pas = Duration::from_micros(1_000_000 / 144);
        let envoyees = (0..144u32).filter(|i| r.decider(depart + pas * *i, true, false)).count();
        assert!((29..=31).contains(&envoyees), "{envoyees}");
    }

    #[test]
    fn ecran_fige_repete_la_derniere_image_lentement() {
        let depart = Instant::now();
        let mut r = Rythme::nouveau(60, depart);
        assert!(r.decider(depart, true, false));
        assert!(!r.decider(depart + Duration::from_millis(100), false, false));
        assert!(!r.decider(depart + Duration::from_millis(499), false, false));
        assert!(r.decider(depart + REPETITION, false, false));
    }

    #[test]
    fn image_cle_demandee_envoyee_sans_attendre_la_repetition() {
        let depart = Instant::now();
        let mut r = Rythme::nouveau(60, depart);
        assert!(r.decider(depart, true, false));
        assert!(!r.decider(depart + Duration::from_millis(5), false, true));
        assert!(r.decider(depart + Duration::from_millis(17), false, true));
    }

    #[test]
    fn attente_bornee_pour_relire_les_demandes() {
        let depart = Instant::now();
        let mut r = Rythme::nouveau(60, depart);
        assert_eq!(r.attente(depart, true, false), Duration::ZERO);
        assert!(r.decider(depart, true, false));
        assert_eq!(r.attente(depart, false, false), ATTENTE_MAX);
        assert_eq!(r.attente(depart + Duration::from_millis(480), false, false), Duration::from_millis(20));
        let avant = r.attente(depart, true, false);
        assert!(avant > Duration::from_millis(12) && avant <= Duration::from_millis(13), "{avant:?}");
    }
}
