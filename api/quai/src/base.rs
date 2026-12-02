use std::{path::Path, str::FromStr, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

fn options(o: SqliteConnectOptions) -> SqliteConnectOptions {
    o.foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
}

pub async fn ouvrir(chemin: &Path) -> Result<SqlitePool, String> {
    let o = options(
        SqliteConnectOptions::new()
            .filename(chemin)
            .create_if_missing(true),
    );
    let base = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(o)
        .await
        .map_err(|e| format!("base {} : {e}", chemin.display()))?;
    let mut migrations = sqlx::migrate!("./migrations");
    migrations.set_ignore_missing(true);
    migrations
        .run(&base)
        .await
        .map_err(|e| format!("migrations : {e}"))?;
    Ok(base)
}

pub async fn memoire() -> SqlitePool {
    let o = SqliteConnectOptions::from_str("sqlite::memory:")
        .expect("options SQLite")
        .foreign_keys(true);
    let base = SqlitePoolOptions::new()
        .max_connections(1)
        .min_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(o)
        .await
        .expect("base en mémoire");
    MIGRATIONS.run(&base).await.expect("migrations");
    base
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn migrations_sur_un_fichier_puis_reouverture() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("quai.db");
        let b = super::ouvrir(&chemin).await.unwrap();
        sqlx::query("INSERT INTO journal (le, sub, nom, action, cible, resultat) VALUES ('t', 's', 'n', 'a', 'c', 'ok')")
            .execute(&b)
            .await
            .unwrap();
        b.close().await;
        let b = super::ouvrir(&chemin).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM journal")
            .fetch_one(&b)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn base_migree_par_une_version_plus_recente_reste_ouvrable() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("quai.db");
        let b = super::ouvrir(&chemin).await.unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time)
             VALUES (99999999, 'future', CURRENT_TIMESTAMP, 1, x'00', 0)",
        )
        .execute(&b)
        .await
        .unwrap();
        sqlx::query("CREATE TABLE future (id INTEGER)")
            .execute(&b)
            .await
            .unwrap();
        b.close().await;
        let b = super::ouvrir(&chemin).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM future")
            .fetch_one(&b)
            .await
            .unwrap();
        assert_eq!(n, 0);
    }
}
