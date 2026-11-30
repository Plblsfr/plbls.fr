use sqlx::PgConnection;

pub async fn classer_personne(c: &mut PgConnection, sub: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE operations o SET categorie = m.categorie, origine = 'commercant'
         FROM commercants m
         WHERE o.sub = $1 AND m.sub = $1 AND o.commercant_id = m.id
           AND m.categorie IS NOT NULL AND NOT m.ambigu
           AND o.origine IS DISTINCT FROM 'manuelle'
           AND (o.categorie IS DISTINCT FROM m.categorie OR o.origine <> 'commercant')",
    )
    .bind(sub)
    .execute(&mut *c)
    .await?;
    Ok(())
}
