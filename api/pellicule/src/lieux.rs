use std::sync::LazyLock;

use sqlx::PgPool;
use uuid::Uuid;

use crate::recherche::sans_accents;

const PORTEE_KM: f64 = 50.0;
const DEGRE_KM: f64 = 111.2;

struct Ville {
    latitude: f64,
    longitude: f64,
    rayon: f64,
    nom: &'static str,
    pays: &'static str,
}

static VILLES: LazyLock<Vec<Ville>> = LazyLock::new(|| {
    let pays: std::collections::HashMap<&str, &str> = include_str!("../pays.tsv")
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .collect();
    include_str!("../villes.tsv")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let mut nombre = || c.next()?.parse::<f64>().ok();
            let (latitude, longitude, rayon) = (nombre()?, nombre()?, nombre()?);
            let (nom, code) = (c.next()?, c.next()?);
            Some(Ville {
                latitude,
                longitude,
                rayon,
                nom,
                pays: pays.get(code).copied().unwrap_or_default(),
            })
        })
        .collect()
});

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lieu {
    pub nom: String,
    pub cle: String,
}

pub fn trouver(latitude: f64, longitude: f64) -> Lieu {
    let echelle = latitude.to_radians().cos();
    let distance = |v: &Ville| {
        let dlon = (v.longitude - longitude + 540.0).rem_euclid(360.0) - 180.0;
        (v.latitude - latitude).hypot(dlon * echelle) * DEGRE_KM
    };
    let proche = VILLES
        .iter()
        .filter(|v| (v.latitude - latitude).abs() * DEGRE_KM <= PORTEE_KM)
        .map(|v| (v, distance(v)))
        .filter(|(_, d)| *d <= PORTEE_KM)
        .min_by(|(a, da), (b, db)| (da - a.rayon).total_cmp(&(db - b.rayon)));
    let Some((v, _)) = proche else {
        return Lieu::default();
    };
    let nom = if v.pays == "France" {
        v.nom.to_string()
    } else {
        format!("{}, {}", v.nom, v.pays)
    };
    let entier = sans_accents(&format!("{} {}", v.nom, v.pays));
    let morceaux = entier.replace(['-', '\'', '’'], " ");
    Lieu {
        nom,
        cle: format!("{entier} {morceaux}"),
    }
}

pub async fn completer(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let mut total = 0;
    loop {
        let lot: Vec<(Uuid, f64, f64)> = sqlx::query_as(
            "SELECT id, latitude, longitude FROM medias
             WHERE lieu IS NULL AND latitude IS NOT NULL AND longitude IS NOT NULL LIMIT 200",
        )
        .fetch_all(pool)
        .await?;
        if lot.is_empty() {
            return Ok(total);
        }
        let lieux = tokio::task::spawn_blocking(move || {
            lot.into_iter()
                .map(|(id, la, lo)| (id, trouver(la, lo)))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| sqlx::Error::Io(std::io::Error::other(e)))?;
        for (id, l) in lieux {
            total += sqlx::query("UPDATE medias SET lieu = $2, lieu_cle = $3 WHERE id = $1")
                .bind(id)
                .bind(l.nom)
                .bind(l.cle)
                .execute(pool)
                .await?
                .rows_affected();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_commune_la_plus_proche_en_francais() {
        assert_eq!(trouver(47.4611, -0.5462).nom, "Angers");
        assert_eq!(trouver(48.2, -4.5).nom, "Crozon");
        let lisbonne = trouver(38.7077, -9.1365);
        assert_eq!(lisbonne.nom, "Lisbonne, Portugal");
        assert!(lisbonne.cle.contains("lisbonne portugal"));
        assert!(trouver(48.2753, -4.5961).cle.contains(" camaret sur mer "));
    }

    #[test]
    fn rien_en_pleine_mer() {
        assert_eq!(trouver(45.0, -30.0), Lieu::default());
    }
}
