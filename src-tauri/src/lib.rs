mod db;
mod renamer;
mod tray;
mod watcher;

use db::{Config, LogEntry, RenamedFile};
use tauri::Manager;

#[tauri::command]
fn get_config() -> Result<Config, String> {
    db::get_config().map_err(|e| format!("Erro ao obter configuração: {}", e))
}

#[tauri::command]
fn save_config(config: Config) -> Result<(), String> {
    db::save_config(&config).map_err(|e| format!("Erro ao salvar configuração: {}", e))
}

#[tauri::command]
fn get_recent_files(limit: i64) -> Result<Vec<RenamedFile>, String> {
    db::get_recent_files(limit).map_err(|e| format!("Erro ao obter arquivos recentes: {}", e))
}

#[tauri::command]
fn get_logs(limit: i64) -> Result<Vec<LogEntry>, String> {
    db::get_logs(limit).map_err(|e| format!("Erro ao obter logs: {}", e))
}

#[tauri::command]
fn clear_logs() -> Result<(), String> {
    db::clear_logs().map_err(|e| format!("Erro ao limpar logs: {}", e))
}

#[tauri::command]
fn start_monitoring(app_handle: tauri::AppHandle) -> Result<(), String> {
    watcher::start_monitoring(app_handle)
}

#[tauri::command]
fn stop_monitoring() -> Result<(), String> {
    watcher::stop_monitoring()
}

#[tauri::command]
fn is_monitoring() -> bool {
    watcher::is_monitoring()
}

#[tauri::command]
fn reset_counter(start_number: i64) -> Result<(), String> {
    db::update_current_number(start_number)
        .map_err(|e| format!("Erro ao resetar contador: {}", e))
}

#[tauri::command]
fn format_preview_number(number: i64) -> String {
    renamer::format_number(number)
}

#[tauri::command]
fn log_event(log_type: String, message: String) -> Result<LogEntry, String> {
    db::log_event(&log_type, &message).map_err(|e| format!("Erro ao registrar log: {}", e))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Initialize database
            db::init_db().expect("Erro ao inicializar banco de dados");

            // Setup system tray
            tray::setup_tray(app.handle())?;

            // Handle window close - hide instead of exit
            let window = app.get_webview_window("main").unwrap();
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window_clone.hide();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_recent_files,
            get_logs,
            clear_logs,
            start_monitoring,
            stop_monitoring,
            is_monitoring,
            reset_counter,
            format_preview_number,
            log_event,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicação Tauri");
}
