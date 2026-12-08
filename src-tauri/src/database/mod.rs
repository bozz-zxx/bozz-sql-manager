use std::path::Path;

use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

use crate::error::AppError;
use crate::utils::file::ensure_dir;
use crate::utils::sql_split::split_sql;

const MIGRATION_SQL: &str = include_str!("../../migrations/001_init.sql");

pub async fn open_pool(db_file: &Path) -> Result<SqlitePool, AppError> {
    if let Some(parent) = db_file.parent() {
        ensure_dir(parent)?;
    }
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(db_file)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?;
    Ok(pool)
}

pub async fn migrate(pool: &SqlitePool) -> Result<(), AppError> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;
    let applied: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM schema_migrations WHERE version = 1")
        .fetch_one(pool)
        .await?;
    if applied > 0 {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for statement in split_sql(MIGRATION_SQL) {
        sqlx::query(&statement).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?)")
        .bind(crate::utils::time::now_rfc3339())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub fn ensure_layout(data_dir: &Path) -> Result<(), AppError> {
    for name in ["database", "sql", "exports", "logs", "secrets", "backups"] {
        ensure_dir(&data_dir.join(name))?;
    }
    Ok(())
}

pub async fn checkpoint(pool: &SqlitePool) -> Result<(), AppError> {
    sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
        .execute(pool)
        .await?;
    Ok(())
}
