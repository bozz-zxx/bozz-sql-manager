use sqlx::FromRow;

use crate::drivers::traits::MysqlConfig;
use crate::error::AppError;
use crate::models::{ConnectionDto, ConnectionInput, TargetInfo};
use crate::utils::time::now_rfc3339;

use super::state::AppState;

#[derive(FromRow)]
struct ConnectionRow {
    id: String,
    name: String,
    db_type: String,
    host: String,
    port: i64,
    username: String,
    database_name: String,
    created_at: String,
    updated_at: String,
}

pub async fn list(state: &AppState) -> Result<Vec<ConnectionDto>, AppError> {
    let pool = state.pool().await;
    let rows = sqlx::query_as::<_, ConnectionRow>(
        "SELECT id, name, db_type, host, port, username, database_name, created_at, updated_at
         FROM connections ORDER BY name COLLATE NOCASE",
    )
    .fetch_all(&pool)
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(to_dto(state, row).await?);
    }
    Ok(items)
}

pub async fn create(state: &AppState, input: ConnectionInput) -> Result<ConnectionDto, AppError> {
    let checked = validate(&input, true)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_rfc3339();
    let pool = state.pool().await;
    let inserted = sqlx::query(
        "INSERT INTO connections
         (id, name, db_type, host, port, username, database_name, created_at, updated_at)
         VALUES (?, ?, 'mysql', ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&checked.name)
    .bind(&checked.host)
    .bind(i64::from(checked.port))
    .bind(&checked.username)
    .bind(&checked.database_name)
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await;
    if let Err(error) = inserted {
        return Err(unique_or(error));
    }
    if let Err(error) = state.credentials.set(&id, &checked.password) {
        let _ = sqlx::query("DELETE FROM connections WHERE id = ?")
            .bind(&id)
            .execute(&pool)
            .await;
        return Err(error);
    }
    get_by_id(state, &id).await
}

pub async fn update(state: &AppState, input: ConnectionInput) -> Result<ConnectionDto, AppError> {
    let id = input
        .id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| AppError::message("缺少连接 ID"))?;
    let checked = validate(&input, false)?;
    let pool = state.pool().await;
    let changed = sqlx::query(
        "UPDATE connections
         SET name = ?, host = ?, port = ?, username = ?, database_name = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&checked.name)
    .bind(&checked.host)
    .bind(i64::from(checked.port))
    .bind(&checked.username)
    .bind(&checked.database_name)
    .bind(now_rfc3339())
    .bind(&id)
    .execute(&pool)
    .await;
    match changed {
        Ok(result) if result.rows_affected() == 0 => return Err(AppError::message("连接不存在")),
        Ok(_) => {}
        Err(error) => return Err(unique_or(error)),
    }
    if !checked.password.is_empty() {
        state.credentials.set(&id, &checked.password)?;
    }
    state.mysql.invalidate(&id).await;
    get_by_id(state, &id).await
}

pub async fn delete(state: &AppState, id: &str) -> Result<(), AppError> {
    let pool = state.pool().await;
    let result = sqlx::query("DELETE FROM connections WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::message("连接不存在"));
    }
    state.credentials.delete(id)?;
    state.mysql.invalidate(id).await;
    Ok(())
}

pub async fn test(state: &AppState, input: ConnectionInput) -> Result<String, AppError> {
    let checked = validate(&input, false)?;
    let mut password = checked.password;
    if password.is_empty() {
        let Some(id) = input.id.as_deref().filter(|value| !value.is_empty()) else {
            return Err(AppError::message("请填写密码"));
        };
        password = state
            .credentials
            .get(id)?
            .ok_or_else(|| AppError::message("该连接没有保存密码"))?;
    }
    crate::drivers::mysql::MysqlManager::test(&MysqlConfig {
        host: checked.host,
        port: checked.port,
        username: checked.username,
        password,
        database: checked.database_name,
    })
    .await
}

pub struct LoadedConnection {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub database_name: String,
    pub config: MysqlConfig,
}

pub async fn load_target(state: &AppState, id: &str) -> Result<TargetInfo, AppError> {
    let pool = state.pool().await;
    let row = sqlx::query_as::<_, ConnectionRow>(
        "SELECT id, name, db_type, host, port, username, database_name, created_at, updated_at
         FROM connections WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::message("数据库连接不存在"))?;
    if row.db_type != "mysql" {
        return Err(AppError::message("当前版本只支持 MySQL"));
    }
    let port = u16::try_from(row.port).map_err(|_| AppError::message("连接端口无效"))?;
    Ok(TargetInfo {
        connection_id: row.id,
        connection_name: row.name,
        host: row.host,
        port,
        database_name: row.database_name,
        username: row.username,
    })
}

pub async fn require_config(state: &AppState, id: &str) -> Result<LoadedConnection, AppError> {
    let pool = state.pool().await;
    let row = sqlx::query_as::<_, ConnectionRow>(
        "SELECT id, name, db_type, host, port, username, database_name, created_at, updated_at
         FROM connections WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::message("数据库连接不存在"))?;
    if row.db_type != "mysql" {
        return Err(AppError::message("当前版本只支持 MySQL"));
    }
    let password = state
        .credentials
        .get(&row.id)?
        .ok_or_else(|| AppError::message("该连接没有保存密码"))?;
    let port = u16::try_from(row.port).map_err(|_| AppError::message("连接端口无效"))?;
    Ok(LoadedConnection {
        id: row.id,
        name: row.name.clone(),
        host: row.host.clone(),
        port,
        username: row.username.clone(),
        database_name: row.database_name.clone(),
        config: MysqlConfig {
            host: row.host,
            port,
            username: row.username,
            password,
            database: row.database_name,
        },
    })
}

async fn get_by_id(state: &AppState, id: &str) -> Result<ConnectionDto, AppError> {
    let pool = state.pool().await;
    let row = sqlx::query_as::<_, ConnectionRow>(
        "SELECT id, name, db_type, host, port, username, database_name, created_at, updated_at
         FROM connections WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await?;
    to_dto(state, row).await
}

async fn to_dto(state: &AppState, row: ConnectionRow) -> Result<ConnectionDto, AppError> {
    let has_password = state.credentials.get(&row.id)?.is_some();
    let port = u16::try_from(row.port).unwrap_or(0);
    Ok(ConnectionDto {
        id: row.id,
        name: row.name,
        db_type: row.db_type,
        host: row.host,
        port,
        username: row.username,
        database_name: row.database_name,
        created_at: row.created_at,
        updated_at: row.updated_at,
        has_password,
    })
}

struct CheckedConnection {
    name: String,
    host: String,
    port: u16,
    username: String,
    password: String,
    database_name: String,
}

fn validate(input: &ConnectionInput, password_required: bool) -> Result<CheckedConnection, AppError> {
    let name = one_line(&input.name, "连接名称", 80)?;
    let host = one_line(&input.host, "主机地址", 255)?;
    let username = one_line(&input.username, "用户名", 128)?;
    let database_name = one_line(&input.database_name, "数据库名称", 128)?;
    if input.port == 0 {
        return Err(AppError::message("端口无效"));
    }
    if password_required && input.password.is_empty() {
        return Err(AppError::message("请填写密码"));
    }
    if input.password.chars().count() > 256 {
        return Err(AppError::message("密码过长"));
    }
    Ok(CheckedConnection {
        name,
        host,
        port: input.port,
        username,
        password: input.password.clone(),
        database_name,
    })
}

fn one_line(value: &str, label: &str, max_chars: usize) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::message(format!("{label}不能为空")));
    }
    if trimmed.chars().any(|ch| ch == '\n' || ch == '\r') {
        return Err(AppError::message(format!("{label}不能包含换行")));
    }
    Ok(trimmed.chars().take(max_chars).collect())
}

fn unique_or(error: sqlx::Error) -> AppError {
    let text = error.to_string();
    if text.contains("UNIQUE") || text.contains("unique") {
        AppError::message("连接名称已存在")
    } else {
        AppError::from(error)
    }
}
