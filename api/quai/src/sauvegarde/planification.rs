use std::str::FromStr;

use chrono::{DateTime, Local, TimeZone};
use cron::Schedule;

const JOURS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

fn jour(texte: &str) -> Result<usize, String> {
    match texte.parse::<usize>() {
        Ok(n) if n <= 7 => Ok(n % 7),
        Ok(_) => Err(format!("jour de la semaine {texte} : 0 à 7 attendu")),
        Err(_) => JOURS
            .iter()
            .position(|j| j.eq_ignore_ascii_case(texte))
            .ok_or_else(|| format!("jour de la semaine « {texte} » inconnu")),
    }
}

fn jours(champ: &str) -> Result<String, String> {
    let mut parties = Vec::new();
    for partie in champ.split(',') {
        let (plage, pas) = match partie.split_once('/') {
            Some((p, s)) => (p, Some(s)),
            None => (partie, None),
        };
        let suffixe = pas.map(|s| format!("/{s}")).unwrap_or_default();
        let traduite = match plage.split_once('-') {
            _ if plage == "*" || plage == "?" => plage.to_string(),
            Some((a, b)) => {
                let a = jour(a)?;
                if b == "7" && a > 0 && pas.is_none() {
                    parties.push("SUN".to_string());
                    format!("{}-SAT", JOURS[a])
                } else {
                    format!("{}-{}", JOURS[a], JOURS[jour(b)?])
                }
            }
            None => JOURS[jour(plage)?].to_string(),
        };
        parties.push(format!("{traduite}{suffixe}"));
    }
    Ok(parties.join(","))
}

#[derive(Clone, Debug)]
pub struct Planification {
    texte: String,
    calendrier: Schedule,
}

impl PartialEq for Planification {
    fn eq(&self, autre: &Self) -> bool {
        self.texte == autre.texte
    }
}

impl Planification {
    pub fn lire(texte: &str) -> Result<Self, String> {
        let champs: Vec<&str> = texte.split_whitespace().collect();
        let [minute, heure, jour_mois, mois, jour_semaine] = champs[..] else {
            return Err(format!(
                "planification « {texte} » : cron à 5 champs attendu (minute heure jour mois jour-de-semaine)"
            ));
        };
        let complet = format!(
            "0 {minute} {heure} {jour_mois} {mois} {}",
            jours(jour_semaine)?
        );
        let calendrier = Schedule::from_str(&complet)
            .map_err(|e| format!("planification « {texte} » invalide : {e}"))?;
        Ok(Self {
            texte: champs.join(" "),
            calendrier,
        })
    }

    pub fn texte(&self) -> &str {
        &self.texte
    }

    pub fn prochaine<Tz: TimeZone>(&self, apres: &DateTime<Tz>) -> Option<DateTime<Tz>> {
        self.calendrier.after(apres).next()
    }

    pub fn echue(&self, depuis: &DateTime<Local>, maintenant: &DateTime<Local>) -> bool {
        self.prochaine(depuis).is_some_and(|p| p <= *maintenant)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Datelike, Timelike, Weekday};

    use super::*;

    fn local(a: i32, m: u32, j: u32, h: u32, mi: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(a, m, j, h, mi, 0).unwrap()
    }

    #[test]
    fn dimanche_cinq_heures() {
        let p = Planification::lire("0 5 * * 0").unwrap();
        let n = p.prochaine(&local(2026, 12, 2, 12, 0)).unwrap();
        assert_eq!(n.weekday(), Weekday::Sun);
        assert_eq!((n.day(), n.hour(), n.minute()), (6, 5, 0));
        assert_eq!(
            Planification::lire("0 5 * * 7")
                .unwrap()
                .prochaine(&local(2026, 12, 2, 12, 0)),
            Some(n)
        );
        assert_eq!(p.texte(), "0 5 * * 0");
    }

    #[test]
    fn plages_listes_et_noms() {
        let p = Planification::lire("30 2 * * 1-5").unwrap();
        let n = p.prochaine(&local(2026, 12, 5, 12, 0)).unwrap();
        assert_eq!((n.weekday(), n.hour(), n.minute()), (Weekday::Mon, 2, 30));
        let p = Planification::lire("0 3 * * 5-7").unwrap();
        let mut d = local(2026, 12, 3, 12, 0);
        let mut vus = vec![];
        for _ in 0..4 {
            d = p.prochaine(&d).unwrap();
            vus.push(d.weekday());
        }
        assert_eq!(
            vus,
            [Weekday::Fri, Weekday::Sat, Weekday::Sun, Weekday::Fri]
        );
        let p = Planification::lire("0 */6 * * sun,wed").unwrap();
        assert_eq!(p.prochaine(&local(2026, 12, 2, 7, 0)).unwrap().hour(), 12);
        assert!(Planification::lire("*/15 * * * *").is_ok());
    }

    #[test]
    fn echeance() {
        let p = Planification::lire("0 3 * * *").unwrap();
        assert!(p.echue(&local(2026, 12, 2, 2, 59), &local(2026, 12, 2, 3, 0)));
        assert!(!p.echue(&local(2026, 12, 2, 3, 0), &local(2026, 12, 2, 3, 30)));
    }

    #[test]
    fn refus() {
        for faux in [
            "",
            "0 5 * *",
            "0 5 * * * *",
            "61 5 * * *",
            "0 5 * * 8",
            "0 5 * * lun",
            "x 5 * * *",
        ] {
            assert!(Planification::lire(faux).is_err(), "{faux}");
        }
    }
}
