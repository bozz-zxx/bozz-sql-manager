use std::collections::HashSet;
use std::path::PathBuf;

use sqlx::FromRow;

use crate::error::AppError;
use crate::models::{CreatePackageRequest, PackageDto, PackageItemDto};
use crate::utils::file::{atomic_write, read_text};
use crate::utils::filename::slug;
use crate::utils::hash::sha256_text;
use crate::utils::time::{local_display, local_stamp, now_rfc3339};

use super::sql_file::resolve_path;
use super::state::AppState;

#[derive(Clone)]
struct SourceFile {
    id: String,
    filename: String,
    title: String,
    author: String,
    content_hash: String,
    content: String,
}

fn render_package(name: &str, generated_at: &str, files: &[SourceFile]) -> String {
    let mut out = String::new();
    out.push_str("-- =========================================\n");
    out.push_str("-- SQL Manager Deployment Package\n");
    out.push_str(&format!("-- Package: {name}\n"));
    out.push_str(&format!("-- Generated At: {generated_at}\n"));
    out.push_str("-- =========================================\n\n");
    out.push_str("-- Included Files:\n");
    for (index, file) in files.iter().enumerate() {
        out.push_str(&format!("-- {}. {}\n", index + 1, file.filename));
    }
    out.push('\n');
    for file in files {
        out.push_str("-- =========================================\n");
        out.push_str(&format!("-- File: {}\n", file.filename));
        out.push_str(&format!("-- Author: {}\n", file.author));
        out.push_str("-- =========================================\n\n");
        out.push_str(&file.content);
        if !file.content.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

pub async fn list(state: &AppState) -> Result<Vec<PackageDto>, AppError> {
    let pool = state.pool().await;
    let rows = sqlx::query_as::<_, PackageRow>(
        "SELECT id, package_name, file_path, package_hash, status, created_at
         FROM packages ORDER BY created_at DESC",
    )
    .fetch_all(&pool)
    .await?;
    let mut packages = Vec::with_capacity(rows.len());
    for row in rows {
        packages.push(load_package(state, row).await?);
    }
    Ok(packages)
}

pub async fn get(state: &AppState, id: &str) -> Result<PackageDto, AppError> {
    let pool = state.pool().await;
    let row = sqlx::query_as::<_, PackageRow>(
        "SELECT id, package_name, file_path, package_hash, status, created_at
         FROM packages WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::message("部署包不存在"))?;
    load_package(state, row).await
}

pub async fn create(state: &AppState, request: CreatePackageRequest) -> Result<PackageDto, AppError> {
    if request.sql_file_ids.is_empty() {
        return Err(AppError::message("请选择至少一个 SQL 文件"));
    }
    let mut seen = HashSet::new();
    for id in &request.sql_file_ids {
        if !seen.insert(id) {
            return Err(AppError::message("同一个 SQL 文件不能在一个部署包里重复选择"));
        }
    }
    let mut files = Vec::with_capacity(request.sql_file_ids.len());
    for id in &request.sql_file_ids {
        files.push(read_source(state, id).await?);
    }
    let package_name = package_name(&request.package_name);
    let generated_at = local_display();
    let body = render_package(&package_name, &generated_at, &files);
    let output = output_path(state, &package_name, &request.output_path);
    atomic_write(&output, body.as_bytes())?;
    let package_hash = sha256_text(&body);
    let package_id = uuid::Uuid::new_v4().to_string();
    let created_at = now_rfc3339();
    let pool = state.pool().await;
    let mut tx = pool.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO packages (id, package_name, file_path, package_hash, status, created_at)
         VALUES (?, ?, ?, ?, 'generated', ?)",
    )
    .bind(&package_id)
    .bind(&package_name)
    .bind(output.display().to_string())
    .bind(&package_hash)
    .bind(&created_at)
    .execute(&mut *tx)
    .await;
    if let Err(error) = inserted {
        let _ = std::fs::remove_file(&output);
        return Err(error.into());
    }
    for (index, file) in files.iter().enumerate() {
        let item_id = uuid::Uuid::new_v4().to_string();
        if let Err(error) = sqlx::query(
            "INSERT INTO package_items
             (id, package_id, sql_file_id, sort_order, content_hash, filename, title, author)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&item_id)
        .bind(&package_id)
        .bind(&file.id)
        .bind(i64::try_from(index + 1).unwrap_or(0))
        .bind(&file.content_hash)
        .bind(&file.filename)
        .bind(&file.title)
        .bind(&file.author)
        .execute(&mut *tx)
        .await
        {
            let _ = std::fs::remove_file(&output);
            return Err(error.into());
        }
    }
    if let Err(error) = tx.commit().await {
        let _ = std::fs::remove_file(&output);
        return Err(error.into());
    }
    get(state, &package_id).await
}

async fn read_source(state: &AppState, id: &str) -> Result<SourceFile, AppError> {
    let pool = state.pool().await;
    let row = sqlx::query_as::<_, SourceRow>(
        "SELECT id, filename, title, author, file_path FROM sql_files WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::message(format!("SQL 文件不存在: {id}")))?;
    let path = resolve_path(&state.data_dir, &row.file_path);
    if !path.is_file() {
        return Err(AppError::message(format!("SQL 文件已丢失: {}", row.filename)));
    }
    let content = read_text(&path)?;
    if content.trim().is_empty() {
        return Err(AppError::message(format!("SQL 文件内容为空: {}", row.filename)));
    }
    let hash = sha256_text(&content);
    Ok(SourceFile {
        id: row.id,
        filename: row.filename,
        title: row.title,
        author: row.author,
        content_hash: hash,
        content,
    })
}

async fn load_package(state: &AppState, row: PackageRow) -> Result<PackageDto, AppError> {
    let pool = state.pool().await;
    let items = sqlx::query_as::<_, ItemRow>(
        "SELECT i.id, i.sql_file_id, i.sort_order, i.content_hash, i.filename, i.title, i.author,
                f.content_hash AS current_hash
         FROM package_items i
         LEFT JOIN sql_files f ON f.id = i.sql_file_id
         WHERE i.package_id = ?
         ORDER BY i.sort_order",
    )
    .bind(&row.id)
    .fetch_all(&pool)
    .await?;
    let items = items
        .into_iter()
        .map(|item| {
            let missing = item.sql_file_id.is_none() || item.current_hash.is_none();
            let stale = match item.current_hash.as_deref() {
                Some(hash) => hash != item.content_hash,
                None => true,
            };
            PackageItemDto {
                id: item.id,
                sql_file_id: item.sql_file_id,
                sort_order: item.sort_order,
                content_hash: item.content_hash,
                filename: item.filename,
                title: item.title,
                author: item.author,
                stale,
                missing,
            }
        })
        .collect::<Vec<_>>();
    let stale = items.iter().any(|item| item.stale || item.missing);
    Ok(PackageDto {
        id: row.id,
        package_name: row.package_name,
        file_path: row.file_path,
        package_hash: row.package_hash,
        status: row.status,
        created_at: row.created_at,
        stale,
        items,
    })
}

fn package_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        format!("deploy_{}", local_stamp())
    } else {
        let name = slug(trimmed);
        if name == "untitled" {
            format!("deploy_{}", local_stamp())
        } else {
            name
        }
    }
}

fn output_path(state: &AppState, package_name: &str, requested: &str) -> PathBuf {
    let requested = requested.trim();
    if requested.is_empty() {
        state
            .data_dir
            .join("exports")
            .join(format!("{package_name}.sql"))
    } else {
        PathBuf::from(requested)
    }
}

#[derive(FromRow)]
struct PackageRow {
    id: String,
    package_name: String,
    file_path: String,
    package_hash: String,
    status: String,
    created_at: String,
}

#[derive(FromRow)]
struct SourceRow {
    id: String,
    filename: String,
    title: String,
    author: String,
    file_path: String,
}

#[derive(FromRow)]
struct ItemRow {
    id: String,
    sql_file_id: Option<String>,
    sort_order: i64,
    content_hash: String,
    filename: String,
    title: String,
    author: String,
    current_hash: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_keeps_original_sql_and_order() {
        let files = vec![
            SourceFile {
                id: "1".to_string(),
                filename: "b.sql".to_string(),
                title: "b".to_string(),
                author: "Li".to_string(),
                content_hash: "h".to_string(),
                content: "CREATE TABLE orders (\n    id BIGINT PRIMARY KEY\n);".to_string(),
            },
            SourceFile {
                id: "2".to_string(),
                filename: "a.sql".to_string(),
                title: "a".to_string(),
                author: "Zhang".to_string(),
                content_hash: "h2".to_string(),
                content: "ALTER TABLE user ADD COLUMN nickname VARCHAR(100);".to_string(),
            },
        ];
        let text = render_package("deploy_20261208_001", "2026-12-08 14:30:00", &files);
        let b = text.find("File: b.sql").unwrap();
        let a = text.find("File: a.sql").unwrap();
        assert!(b < a);
        assert!(text.contains("CREATE TABLE orders (\n    id BIGINT PRIMARY KEY\n);"));
        assert!(text.contains("ALTER TABLE user ADD COLUMN nickname VARCHAR(100);"));
        assert!(text.contains("-- Package: deploy_20261208_001"));
        assert!(text.contains("-- 1. b.sql"));
        assert!(text.contains("-- Author: Zhang"));
    }
}
