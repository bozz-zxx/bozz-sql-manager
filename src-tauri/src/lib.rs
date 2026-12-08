mod credentials;
mod database;
mod drivers;
mod error;
mod models;
mod services;
mod utils;

#[cfg(feature = "gui")]
mod commands;
#[cfg(feature = "gui")]
mod logging;

#[cfg(feature = "gui")]
pub fn run() {
    use tauri::Manager;

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
            let state = tauri::async_runtime::block_on(async move {
                logging::init(&dir);
                services::state::AppState::initialize(dir).await
            })
            .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_connections,
            commands::create_connection,
            commands::update_connection,
            commands::delete_connection,
            commands::test_connection,
            commands::list_sql_files,
            commands::get_sql_file,
            commands::save_sql_file,
            commands::delete_sql_file,
            commands::import_sql_files,
            commands::execute_sql,
            commands::list_history,
            commands::list_packages,
            commands::get_package,
            commands::create_package,
            commands::get_settings,
            commands::update_settings,
            commands::backup_data,
            commands::restore_data,
            commands::open_path,
        ])
        .run(tauri::generate_context!())
        .expect("启动 SQL Manager 失败");
}

#[cfg(test)]
mod tests_flow;
