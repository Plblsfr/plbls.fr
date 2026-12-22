use std::{path::Path, sync::Arc};

use axum::body::{Body, Bytes};
use tokio::io::AsyncReadExt;
use uuid::Uuid;

use crate::{
    chiffrement::{BLOC, Objet, blocs, plage_chiffree, taille_chiffree},
    etat::AppState,
    stockage::Erreur,
};

pub const VARIANTES: [&str; 4] = ["o", "t", "p", "v"];
const LECTURE_MAX_BLOCS: u64 = 8;

pub fn nom(id: Uuid, variante: &str) -> String {
    format!("m/{id}/{variante}")
}

pub fn rendu(id: Uuid, version: Uuid) -> String {
    nom(id, &format!("r-{version}"))
}

pub fn rendu_miniature(id: Uuid, version: Uuid) -> String {
    nom(id, &format!("s-{version}"))
}

pub async fn deposer(
    state: &AppState,
    sel: &[u8],
    nom: &str,
    chemin: &Path,
) -> Result<u64, Erreur> {
    let f = tokio::fs::File::open(chemin)
        .await
        .map_err(|e| Erreur::Autre(format!("{}: {e}", chemin.display())))?;
    let taille = f
        .metadata()
        .await
        .map_err(|e| Erreur::Autre(e.to_string()))?
        .len();
    let n = blocs(taille);
    let objet = Arc::new(state.coffre().objet(sel, nom));
    let flux = futures_util::stream::unfold((f, 0u64), move |(mut f, i)| {
        let objet = objet.clone();
        async move {
            if i >= n {
                return None;
            }
            let mut b = vec![0u8; BLOC.min(taille - i * BLOC) as usize];
            if let Err(e) = f.read_exact(&mut b).await {
                return Some((Err(e), (f, n)));
            }
            objet.sceller(i, i == n - 1, &mut b);
            Some((Ok(Bytes::from(b)), (f, i + 1)))
        }
    });
    state
        .stockage()
        .deposer(
            nom,
            reqwest::Body::wrap_stream(flux),
            taille_chiffree(taille),
        )
        .await?;
    Ok(taille)
}

pub async fn plage_claire(
    state: &AppState,
    objet: &Objet,
    nom: &str,
    taille: u64,
    debut: u64,
    fin: u64,
) -> Result<Vec<u8>, Erreur> {
    let p = plage_chiffree(taille, debut, fin);
    let chiffre = state.stockage().lire(nom, p.debut, p.fin).await?;
    let clair = objet
        .ouvrir_suite(taille, p.premier_bloc, chiffre)
        .ok_or_else(|| Erreur::Autre(format!("{nom} indéchiffrable")))?;
    let decalage = (debut - p.premier_bloc * BLOC) as usize;
    clair
        .get(decalage..decalage + (fin - debut + 1) as usize)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| Erreur::Autre(format!("{nom} trop court")))
}

pub async fn lire(state: &AppState, sel: &[u8], nom: &str, taille: u64) -> Result<Vec<u8>, Erreur> {
    if taille == 0 {
        return Ok(Vec::new());
    }
    let objet = state.coffre().objet(sel, nom);
    plage_claire(state, &objet, nom, taille, 0, taille - 1).await
}

pub fn flux(state: AppState, sel: Vec<u8>, nom: String, taille: u64, debut: u64, fin: u64) -> Body {
    let objet = Arc::new(state.coffre().objet(&sel, &nom));
    let etapes = futures_util::stream::unfold(Some(debut), move |pos| {
        let (state, objet, nom) = (state.clone(), objet.clone(), nom.clone());
        async move {
            let pos = pos.filter(|p| *p <= fin && taille > 0)?;
            let bout = ((pos / BLOC + LECTURE_MAX_BLOCS) * BLOC - 1).min(fin);
            match plage_claire(&state, &objet, &nom, taille, pos, bout).await {
                Ok(o) => Some((Ok(Bytes::from(o)), Some(bout + 1))),
                Err(e) => {
                    tracing::warn!("lecture de {nom} interrompue : {e}");
                    Some((Err(std::io::Error::other(e.to_string())), None))
                }
            }
        }
    });
    Body::from_stream(etapes)
}

pub async fn effacer(state: &AppState, id: Uuid) -> Result<(), Erreur> {
    for v in VARIANTES {
        state.stockage().supprimer(&nom(id, v)).await?;
    }
    let version: Option<Uuid> = sqlx::query_scalar("SELECT rendu FROM medias WHERE id = $1")
        .bind(id)
        .fetch_optional(state.pool())
        .await
        .map_err(|e| Erreur::Autre(e.to_string()))?
        .flatten();
    if let Some(v) = version {
        state.stockage().supprimer(&rendu(id, v)).await?;
        state.stockage().supprimer(&rendu_miniature(id, v)).await?;
    }
    Ok(())
}
