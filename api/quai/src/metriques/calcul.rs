use super::hote::Cpu;
use crate::moteur::StatsConteneur;

pub fn cpu_hote(avant: Cpu, apres: Cpu) -> Option<f64> {
    let total = apres.total.checked_sub(avant.total).filter(|t| *t > 0)?;
    let inactif = apres.inactif.saturating_sub(avant.inactif).min(total);
    Some(((total - inactif) as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
}

pub fn cpu_conteneur(avant: &StatsConteneur, apres: &StatsConteneur) -> Option<f64> {
    let conteneur = apres.cpu_total.checked_sub(avant.cpu_total)?;
    let systeme = apres
        .cpu_systeme
        .checked_sub(avant.cpu_systeme)
        .filter(|s| *s > 0)?;
    Some(conteneur as f64 / systeme as f64 * f64::from(apres.cpus.max(1)) * 100.0)
}

pub fn debit(avant: u64, apres: u64, secondes: f64) -> Option<f64> {
    if secondes <= 0.0 {
        return None;
    }
    Some(apres.checked_sub(avant)? as f64 / secondes)
}

pub fn memoire_utilisee(s: &StatsConteneur) -> u64 {
    if s.memoire_cache < s.memoire {
        s.memoire - s.memoire_cache
    } else {
        s.memoire
    }
}

pub fn part(utilise: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        utilise as f64 / total as f64 * 100.0
    }
}

pub fn somme(valeurs: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    valeurs
        .into_iter()
        .flatten()
        .fold(None, |a, v| Some(a.unwrap_or(0.0) + v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_de_l_hote_par_difference() {
        let a = Cpu {
            total: 1000,
            inactif: 800,
            coeurs: 2,
        };
        let b = Cpu {
            total: 1200,
            inactif: 850,
            coeurs: 2,
        };
        assert_eq!(cpu_hote(a, b), Some(75.0));
        assert_eq!(cpu_hote(a, a), None);
        assert_eq!(cpu_hote(b, a), None);
    }

    #[test]
    fn cpu_d_un_conteneur_comme_docker_stats() {
        let a = StatsConteneur {
            cpu_total: 1_000_000_000,
            cpu_systeme: 100_000_000_000,
            cpus: 4,
            ..Default::default()
        };
        let b = StatsConteneur {
            cpu_total: 3_000_000_000,
            cpu_systeme: 140_000_000_000,
            ..a
        };
        assert_eq!(cpu_conteneur(&a, &b), Some(20.0));
        let deux_coeurs_pleins = StatsConteneur {
            cpu_total: 21_000_000_000,
            ..b
        };
        assert_eq!(cpu_conteneur(&a, &deux_coeurs_pleins), Some(200.0));
        assert_eq!(cpu_conteneur(&b, &a), None);
        assert_eq!(cpu_conteneur(&a, &a), None);
    }

    #[test]
    fn debits_et_compteurs_remis_a_zero() {
        assert_eq!(debit(1000, 6000, 10.0), Some(500.0));
        assert_eq!(debit(6000, 10, 10.0), None);
        assert_eq!(debit(0, 10, 0.0), None);
    }

    #[test]
    fn memoire_hors_cache() {
        let s = |memoire, memoire_cache| StatsConteneur {
            memoire,
            memoire_cache,
            ..Default::default()
        };
        assert_eq!(memoire_utilisee(&s(300, 100)), 200);
        assert_eq!(memoire_utilisee(&s(300, 400)), 300);
        assert_eq!(memoire_utilisee(&s(0, 0)), 0);
    }

    #[test]
    fn parts_et_sommes() {
        assert_eq!(part(25, 100), 25.0);
        assert_eq!(part(1, 0), 0.0);
        assert_eq!(somme([None, None]), None);
        assert_eq!(somme([Some(1.5), None, Some(2.0)]), Some(3.5));
    }
}
