use sqlx::FromRow;

use crate::error::AppError;
use crate::models::{HistoryDto, ListHistoryRequest, StatementResult};

use super::state::AppState;

#[derive(FromRow)]
struct HistoryRow {
    id: String,
    sql_file_id: Option<String>,
    sql_filename: String,
    connection_id: Option<String>,
    connection_name: String,
    execution_status: String,
    content_hash: String,
    started_at: String,
    finished_at: String,
    duration_ms: i64,
    affected_rows: Option<i64>,
    error_message: Option<String>,
    statement_index: Option<i64>,
    statements_total: i64,
    result_summary: Option<String>,
}

pub async fn list(state: &AppState, request: ListHistoryRequest) -> Result<Vec<HistoryDto>, AppError> {
    let limit = request.limit.unwrap_or(200).clamp(1, 500);
    let search = request
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(like_contains);
    let mut sql = String::from(
        "SELECT id, sql_file_id, sql_filename, connection_id, connection_name, execution_status,
                content_hash, started_at, finished_at, duration_ms, affected_rows, error_message,
                statement_index, statements_total, result_summary
         FROM execution_records WHERE 1 = 1",
    );
    if request.sql_file_id.as_deref().is_some_and(|value| !value.is_empty()) {
        sql.push_str(" AND sql_file_id = ?");
    }
    if request.connection_id.as_deref().is_some_and(|value| !value.is_empty()) {
        sql.push_str(" AND connection_id = ?");
    }
    if search.is_some() {
        sql.push_str(" AND sql_filename LIKE ? ESCAPE '\\'");
    }
    sql.push_str(" ORDER BY started_at DESC LIMIT ?");
    let pool = state.pool().await;
    let mut query = sqlx::query_as::<_, HistoryRow>(&sql);
    if let Some(id) = request.sql_file_id.as_deref().filter(|value| !value.is_empty()) {
        query = query.bind(id);
    }
    if let Some(id) = request.connection_id.as_deref().filter(|value| !value.is_empty()) {
        query = query.bind(id);
    }
    if let Some(pattern) = &search {
        query = query.bind(pattern);
    }
    let rows = query.bind(limit).fetch_all(&pool).await?;
    Ok(rows.into_iter().map(to_dto).collect())
}

fn to_dto(row: HistoryRow) -> HistoryDto {
    let statements = row
        .result_summary
        .as_deref()
        .and_then(|value| serde_json::from_str::<Vec<StatementResult>>(value).ok())
        .unwrap_or_default();
    HistoryDto {
        id: row.id,
        sql_file_id: row.sql_file_id,
        sql_filename: row.sql_filename,
        connection_id: row.connection_id,
        connection_name: row.connection_name,
        execution_status: row.execution_status,
        content_hash: row.content_hash,
        started_at: row.started_at,
        finished_at: row.finished_at,
        duration_ms: row.duration_ms,
        affected_rows: row.affected_rows,
        error_message: row.error_message,
        statement_index: row.statement_index,
        statements_total: row.statements_total,
        statements,
    }
}

fn like_contains(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}
