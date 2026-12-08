use async_trait::async_trait;

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct StatementOutcome {
    pub affected_rows: Option<i64>,
    pub rows_returned: Option<i64>,
    pub message: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

#[async_trait]
pub trait SqlExecutor: Send + Sync {
    async fn execute_sql(&self, sql: &str) -> Result<StatementOutcome, AppError>;
}

#[derive(Clone)]
pub struct MysqlConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: String,
}
