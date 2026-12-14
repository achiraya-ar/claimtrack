use serde::{Deserialize, Serialize};

// ── Sheet Column Info ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetColumnInfo {
    pub letter: String,
    pub index: usize,
    pub sample_values: Vec<String>,
}

// ── Connection ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
    pub password: String,
    /// True when a password is already stored (encrypted) in SQLite.
    /// The password itself is never sent back to the webview.
    #[serde(default)]
    pub has_saved_password: bool,
    /// Set when the stored password exists but cannot be decrypted, for
    /// example after the OS keychain entry was removed or changed.
    #[serde(default)]
    pub password_error: Option<String>,
}

// ── Session ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUser {
    pub officer_id: i64,
    pub login_name: String,
    pub display_name: String,
    pub doctor_code: Option<String>,
    pub role: String,
}

// ── Claim Item ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimItem {
    pub id: Option<i64>,
    pub name: String,
    pub description: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

// ── SQL Config ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub sql_text: String,
    pub tested_at: Option<String>,
    pub test_result_preview: Option<String>,
}

// ── Excel Source ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelSourceConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub source_type: String,
    pub source_path: String,
}

// ── Excel Sheet ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelSheetConfig {
    pub id: Option<i64>,
    pub excel_source_id: i64,
    pub sheet_name: String,
    pub header_row: i32,
}

// ── Excel Column ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelColumnConfig {
    pub id: Option<i64>,
    pub sheet_config_id: i64,
    pub column_name: String,
    pub display_name: String,
}

// ── Sheet Join ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetJoinConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub left_sheet_config_id: i64,
    pub left_column: String,
    pub right_sheet_config_id: i64,
    pub right_column: String,
}

// ── Field Mapping ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMappingConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub hosxp_column: String,
    pub excel_sheet_name: String,
    pub excel_column: String,
    pub sort_order: i32,
}

// ── Compensation Diff ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompensationDiffConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub excel_sheet_name: String,
    pub excel_column: String,
    pub hosxp_column: String,
}

// ── SQL Validation Result ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlValidation {
    pub safe: bool,
    pub reason: Option<String>,
}

// ── Reconcile Result ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileResultRow {
    pub hosxp_data: serde_json::Map<String, serde_json::Value>,
    pub excel_data: serde_json::Map<String, serde_json::Value>,
    pub found: String,
    pub warning: Option<String>,
    pub compensation_diff: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileProgress {
    pub step: String,
    pub step_label: String,
    pub current: usize,
    pub total: usize,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileDiagnostic {
    pub hosxp_row_count: usize,
    pub excel_row_count: usize,
    pub sheets_loaded: Vec<String>,
    pub columns_used: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileResult {
    pub hosxp_columns: Vec<String>,
    pub excel_columns: Vec<String>,
    pub rows: Vec<ReconcileResultRow>,
    pub total_rows: usize,
    pub matched_count: usize,
    pub unmatched_count: usize,
    pub diagnostic: ReconcileDiagnostic,
}

// ── Import/Export ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportData {
    pub schema_version: i32,
    pub exported_at: String,
    pub items: Vec<ExportItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportItem {
    pub name: String,
    pub description: String,
    pub sql_config: Option<SqlConfigExport>,
    pub excel_source_config: Option<ExcelSourceExport>,
    pub excel_sheet_configs: Vec<ExcelSheetExport>,
    pub excel_column_configs: Vec<ExcelColumnExport>,
    pub sheet_join_configs: Vec<SheetJoinExport>,
    pub field_mapping_configs: Vec<FieldMappingExport>,
    pub compensation_diff_config: Option<CompensationDiffExport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlConfigExport {
    pub sql_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelSourceExport {
    pub source_type: String,
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelSheetExport {
    pub sheet_name: String,
    pub header_row: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelColumnExport {
    pub sheet_name: String,
    pub column_name: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetJoinExport {
    pub left_sheet_name: String,
    pub left_column: String,
    pub right_sheet_name: String,
    pub right_column: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMappingExport {
    pub hosxp_column: String,
    pub excel_sheet_name: String,
    pub excel_column: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompensationDiffExport {
    pub excel_sheet_name: String,
    pub excel_column: String,
    pub hosxp_column: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub imported_count: usize,
    pub skipped: Vec<String>,
    pub errors: Vec<String>,
}

// ── Sum Column Config ──
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SumColumnConfig {
    pub id: Option<i64>,
    pub claim_item_id: i64,
    pub source_type: String, // "hosxp" | "excel"
    pub column_key: String,  // exact key in hosxp_data or excel_data
    pub alias: String,       // user-defined display name
    pub sort_order: i32,
}
