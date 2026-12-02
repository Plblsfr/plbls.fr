use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::alertes::{Alerte, Genre};

pub const DUREE_SEUIL: i64 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seuils {
    pub cpu: f64,
    pub memoire: f64,
    pub disque: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum GenreEvenement {
    #[serde(rename = "oom")]
    Oom,
    #[serde(rename = "restart")]
    Redemarrage,
    #[serde(rename = "threshold")]
    Seuil,
    #[serde(rename = "recovered")]
    Retabli,
    #[serde(rename = "probe_down")]
    SondeEnEchec,
    #[serde(rename = "probe_up")]
    SondeRetablie,
    #[serde(rename = "certificate_expiring")]
    Certificat,
}

impl GenreEvenement {
    pub fn cle(self) -> &'static str {
        match self {
            GenreEvenement::Oom => "oom",
            GenreEvenement::Redemarrage => "restart",
            GenreEvenement::Seuil => "threshold",
            GenreEvenement::Retabli => "recovered",
            GenreEvenement::SondeEnEchec => "probe_down",
            GenreEvenement::SondeRetablie => "probe_up",
            GenreEvenement::Certificat => "certificate_expiring",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        [
            GenreEvenement::Oom,
            GenreEvenement::Redemarrage,
            GenreEvenement::Seuil,
            GenreEvenement::Retabli,
            GenreEvenement::SondeEnEchec,
            GenreEvenement::SondeRetablie,
            GenreEvenement::Certificat,
        ]
        .into_iter()
        .find(|g| g.cle() == v)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evenement {
    #[serde(rename = "at")]
    pub le: DateTime<Utc>,
    #[serde(rename = "kind")]
    pub genre: GenreEvenement,
    #[serde(rename = "target")]
    pub cible: String,
    #[serde(rename = "container")]
    pub conteneur: Option<String>,
    #[serde(rename = "metric")]
    pub mesure: Option<String>,
    #[serde(rename = "value")]
    pub valeur: Option<f64>,
    #[serde(rename = "threshold")]
    pub seuil: Option<f64>,
    pub message: String,
}

impl Evenement {
    pub fn alerte(&self) -> Option<Alerte> {
        let genre = match self.genre {
            GenreEvenement::Oom => Genre::Oom,
            GenreEvenement::Redemarrage => Genre::Redemarrage,
            GenreEvenement::Seuil => Genre::Seuil,
            GenreEvenement::SondeEnEchec => Genre::SondeEnEchec,
            GenreEvenement::SondeRetablie => Genre::SondeRetablie,
            GenreEvenement::Certificat => Genre::Certificat,
            GenreEvenement::Retabli => return None,
        };
        Some(Alerte {
            genre,
            sujet: self.cible.clone(),
            message: self.message.clone(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EtatSeuil {
    pub depuis: Option<i64>,
    pub signale: bool,
}

pub fn evaluer(e: &mut EtatSeuil, valeur: f64, seuil: f64, le: i64) -> Option<GenreEvenement> {
    if valeur >= seuil {
        let depuis = *e.depuis.get_or_insert(le);
        if !e.signale && le - depuis >= DUREE_SEUIL {
            e.signale = true;
            return Some(GenreEvenement::Seuil);
        }
        None
    } else {
        e.depuis = None;
        std::mem::take(&mut e.signale).then_some(GenreEvenement::Retabli)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seuil_franchi_apres_une_minute_puis_retabli() {
        let mut e = EtatSeuil::default();
        assert_eq!(evaluer(&mut e, 95.0, 90.0, 0), None);
        assert_eq!(evaluer(&mut e, 92.0, 90.0, 30), None);
        assert_eq!(evaluer(&mut e, 99.0, 90.0, 60), Some(GenreEvenement::Seuil));
        assert_eq!(evaluer(&mut e, 99.0, 90.0, 70), None);
        assert_eq!(
            evaluer(&mut e, 10.0, 90.0, 80),
            Some(GenreEvenement::Retabli)
        );
        assert_eq!(evaluer(&mut e, 10.0, 90.0, 90), None);
        assert_eq!(evaluer(&mut e, 95.0, 90.0, 100), None);
        assert_eq!(evaluer(&mut e, 50.0, 90.0, 110), None);
        assert_eq!(evaluer(&mut e, 95.0, 90.0, 120), None);
        assert_eq!(
            e,
            EtatSeuil {
                depuis: Some(120),
                signale: false
            }
        );
    }

    #[test]
    fn genres_lus_et_alertes() {
        for g in [
            "oom",
            "restart",
            "threshold",
            "recovered",
            "probe_down",
            "probe_up",
            "certificate_expiring",
        ] {
            assert_eq!(GenreEvenement::lire(g).unwrap().cle(), g);
        }
        let mut e = Evenement {
            le: Utc::now(),
            genre: GenreEvenement::Oom,
            cible: "service:web".into(),
            conteneur: Some("quai-web".into()),
            mesure: None,
            valeur: None,
            seuil: None,
            message: "m".into(),
        };
        assert_eq!(e.alerte().unwrap().genre, Genre::Oom);
        e.genre = GenreEvenement::Retabli;
        assert!(e.alerte().is_none());
    }
}
