mod carburants;
pub mod csv;
mod datatourisme;
mod peages;

use std::{
    io::{Cursor, Read},
    sync::Arc,
    time::Duration,
};

use estompe_core::state::AppState;
use sqlx::PgPool;

use crate::reglages::Reglages;

const PERIODE: Duration = Duration::from_secs(300);
const NOUVEL_ESSAI_S: f64 = 900.0;
pub const LOT: usize = 1000;

pub async fn lire_borne(mut reponse: reqwest::Response, max: usize) -> Option<Vec<u8>> {
    let mut corps = Vec::new();
    while let Some(morceau) = reponse.chunk().await.ok()? {
        corps.extend_from_slice(&morceau);
        if corps.len() > max {
            return None;
        }
    }
    Some(corps)
}

fn lire_au_plus(lecteur: impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut sortie = Vec::new();
    lecteur
        .take(max as u64 + 1)
        .read_to_end(&mut sortie)
        .map_err(|e| format!("décompression : {e}"))?;
    if sortie.len() > max {
        return Err("fichier décompressé trop lourd".into());
    }
    Ok(sortie)
}

pub fn decompresser(octets: Vec<u8>, max: usize) -> Result<Vec<u8>, String> {
    if octets.starts_with(&[0x1f, 0x8b]) {
        return lire_au_plus(flate2::read::MultiGzDecoder::new(Cursor::new(octets)), max);
    }
    if octets.starts_with(b"PK\x03\x04") {
        let mut archive = zip::ZipArchive::new(Cursor::new(octets))
            .map_err(|e| format!("ZIP illisible : {e}"))?;
        let noms: Vec<String> = archive
            .file_names()
            .filter_map(Result::ok)
            .map(|n| n.to_string())
            .collect();
        let nom = noms
            .iter()
            .find(|n| n.to_lowercase().ends_with(".csv"))
            .or_else(|| noms.iter().find(|n| !n.ends_with('/')))
            .ok_or("ZIP vide")?
            .clone();
        let entree = archive
            .by_name(&nom)
            .map_err(|e| format!("ZIP illisible : {e}"))?;
        return lire_au_plus(entree, max);
    }
    Ok(octets)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Carburants,
    Datatourisme,
    PeagesGares,
    PeagesTarifs,
}

pub const SOURCES: [Source; 4] = [
    Source::Carburants,
    Source::Datatourisme,
    Source::PeagesGares,
    Source::PeagesTarifs,
];

impl Source {
    pub fn code(self) -> &'static str {
        match self {
            Source::Carburants => "carburants",
            Source::Datatourisme => "datatourisme",
            Source::PeagesGares => "peages_gares",
            Source::PeagesTarifs => "peages_tarifs",
        }
    }

    fn url(self, r: &Reglages) -> &str {
        match self {
            Source::Carburants => &r.carburants_url,
            Source::Datatourisme => &r.datatourisme_url,
            Source::PeagesGares => &r.peages_gares_url,
            Source::PeagesTarifs => &r.peages_tarifs_url,
        }
    }

    fn periode(self, r: &Reglages) -> Duration {
        match self {
            Source::Carburants => r.carburants_periode,
            Source::Datatourisme => r.datatourisme_periode,
            Source::PeagesGares | Source::PeagesTarifs => r.peages_periode,
        }
    }

    fn max(self) -> usize {
        match self {
            Source::Carburants => 64 << 20,
            Source::Datatourisme => 512 << 20,
            Source::PeagesGares | Source::PeagesTarifs => 32 << 20,
        }
    }
}

pub struct Planificateur {
    state: AppState,
    reglages: Arc<Reglages>,
    client: reqwest::Client,
}

impl Planificateur {
    pub fn new(state: AppState, reglages: Arc<Reglages>) -> Self {
        let client = commun::http::client_public(Duration::from_secs(300), reglages.prives);
        Self {
            state,
            reglages,
            client,
        }
    }

    pub fn lancer(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut t = tokio::time::interval_at(
                tokio::time::Instant::now() + Duration::from_secs(60),
                PERIODE,
            );
            loop {
                t.tick().await;
                self.passage().await;
            }
        })
    }

    pub async fn passage(&self) {
        let Ok(pool) = self.state.pool() else {
            return;
        };
        for source in SOURCES {
            if source.url(&self.reglages).is_empty() {
                continue;
            }
            match a_faire(pool, source, source.periode(&self.reglages)).await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => {
                    tracing::warn!("voyages : import {} : {e}", source.code());
                    continue;
                }
            }
            let resultat = self.importer(pool, source).await;
            let (lignes, erreur) = match &resultat {
                Ok(n) => (*n as i32, String::new()),
                Err(e) => {
                    tracing::warn!("voyages : import {} : {e}", source.code());
                    (0, e.chars().take(500).collect())
                }
            };
            let fin = sqlx::query(
                "UPDATE voyage_imports SET erreur=$2,
                    lignes = CASE WHEN $2 = '' THEN $3 ELSE lignes END,
                    reussi_at = CASE WHEN $2 = '' THEN now() ELSE reussi_at END
                 WHERE source=$1",
            )
            .bind(source.code())
            .bind(&erreur)
            .bind(lignes)
            .execute(pool)
            .await;
            if let Err(e) = fin {
                tracing::warn!("voyages : import {} : {e}", source.code());
            }
        }
    }

    async fn telecharger(&self, source: Source) -> Result<Vec<u8>, String> {
        let reponse = self
            .client
            .get(source.url(&self.reglages))
            .send()
            .await
            .map_err(|e| format!("téléchargement : {}", commun::http::cause(&e)))?;
        if !reponse.status().is_success() {
            return Err(format!(
                "téléchargement : statut {}",
                reponse.status().as_u16()
            ));
        }
        let octets = lire_borne(reponse, source.max())
            .await
            .ok_or("téléchargement interrompu ou trop lourd")?;
        decompresser(octets, source.max())
    }

    async fn importer(&self, pool: &PgPool, source: Source) -> Result<usize, String> {
        let octets = self.telecharger(source).await?;
        let base = |e: sqlx::Error| format!("base : {e}");
        let n = match source {
            Source::Carburants => carburants::enregistrer(pool, carburants::lire(&octets)?)
                .await
                .map_err(base)?,
            Source::Datatourisme => datatourisme::enregistrer(pool, datatourisme::lire(&octets)?)
                .await
                .map_err(base)?,
            Source::PeagesGares => peages::enregistrer_gares(pool, peages::lire_gares(&octets)?)
                .await
                .map_err(base)?,
            Source::PeagesTarifs => peages::enregistrer_tarifs(pool, peages::lire_tarifs(&octets)?)
                .await
                .map_err(base)?,
        };
        Ok(n)
    }
}

async fn a_faire(pool: &PgPool, source: Source, periode: Duration) -> Result<bool, sqlx::Error> {
    let du: Option<bool> = sqlx::query_scalar(
        "SELECT (reussi_at IS NULL OR reussi_at < now() - make_interval(secs => $2))
            AND (essai_at IS NULL OR essai_at < now() - make_interval(secs => $3))
         FROM voyage_imports WHERE source=$1",
    )
    .bind(source.code())
    .bind(periode.as_secs_f64())
    .bind(NOUVEL_ESSAI_S)
    .fetch_optional(pool)
    .await?;
    if du == Some(false) {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO voyage_imports (source, essai_at) VALUES ($1, now())
         ON CONFLICT (source) DO UPDATE SET essai_at = now()",
    )
    .bind(source.code())
    .execute(pool)
    .await?;
    Ok(true)
}

pub async fn maj(pool: &PgPool, sources: &[Source]) -> Result<Option<String>, sqlx::Error> {
    let codes: Vec<&str> = sources.iter().map(|s| s.code()).collect();
    let t: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM voyage_imports WHERE source = ANY($1) AND reussi_at IS NOT NULL ORDER BY reussi_at LIMIT 1",
        estompe_core::servers::horodatage("reussi_at")
    )))
    .bind(&codes)
    .fetch_optional(pool)
    .await?;
    Ok(t.map(|t| estompe_core::servers::rfc3339(&t)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    pub fn gzip(octets: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(octets).unwrap();
        e.finish().unwrap()
    }

    pub fn zip(nom: &str, octets: &[u8]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file(nom, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(octets).unwrap();
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn decompression() {
        assert_eq!(decompresser(b"brut".to_vec(), 10).unwrap(), b"brut");
        assert_eq!(decompresser(gzip(b"compresse"), 100).unwrap(), b"compresse");
        assert!(decompresser(gzip(&[b'x'; 200]), 100).is_err());
        assert_eq!(
            decompresser(zip("dossier/flux.CSV", b"a;b\n"), 100).unwrap(),
            b"a;b\n"
        );
        assert!(decompresser(b"PK\x03\x04pas un zip".to_vec(), 100).is_err());
    }
}
