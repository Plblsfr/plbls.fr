use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path as Chemin,
    time::UNIX_EPOCH,
};

use axum::{
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::Response,
};
use flate2::{Compression, write::GzEncoder};
use serde_json::json;

use crate::{
    alertes::{Reponse, limiter},
    etat::AppState,
    garde::Personne,
    outils::{non_trouve, write_err, write_json},
};

const TUILES_PAR_MINUTE: usize = 300;
const BLOC: usize = 512;
const ENTREE: usize = 16;
const INDEX_MAX: usize = 16 << 20;
const TUILE_MAX: u32 = 64 << 20;

fn lire_version(archive: &File) -> io::Result<String> {
    let date = archive.metadata()?.modified()?;
    let ecoule = date.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(ecoule.as_secs().to_string())
}

fn entier(octets: &[u8]) -> u64 {
    octets.iter().rev().fold(0, |n, o| n << 8 | u64::from(*o))
}

fn lire_index(archive: &mut File) -> io::Result<Vec<u8>> {
    let mut entete = [0; BLOC];
    archive.read_exact(&mut entete)?;
    let taille = std::str::from_utf8(&entete[124..136])
        .ok()
        .and_then(|t| usize::from_str_radix(t.trim_matches(['\0', ' ']), 8).ok())
        .filter(|t| entete.starts_with(b"index.bin\0") && *t <= INDEX_MAX && *t % ENTREE == 0)
        .ok_or_else(|| io::Error::other("archive de tuiles sans index"))?;
    let mut index = vec![0; taille];
    archive.read_exact(&mut index)?;
    Ok(index)
}

fn lire_tuile(chemin: &Chemin, version: &str, id: u32) -> io::Result<Option<Vec<u8>>> {
    let mut archive = File::open(chemin)?;
    if lire_version(&archive)? != version {
        return Ok(None);
    }
    let index = lire_index(&mut archive)?;
    let Some((debut, taille)) = index
        .as_chunks::<ENTREE>()
        .0
        .iter()
        .find(|e| entier(&e[8..12]) == u64::from(id))
        .map(|e| (entier(&e[..8]), entier(&e[12..]) as u32))
        .filter(|(_, taille)| (1..=TUILE_MAX).contains(taille))
    else {
        return Ok(None);
    };
    archive.seek(SeekFrom::Start(debut))?;
    let mut tuile = vec![0; taille as usize];
    archive.read_exact(&mut tuile)?;
    if lire_version(&archive)? != version {
        return Ok(None);
    }
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&tuile)?;
    gz.finish().map(Some)
}

async fn lire<T: Send + 'static>(
    state: &AppState,
    lecture: impl FnOnce(&Chemin) -> io::Result<T> + Send + 'static,
) -> Result<T, Response> {
    let chemin = state.config().reglages.valhalla_tuiles.clone();
    tokio::task::spawn_blocking(move || lecture(Chemin::new(&chemin)))
        .await
        .map_err(io::Error::other)
        .flatten()
        .map_err(|e| {
            tracing::warn!("escale : carte routière : {e}");
            write_err(
                StatusCode::SERVICE_UNAVAILABLE,
                "road_map_unavailable",
                "carte routière indisponible",
            )
        })
}

pub async fn version(State(state): State<AppState>, p: Personne) -> Reponse {
    limiter(&state.limiteur_carte, &p, TUILES_PAR_MINUTE)?;
    let version = lire(&state, |c| lire_version(&File::open(c)?)).await?;
    Ok(write_json(StatusCode::OK, &json!({"version": version})))
}

pub async fn tuile(
    State(state): State<AppState>,
    p: Personne,
    Path((version, niveau, tuile)): Path<(String, u32, u32)>,
) -> Reponse {
    let absente = || non_trouve("tuile absente de cette version de la carte");
    if niveau > 2 || tuile >= 1 << 22 {
        return Err(absente());
    }
    limiter(&state.limiteur_carte, &p, TUILES_PAR_MINUTE)?;
    let octets = lire(&state, move |c| {
        lire_tuile(c, &version, niveau | tuile << 3)
    })
    .await?
    .ok_or_else(absente)?;
    Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_ENCODING, "gzip")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(octets))
        .map_err(|_| absente())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuile_lue_dans_l_archive_de_valhalla() {
        let id = 2 | 818_660 << 3;
        let mut archive = vec![0; 3 * BLOC];
        archive[..9].copy_from_slice(b"index.bin");
        archive[124..135].copy_from_slice(b"00000000020");
        archive[BLOC..BLOC + 8].copy_from_slice(&(2 * BLOC as u64).to_le_bytes());
        archive[BLOC + 8..BLOC + 12].copy_from_slice(&u32::to_le_bytes(id));
        archive[BLOC + 12..BLOC + 16].copy_from_slice(&4u32.to_le_bytes());
        archive[2 * BLOC..2 * BLOC + 4].copy_from_slice(b"pont");
        let chemin = std::env::temp_dir().join(format!("tuiles-{}.tar", std::process::id()));
        std::fs::write(&chemin, archive).unwrap();
        let version = lire_version(&File::open(&chemin).unwrap()).unwrap();
        let gz = lire_tuile(&chemin, &version, id).unwrap().unwrap();
        let mut lue = String::new();
        flate2::read::GzDecoder::new(&gz[..])
            .read_to_string(&mut lue)
            .unwrap();
        assert_eq!(lue, "pont");
        assert_eq!(lire_tuile(&chemin, &version, id + 8).unwrap(), None);
        assert_eq!(lire_tuile(&chemin, "0", id).unwrap(), None);
        std::fs::remove_file(&chemin).unwrap();
        assert!(lire_tuile(&chemin, &version, id).is_err());
    }
}
