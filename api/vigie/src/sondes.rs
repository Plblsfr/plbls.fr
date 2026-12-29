use std::time::{Duration, Instant};

use sqlx::{FromRow, PgPool};
use tokio::net::TcpStream;

use crate::etat::AppState;

pub const CORPS_MAX: usize = 1024 * 1024;

#[derive(Clone, Debug, FromRow)]
pub struct Sonde {
    pub id: i64,
    pub genre: String,
    pub cible: String,
    pub statut_attendu: Option<i32>,
    pub texte_attendu: Option<String>,
    pub delai: i32,
}

pub async fn a_verifier(pool: &PgPool) -> sqlx::Result<Vec<Sonde>> {
    sqlx::query_as(
        "UPDATE surveillances SET prochaine_le = now() + make_interval(secs => intervalle)
         WHERE id IN (
             SELECT id FROM surveillances WHERE active AND prochaine_le <= now()
             FOR UPDATE SKIP LOCKED
         )
         RETURNING id, genre, cible, statut_attendu, texte_attendu, delai",
    )
    .fetch_all(pool)
    .await
}

pub async fn sonder(s: &Sonde) -> Result<i32, String> {
    let delai = Duration::from_secs(s.delai.unsigned_abs().into());
    let debut = Instant::now();
    let essai = async {
        if s.genre == "tcp" {
            TcpStream::connect(&s.cible)
                .await
                .map(|_| ())
                .map_err(|e| format!("connexion impossible : {e}"))
        } else {
            http(s, delai).await
        }
    };
    tokio::time::timeout(delai, essai)
        .await
        .map_err(|_| format!("pas de réponse en {} s", s.delai))??;
    Ok(i32::try_from(debut.elapsed().as_millis()).unwrap_or(i32::MAX))
}

async fn http(s: &Sonde, delai: Duration) -> Result<(), String> {
    let echec = |e: reqwest::Error| {
        if e.is_timeout() {
            format!("pas de réponse en {} s", s.delai)
        } else {
            format!("requête impossible : {}", commun::http::cause(&e))
        }
    };
    let redirection_attendue = s.statut_attendu.is_some_and(|c| (300..400).contains(&c));
    let client = if redirection_attendue {
        commun::http::client(delai)
    } else {
        commun::http::client_public(delai, true)
    };
    let mut r = client
        .get(&s.cible)
        .header(reqwest::header::USER_AGENT, "plbls-vigie")
        .send()
        .await
        .map_err(echec)?;
    let statut = r.status();
    let attendu = match s.statut_attendu {
        Some(a) => i32::from(statut.as_u16()) == a,
        None => statut.is_success(),
    };
    if !attendu {
        return Err(format!("réponse HTTP {}", statut.as_u16()));
    }
    let Some(texte) = &s.texte_attendu else {
        return Ok(());
    };
    let mut lu = Vec::new();
    while let Some(m) = r.chunk().await.map_err(echec)? {
        lu.extend_from_slice(&m);
        if lu.len() >= CORPS_MAX {
            break;
        }
    }
    if String::from_utf8_lossy(&lu).contains(texte.as_str()) {
        Ok(())
    } else {
        Err("texte attendu absent de la réponse".into())
    }
}

pub async fn verifier(etat: &AppState, s: &Sonde) {
    let resultat = sonder(s).await;
    if let Err(e) = enregistrer(
        etat.pool(),
        &etat.config().fuseau,
        etat.config().echecs_max,
        s,
        &resultat,
    )
    .await
    {
        tracing::warn!("surveillance {} : mesure perdue ({e})", s.id);
    }
}

pub async fn enregistrer(
    pool: &PgPool,
    fuseau: &str,
    echecs_max: i32,
    s: &Sonde,
    resultat: &Result<i32, String>,
) -> sqlx::Result<()> {
    let latence = resultat.as_ref().ok().copied();
    let erreur = resultat.as_ref().err();
    let mut tx = pool.begin().await?;
    let connue: Option<(Option<bool>, i32)> = sqlx::query_as(
        "SELECT en_ligne, echecs FROM surveillances
         WHERE id = $1 AND active AND genre = $2 AND cible = $3
             AND statut_attendu IS NOT DISTINCT FROM $4 AND texte_attendu IS NOT DISTINCT FROM $5
         FOR UPDATE",
    )
    .bind(s.id)
    .bind(&s.genre)
    .bind(&s.cible)
    .bind(s.statut_attendu)
    .bind(&s.texte_attendu)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((avant, echecs)) = connue else {
        return Ok(());
    };
    let echecs = if erreur.is_some() { echecs + 1 } else { 0 };
    let apres = if erreur.is_none() {
        Some(true)
    } else if echecs >= echecs_max {
        Some(false)
    } else {
        avant
    };
    let premier_echec: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
        "UPDATE surveillances SET
             premier_echec = CASE WHEN $4 = 0 THEN NULL WHEN $4 = 1 THEN now() ELSE premier_echec END,
             depuis = CASE
                 WHEN en_ligne IS NOT DISTINCT FROM $2 THEN depuis
                 WHEN $2 THEN now()
                 ELSE COALESCE(premier_echec, now()) END,
             en_ligne = $2, latence = $3, echecs = $4, erreur = $5, verifiee_le = now()
         WHERE id = $1 RETURNING premier_echec",
    )
    .bind(s.id)
    .bind(apres)
    .bind(latence)
    .bind(echecs)
    .bind(erreur)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO journees (surveillance_id, jour, total, reussies, latence_somme)
         VALUES ($1, (now() AT TIME ZONE $4)::date, 1, $2, $3)
         ON CONFLICT (surveillance_id, jour) DO UPDATE SET
             total = journees.total + 1,
             reussies = journees.reussies + excluded.reussies,
             latence_somme = journees.latence_somme + excluded.latence_somme",
    )
    .bind(s.id)
    .bind(i32::from(erreur.is_none()))
    .bind(i64::from(latence.unwrap_or(0)))
    .bind(fuseau)
    .execute(&mut *tx)
    .await?;
    if let (Some(e), Some(false)) = (erreur, apres)
        && avant != Some(false)
    {
        sqlx::query(
            "INSERT INTO incidents (surveillance_id, debut, erreur) VALUES ($1, COALESCE($2, now()), $3)",
        )
        .bind(s.id)
        .bind(premier_echec)
        .bind(e)
        .execute(&mut *tx)
        .await?;
    } else if erreur.is_none() && avant == Some(false) {
        sqlx::query("UPDATE incidents SET fin = now() WHERE surveillance_id = $1 AND fin IS NULL")
            .bind(s.id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}
