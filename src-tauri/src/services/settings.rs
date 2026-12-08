use sqlx::SqlitePool;

use crate::error::AppError;
use crate::models::{SettingsDto, UpdateSettingsRequest};

use super::state::AppState;

pub async fn ensure_defaults(pool: &SqlitePool) -> Result<(), AppError> {
    if get_raw(pool, "author").await?.is_none() {
        set_raw(pool, "author", &default_author()).await?;
    }
    if get_raw(pool, "theme").await?.is_none() {
        set_raw(pool, "theme", "dark").await?;
    }
    Ok(())
}

pub async fn get_settings(state: &AppState) -> Result<SettingsDto, AppError> {
    let pool = state.pool().await;
    let backend = state.credentials.backend();
    Ok(SettingsDto {
        author: author_of(&pool).await?,
        theme: theme_of(&pool).await?,
        data_dir: state.data_dir.display().to_string(),
        credential_backend: backend.name().to_string(),
        credential_note: backend.note().to_string(),
    })
}

pub async fn update_settings(
    state: &AppState,
    request: UpdateSettingsRequest,
) -> Result<SettingsDto, AppError> {
    let author = normalize_author(&request.author)?;
    let theme = normalize_theme(&request.theme)?;
    let pool = state.pool().await;
    set_raw(&pool, "author", &author).await?;
    set_raw(&pool, "theme", &theme).await?;
    get_settings(state).await
}

pub async fn author_of(pool: &SqlitePool) -> Result<String, AppError> {
    Ok(get_raw(pool, "author")
        .await?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(default_author))
}

pub async fn theme_of(pool: &SqlitePool) -> Result<String, AppError> {
    Ok(get_raw(pool, "theme")
        .await?
        .filter(|value| value == "light" || value == "dark")
        .unwrap_or_else(|| "dark".to_string()))
}

async fn get_raw(pool: &SqlitePool, key: &str) -> Result<Option<String>, AppError> {
    let value = sqlx::query_scalar("SELECT value FROM app_settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(value)
}

async fn set_raw(pool: &SqlitePool, key: &str, value: &str) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO app_settings (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

fn normalize_author(author: &str) -> Result<String, AppError> {
    let author = author.trim();
    if author.is_empty() {
        return Err(AppError::message("作者不能为空"));
    }
    Ok(author.chars().take(64).collect())
}

fn normalize_theme(theme: &str) -> Result<String, AppError> {
    match theme {
        "dark" | "light" => Ok(theme.to_string()),
        _ => Err(AppError::message("主题只能是 dark 或 light")),
    }
}

fn default_author() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".to_string())
}
