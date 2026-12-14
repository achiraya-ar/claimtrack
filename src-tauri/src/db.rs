use rusqlite::{Connection, Result};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppDatabase {
    pub conn: Mutex<Connection>,
}

impl AppDatabase {
    pub fn new() -> Result<Self> {
        let db_path = Self::get_db_path();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_tables()?;
        Ok(db)
    }

    fn get_db_path() -> PathBuf {
        let mut path = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("ClaimTrack");
        path.push("claimtrack.db");
        path
    }

    fn init_tables(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch("
            CREATE TABLE IF NOT EXISTS connection_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                host TEXT NOT NULL DEFAULT '',
                port INTEGER NOT NULL DEFAULT 3306,
                database_name TEXT NOT NULL DEFAULT '',
                username TEXT NOT NULL DEFAULT '',
                password_enc TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );

            CREATE TABLE IF NOT EXISTS claim_item (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                description TEXT DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );

            CREATE TABLE IF NOT EXISTS sql_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                sql_text TEXT NOT NULL DEFAULT '',
                tested_at TEXT,
                test_result_preview TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS excel_source_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                source_type TEXT NOT NULL DEFAULT 'file' CHECK (source_type IN ('file','folder')),
                source_path TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS excel_sheet_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                excel_source_id INTEGER NOT NULL,
                sheet_name TEXT NOT NULL DEFAULT '',
                header_row INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY (excel_source_id) REFERENCES excel_source_config(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS excel_column_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sheet_config_id INTEGER NOT NULL,
                column_name TEXT NOT NULL DEFAULT '',
                display_name TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (sheet_config_id) REFERENCES excel_sheet_config(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS sheet_join_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                left_sheet_config_id INTEGER NOT NULL,
                left_column TEXT NOT NULL DEFAULT '',
                right_sheet_config_id INTEGER NOT NULL,
                right_column TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE,
                FOREIGN KEY (left_sheet_config_id) REFERENCES excel_sheet_config(id) ON DELETE CASCADE,
                FOREIGN KEY (right_sheet_config_id) REFERENCES excel_sheet_config(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS field_mapping_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                hosxp_column TEXT NOT NULL DEFAULT '',
                excel_sheet_name TEXT NOT NULL DEFAULT '',
                excel_column TEXT NOT NULL DEFAULT '',
                sort_order INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS compensation_diff_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                excel_sheet_name TEXT NOT NULL DEFAULT '',
                excel_column TEXT NOT NULL DEFAULT '',
                hosxp_column TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS sum_column_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                source_type TEXT NOT NULL DEFAULT 'hosxp',
                column_key TEXT NOT NULL DEFAULT '',
                alias TEXT NOT NULL DEFAULT '',
                sort_order INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (claim_item_id) REFERENCES claim_item(id) ON DELETE CASCADE
            );

            INSERT OR IGNORE INTO connection_config (id, host, port, database_name, username, password_enc)
            VALUES (1, '', 3306, '', '', '');
        ")?;
        Ok(())
    }
}
