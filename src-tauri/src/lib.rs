mod auth;
mod commands;
mod crypto;
mod db;
mod models;

use db::AppDatabase;
use models::SessionUser;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub struct CancelFlag(pub Arc<AtomicBool>);

/// In-memory login session. Cleared when the app exits, so the user signs in
/// again on every launch (matching PayPerCase behaviour).
pub struct SessionState(pub Mutex<Option<SessionUser>>);

impl SessionState {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub fn set(&self, user: Option<SessionUser>) -> Result<(), String> {
        *self.0.lock().map_err(|_| "ระบบเซสชันขัดข้อง".to_string())? = user;
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        self.set(None)
    }

    pub fn current(&self) -> Result<Option<SessionUser>, String> {
        self.0
            .lock()
            .map(|guard| guard.clone())
            .map_err(|_| "ระบบเซสชันขัดข้อง".to_string())
    }

    pub fn require(&self) -> Result<SessionUser, String> {
        self.current()?
            .ok_or_else(|| "กรุณาเข้าสู่ระบบก่อนใช้งาน".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let database = AppDatabase::new().expect("Failed to initialize database");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(database)
        .manage(CancelFlag(Arc::new(AtomicBool::new(false))))
        .manage(SessionState::new())
        .invoke_handler(tauri::generate_handler![
            // Connection
            commands::get_connection,
            commands::save_connection,
            commands::test_connection,
            commands::connection_configured,
            // Authentication
            commands::login,
            commands::logout,
            commands::current_session,
            // SQL
            commands::validate_sql,
            commands::run_sql_preview,
            // Claim Items
            commands::get_claim_items,
            commands::create_claim_item,
            commands::update_claim_item,
            commands::delete_claim_item,
            commands::duplicate_claim_item,
            // SQL Config
            commands::get_sql_config,
            commands::save_sql_config,
            // Excel Source
            commands::get_excel_source,
            commands::save_excel_source,
            // Excel Sheets
            commands::get_excel_sheets,
            commands::save_excel_sheets,
            // Excel Columns
            commands::get_excel_columns,
            commands::save_excel_columns,
            // Sheet Joins
            commands::get_sheet_joins,
            commands::save_sheet_joins,
            // Field Mappings
            commands::get_field_mappings,
            commands::save_field_mappings,
            // Compensation Diff
            commands::get_compensation_diff,
            commands::save_compensation_diff,
            // Show Filename
            commands::get_show_filename,
            commands::save_show_filename,
            // Sum Columns
            commands::get_sum_columns,
            commands::save_sum_columns,
            // Excel Parsing
            commands::parse_excel,
            commands::get_excel_column_letters,
            commands::get_excel_sheet_names,
            // Reconciliation
            commands::reconcile,
            commands::cancel_reconcile,
            // Export
            commands::export_result_excel,
            // Config Import/Export
            commands::export_config,
            commands::import_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
