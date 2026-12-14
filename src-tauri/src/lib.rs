mod commands;
mod db;
mod models;

use db::AppDatabase;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct CancelFlag(pub Arc<AtomicBool>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let database = AppDatabase::new().expect("Failed to initialize database");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(database)
        .manage(CancelFlag(Arc::new(AtomicBool::new(false))))
        .invoke_handler(tauri::generate_handler![
            // Connection
            commands::get_connection,
            commands::save_connection,
            commands::test_connection,
            // SQL
            commands::validate_sql,
            commands::run_sql_preview,
            // Claim Items
            commands::get_claim_items,
            commands::create_claim_item,
            commands::update_claim_item,
            commands::delete_claim_item,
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
