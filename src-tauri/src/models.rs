use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDto {
    pub id: String,
    pub name: String,
    pub db_type: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub database_name: String,
    pub created_at: String,
    pub updated_at: String,
    pub has_password: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    pub id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlFileDto {
    pub id: String,
    pub filename: String,
    pub title: String,
    pub author: String,
    pub file_path: String,
    pub content_hash: String,
    pub created_at: String,
    pub updated_at: String,
    pub last_executed_at: Option<String>,
    pub execution_status: String,
    pub package_status: String,
    pub package_stale: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlFileDetail {
    pub file: SqlFileDto,
    pub content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSqlFileRequest {
    pub file_id: Option<String>,
    pub title: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSqlFilesRequest {
    pub connection_id: Option<String>,
    pub search: Option<String>,
    pub execution_status: Option<String>,
    pub package_status: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSqlFilesRequest {
    pub paths: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSqlFilesResult {
    pub imported: Vec<SqlFileDto>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementResult {
    pub index: usize,
    pub status: String,
    pub preview: String,
    pub duration_ms: i64,
    pub affected_rows: Option<i64>,
    pub rows_returned: Option<i64>,
    pub message: String,
    pub error: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionResultDto {
    pub id: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: i64,
    pub affected_rows: Option<i64>,
    pub error_message: Option<String>,
    pub statement_index: Option<i64>,
    pub statements_total: i64,
    pub statements: Vec<StatementResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    pub connection_id: String,
    pub connection_name: String,
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResponse {
    pub executed: bool,
    pub needs_confirmation: bool,
    pub message: Option<String>,
    pub target: TargetInfo,
    pub risks: Vec<crate::utils::sql_safety::SafetyFinding>,
    pub warnings: Vec<crate::utils::sql_safety::SafetyFinding>,
    pub file: Option<SqlFileDto>,
    pub result: Option<ExecutionResultDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteRequest {
    pub connection_id: String,
    pub sql: String,
    pub title: String,
    pub file_id: Option<String>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDto {
    pub id: String,
    pub sql_file_id: Option<String>,
    pub sql_filename: String,
    pub connection_id: Option<String>,
    pub connection_name: String,
    pub execution_status: String,
    pub content_hash: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: i64,
    pub affected_rows: Option<i64>,
    pub error_message: Option<String>,
    pub statement_index: Option<i64>,
    pub statements_total: i64,
    pub statements: Vec<StatementResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListHistoryRequest {
    pub sql_file_id: Option<String>,
    pub connection_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageItemDto {
    pub id: String,
    pub sql_file_id: Option<String>,
    pub sort_order: i64,
    pub content_hash: String,
    pub filename: String,
    pub title: String,
    pub author: String,
    pub stale: bool,
    pub missing: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDto {
    pub id: String,
    pub package_name: String,
    pub file_path: String,
    pub package_hash: String,
    pub status: String,
    pub created_at: String,
    pub stale: bool,
    pub items: Vec<PackageItemDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePackageRequest {
    pub package_name: String,
    pub sql_file_ids: Vec<String>,
    pub output_path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub author: String,
    pub theme: String,
    pub data_dir: String,
    pub credential_backend: String,
    pub credential_note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsRequest {
    pub author: String,
    pub theme: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathRequest {
    pub path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRequest {
    pub output_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRequest {
    pub zip_path: String,
}
