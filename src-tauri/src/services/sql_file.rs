use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sqlx::FromRow;

use crate::error::AppError;
use crate::models::{
    ImportSqlFilesRequest, ImportSqlFilesResult, ListSqlFilesRequest, SaveSqlFileRequest, SqlFileDetail,
    SqlFileDto,
};
use crate::utils::file::{atomic_write, read_text};
use crate::utils::filename::{next_filename, rename_filename};
use crate::utils::hash::sha256_text;
use crate::utils::status::{derive_execution_status, derive_package_status};
use crate::utils::time::{local_stamp, now_rfc3339};

use super::settings::author_of;
use super::state::AppState;

const MAX_SQL_BYTES: usize = 5_000_000;

#[derive(FromRow)]
struct FileListRow {
    id: String,
    filename: String,
    title: String,
    author: String,
    file_path: String,
    content_hash: String,
    created_at: String,
    updated_at: String,
    last_status: Option<String>,
    last_hash: Option<String>,
    last_executed_at: Option<String>,
    package_count: i64,
    stale_count: i64,
}

pub async fn list(state: &AppState, request: ListSqlFilesRequest) -> Result<Vec<SqlFileDto>, AppError> {
    let has_connection = request
        .connection_id
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    let connection_id = request.connection_id.unwrap_or_default();
    let sort = sort_clause(
        request.sort_by.as_deref().unwrap_or("created_at"),
        request.sort_dir.as_deref().unwrap_or("desc"),
    );
    let search = request
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(like_contains);
    let mut sql = String::from(
        "SELECT f.id, f.filename, f.title, f.author, f.file_path, f.content_hash, f.created_at, f.updated_at,
            (SELECT e.execution_status FROM execution_records e
              WHERE e.sql_file_id = f.id AND e.connection_id = ?
              ORDER BY e.started_at DESC LIMIT 1) AS last_status,
            (SELECT e.content_hash FROM execution_records e
              WHERE e.sql_file_id = f.id AND e.connection_id = ?
              ORDER BY e.started_at DESC LIMIT 1) AS last_hash,
            (SELECT e.finished_at FROM execution_records e
              WHERE e.sql_file_id = f.id AND e.connection_id = ?
              ORDER BY e.started_at DESC LIMIT 1) AS last_executed_at,
            (SELECT COUNT(*) FROM package_items p WHERE p.sql_file_id = f.id) AS package_count,
            (SELECT COUNT(*) FROM package_items p
              WHERE p.sql_file_id = f.id AND p.content_hash != f.content_hash) AS stale_count
         FROM sql_files f",
    );
    if search.is_some() {
        sql.push_str(" WHERE (f.filename LIKE ? ESCAPE '\\' OR f.title LIKE ? ESCAPE '\\')");
    }
    sql.push_str(" ORDER BY ");
    sql.push_str(sort);
    let pool = state.pool().await;
    let mut query = sqlx::query_as::<_, FileListRow>(&sql)
        .bind(&connection_id)
        .bind(&connection_id)
        .bind(&connection_id);
    if let Some(pattern) = &search {
        query = query.bind(pattern).bind(pattern);
    }
    let rows = query.fetch_all(&pool).await?;
    let mut items: Vec<SqlFileDto> = rows
        .into_iter()
        .map(|row| to_dto(state, row, has_connection))
        .collect();
    if let Some(status) = request
        .execution_status
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        items.retain(|item| item.execution_status == status);
    }
    if let Some(status) = request
        .package_status
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        items.retain(|item| item.package_status == status);
    }
    Ok(items)
}

pub async fn get(state: &AppState, id: &str, connection_id: Option<String>) -> Result<SqlFileDetail, AppError> {
    let file = load_dto(state, id, connection_id).await?;
    let content = read_text(&resolve_path(&state.data_dir, &stored_path(state, id).await?))?;
    Ok(SqlFileDetail { file, content })
}

pub async fn save(state: &AppState, request: SaveSqlFileRequest) -> Result<SqlFileDto, AppError> {
    validate_content(&request.content)?;
    let title = normalize_title(&request.title);
    let pool = state.pool().await;
    if let Some(file_id) = request.file_id.as_deref().filter(|value| !value.is_empty()) {
        update_existing(state, &pool, file_id, &title, &request.content).await
    } else {
        let author = author_of(&pool).await?;
        create_new(state, &pool, &title, &author, &request.content).await
    }
}

pub async fn delete(state: &AppState, id: &str) -> Result<(), AppError> {
    let pool = state.pool().await;
    let stored = scalar_path(&pool, id).await?;
    let result = sqlx::query("DELETE FROM sql_files WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::message("SQL 文件不存在"));
    }
    let path = resolve_path(&state.data_dir, &stored);
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

pub async fn import(
    state: &AppState,
    request: ImportSqlFilesRequest,
) -> Result<ImportSqlFilesResult, AppError> {
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    for path in request.paths {
        match import_one(state, Path::new(&path)).await {
            Ok(file) => imported.push(file),
            Err(error) => errors.push(format!("{path}: {error}")),
        }
    }
    Ok(ImportSqlFilesResult { imported, errors })
}

async fn import_one(state: &AppState, path: &Path) -> Result<SqlFileDto, AppError> {
    if !path.is_file() {
        return Err(AppError::message("不是文件"));
    }
    let content = read_text(path)?;
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("导入的 SQL");
    save(
        state,
        SaveSqlFileRequest {
            file_id: None,
            title: stem.to_string(),
            content,
        },
    )
    .await
}

async fn create_new(
    state: &AppState,
    pool: &sqlx::SqlitePool,
    title: &str,
    author: &str,
    content: &str,
) -> Result<SqlFileDto, AppError> {
    let occupied = occupied_names(pool, &state.data_dir, None).await?;
    let filename = next_filename(&local_stamp(), title, &|name| occupied.contains(name));
    let relative = format!("sql/{filename}");
    let absolute = state.data_dir.join(&relative);
    atomic_write(&absolute, content.as_bytes())?;
    let now = now_rfc3339();
    let id = uuid::Uuid::new_v4().to_string();
    let hash = sha256_text(content);
    let inserted = sqlx::query(
        "INSERT INTO sql_files
         (id, filename, title, author, file_path, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&filename)
    .bind(title)
    .bind(author)
    .bind(&relative)
    .bind(&hash)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await;
    if let Err(error) = inserted {
        let _ = std::fs::remove_file(absolute);
        return Err(error.into());
    }
    load_dto(state, &id, None).await
}

async fn update_existing(
    state: &AppState,
    pool: &sqlx::SqlitePool,
    id: &str,
    title: &str,
    content: &str,
) -> Result<SqlFileDto, AppError> {
    let current = sqlx::query_as::<_, ExistingFile>(
        "SELECT filename, file_path FROM sql_files WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::message("SQL 文件不存在"))?;
    let occupied = occupied_names(pool, &state.data_dir, Some(id)).await?;
    let filename = rename_filename(&current.filename, title, &|name| occupied.contains(name));
    let relative = format!("sql/{filename}");
    let absolute = state.data_dir.join(&relative);
    let old_absolute = resolve_path(&state.data_dir, &current.file_path);
    let previous = if old_absolute.exists() {
        Some(std::fs::read(&old_absolute)?)
    } else {
        None
    };
    atomic_write(&absolute, content.as_bytes())?;
    let hash = sha256_text(content);
    let updated = sqlx::query(
        "UPDATE sql_files
         SET filename = ?, title = ?, file_path = ?, content_hash = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&filename)
    .bind(title)
    .bind(&relative)
    .bind(&hash)
    .bind(now_rfc3339())
    .bind(id)
    .execute(pool)
    .await;
    if let Err(error) = updated {
        if absolute != old_absolute {
            let _ = std::fs::remove_file(&absolute);
        } else if let Some(bytes) = previous {
            let _ = atomic_write(&old_absolute, &bytes);
        }
        return Err(error.into());
    }
    if absolute != old_absolute && old_absolute.exists() {
        let _ = std::fs::remove_file(old_absolute);
    }
    load_dto(state, id, None).await
}

async fn occupied_names(
    pool: &sqlx::SqlitePool,
    data_dir: &Path,
    except_id: Option<&str>,
) -> Result<HashSet<String>, AppError> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT id, filename FROM sql_files",
    )
    .fetch_all(pool)
    .await?;
    let mut names = HashSet::new();
    for (id, filename) in rows {
        if except_id == Some(id.as_str()) {
            continue;
        }
        names.insert(filename);
    }
    if let Ok(entries) = std::fs::read_dir(data_dir.join("sql")) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.ends_with(".sql") {
                    names.insert(name.to_string());
                }
            }
        }
    }
    Ok(names)
}

async fn load_dto(
    state: &AppState,
    id: &str,
    connection_id: Option<String>,
) -> Result<SqlFileDto, AppError> {
    let mut items = list(
        state,
        ListSqlFilesRequest {
            connection_id,
            search: None,
            execution_status: None,
            package_status: None,
            sort_by: None,
            sort_dir: None,
        },
    )
    .await?;
    items
        .drain(..)
        .find(|item| item.id == id)
        .ok_or_else(|| AppError::message("SQL 文件不存在"))
}

async fn stored_path(state: &AppState, id: &str) -> Result<String, AppError> {
    let pool = state.pool().await;
    scalar_path(&pool, id).await
}

async fn scalar_path(pool: &sqlx::SqlitePool, id: &str) -> Result<String, AppError> {
    sqlx::query_scalar("SELECT file_path FROM sql_files WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::message("SQL 文件不存在"))
}

fn to_dto(state: &AppState, row: FileListRow, has_connection: bool) -> SqlFileDto {
    let package_count = row.package_count;
    SqlFileDto {
        execution_status: derive_execution_status(
            has_connection,
            &row.content_hash,
            row.last_status.as_deref(),
            row.last_hash.as_deref(),
        ),
        package_status: derive_package_status(package_count),
        package_stale: package_count > 0 && row.stale_count > 0,
        file_path: resolve_path(&state.data_dir, &row.file_path)
            .display()
            .to_string(),
        id: row.id,
        filename: row.filename,
        title: row.title,
        author: row.author,
        content_hash: row.content_hash,
        created_at: row.created_at,
        updated_at: row.updated_at,
        last_executed_at: row.last_executed_at,
    }
}

pub fn resolve_path(data_dir: &Path, stored: &str) -> PathBuf {
    let path = PathBuf::from(stored);
    if path.is_absolute() {
        path
    } else {
        data_dir.join(path)
    }
}

fn validate_content(content: &str) -> Result<(), AppError> {
    if content.trim().is_empty() {
        return Err(AppError::message("SQL 内容为空"));
    }
    if content.len() > MAX_SQL_BYTES {
        return Err(AppError::message("SQL 内容超过 5 MB"));
    }
    Ok(())
}

fn normalize_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        "未命名变更".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn like_contains(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn sort_clause(sort_by: &str, sort_dir: &str) -> &'static str {
    match (sort_by, sort_dir) {
        ("filename", "asc") => "f.filename COLLATE NOCASE ASC",
        ("filename", "desc") => "f.filename COLLATE NOCASE DESC",
        ("title", "asc") => "f.title COLLATE NOCASE ASC",
        ("title", "desc") => "f.title COLLATE NOCASE DESC",
        ("updated_at", "asc") | ("updatedAt", "asc") => "f.updated_at ASC",
        ("updated_at", "desc") | ("updatedAt", "desc") => "f.updated_at DESC",
        (_, "asc") => "f.created_at ASC",
        _ => "f.created_at DESC",
    }
}

#[derive(FromRow)]
struct ExistingFile {
    filename: String,
    file_path: String,
}
