use crate::db::{self, RenamedFile};
use crate::renamer;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use tauri::{AppHandle, Emitter};

static WATCHER_HANDLE: OnceCell<Mutex<Option<WatcherHandle>>> = OnceCell::new();

struct WatcherHandle {
    _watcher: RecommendedWatcher,
    stop_tx: Sender<()>,
}

#[derive(Clone, serde::Serialize)]
pub struct FileRenamedEvent {
    pub renamed_file: RenamedFile,
}

#[derive(Clone, serde::Serialize)]
pub struct WatcherErrorEvent {
    pub error: String,
}

#[derive(Clone, serde::Serialize)]
pub struct LogEvent {
    pub log_type: String,
    pub message: String,
}

pub fn is_monitoring() -> bool {
    if let Some(handle) = WATCHER_HANDLE.get() {
        handle.lock().is_some()
    } else {
        false
    }
}

pub fn start_monitoring(app_handle: AppHandle) -> Result<(), String> {
    let config = db::get_config().map_err(|e| format!("Erro ao obter configuração: {}", e))?;

    if config.monitor_folder.is_empty() {
        return Err("Pasta de monitoramento não configurada".to_string());
    }

    let monitor_path = Path::new(&config.monitor_folder);
    if !monitor_path.exists() {
        return Err(format!(
            "Pasta de monitoramento não existe: {}",
            config.monitor_folder
        ));
    }

    // Stop any existing watcher
    stop_monitoring()?;

    let (stop_tx, stop_rx): (Sender<()>, Receiver<()>) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();

    let app_handle_clone = app_handle.clone();
    let output_folder = config.output_folder.clone();
    let prefix = config.prefix.clone();

    // Create watcher
    let watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                let _ = event_tx.send(event);
            }
        },
        Config::default(),
    )
    .map_err(|e| format!("Erro ao criar watcher: {}", e))?;

    let mut watcher = watcher;
    watcher
        .watch(monitor_path, RecursiveMode::NonRecursive)
        .map_err(|e| format!("Erro ao iniciar monitoramento: {}", e))?;

    // Spawn thread to handle events
    thread::spawn(move || {
        loop {
            // Check for stop signal
            if stop_rx.try_recv().is_ok() {
                break;
            }

            // Process events with timeout
            match event_rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(event) => {
                    if matches!(event.kind, EventKind::Create(_)) {
                        for path in event.paths {
                            // Skip if it's a directory
                            if path.is_dir() {
                                continue;
                            }

                            // Skip temporary/hidden files
                            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                                if name.starts_with('.') || name.ends_with(".tmp") {
                                    continue;
                                }
                            }

                            // Small delay to ensure file is fully written
                            thread::sleep(std::time::Duration::from_millis(100));

                            // Get current number from config
                            let current_config = match db::get_config() {
                                Ok(c) => c,
                                Err(e) => {
                                    let _ = app_handle_clone.emit(
                                        "watcher-error",
                                        WatcherErrorEvent {
                                            error: format!("Erro ao obter configuração: {}", e),
                                        },
                                    );
                                    continue;
                                }
                            };

                            // Rename the file
                            match renamer::rename_file(
                                &path,
                                &output_folder,
                                &prefix,
                                current_config.current_number,
                            ) {
                                Ok(renamed_file) => {
                                    // Emit success event
                                    let _ = app_handle_clone.emit(
                                        "file-renamed",
                                        FileRenamedEvent {
                                            renamed_file: renamed_file.clone(),
                                        },
                                    );

                                    let _ = app_handle_clone.emit(
                                        "log",
                                        LogEvent {
                                            log_type: "INFO".to_string(),
                                            message: format!(
                                                "Arquivo renomeado: {} → {}",
                                                renamed_file.original_name, renamed_file.new_name
                                            ),
                                        },
                                    );
                                }
                                Err(e) => {
                                    let _ = db::log_event("ERROR", &e);
                                    let _ = app_handle_clone.emit(
                                        "watcher-error",
                                        WatcherErrorEvent { error: e.clone() },
                                    );
                                    let _ = app_handle_clone.emit(
                                        "log",
                                        LogEvent {
                                            log_type: "ERROR".to_string(),
                                            message: e,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    // Store watcher handle
    let handle = WatcherHandle {
        _watcher: watcher,
        stop_tx,
    };

    WATCHER_HANDLE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .replace(handle);

    // Log start
    db::log_event(
        "INFO",
        &format!(
            "Monitoramento iniciado na pasta: {}",
            config.monitor_folder
        ),
    )
    .ok();

    // Emit start event
    let _ = app_handle.emit(
        "log",
        LogEvent {
            log_type: "INFO".to_string(),
            message: format!(
                "Monitoramento iniciado na pasta: {}",
                config.monitor_folder
            ),
        },
    );

    Ok(())
}

pub fn stop_monitoring() -> Result<(), String> {
    if let Some(handle_mutex) = WATCHER_HANDLE.get() {
        if let Some(handle) = handle_mutex.lock().take() {
            let _ = handle.stop_tx.send(());
            db::log_event("INFO", "Monitoramento parado").ok();
        }
    }
    Ok(())
}

