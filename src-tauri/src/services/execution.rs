use std::time::Instant;

use crate::drivers::traits::StatementOutcome;
use crate::error::AppError;
use crate::models::{
    ExecuteRequest, ExecuteResponse, ExecutionResultDto, SaveSqlFileRequest, StatementResult,
};
use crate::utils::sql_safety::analyze_sql;
use crate::utils::sql_split::preview;
use crate::utils::status::{FAILED, SUCCESS};
use crate::utils::time::{elapsed_ms, now_rfc3339};

use super::connection;
use super::sql_file;
use super::state::AppState;

pub async fn execute(state: &AppState, request: ExecuteRequest) -> Result<ExecuteResponse, AppError> {
    if request.sql.trim().is_empty() {
        return Err(AppError::message("SQL 内容为空"));
    }
    if request.sql.len() > 5_000_000 {
        return Err(AppError::message("SQL 内容超过 5 MB"));
    }
    let target = connection::load_target(state, &request.connection_id).await?;
    let (statements, safety) = analyze_sql(&request.sql);
    if statements.is_empty() {
        return Err(AppError::message("没有可执行的 SQL 语句"));
    }
    let file = sql_file::save(
        state,
        SaveSqlFileRequest {
            file_id: request.file_id.clone(),
            title: request.title.clone(),
            content: request.sql.clone(),
        },
    )
    .await?;
    let file_id = file.id.clone();
    let filename = file.filename.clone();
    let content_hash = file.content_hash.clone();
    if safety.needs_confirmation() && !request.confirmed {
        return Ok(ExecuteResponse {
            executed: false,
            needs_confirmation: true,
            message: Some("这条 SQL 需要确认后才会执行".to_string()),
            target,
            risks: safety.risks,
            warnings: safety.warnings,
            file: Some(file),
            result: None,
        });
    }

    let started = Instant::now();
    let started_at = now_rfc3339();
    let loaded = match connection::require_config(state, &request.connection_id).await {
        Ok(loaded) => loaded,
        Err(error) => {
            let connection_id = target.connection_id.clone();
            let connection_name = target.connection_name.clone();
            return Ok(finish(
                state,
                &file_id,
                &filename,
                &content_hash,
                &connection_id,
                &connection_name,
                &statements,
                started,
                started_at,
                FAILED,
                None,
                Some(error.to_string()),
                skipped_results(&statements),
                safety.risks,
                safety.warnings,
                target,
                file,
            )
            .await?);
        }
    };

    let mut results = Vec::with_capacity(statements.len());
    let mut failed_index = None;
    let mut error_message = None;
    for (offset, statement) in statements.iter().enumerate() {
        let index = offset + 1;
        if failed_index.is_some() {
            results.push(skipped_result(index, statement));
            continue;
        }
        let statement_started = Instant::now();
        match state
            .mysql
            .execute(&loaded.id, &loaded.config, statement)
            .await
        {
            Ok(outcome) => results.push(success_result(index, statement, statement_started, outcome)),
            Err(error) => {
                failed_index = Some(i64::try_from(index).unwrap_or(i64::MAX));
                error_message = Some(error.to_string());
                results.push(failed_result(
                    index,
                    statement,
                    statement_started,
                    error_message.clone().unwrap_or_default(),
                ));
            }
        }
    }
    let status = if failed_index.is_none() { SUCCESS } else { FAILED };
    finish(
        state,
        &file_id,
        &filename,
        &content_hash,
        &loaded.id,
        &loaded.name,
        &statements,
        started,
        started_at,
        status,
        failed_index,
        error_message,
        results,
        safety.risks,
        safety.warnings,
        target,
        file,
    )
    .await
}

async fn finish(
    state: &AppState,
    file_id: &str,
    filename: &str,
    content_hash: &str,
    connection_id: &str,
    connection_name: &str,
    statements: &[String],
    started: Instant,
    started_at: String,
    status: &str,
    statement_index: Option<i64>,
    error_message: Option<String>,
    results: Vec<StatementResult>,
    risks: Vec<crate::utils::sql_safety::SafetyFinding>,
    warnings: Vec<crate::utils::sql_safety::SafetyFinding>,
    target: crate::models::TargetInfo,
    file: crate::models::SqlFileDto,
) -> Result<ExecuteResponse, AppError> {
    let finished_at = now_rfc3339();
    let duration_ms = elapsed_ms(started);
    let affected_rows = sum_affected(&results);
    let summary = serde_json::to_string(&results)
        .map_err(|error| AppError::message(format!("执行结果序列化失败: {error}")))?;
    let id = uuid::Uuid::new_v4().to_string();
    let pool = state.pool().await;
    sqlx::query(
        "INSERT INTO execution_records (
            id, sql_file_id, sql_filename, connection_id, connection_name, execution_status,
            content_hash, started_at, finished_at, duration_ms, affected_rows, error_message,
            statement_index, statements_total, result_summary
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(file_id)
    .bind(filename)
    .bind(connection_id)
    .bind(connection_name)
    .bind(status)
    .bind(content_hash)
    .bind(&started_at)
    .bind(&finished_at)
    .bind(duration_ms)
    .bind(affected_rows)
    .bind(&error_message)
    .bind(statement_index)
    .bind(i64::try_from(statements.len()).unwrap_or(0))
    .bind(summary)
    .execute(&pool)
    .await?;
    tracing::info!(
        file_id,
        connection_id,
        status,
        duration_ms,
        "sql execution finished"
    );
    Ok(ExecuteResponse {
        executed: true,
        needs_confirmation: false,
        message: error_message.clone(),
        target,
        risks,
        warnings,
        file: Some(file),
        result: Some(ExecutionResultDto {
            id,
            status: status.to_string(),
            started_at,
            finished_at,
            duration_ms,
            affected_rows,
            error_message,
            statement_index,
            statements_total: i64::try_from(statements.len()).unwrap_or(0),
            statements: results,
        }),
    })
}

fn sum_affected(results: &[StatementResult]) -> Option<i64> {
    let values: Vec<i64> = results.iter().filter_map(|item| item.affected_rows).collect();
    if values.is_empty() {
        None
    } else {
        Some(values.into_iter().sum())
    }
}

fn success_result(
    index: usize,
    sql: &str,
    started: Instant,
    outcome: StatementOutcome,
) -> StatementResult {
    StatementResult {
        index,
        status: SUCCESS.to_string(),
        preview: preview(sql, 180),
        duration_ms: elapsed_ms(started),
        affected_rows: outcome.affected_rows,
        rows_returned: outcome.rows_returned,
        message: outcome.message,
        error: None,
        columns: outcome.columns,
        rows: outcome.rows,
        truncated: outcome.truncated,
    }
}

fn failed_result(index: usize, sql: &str, started: Instant, error: String) -> StatementResult {
    StatementResult {
        index,
        status: FAILED.to_string(),
        preview: preview(sql, 180),
        duration_ms: elapsed_ms(started),
        affected_rows: None,
        rows_returned: None,
        message: "执行失败".to_string(),
        error: Some(error),
        columns: Vec::new(),
        rows: Vec::new(),
        truncated: false,
    }
}

fn skipped_result(index: usize, sql: &str) -> StatementResult {
    StatementResult {
        index,
        status: "skipped".to_string(),
        preview: preview(sql, 180),
        duration_ms: 0,
        affected_rows: None,
        rows_returned: None,
        message: "未执行".to_string(),
        error: None,
        columns: Vec::new(),
        rows: Vec::new(),
        truncated: false,
    }
}

fn skipped_results(statements: &[String]) -> Vec<StatementResult> {
    statements
        .iter()
        .enumerate()
        .map(|(offset, sql)| skipped_result(offset + 1, sql))
        .collect()
}
