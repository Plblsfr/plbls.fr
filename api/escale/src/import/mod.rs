mod bison_fute;
pub mod carburants;
mod carte_radars;
pub mod csv;
mod datatourisme;
mod lieux;
mod peages;
mod radars;

use std::{
    io::{self, BufRead, BufReader, Cursor, Read},
    sync::Arc,
    time::Duration,
};

use crate::etat::AppState;
use sqlx::PgPool;

use crate::{reglages::Reglages, trafic::Etat};

const PERIODE: Duration = Duration::from_secs(300);
const NOUVEL_ESSAI_S: f64 = 900.0;
const DELAI_FLUX: Duration = Duration::from_secs(1800);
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

struct Borne<R> {
    lecteur: R,
    reste: usize,
}

impl<R: Read> Read for Borne<R> {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        let n = self.lecteur.read(tampon)?;
        self.reste = self
            .reste
            .checked_sub(n)
            .ok_or_else(|| io::Error::other("fichier trop lourd"))?;
        Ok(n)
    }
}

struct LecteurCanal {
    canal: tokio::sync::mpsc::Receiver<Result<Vec<u8>, String>>,
    morceau: Vec<u8>,
    pos: usize,
}

impl Read for LecteurCanal {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        while self.pos >= self.morceau.len() {
            match self.canal.blocking_recv() {
                Some(Ok(m)) => {
                    self.morceau = m;
                    self.pos = 0;
                }
                Some(Err(e)) => return Err(io::Error::other(e)),
                None => return Ok(0),
            }
        }
        let n = tampon.len().min(self.morceau.len() - self.pos);
        tampon[..n].copy_from_slice(&self.morceau[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn lire_hebergements(lecteur: impl Read, max: usize) -> Result<Vec<datatourisme::Ligne>, String> {
    let mut brut = BufReader::with_capacity(1 << 16, lecteur);
    let debut = brut
        .fill_buf()
        .map_err(|e| format!("téléchargement : {e}"))?;
    if debut.starts_with(&[0x1f, 0x8b]) {
        let gz = flate2::read::MultiGzDecoder::new(brut);
        return datatourisme::lire_flux(BufReader::new(Borne {
            lecteur: gz,
            reste: max,
        }));
    }
    if debut.starts_with(b"PK\x03\x04") {
        let octets = lire_au_plus(brut, max)?;
        return datatourisme::lire(&decompresser(octets, max)?);
    }
    datatourisme::lire_flux(brut)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Carburants,
    Datatourisme,
    PeagesGares,
    PeagesTarifs,
    BisonFute,
    Parkings,
    Bornes,
    Radars,
    Enseignes,
}

pub const SOURCES: [Source; 9] = [
    Source::BisonFute,
    Source::Carburants,
    Source::Datatourisme,
    Source::PeagesGares,
    Source::PeagesTarifs,
    Source::Parkings,
    Source::Bornes,
    Source::Radars,
    Source::Enseignes,
];

impl Source {
    pub fn code(self) -> &'static str {
        match self {
            Source::Carburants => "carburants",
            Source::Datatourisme => "datatourisme",
            Source::PeagesGares => "peages_gares",
            Source::PeagesTarifs => "peages_tarifs",
            Source::BisonFute => "bison_fute",
            Source::Parkings => "parkings",
            Source::Bornes => "bornes",
            Source::Radars => "radars",
            Source::Enseignes => "enseignes",
        }
    }

    fn url(self, r: &Reglages) -> &str {
        match self {
            Source::Carburants => &r.carburants_url,
            Source::Datatourisme => &r.datatourisme_url,
            Source::PeagesGares => &r.peages_gares_url,
            Source::PeagesTarifs => &r.peages_tarifs_url,
            Source::BisonFute => &r.bison_fute_url,
            Source::Parkings => &r.parkings_url,
            Source::Bornes => &r.bornes_url,
            Source::Radars => &r.radars_url,
            Source::Enseignes => &r.enseignes_url,
        }
    }

    fn periode(self, r: &Reglages) -> Duration {
        match self {
            Source::Carburants => r.carburants_periode,
            Source::Datatourisme => r.datatourisme_periode,
            Source::PeagesGares | Source::PeagesTarifs => r.peages_periode,
            Source::BisonFute => PERIODE.mul_f64(0.8),
            Source::Bornes => Duration::from_secs(24 * 3600),
            Source::Parkings | Source::Radars | Source::Enseignes => {
                Duration::from_secs(7 * 24 * 3600)
            }
        }
    }

    fn max(self) -> usize {
        match self {
            Source::Carburants => 64 << 20,
            Source::Datatourisme => 2048 << 20,
            Source::Bornes => 512 << 20,
            Source::PeagesGares
            | Source::PeagesTarifs
            | Source::BisonFute
            | Source::Parkings
            | Source::Radars
            | Source::Enseignes => 32 << 20,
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
            let (lentes, autres): (Vec<Source>, Vec<Source>) =
                SOURCES.into_iter().partition(|s| *s == Source::Radars);
            tokio::join!(self.boucle(&lentes), self.boucle(&autres));
        })
    }

    async fn boucle(&self, sources: &[Source]) {
        let mut t = tokio::time::interval_at(
            tokio::time::Instant::now() + Duration::from_secs(60),
            PERIODE,
        );
        t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            t.tick().await;
            self.passage(sources).await;
        }
    }

    pub async fn passage(&self, sources: &[Source]) {
        let pool = self.state.pool();
        for &source in sources {
            if source.url(&self.reglages).is_empty() {
                continue;
            }
            match a_faire(pool, source, source.periode(&self.reglages)).await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => {
                    tracing::warn!("escale : import {} : {e}", source.code());
                    continue;
                }
            }
            let resultat = self.importer(pool, source).await;
            let (lignes, erreur) = match &resultat {
                Ok(n) => (*n as i32, String::new()),
                Err(e) => {
                    tracing::warn!("escale : import {} : {e}", source.code());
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
                tracing::warn!("escale : import {} : {e}", source.code());
            }
        }
    }

    async fn telecharger(&self, source: Source) -> Result<Vec<u8>, String> {
        self.telecharger_url(source, source.url(&self.reglages))
            .await
    }

    async fn telecharger_url(&self, source: Source, url: &str) -> Result<Vec<u8>, String> {
        let reponse = self
            .client
            .get(url)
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

    async fn au_fil_de_l_eau<T: Send + 'static>(
        &self,
        source: Source,
        lire: impl FnOnce(LecteurCanal, usize) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let mut reponse = self
            .client
            .get(source.url(&self.reglages))
            .timeout(DELAI_FLUX)
            .send()
            .await
            .map_err(|e| format!("téléchargement : {}", commun::http::cause(&e)))?;
        if !reponse.status().is_success() {
            return Err(format!(
                "téléchargement : statut {}",
                reponse.status().as_u16()
            ));
        }
        let max = source.max();
        let (envoi, canal) = tokio::sync::mpsc::channel(32);
        let analyse = tokio::task::spawn_blocking(move || {
            lire(
                LecteurCanal {
                    canal,
                    morceau: Vec::new(),
                    pos: 0,
                },
                max,
            )
        });
        let mut total = 0usize;
        loop {
            let morceau = match reponse.chunk().await {
                Ok(Some(m)) => {
                    total += m.len();
                    if total > max {
                        Err("téléchargement trop lourd".to_string())
                    } else {
                        Ok(m.to_vec())
                    }
                }
                Ok(None) => break,
                Err(e) => Err(format!("téléchargement : {}", commun::http::cause(&e))),
            };
            let fin = morceau.is_err();
            if envoi.send(morceau).await.is_err() || fin {
                break;
            }
        }
        drop(envoi);
        analyse
            .await
            .map_err(|e| format!("analyse interrompue : {e}"))?
    }

    async fn importer(&self, pool: &PgPool, source: Source) -> Result<usize, String> {
        let base = |e: sqlx::Error| format!("base : {e}");
        let n = match source {
            Source::Datatourisme => {
                let lignes = self.au_fil_de_l_eau(source, lire_hebergements).await?;
                datatourisme::enregistrer(pool, lignes)
                    .await
                    .map_err(base)?
            }
            Source::Bornes => {
                let lire = |canal, _| lieux::lire_bornes(BufReader::with_capacity(1 << 16, canal));
                let bornes = self.au_fil_de_l_eau(source, lire).await?;
                lieux::enregistrer(pool, "recharge", bornes)
                    .await
                    .map_err(base)?
            }
            Source::Parkings => {
                let octets = self.telecharger(source).await?;
                lieux::enregistrer(pool, "parking", lieux::lire_parkings(&octets)?)
                    .await
                    .map_err(base)?
            }
            Source::BisonFute => {
                let octets = self.telecharger(source).await?;
                let mut liste = bison_fute::lire(&octets, chrono::Utc::now())?;
                bison_fute::tracer(&self.state.valhalla, &mut liste).await;
                bison_fute::enregistrer(pool, liste).await.map_err(base)?
            }
            Source::Radars => {
                let url = radars::derniere_liste(&self.telecharger(source).await?)?;
                let liste = radars::lire(&self.telecharger_url(source, &url).await?)?;
                radars::verifier_nombre(pool, liste.len()).await?;
                let secret = radars::secret(pool).await.map_err(base)?;
                let carte =
                    carte_radars::completer(&self.client, &self.reglages, pool, &secret, &liste)
                        .await
                        .map_err(base)?;
                let zones = radars::zones(&self.state.valhalla, &secret, &liste, &carte).await?;
                radars::enregistrer(pool, zones).await.map_err(base)?
            }
            Source::Carburants => {
                let octets = self.telecharger(source).await?;
                carburants::enregistrer(pool, carburants::lire(&octets)?)
                    .await
                    .map_err(base)?
            }
            Source::Enseignes => {
                let octets = self.telecharger(source).await?;
                carburants::enregistrer_enseignes(pool, carburants::lire_enseignes(&octets)?)
                    .await
                    .map_err(base)?
            }
            Source::PeagesGares => {
                let octets = self.telecharger(source).await?;
                peages::enregistrer_gares(pool, peages::lire_gares(&octets)?)
                    .await
                    .map_err(base)?
            }
            Source::PeagesTarifs => {
                let octets = self.telecharger(source).await?;
                peages::enregistrer_tarifs(pool, peages::lire_tarifs(&octets)?)
                    .await
                    .map_err(base)?
            }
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
    .bind(NOUVEL_ESSAI_S.min(periode.as_secs_f64()))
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
        crate::outils::horodatage("reussi_at")
    )))
    .bind(&codes)
    .fetch_optional(pool)
    .await?;
    Ok(t.map(|t| crate::outils::rfc3339(&t)))
}

pub async fn fraicheur(
    pool: &PgPool,
    source: Source,
    r: &Reglages,
) -> Result<(Etat, Option<String>), sqlx::Error> {
    let maj = maj(pool, &[source]).await?;
    let limite = chrono::Utc::now() - source.periode(r) * 4;
    let etat = match maj.as_deref().and_then(carburants::instant) {
        None => Etat::Absent,
        Some(t) if t < limite => Etat::Ancien,
        Some(_) => Etat::Frais,
    };
    Ok((etat, maj))
}

#[cfg(test)]
pub use bison_fute::tests::flux as bison_factice;

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    const CSV: &str = "Nom_du_POI;Categories_de_POI;Latitude;Longitude\nHôtel du Centre;core#Hotel;47,02;4,84\nMusée;core#Museum;47,02;4,84\n";

    fn canal(morceaux: Vec<Result<Vec<u8>, String>>) -> LecteurCanal {
        let (envoi, canal) = tokio::sync::mpsc::channel(morceaux.len().max(1));
        for m in morceaux {
            envoi.try_send(m).unwrap();
        }
        LecteurCanal {
            canal,
            morceau: Vec::new(),
            pos: 0,
        }
    }

    #[test]
    fn flux_par_morceaux() {
        let morceaux = CSV.as_bytes().chunks(7).map(|m| Ok(m.to_vec())).collect();
        let l = lire_hebergements(canal(morceaux), 1 << 20).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].categorie, "Hôtel");
    }

    #[test]
    fn flux_gzip_borne_et_coupure() {
        let compresse = gzip(CSV.as_bytes());
        assert_eq!(
            lire_hebergements(canal(vec![Ok(compresse.clone())]), 1 << 20)
                .unwrap()
                .len(),
            1
        );
        assert!(
            lire_hebergements(canal(vec![Ok(compresse)]), 10)
                .unwrap_err()
                .contains("trop lourd")
        );
        let coupe = canal(vec![
            Ok(CSV.as_bytes()[..40].to_vec()),
            Err("téléchargement trop lourd".into()),
        ]);
        assert!(
            lire_hebergements(coupe, 1 << 20)
                .unwrap_err()
                .contains("trop lourd")
        );
    }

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
