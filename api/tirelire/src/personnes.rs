use sqlx::{PgConnection, PgPool};

use crate::periodes::Reglage;

pub async fn verrouiller(c: &mut PgConnection, sub: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO personnes (sub) VALUES ($1) ON CONFLICT (sub) DO NOTHING")
        .bind(sub)
        .execute(&mut *c)
        .await?;
    sqlx::query("SELECT 1 FROM personnes WHERE sub = $1 FOR UPDATE")
        .bind(sub)
        .execute(&mut *c)
        .await?;
    Ok(())
}

pub async fn reglage(pool: &PgPool, sub: &str) -> Result<Reglage, sqlx::Error> {
    let ligne: Option<(String, Option<i32>)> =
        sqlx::query_as("SELECT periode, jour_debut FROM personnes WHERE sub = $1")
            .bind(sub)
            .fetch_optional(pool)
            .await?;
    Ok(ligne
        .and_then(|(mode, jour)| {
            let jour = if mode == "jour" {
                jour.map(i64::from)
            } else {
                None
            };
            Reglage::lire(&mode, jour).ok()
        })
        .unwrap_or(Reglage::Calendaire))
}

pub async fn regler(c: &mut PgConnection, sub: &str, r: Reglage) -> Result<(), sqlx::Error> {
    verrouiller(c, sub).await?;
    sqlx::query("UPDATE personnes SET periode = $2, jour_debut = $3 WHERE sub = $1")
        .bind(sub)
        .bind(r.mode())
        .bind(r.jour().and_then(|j| i32::try_from(j).ok()))
        .execute(&mut *c)
        .await?;
    Ok(())
}
