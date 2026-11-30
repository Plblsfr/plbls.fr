use sqlx::PgConnection;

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
