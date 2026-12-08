use std::fs;
use std::path::PathBuf;

use crate::models::{
    ConnectionInput, CreatePackageRequest, ExecuteRequest, ListSqlFilesRequest, SaveSqlFileRequest,
};
use crate::services::{self, state::AppState};
use crate::utils::hash::sha256_text;
use crate::utils::status::{CONTENT_CHANGED, NOT_EXECUTED, SUCCESS};
use crate::utils::time::now_rfc3339;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sql-manager-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn test_state() -> (TempDir, AppState) {
    let dir = TempDir::new();
    let state = AppState::initialize_with(dir.0.clone(), false).await.unwrap();
    (dir, state)
}

#[tokio::test]
async fn metadata_files_packages_and_secrets() {
    let (_dir, state) = test_state().await;
    let created = services::connection::create(
        &state,
        ConnectionInput {
            id: None,
            name: "本地开发".to_string(),
            host: "127.0.0.1".to_string(),
            port: 3306,
            username: "root".to_string(),
            password: "SuperSecret123".to_string(),
            database_name: "app".to_string(),
        },
    )
    .await
    .unwrap();
    assert!(created.has_password);
    crate::database::checkpoint(&state.pool().await).await.unwrap();
    let db_bytes = fs::read(state.data_dir.join("database/metadata.db")).unwrap();
    let db_text = String::from_utf8_lossy(&db_bytes);
    assert!(!db_text.contains("SuperSecret123"));
    let secret_text = fs::read_to_string(state.data_dir.join("secrets/credentials.json")).unwrap();
    assert!(!secret_text.contains("SuperSecret123"));
    assert_eq!(
        state.credentials.get(&created.id).unwrap().as_deref(),
        Some("SuperSecret123")
    );

    let first = services::sql_file::save(
        &state,
        SaveSqlFileRequest {
            file_id: None,
            title: "add user".to_string(),
            content: "ALTER TABLE user ADD COLUMN nickname VARCHAR(100);\n".to_string(),
        },
    )
    .await
    .unwrap();
    let second = services::sql_file::save(
        &state,
        SaveSqlFileRequest {
            file_id: None,
            title: "create order".to_string(),
            content: "CREATE TABLE orders (\n    id BIGINT PRIMARY KEY\n);\n".to_string(),
        },
    )
    .await
    .unwrap();
    let listed = services::sql_file::list(
        &state,
        ListSqlFilesRequest {
            connection_id: Some(created.id.clone()),
            search: Some("order".to_string()),
            execution_status: None,
            package_status: None,
            sort_by: Some("created_at".to_string()),
            sort_dir: Some("asc".to_string()),
        },
    )
    .await
    .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].execution_status, NOT_EXECUTED);
    assert!(listed[0].filename.contains("create_order"));

    let now = now_rfc3339();
    sqlx::query(
        "INSERT INTO execution_records (
            id, sql_file_id, sql_filename, connection_id, connection_name, execution_status,
            content_hash, started_at, finished_at, duration_ms, affected_rows, error_message,
            statement_index, statements_total, result_summary
        ) VALUES (?, ?, ?, ?, ?, 'success', ?, ?, ?, 3, 0, NULL, NULL, 1, '[]')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&first.id)
    .bind(&first.filename)
    .bind(&created.id)
    .bind("本地开发")
    .bind(&first.content_hash)
    .bind(&now)
    .bind(&now)
    .execute(&state.pool().await)
    .await
    .unwrap();
    let after_success = services::sql_file::get(&state, &first.id, Some(created.id.clone()))
        .await
        .unwrap();
    assert_eq!(after_success.file.execution_status, SUCCESS);

    let original = fs::read(state.data_dir.join("sql").join(&first.filename)).unwrap();
    let updated = services::sql_file::save(
        &state,
        SaveSqlFileRequest {
            file_id: Some(first.id.clone()),
            title: "add user nickname".to_string(),
            content: "ALTER TABLE user ADD COLUMN nickname VARCHAR(120);\n".to_string(),
        },
    )
    .await
    .unwrap();
    assert_ne!(updated.content_hash, first.content_hash);
    let changed = services::sql_file::list(
        &state,
        ListSqlFilesRequest {
            connection_id: Some(created.id.clone()),
            search: Some(updated.filename.clone()),
            execution_status: Some(CONTENT_CHANGED.to_string()),
            package_status: None,
            sort_by: None,
            sort_dir: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].execution_status, CONTENT_CHANGED);
    assert_ne!(sha256_text("ALTER TABLE user ADD COLUMN nickname VARCHAR(100);\n"), updated.content_hash);

    let pending = services::execution::execute(
        &state,
        ExecuteRequest {
            connection_id: created.id.clone(),
            sql: "DROP TABLE users;".to_string(),
            title: "drop users".to_string(),
            file_id: None,
            confirmed: false,
        },
    )
    .await
    .unwrap();
    assert!(!pending.executed);
    assert!(pending.needs_confirmation);
    assert_eq!(pending.risks.len(), 1);
    assert!(pending.file.is_some());

    let package = services::package::create(
        &state,
        CreatePackageRequest {
            package_name: "deploy_20261208_001".to_string(),
            sql_file_ids: vec![second.id.clone(), updated.id.clone()],
            output_path: String::new(),
        },
    )
    .await
    .unwrap();
    assert_eq!(package.items.len(), 2);
    assert_eq!(package.items[0].filename, second.filename);
    assert!(!package.stale);
    let merged = fs::read_to_string(&package.file_path).unwrap();
    let first_pos = merged.find(&second.filename).unwrap();
    let second_pos = merged.find(&updated.filename).unwrap();
    assert!(first_pos < second_pos);
    assert!(merged.contains("CREATE TABLE orders (\n    id BIGINT PRIMARY KEY\n);"));
    assert_eq!(
        fs::read(state.data_dir.join("sql").join(&second.filename)).unwrap(),
        b"CREATE TABLE orders (\n    id BIGINT PRIMARY KEY\n);\n"
    );
    let _ = original;

    let again = services::package::create(
        &state,
        CreatePackageRequest {
            package_name: "deploy_again".to_string(),
            sql_file_ids: vec![updated.id.clone()],
            output_path: String::new(),
        },
    )
    .await
    .unwrap();
    assert!(!again.stale);
    services::sql_file::save(
        &state,
        SaveSqlFileRequest {
            file_id: Some(updated.id.clone()),
            title: "add user nickname".to_string(),
            content: "ALTER TABLE user ADD COLUMN nickname VARCHAR(200);\n".to_string(),
        },
    )
    .await
    .unwrap();
    let stale = services::package::get(&state, &package.id).await.unwrap();
    assert!(stale.stale);
    assert!(stale.items.iter().any(|item| item.filename == updated.filename && item.stale));
    assert!(services::package::get(&state, &again.id).await.unwrap().stale);

    let backup_path = state.data_dir.join("backups").join("unit.zip");
    services::backup::backup(&state, &backup_path.display().to_string())
        .await
        .unwrap();
    services::sql_file::delete(&state, &second.id).await.unwrap();
    let kept = services::package::get(&state, &package.id).await.unwrap();
    assert!(kept.items.iter().any(|item| item.filename == second.filename && item.missing));
    services::backup::restore(&state, &backup_path.display().to_string())
        .await
        .unwrap();
    let restored = services::sql_file::get(&state, &second.id, Some(created.id.clone()))
        .await
        .unwrap();
    assert!(restored.content.contains("CREATE TABLE orders"));
    AppState::initialize_with(state.data_dir.clone(), false)
        .await
        .unwrap();
}
