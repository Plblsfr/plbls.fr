use sqlx::{Row, SqlitePool, sqlite::SqliteRow};
use zeroize::Zeroizing;

use super::{Connexion, DOMAINE, HOTE, indechiffrable};
use crate::{coffre::chiffrement::Coffre, garde::Personne, http::Erreur};

const CHOISIR: &str = "SELECT hote, organisation, utilisateur, jeton, modifie_le, nom, verifie_le FROM registre WHERE id = 1";

fn ligne(l: &SqliteRow) -> Connexion {
    Connexion {
        hote: l.get("hote"),
        organisation: l.get("organisation"),
        utilisateur: l.get("utilisateur"),
        modifie_le: l.get("modifie_le"),
        modifie_par: l.get("nom"),
        verifie_le: l.get("verifie_le"),
    }
}

pub async fn lire(base: &SqlitePool) -> Result<Option<Connexion>, Erreur> {
    Ok(sqlx::query(CHOISIR)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne))
}

pub async fn lire_jeton(
    base: &SqlitePool,
    coffre: &Coffre,
) -> Result<Option<(Connexion, Zeroizing<String>)>, Erreur> {
    let Some(l) = sqlx::query(CHOISIR).fetch_optional(base).await? else {
        return Ok(None);
    };
    let c = ligne(&l);
    let chiffre: Vec<u8> = l.get("jeton");
    let clair = coffre
        .ouvrir(&[DOMAINE], c.hote.as_bytes(), &chiffre)
        .map_err(|_| indechiffrable())?;
    let jeton = std::str::from_utf8(&clair)
        .map(|j| Zeroizing::new(j.to_string()))
        .map_err(|_| indechiffrable())?;
    Ok(Some((c, jeton)))
}

pub async fn enregistrer(
    base: &SqlitePool,
    coffre: &Coffre,
    p: &Personne,
    organisation: &str,
    utilisateur: &str,
    jeton: &str,
) -> Result<Connexion, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let chiffre = coffre.sceller(&[DOMAINE], HOTE.as_bytes(), jeton.as_bytes());
    sqlx::query(
        "INSERT INTO registre (id, hote, organisation, utilisateur, jeton, modifie_le, sub, nom, verifie_le)
         VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (id) DO UPDATE SET hote = excluded.hote, organisation = excluded.organisation,
         utilisateur = excluded.utilisateur, jeton = excluded.jeton, modifie_le = excluded.modifie_le,
         sub = excluded.sub, nom = excluded.nom, verifie_le = excluded.verifie_le",
    )
    .bind(HOTE)
    .bind(organisation)
    .bind(utilisateur)
    .bind(chiffre)
    .bind(&maintenant)
    .bind(p.sub())
    .bind(&p.identite.nom)
    .bind(&maintenant)
    .execute(base)
    .await?;
    lire(base).await?.ok_or_else(Erreur::interne)
}

pub async fn verifie(base: &SqlitePool) -> Result<(), Erreur> {
    sqlx::query("UPDATE registre SET verifie_le = ? WHERE id = 1")
        .bind(chrono::Utc::now().to_rfc3339())
        .execute(base)
        .await?;
    Ok(())
}

pub async fn supprimer(base: &SqlitePool) -> Result<bool, Erreur> {
    Ok(sqlx::query("DELETE FROM registre WHERE id = 1")
        .execute(base)
        .await?
        .rows_affected()
        > 0)
}
