use chrono::{DateTime, Local};
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use rusqlite::{params, Connection, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

static DB_CONNECTION: OnceCell<Mutex<Connection>> = OnceCell::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub id: i64,
    pub monitor_folder: String,
    pub output_folder: String,
    pub prefix: String,
    pub start_number: i64,
    pub current_number: i64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            id: 1,
            monitor_folder: String::new(),
            output_folder: String::new(),
            prefix: String::from("DOC_"),
            start_number: 1,
            current_number: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenamedFile {
    pub id: i64,
    pub original_name: String,
    pub new_name: String,
    pub original_path: String,
    pub new_path: String,
    pub renamed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: i64,
    pub log_type: String,
    pub message: String,
    pub created_at: String,
}

fn get_db_path() -> PathBuf {
    let app_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("file-renamer");
    std::fs::create_dir_all(&app_dir).ok();
    app_dir.join("data.db")
}

pub fn init_db() -> SqliteResult<()> {
    let db_path = get_db_path();
    let conn = Connection::open(&db_path)?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS config (
            id INTEGER PRIMARY KEY,
            monitor_folder TEXT NOT NULL DEFAULT '',
            output_folder TEXT NOT NULL DEFAULT '',
            prefix TEXT NOT NULL DEFAULT 'DOC_',
            start_number INTEGER NOT NULL DEFAULT 1,
            current_number INTEGER NOT NULL DEFAULT 1
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS renamed_files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            original_name TEXT NOT NULL,
            new_name TEXT NOT NULL,
            original_path TEXT NOT NULL,
            new_path TEXT NOT NULL,
            renamed_at TEXT NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            log_type TEXT NOT NULL,
            message TEXT NOT NULL,
            created_at TEXT NOT NULL
        )",
        [],
    )?;

    // Insert default config if not exists
    conn.execute(
        "INSERT OR IGNORE INTO config (id, monitor_folder, output_folder, prefix, start_number, current_number) 
         VALUES (1, '', '', 'DOC_', 1, 1)",
        [],
    )?;

    DB_CONNECTION
        .set(Mutex::new(conn))
        .map_err(|_| rusqlite::Error::InvalidQuery)?;

    log_event("INFO", "Banco de dados inicializado com sucesso")?;

    Ok(())
}

pub fn get_connection() -> &'static Mutex<Connection> {
    DB_CONNECTION
        .get()
        .expect("Database connection not initialized")
}

pub fn get_config() -> SqliteResult<Config> {
    let conn = get_connection().lock();
    let mut stmt = conn.prepare(
        "SELECT id, monitor_folder, output_folder, prefix, start_number, current_number FROM config WHERE id = 1",
    )?;

    let config = stmt.query_row([], |row| {
        Ok(Config {
            id: row.get(0)?,
            monitor_folder: row.get(1)?,
            output_folder: row.get(2)?,
            prefix: row.get(3)?,
            start_number: row.get(4)?,
            current_number: row.get(5)?,
        })
    })?;

    Ok(config)
}

pub fn save_config(config: &Config) -> SqliteResult<()> {
    let conn = get_connection().lock();
    conn.execute(
        "UPDATE config SET monitor_folder = ?1, output_folder = ?2, prefix = ?3, start_number = ?4, current_number = ?5 WHERE id = 1",
        params![
            config.monitor_folder,
            config.output_folder,
            config.prefix,
            config.start_number,
            config.current_number,
        ],
    )?;

    Ok(())
}

pub fn update_current_number(number: i64) -> SqliteResult<()> {
    let conn = get_connection().lock();
    conn.execute(
        "UPDATE config SET current_number = ?1 WHERE id = 1",
        params![number],
    )?;
    Ok(())
}

pub fn save_renamed_file(
    original_name: &str,
    new_name: &str,
    original_path: &str,
    new_path: &str,
) -> SqliteResult<RenamedFile> {
    let conn = get_connection().lock();
    let now: DateTime<Local> = Local::now();
    let renamed_at = now.format("%Y-%m-%d %H:%M:%S").to_string();

    conn.execute(
        "INSERT INTO renamed_files (original_name, new_name, original_path, new_path, renamed_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![original_name, new_name, original_path, new_path, renamed_at],
    )?;

    let id = conn.last_insert_rowid();

    Ok(RenamedFile {
        id,
        original_name: original_name.to_string(),
        new_name: new_name.to_string(),
        original_path: original_path.to_string(),
        new_path: new_path.to_string(),
        renamed_at,
    })
}

pub fn get_recent_files(limit: i64) -> SqliteResult<Vec<RenamedFile>> {
    let conn = get_connection().lock();
    let mut stmt = conn.prepare(
        "SELECT id, original_name, new_name, original_path, new_path, renamed_at 
         FROM renamed_files ORDER BY id DESC LIMIT ?1",
    )?;

    let files = stmt
        .query_map(params![limit], |row| {
            Ok(RenamedFile {
                id: row.get(0)?,
                original_name: row.get(1)?,
                new_name: row.get(2)?,
                original_path: row.get(3)?,
                new_path: row.get(4)?,
                renamed_at: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(files)
}

pub fn log_event(log_type: &str, message: &str) -> SqliteResult<LogEntry> {
    let conn = get_connection().lock();
    let now: DateTime<Local> = Local::now();
    let created_at = now.format("%Y-%m-%d %H:%M:%S").to_string();

    conn.execute(
        "INSERT INTO logs (log_type, message, created_at) VALUES (?1, ?2, ?3)",
        params![log_type, message, created_at],
    )?;

    let id = conn.last_insert_rowid();

    Ok(LogEntry {
        id,
        log_type: log_type.to_string(),
        message: message.to_string(),
        created_at,
    })
}

pub fn get_logs(limit: i64) -> SqliteResult<Vec<LogEntry>> {
    let conn = get_connection().lock();
    let mut stmt = conn.prepare(
        "SELECT id, log_type, message, created_at FROM logs ORDER BY id DESC LIMIT ?1",
    )?;

    let logs = stmt
        .query_map(params![limit], |row| {
            Ok(LogEntry {
                id: row.get(0)?,
                log_type: row.get(1)?,
                message: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(logs)
}

pub fn clear_logs() -> SqliteResult<()> {
    let conn = get_connection().lock();
    conn.execute("DELETE FROM logs", [])?;
    Ok(())
}

