use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow, MySqlSslMode};
use sqlx::{Column, Row, TypeInfo};

use super::traits::{MysqlConfig, SqlExecutor, StatementOutcome};
use crate::error::{redact, AppError};
use crate::utils::sql_split::is_query;

const MAX_ROWS: usize = 100;
const MAX_CELL: usize = 400;

pub struct MysqlManager {
    pools: tokio::sync::Mutex<HashMap<String, MySqlPool>>,
}

impl Default for MysqlManager {
    fn default() -> Self {
        Self {
            pools: tokio::sync::Mutex::new(HashMap::new()),
        }
    }
}

impl MysqlManager {
    pub async fn test(config: &MysqlConfig) -> Result<String, AppError> {
        let pool = connect(config).await?;
        let result = sqlx::raw_sql("SELECT 1").fetch_one(&pool).await;
        pool.close().await;
        result.map_err(|err| AppError::message(redact(format!("连接失败: {err}"), &config.password)))?;
        Ok(format!(
            "连接成功：{}@{}:{}/{}",
            config.username, config.host, config.port, config.database
        ))
    }

    pub async fn execute(
        &self,
        connection_id: &str,
        config: &MysqlConfig,
        sql: &str,
    ) -> Result<StatementOutcome, AppError> {
        let pool = self.pool_for(connection_id, config).await?;
        match pool.execute_sql(sql).await {
            Ok(outcome) => Ok(outcome),
            Err(error) => {
                self.invalidate(connection_id).await;
                Err(error)
            }
        }
    }

    pub async fn invalidate(&self, connection_id: &str) {
        let mut pools = self.pools.lock().await;
        if let Some(pool) = pools.remove(connection_id) {
            pool.close().await;
        }
    }

    async fn pool_for(&self, connection_id: &str, config: &MysqlConfig) -> Result<MySqlPool, AppError> {
        if let Some(pool) = self.pools.lock().await.get(connection_id).cloned() {
            return Ok(pool);
        }
        let pool = connect(config).await?;
        self.pools
            .lock()
            .await
            .insert(connection_id.to_string(), pool.clone());
        Ok(pool)
    }
}

#[async_trait]
impl SqlExecutor for MySqlPool {
    async fn execute_sql(&self, sql: &str) -> Result<StatementOutcome, AppError> {
        run_statement(self, sql).await
    }
}

async fn connect(config: &MysqlConfig) -> Result<MySqlPool, AppError> {
    let options = MySqlConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .username(&config.username)
        .password(&config.password)
        .database(&config.database)
        .ssl_mode(MySqlSslMode::Preferred);
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(options)
        .await
        .map_err(|err| AppError::message(redact(format!("连接失败: {err}"), &config.password)))?;
    if let Err(err) = sqlx::raw_sql("SET NAMES utf8mb4").execute(&pool).await {
        let message = redact(format!("连接失败: {err}"), &config.password);
        pool.close().await;
        return Err(AppError::message(message));
    }
    Ok(pool)
}

async fn run_statement(pool: &MySqlPool, sql: &str) -> Result<StatementOutcome, AppError> {
    if is_query(sql) {
        match sqlx::raw_sql(sql).fetch_all(pool).await {
            Ok(rows) => Ok(outcome_from_rows(rows)),
            Err(err) if is_result_mismatch(&err) => match sqlx::raw_sql(sql).execute(pool).await {
                Ok(result) => Ok(outcome_from_change(result.rows_affected())),
                Err(exec_err) => Err(AppError::message(exec_err.to_string())),
            },
            Err(err) => Err(AppError::message(err.to_string())),
        }
    } else {
        match sqlx::raw_sql(sql).execute(pool).await {
            Ok(result) => Ok(outcome_from_change(result.rows_affected())),
            Err(err) if is_result_mismatch(&err) => match sqlx::raw_sql(sql).fetch_all(pool).await {
                Ok(rows) => Ok(outcome_from_rows(rows)),
                Err(fetch_err) => Err(AppError::message(fetch_err.to_string())),
            },
            Err(err) => Err(AppError::message(err.to_string())),
        }
    }
}

fn outcome_from_change(rows: u64) -> StatementOutcome {
    let affected = i64::try_from(rows).unwrap_or(i64::MAX);
    StatementOutcome {
        affected_rows: Some(affected),
        rows_returned: None,
        message: format!("影响 {affected} 行"),
        columns: Vec::new(),
        rows: Vec::new(),
        truncated: false,
    }
}

fn outcome_from_rows(rows: Vec<MySqlRow>) -> StatementOutcome {
    let truncated = rows.len() > MAX_ROWS;
    let shown = if truncated { &rows[..MAX_ROWS] } else { &rows[..] };
    let columns = shown
        .first()
        .map(|row| row.columns().iter().map(|column| column.name().to_string()).collect())
        .unwrap_or_default();
    let mapped = shown
        .iter()
        .map(|row| {
            (0..row.columns().len())
                .map(|index| format_cell(row, index))
                .collect()
        })
        .collect();
    let count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    StatementOutcome {
        affected_rows: None,
        rows_returned: Some(count),
        message: if truncated {
            format!("返回 {count} 行，仅显示前 {MAX_ROWS} 行")
        } else {
            format!("返回 {count} 行")
        },
        columns,
        rows: mapped,
        truncated,
    }
}

fn format_cell(row: &MySqlRow, index: usize) -> String {
    let type_name = row.column(index).type_info().name().to_ascii_uppercase();
    let value = match type_name.as_str() {
        "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "BIGINT" | "YEAR" => {
            match row.try_get::<Option<i64>, _>(index) {
                Ok(Some(value)) => value.to_string(),
                Ok(None) => return "NULL".to_string(),
                Err(_) => fallback_text(row, index),
            }
        }
        "FLOAT" | "DOUBLE" | "DECIMAL" | "NUMERIC" | "NEWDECIMAL" => {
            if let Ok(value) = row.try_get::<Option<String>, _>(index) {
                match value {
                    Some(text) => text,
                    None => return "NULL".to_string(),
                }
            } else if let Ok(Some(value)) = row.try_get::<Option<f64>, _>(index) {
                value.to_string()
            } else if let Ok(None) = row.try_get::<Option<f64>, _>(index) {
                return "NULL".to_string();
            } else {
                fallback_text(row, index)
            }
        }
        "DATE" => match row.try_get::<Option<chrono::NaiveDate>, _>(index) {
            Ok(Some(value)) => value.to_string(),
            Ok(None) => return "NULL".to_string(),
            Err(_) => fallback_text(row, index),
        },
        "TIME" => match row.try_get::<Option<chrono::NaiveTime>, _>(index) {
            Ok(Some(value)) => value.to_string(),
            Ok(None) => return "NULL".to_string(),
            Err(_) => fallback_text(row, index),
        },
        "DATETIME" | "TIMESTAMP" => match row.try_get::<Option<chrono::NaiveDateTime>, _>(index) {
            Ok(Some(value)) => value.format("%Y-%m-%d %H:%M:%S").to_string(),
            Ok(None) => return "NULL".to_string(),
            Err(_) => fallback_text(row, index),
        },
        "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" | "BINARY" | "VARBINARY" => {
            match row.try_get::<Option<Vec<u8>>, _>(index) {
                Ok(Some(bytes)) => format_bytes(&bytes),
                Ok(None) => return "NULL".to_string(),
                Err(_) => fallback_text(row, index),
            }
        }
        _ => match row.try_get::<Option<String>, _>(index) {
            Ok(Some(value)) => value,
            Ok(None) => return "NULL".to_string(),
            Err(_) => fallback_text(row, index),
        },
    };
    truncate_cell(&value)
}

fn fallback_text(row: &MySqlRow, index: usize) -> String {
    match row.try_get::<Option<String>, _>(index) {
        Ok(Some(value)) => truncate_cell(&value),
        Ok(None) => "NULL".to_string(),
        Err(_) => "<无法显示>".to_string(),
    }
}

fn format_bytes(bytes: &[u8]) -> String {
    match String::from_utf8(bytes.to_vec()) {
        Ok(text) if text.chars().all(|ch| !ch.is_control() || ch == '\n' || ch == '\t') => {
            truncate_cell(&text)
        }
        _ => truncate_cell(&format!("0x{}", hex::encode(bytes))),
    }
}

fn truncate_cell(value: &str) -> String {
    if value.chars().count() <= MAX_CELL {
        value.to_string()
    } else {
        let trimmed: String = value.chars().take(MAX_CELL).collect();
        format!("{trimmed}…")
    }
}

fn is_result_mismatch(err: &sqlx::Error) -> bool {
    let text = err.to_string().to_lowercase();
    (text.contains("expected") && text.contains("result"))
        || text.contains("no result set")
        || text.contains("did not return")
        || text.contains("unexpected packet")
}
