use tauri::State;

use crate::models::{
    BackupRequest, ConnectionInput, CreatePackageRequest, ExecuteRequest, ImportSqlFilesRequest,
    ListHistoryRequest, ListSqlFilesRequest, PathRequest, RestoreRequest, SaveSqlFileRequest,
    UpdateSettingsRequest,
};
use crate::services::{self, state::AppState};

fn map_err(error: crate::error::AppError) -> String {
    error.to_string()
}

#[tauri::command]
pub async fn list_connections(state: State<'_, AppState>) -> Result<Vec<crate::models::ConnectionDto>, String> {
    services::connection::list(&state).await.map_err(map_err)
}

#[tauri::command]
pub async fn create_connection(
    state: State<'_, AppState>,
    request: ConnectionInput,
) -> Result<crate::models::ConnectionDto, String> {
    services::connection::create(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn update_connection(
    state: State<'_, AppState>,
    request: ConnectionInput,
) -> Result<crate::models::ConnectionDto, String> {
    services::connection::update(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn delete_connection(state: State<'_, AppState>, id: String) -> Result<(), String> {
    services::connection::delete(&state, &id).await.map_err(map_err)
}

#[tauri::command]
pub async fn test_connection(state: State<'_, AppState>, request: ConnectionInput) -> Result<String, String> {
    services::connection::test(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn list_sql_files(
    state: State<'_, AppState>,
    request: ListSqlFilesRequest,
) -> Result<Vec<crate::models::SqlFileDto>, String> {
    services::sql_file::list(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn get_sql_file(
    state: State<'_, AppState>,
    id: String,
    connection_id: Option<String>,
) -> Result<crate::models::SqlFileDetail, String> {
    services::sql_file::get(&state, &id, connection_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn save_sql_file(
    state: State<'_, AppState>,
    request: SaveSqlFileRequest,
) -> Result<crate::models::SqlFileDto, String> {
    services::sql_file::save(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn delete_sql_file(state: State<'_, AppState>, id: String) -> Result<(), String> {
    services::sql_file::delete(&state, &id).await.map_err(map_err)
}

#[tauri::command]
pub async fn import_sql_files(
    state: State<'_, AppState>,
    request: ImportSqlFilesRequest,
) -> Result<crate::models::ImportSqlFilesResult, String> {
    services::sql_file::import(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn execute_sql(
    state: State<'_, AppState>,
    request: ExecuteRequest,
) -> Result<crate::models::ExecuteResponse, String> {
    services::execution::execute(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn list_history(
    state: State<'_, AppState>,
    request: ListHistoryRequest,
) -> Result<Vec<crate::models::HistoryDto>, String> {
    services::history::list(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn list_packages(state: State<'_, AppState>) -> Result<Vec<crate::models::PackageDto>, String> {
    services::package::list(&state).await.map_err(map_err)
}

#[tauri::command]
pub async fn get_package(state: State<'_, AppState>, id: String) -> Result<crate::models::PackageDto, String> {
    services::package::get(&state, &id).await.map_err(map_err)
}

#[tauri::command]
pub async fn create_package(
    state: State<'_, AppState>,
    request: CreatePackageRequest,
) -> Result<crate::models::PackageDto, String> {
    services::package::create(&state, request).await.map_err(map_err)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<crate::models::SettingsDto, String> {
    services::settings::get_settings(&state).await.map_err(map_err)
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    request: UpdateSettingsRequest,
) -> Result<crate::models::SettingsDto, String> {
    services::settings::update_settings(&state, request)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn backup_data(state: State<'_, AppState>, request: BackupRequest) -> Result<String, String> {
    services::backup::backup(&state, &request.output_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn restore_data(state: State<'_, AppState>, request: RestoreRequest) -> Result<String, String> {
    services::backup::restore(&state, &request.zip_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn open_path(request: PathRequest) -> Result<(), String> {
    crate::utils::file::open_path(std::path::Path::new(&request.path)).map_err(map_err)
}
