use crate::db::AppDatabase;
use crate::models::*;
use crate::CancelFlag;
use crate::SessionState;
use crate::{auth, crypto::SettingCipher};
use ahash::AHashMap;
#[allow(unused_imports)]
use calamine::{open_workbook_auto, Data, Reader};
use chrono::NaiveDate;
use encoding_rs;
use once_cell::sync::Lazy;
use rayon::prelude::*;
use regex::Regex;
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use tauri::{Emitter, State};

// ═══════════════════════════════════════════
// Helper: decode MySQL bytes (TIS-620 / UTF-8)
// ═══════════════════════════════════════════

fn decode_mysql_bytes(b: &[u8]) -> String {
    // Try UTF-8 first
    let s = if let Ok(s) = std::str::from_utf8(b) {
        s.to_string()
    } else {
        // Try Windows-874 (TIS-620 / Thai)
        let (decoded, _, had_errors) = encoding_rs::WINDOWS_874.decode(b);
        if !had_errors {
            decoded.to_string()
        } else {
            // Fallback
            String::from_utf8_lossy(b).to_string()
        }
    };

    // If the decoded string is a number with no fractional part (e.g. "28.000", "120.0"),
    // return it as an integer string to avoid spurious ".000" decimals from MySQL DECIMAL columns.
    let trimmed = s.trim();
    if let Ok(f) = trimmed.parse::<f64>() {
        if f.is_finite() && f == f.floor() && f.abs() < 1e15 {
            return (f as i64).to_string();
        }
    }
    s
}

// ═══════════════════════════════════════════
// Connection Config
// ═══════════════════════════════════════════

struct StoredConnection {
    host: String,
    port: u16,
    database_name: String,
    username: String,
    password_enc: String,
}

fn read_stored_connection(conn: &rusqlite::Connection) -> Result<StoredConnection, String> {
    conn.query_row(
        "SELECT host, port, database_name, username, password_enc FROM connection_config WHERE id = 1",
        [],
        |row| {
            Ok(StoredConnection {
                host: row.get(0)?,
                port: row.get::<_, i32>(1)? as u16,
                database_name: row.get(2)?,
                username: row.get(3)?,
                password_enc: row.get(4)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

/// If a legacy plaintext password is found, encrypt it and write it back.
fn ensure_encrypted_password(
    conn: &rusqlite::Connection,
    password_enc: &str,
) -> Result<String, String> {
    if password_enc.is_empty() || SettingCipher::is_encrypted(password_enc) {
        return Ok(password_enc.to_string());
    }

    let cipher = SettingCipher::new()?;
    let encrypted = cipher.encrypt(password_enc)?;
    conn.execute(
        "UPDATE connection_config SET password_enc = ?1, updated_at = datetime('now','localtime') WHERE id = 1",
        params![encrypted],
    )
    .map_err(|e| e.to_string())?;
    Ok(encrypted)
}

fn decrypt_stored_password(
    conn: &rusqlite::Connection,
    cipher: &SettingCipher,
    password_enc: &str,
) -> Result<String, String> {
    if password_enc.is_empty() {
        return Ok(String::new());
    }

    let decoded = cipher.decrypt_with_legacy(password_enc)?;
    if decoded.legacy {
        let reencrypted = cipher.encrypt(&decoded.value)?;
        conn.execute(
            "UPDATE connection_config SET password_enc = ?1, updated_at = datetime('now','localtime') WHERE id = 1",
            params![reencrypted],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(decoded.value)
}

/// Load the saved connection with the password decrypted for internal use.
fn load_connection_config(conn: &rusqlite::Connection) -> Result<ConnectionConfig, String> {
    let stored = read_stored_connection(conn)?;
    let password_enc = ensure_encrypted_password(conn, &stored.password_enc)?;
    let cipher = SettingCipher::new()?;
    let password = decrypt_stored_password(conn, &cipher, &password_enc)?;

    Ok(ConnectionConfig {
        host: stored.host,
        port: stored.port,
        database_name: stored.database_name,
        username: stored.username,
        password,
        has_saved_password: !password_enc.is_empty(),
        password_error: None,
    })
}

fn build_mysql_opts(config: &ConnectionConfig) -> mysql_async::Opts {
    use mysql_async::{Opts, OptsBuilder};

    Opts::from(
        OptsBuilder::default()
            .ip_or_hostname(config.host.clone())
            .tcp_port(config.port)
            .db_name(Some(config.database_name.clone()))
            .user(Some(config.username.clone()))
            .pass(Some(config.password.clone()))
            .init(vec!["SET NAMES utf8mb4"]),
    )
}

#[tauri::command]
pub fn get_connection(db: State<'_, AppDatabase>) -> Result<ConnectionConfig, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let stored = read_stored_connection(&conn)?;
    let password_enc = ensure_encrypted_password(&conn, &stored.password_enc)?;

    // Verify that the stored password can be decrypted, but never expose it.
    // If the keychain key changed/vanished, the UI can ask for a new password
    // instead of failing later at login.
    let password_error = if password_enc.is_empty() {
        None
    } else {
        let cipher = SettingCipher::new()?;
        decrypt_stored_password(&conn, &cipher, &password_enc).err()
    };

    Ok(ConnectionConfig {
        host: stored.host,
        port: stored.port,
        database_name: stored.database_name,
        username: stored.username,
        password: String::new(),
        has_saved_password: !password_enc.is_empty(),
        password_error,
    })
}

#[tauri::command]
pub fn save_connection(db: State<'_, AppDatabase>, config: ConnectionConfig) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;

    let existing_enc: String = conn
        .query_row(
            "SELECT password_enc FROM connection_config WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .unwrap_or_default();

    // Encrypt a newly typed password. If the field is blank, keep the
    // previously saved (encrypted) password untouched.
    let password_enc = if !config.password.is_empty() {
        SettingCipher::new()?.encrypt(&config.password)?
    } else if !existing_enc.is_empty() && !SettingCipher::is_encrypted(&existing_enc) {
        SettingCipher::new()?.encrypt(&existing_enc)?
    } else {
        existing_enc
    };

    conn.execute(
        "UPDATE connection_config SET host = ?1, port = ?2, database_name = ?3, username = ?4, password_enc = ?5, updated_at = datetime('now','localtime') WHERE id = 1",
        params![
            config.host,
            config.port as i32,
            config.database_name,
            config.username,
            password_enc
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn connection_configured(db: State<'_, AppDatabase>) -> Result<bool, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let stored = read_stored_connection(&conn)?;
    Ok(!stored.host.trim().is_empty() && !stored.username.trim().is_empty())
}

#[tauri::command]
pub async fn test_connection(
    db: State<'_, AppDatabase>,
    config: ConnectionConfig,
) -> Result<String, String> {
    use mysql_async::prelude::*;

    let mut config = config;
    // Blank password means "use the password saved in SQLite".
    if config.password.is_empty() {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        config.password = load_connection_config(&conn)?.password;
    }

    let pool = mysql_async::Pool::new(build_mysql_opts(&config));
    let mut conn = pool
        .get_conn()
        .await
        .map_err(|e| format!("Connection failed: {}", e))?;
    let _: Vec<String> = conn
        .query("SELECT 'ClaimTrack connected' AS status")
        .await
        .map_err(|e| format!("Query failed: {}", e))?;
    drop(conn);
    pool.disconnect()
        .await
        .map_err(|e| format!("Disconnect error: {}", e))?;
    Ok("เชื่อมต่อสำเร็จ".to_string())
}

// ═══════════════════════════════════════════
// Authentication (HOSxP officer)
// ═══════════════════════════════════════════

#[derive(Debug, serde::Deserialize)]
pub struct LoginInput {
    pub username: String,
    pub password: String,
}

#[tauri::command]
pub async fn login(
    db: State<'_, AppDatabase>,
    session: State<'_, crate::SessionState>,
    input: LoginInput,
) -> Result<SessionUser, String> {
    use mysql_async::prelude::*;

    let username = input.username.trim().to_string();
    if username.is_empty() {
        return Err("กรุณากรอกชื่อผู้ใช้".to_string());
    }
    if username.chars().count() > 100 {
        return Err("ชื่อผู้ใช้ยาวเกินไป".to_string());
    }
    if input.password.is_empty() {
        return Err("กรุณากรอกรหัสผ่าน".to_string());
    }
    if input.password.chars().count() > 200 {
        return Err("รหัสผ่านยาวเกินไป".to_string());
    }

    session.clear()?;

    let config = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        load_connection_config(&conn)?
    };
    if config.host.trim().is_empty() || config.username.trim().is_empty() {
        return Err("ยังไม่ได้ตั้งค่าการเชื่อมต่อ HOSxP".to_string());
    }

    let sql = r#"
        SELECT
            CAST(o.officer_id AS SIGNED) AS officer_id,
            o.officer_login_name AS login_name,
            COALESCE(o.officer_login_password_md5, '') AS password_md5,
            COALESCE(o.officer_active, 'N') AS active,
            CAST(COALESCE(o.officer_authentication_type_id, 1) AS SIGNED) AS auth_type_id,
            NULLIF(o.officer_doctor_code, '') AS doctor_code,
            COALESCE(
                NULLIF(TRIM(CONCAT(
                    COALESCE(o.officer_pname, ''),
                    COALESCE(o.officer_fname, ''),
                    ' ',
                    COALESCE(o.officer_lname, '')
                )), ''),
                NULLIF(TRIM(d.name), ''),
                ''
            ) AS display_name
        FROM officer o
        LEFT JOIN doctor d ON d.code = NULLIF(o.officer_doctor_code, '')
        WHERE o.officer_login_name = ?
        LIMIT 1
    "#;

    let pool = mysql_async::Pool::new(build_mysql_opts(&config));
    let mut conn = match pool.get_conn().await {
        Ok(conn) => conn,
        Err(e) => {
            let _ = pool.disconnect().await;
            return Err(format!("เชื่อมต่อฐานข้อมูล HOSxP ไม่สำเร็จ: {}", e));
        }
    };

    let row_result: Result<Option<mysql_async::Row>, _> =
        conn.exec_first(sql, (username.as_str(),)).await;
    drop(conn);
    let _ = pool.disconnect().await;

    let row = row_result.map_err(|e| format!("ดึงข้อมูลบัญชีผู้ใช้ไม่สำเร็จ: {}", e))?;
    let Some(mut row) = row else {
        return Err("ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง".to_string());
    };

    let officer_id = row
        .take_opt::<i64, _>("officer_id")
        .and_then(|v| v.ok())
        .unwrap_or(0);
    let login_name = row
        .take_opt::<String, _>("login_name")
        .and_then(|v| v.ok())
        .unwrap_or_default();
    let password_md5 = row
        .take_opt::<String, _>("password_md5")
        .and_then(|v| v.ok())
        .unwrap_or_default();
    let active = row
        .take_opt::<String, _>("active")
        .and_then(|v| v.ok())
        .unwrap_or_else(|| "N".to_string());
    let auth_type_id = row
        .take_opt::<i64, _>("auth_type_id")
        .and_then(|v| v.ok())
        .unwrap_or(1);
    let doctor_code = row
        .take_opt::<Option<String>, _>("doctor_code")
        .and_then(|v| v.ok())
        .flatten();
    let display_name = row
        .take_opt::<String, _>("display_name")
        .and_then(|v| v.ok())
        .unwrap_or_default();

    if !active.eq_ignore_ascii_case("Y") {
        return Err("บัญชีนี้ถูกปิดใช้งาน กรุณาติดต่อผู้ดูแลระบบ".to_string());
    }
    if auth_type_id != 1 {
        return Err("บัญชีนี้ใช้การยืนยันตัวตนแบบ LDAP ซึ่งยังไม่เปิดใช้งาน".to_string());
    }
    if !auth::verify_password(&input.password, &password_md5) {
        return Err("ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง".to_string());
    }

    let display_name = if display_name.trim().is_empty() {
        login_name.clone()
    } else {
        display_name
    };
    let user = SessionUser {
        officer_id,
        login_name,
        display_name,
        doctor_code,
        role: "STAFF".to_string(),
    };
    session.set(Some(user.clone()))?;
    Ok(user)
}

#[tauri::command]
pub fn logout(session: State<'_, crate::SessionState>) -> Result<(), String> {
    session.clear()
}

#[tauri::command]
pub fn current_session(
    session: State<'_, crate::SessionState>,
) -> Result<Option<SessionUser>, String> {
    session.current()
}

// ═══════════════════════════════════════════
// SQL Safety
// ═══════════════════════════════════════════

fn is_safe_sql(sql: &str) -> SqlValidation {
    let normalized = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();

    let trimmed = normalized.trim().to_string();

    if trimmed.is_empty() {
        return SqlValidation {
            safe: false,
            reason: Some("SQL query is empty".to_string()),
        };
    }

    if !trimmed.starts_with("SELECT") {
        return SqlValidation {
            safe: false,
            reason: Some("SQL must start with SELECT".to_string()),
        };
    }

    let blocked = [
        "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "TRUNCATE", "CREATE", "GRANT", "REVOKE",
    ];
    for kw in &blocked {
        let pattern = format!(r"\b{}\b", kw);
        if let Ok(re) = Regex::new(&pattern) {
            if re.is_match(&trimmed) {
                return SqlValidation {
                    safe: false,
                    reason: Some(format!("SQL contains blocked keyword: {}", kw)),
                };
            }
        }
    }

    SqlValidation {
        safe: true,
        reason: None,
    }
}

#[tauri::command]
pub fn validate_sql(sql: String) -> SqlValidation {
    is_safe_sql(&sql)
}

#[tauri::command]
pub async fn run_sql_preview(
    db: State<'_, AppDatabase>,
    session: State<'_, SessionState>,
    sql: String,
    date_from: String,
    date_to: String,
) -> Result<Vec<Map<String, Value>>, String> {
    session.require()?;

    let validation = is_safe_sql(&sql);
    if !validation.safe {
        return Err(validation.reason.unwrap_or("Unsafe SQL".to_string()));
    }

    let conn_config = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        load_connection_config(&conn)?
    };

    use mysql_async::prelude::*;

    let pool = mysql_async::Pool::new(build_mysql_opts(&conn_config));
    let mut conn = pool
        .get_conn()
        .await
        .map_err(|e| format!("Connection failed: {}", e))?;

    // Replace date placeholders
    let final_sql = sql
        .replace("'2025-10-01'", &format!("'{}'", date_from))
        .replace("'2026-09-30'", &format!("'{}'", date_to));

    // Add LIMIT 5 for preview
    let preview_sql = if final_sql.to_uppercase().contains("LIMIT") {
        final_sql.clone()
    } else {
        format!("{} LIMIT 5", final_sql.trim().trim_end_matches(';'))
    };

    let result: Vec<mysql_async::Row> = conn
        .query(&preview_sql)
        .await
        .map_err(|e| format!("Query error: {}", e))?;

    let mut rows: Vec<Map<String, Value>> = Vec::new();
    for row in &result {
        let mut map = Map::new();
        {
            let columns = row.columns_ref();
            for (i, col) in columns.iter().enumerate() {
                let col_name: String = col.name_str().to_string();
                let val: Value = match row.as_ref(i) {
                    Some(mysql_async::Value::NULL) => Value::Null,
                    Some(mysql_async::Value::Bytes(b)) => Value::String(decode_mysql_bytes(b)),
                    Some(mysql_async::Value::Int(n)) => json!(*n),
                    Some(mysql_async::Value::UInt(n)) => json!(*n),
                    Some(mysql_async::Value::Float(f)) => {
                        if f.is_finite() && *f == f.floor() && f.abs() < 1e15_f32 {
                            json!(*f as i64)
                        } else {
                            json!(*f)
                        }
                    }
                    Some(mysql_async::Value::Double(f)) => {
                        if f.is_finite() && *f == f.floor() && f.abs() < 1e15_f64 {
                            json!(*f as i64)
                        } else {
                            json!(*f)
                        }
                    }
                    Some(mysql_async::Value::Date(y, m, d, h, mi, s, _us)) => Value::String(
                        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, h, mi, s),
                    ),
                    Some(mysql_async::Value::Time(neg, d, h, m, s, _us)) => {
                        let sign = if *neg { "-" } else { "" };
                        Value::String(format!("{}{} {:02}:{:02}:{:02}", sign, d, h, m, s))
                    }
                    _ => Value::Null,
                };
                map.insert(col_name, val);
            }
        }
        rows.push(map);
    }

    drop(conn);
    pool.disconnect().await.map_err(|e| e.to_string())?;

    Ok(rows)
}

// ═══════════════════════════════════════════
// Claim Items CRUD
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_claim_items(db: State<'_, AppDatabase>) -> Result<Vec<ClaimItem>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, name, description, created_at, updated_at FROM claim_item ORDER BY id")
        .map_err(|e| e.to_string())?;
    let items = stmt
        .query_map([], |row| {
            Ok(ClaimItem {
                id: Some(row.get(0)?),
                name: row.get(1)?,
                description: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(items)
}

#[tauri::command]
pub fn create_claim_item(
    db: State<'_, AppDatabase>,
    name: String,
    description: String,
) -> Result<ClaimItem, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO claim_item (name, description) VALUES (?1, ?2)",
        params![name, description],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    Ok(ClaimItem {
        id: Some(id),
        name,
        description,
        created_at: None,
        updated_at: None,
    })
}

#[tauri::command]
pub fn update_claim_item(
    db: State<'_, AppDatabase>,
    id: i64,
    name: String,
    description: String,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE claim_item SET name = ?1, description = ?2, updated_at = datetime('now','localtime') WHERE id = ?3",
        params![name, description, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_claim_item(db: State<'_, AppDatabase>, id: i64) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM claim_item WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// คัดลอกรายการกระทบยอดพร้อมการตั้งค่าทั้งหมด
/// (SQL, Excel source/sheets/columns, joins, mappings, compensation diff, sum columns)
/// แล้วคืนรายการใหม่ ให้ผู้ใช้เข้าไปแก้ไขการตั้งค่าต่อได้ทันที
#[tauri::command]
pub fn duplicate_claim_item(
    db: State<'_, AppDatabase>,
    source_id: i64,
    name: String,
    description: String,
) -> Result<ClaimItem, String> {
    let mut conn = db.conn.lock().map_err(|e| e.to_string())?;
    duplicate_claim_item_impl(&mut conn, source_id, name, description)
}

fn duplicate_claim_item_impl(
    conn: &mut rusqlite::Connection,
    source_id: i64,
    name: String,
    description: String,
) -> Result<ClaimItem, String> {
    // Migration-safe: เผื่อฐานข้อมูลเดิมยังไม่มีคอลัมน์ show_filename
    let _ = conn.execute(
        "ALTER TABLE compensation_diff_config ADD COLUMN show_filename INTEGER NOT NULL DEFAULT 0",
        [],
    );

    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let source_name: String = match tx.query_row(
        "SELECT name FROM claim_item WHERE id = ?1",
        params![source_id],
        |row| row.get(0),
    ) {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err("ไม่พบรายการต้นฉบับที่ต้องการคัดลอก".into());
        }
        Err(e) => return Err(e.to_string()),
    };

    let new_name = name.trim().to_string();
    if new_name.is_empty() {
        return Err("กรุณากรอกชื่อรายการใหม่".into());
    }
    let new_desc = if description.trim().is_empty() {
        format!("คัดลอกจาก {}", source_name)
    } else {
        description.trim().to_string()
    };

    tx.execute(
        "INSERT INTO claim_item (name, description) VALUES (?1, ?2)",
        params![new_name, new_desc],
    )
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            format!("ชื่อรายการ \"{}\" มีอยู่แล้ว กรุณาใช้ชื่ออื่น", new_name)
        } else {
            e.to_string()
        }
    })?;
    let new_id = tx.last_insert_rowid();

    // SQL config (คง tested_at / preview เดิมไว้ เพราะ SQL เหมือนกัน)
    tx.execute(
        "INSERT INTO sql_config (claim_item_id, sql_text, tested_at, test_result_preview)
         SELECT ?1, sql_text, tested_at, test_result_preview FROM sql_config WHERE claim_item_id = ?2",
        params![new_id, source_id],
    )
    .map_err(|e| e.to_string())?;

    // Excel source + sheets + columns + joins
    let old_source_id: Option<i64> = match tx.query_row(
        "SELECT id FROM excel_source_config WHERE claim_item_id = ?1",
        params![source_id],
        |row| row.get(0),
    ) {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(e.to_string()),
    };

    if let Some(old_source_id) = old_source_id {
        let (source_type, source_path): (String, String) = tx
            .query_row(
                "SELECT source_type, source_path FROM excel_source_config WHERE id = ?1",
                params![old_source_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|e| e.to_string())?;

        tx.execute(
            "INSERT INTO excel_source_config (claim_item_id, source_type, source_path)
             VALUES (?1, ?2, ?3)",
            params![new_id, source_type, source_path],
        )
        .map_err(|e| e.to_string())?;
        let new_source_id = tx.last_insert_rowid();

        let old_sheets: Vec<(i64, String, i64)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id, sheet_name, header_row FROM excel_sheet_config
                     WHERE excel_source_id = ?1 ORDER BY id",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![old_source_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            rows
        };

        let mut sheet_map: HashMap<i64, i64> = HashMap::new();
        for (old_sheet_id, sheet_name, header_row) in old_sheets {
            tx.execute(
                "INSERT INTO excel_sheet_config (excel_source_id, sheet_name, header_row)
                 VALUES (?1, ?2, ?3)",
                params![new_source_id, sheet_name, header_row],
            )
            .map_err(|e| e.to_string())?;
            let new_sheet_id = tx.last_insert_rowid();
            sheet_map.insert(old_sheet_id, new_sheet_id);

            tx.execute(
                "INSERT INTO excel_column_config (sheet_config_id, column_name, display_name)
                 SELECT ?1, column_name, display_name FROM excel_column_config
                 WHERE sheet_config_id = ?2 ORDER BY id",
                params![new_sheet_id, old_sheet_id],
            )
            .map_err(|e| e.to_string())?;
        }

        let joins: Vec<(i64, String, i64, String)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT left_sheet_config_id, left_column, right_sheet_config_id, right_column
                     FROM sheet_join_config WHERE claim_item_id = ?1 ORDER BY id",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![source_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            rows
        };

        for (left_id, left_col, right_id, right_col) in joins {
            if let (Some(&new_left), Some(&new_right)) =
                (sheet_map.get(&left_id), sheet_map.get(&right_id))
            {
                tx.execute(
                    "INSERT INTO sheet_join_config
                     (claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![new_id, new_left, left_col, new_right, right_col],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }

    // Field mappings
    tx.execute(
        "INSERT INTO field_mapping_config
         (claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order)
         SELECT ?1, hosxp_column, excel_sheet_name, excel_column, sort_order
         FROM field_mapping_config WHERE claim_item_id = ?2 ORDER BY sort_order, id",
        params![new_id, source_id],
    )
    .map_err(|e| e.to_string())?;

    // Compensation diff (รวม show_filename)
    tx.execute(
        "INSERT INTO compensation_diff_config
         (claim_item_id, excel_sheet_name, excel_column, hosxp_column, show_filename)
         SELECT ?1, excel_sheet_name, excel_column, hosxp_column, show_filename
         FROM compensation_diff_config WHERE claim_item_id = ?2",
        params![new_id, source_id],
    )
    .map_err(|e| e.to_string())?;

    // Sum columns
    tx.execute(
        "INSERT INTO sum_column_config
         (claim_item_id, source_type, column_key, alias, sort_order)
         SELECT ?1, source_type, column_key, alias, sort_order
         FROM sum_column_config WHERE claim_item_id = ?2 ORDER BY sort_order, id",
        params![new_id, source_id],
    )
    .map_err(|e| e.to_string())?;

    let created_at: Option<String> = tx
        .query_row(
            "SELECT created_at FROM claim_item WHERE id = ?1",
            params![new_id],
            |row| row.get(0),
        )
        .ok();

    tx.commit().map_err(|e| e.to_string())?;

    Ok(ClaimItem {
        id: Some(new_id),
        name: new_name,
        description: new_desc,
        created_at: created_at.clone(),
        updated_at: created_at,
    })
}

// ═══════════════════════════════════════════
// SQL Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_sql_config(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Option<SqlConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, claim_item_id, sql_text, tested_at, test_result_preview FROM sql_config WHERE claim_item_id = ?1")
        .map_err(|e| e.to_string())?;
    let result = stmt.query_row(params![claim_item_id], |row| {
        Ok(SqlConfig {
            id: Some(row.get(0)?),
            claim_item_id: row.get(1)?,
            sql_text: row.get(2)?,
            tested_at: row.get(3)?,
            test_result_preview: row.get(4)?,
        })
    });
    match result {
        Ok(config) => Ok(Some(config)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn save_sql_config(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    sql_text: String,
    tested_at: Option<String>,
    test_result_preview: Option<String>,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO sql_config (claim_item_id, sql_text, tested_at, test_result_preview) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(claim_item_id) DO UPDATE SET sql_text = ?2, tested_at = ?3, test_result_preview = ?4",
        params![claim_item_id, sql_text, tested_at, test_result_preview],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ═══════════════════════════════════════════
// Excel Source Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_excel_source(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Option<ExcelSourceConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, claim_item_id, source_type, source_path FROM excel_source_config WHERE claim_item_id = ?1")
        .map_err(|e| e.to_string())?;
    let result = stmt.query_row(params![claim_item_id], |row| {
        Ok(ExcelSourceConfig {
            id: Some(row.get(0)?),
            claim_item_id: row.get(1)?,
            source_type: row.get(2)?,
            source_path: row.get(3)?,
        })
    });
    match result {
        Ok(c) => Ok(Some(c)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn save_excel_source(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    source_type: String,
    source_path: String,
) -> Result<i64, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO excel_source_config (claim_item_id, source_type, source_path) VALUES (?1, ?2, ?3)
         ON CONFLICT(claim_item_id) DO UPDATE SET source_type = ?2, source_path = ?3",
        params![claim_item_id, source_type, source_path],
    )
    .map_err(|e| e.to_string())?;

    let id: i64 = conn
        .query_row(
            "SELECT id FROM excel_source_config WHERE claim_item_id = ?1",
            params![claim_item_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(id)
}

// ═══════════════════════════════════════════
// Excel Sheet Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_excel_sheets(
    db: State<'_, AppDatabase>,
    excel_source_id: i64,
) -> Result<Vec<ExcelSheetConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, excel_source_id, sheet_name, header_row FROM excel_sheet_config WHERE excel_source_id = ?1")
        .map_err(|e| e.to_string())?;
    let sheets = stmt
        .query_map(params![excel_source_id], |row| {
            Ok(ExcelSheetConfig {
                id: Some(row.get(0)?),
                excel_source_id: row.get(1)?,
                sheet_name: row.get(2)?,
                header_row: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(sheets)
}

#[tauri::command]
pub fn save_excel_sheets(
    db: State<'_, AppDatabase>,
    excel_source_id: i64,
    sheets: Vec<ExcelSheetConfig>,
) -> Result<Vec<ExcelSheetConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    // Delete old
    conn.execute(
        "DELETE FROM excel_sheet_config WHERE excel_source_id = ?1",
        params![excel_source_id],
    )
    .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for s in &sheets {
        conn.execute(
            "INSERT INTO excel_sheet_config (excel_source_id, sheet_name, header_row) VALUES (?1, ?2, ?3)",
            params![excel_source_id, s.sheet_name, s.header_row],
        )
        .map_err(|e| e.to_string())?;
        let id = conn.last_insert_rowid();
        result.push(ExcelSheetConfig {
            id: Some(id),
            excel_source_id,
            sheet_name: s.sheet_name.clone(),
            header_row: s.header_row,
        });
    }
    Ok(result)
}

// ═══════════════════════════════════════════
// Excel Column Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_excel_columns(
    db: State<'_, AppDatabase>,
    sheet_config_id: i64,
) -> Result<Vec<ExcelColumnConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, sheet_config_id, column_name, display_name FROM excel_column_config WHERE sheet_config_id = ?1")
        .map_err(|e| e.to_string())?;
    let cols = stmt
        .query_map(params![sheet_config_id], |row| {
            Ok(ExcelColumnConfig {
                id: Some(row.get(0)?),
                sheet_config_id: row.get(1)?,
                column_name: row.get(2)?,
                display_name: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(cols)
}

#[tauri::command]
pub fn save_excel_columns(
    db: State<'_, AppDatabase>,
    sheet_config_id: i64,
    columns: Vec<ExcelColumnConfig>,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM excel_column_config WHERE sheet_config_id = ?1",
        params![sheet_config_id],
    )
    .map_err(|e| e.to_string())?;
    for c in &columns {
        conn.execute(
            "INSERT INTO excel_column_config (sheet_config_id, column_name, display_name) VALUES (?1, ?2, ?3)",
            params![sheet_config_id, c.column_name, c.display_name],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ═══════════════════════════════════════════
// Sheet Join Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_sheet_joins(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Vec<SheetJoinConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column FROM sheet_join_config WHERE claim_item_id = ?1")
        .map_err(|e| e.to_string())?;
    let joins = stmt
        .query_map(params![claim_item_id], |row| {
            Ok(SheetJoinConfig {
                id: Some(row.get(0)?),
                claim_item_id: row.get(1)?,
                left_sheet_config_id: row.get(2)?,
                left_column: row.get(3)?,
                right_sheet_config_id: row.get(4)?,
                right_column: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(joins)
}

#[tauri::command]
pub fn save_sheet_joins(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    joins: Vec<SheetJoinConfig>,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM sheet_join_config WHERE claim_item_id = ?1",
        params![claim_item_id],
    )
    .map_err(|e| e.to_string())?;
    for j in &joins {
        conn.execute(
            "INSERT INTO sheet_join_config (claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![claim_item_id, j.left_sheet_config_id, j.left_column, j.right_sheet_config_id, j.right_column],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ═══════════════════════════════════════════
// Field Mapping Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_field_mappings(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Vec<FieldMappingConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order FROM field_mapping_config WHERE claim_item_id = ?1 ORDER BY sort_order")
        .map_err(|e| e.to_string())?;
    let mappings = stmt
        .query_map(params![claim_item_id], |row| {
            Ok(FieldMappingConfig {
                id: Some(row.get(0)?),
                claim_item_id: row.get(1)?,
                hosxp_column: row.get(2)?,
                excel_sheet_name: row.get(3)?,
                excel_column: row.get(4)?,
                sort_order: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(mappings)
}

#[tauri::command]
pub fn save_field_mappings(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    mappings: Vec<FieldMappingConfig>,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM field_mapping_config WHERE claim_item_id = ?1",
        params![claim_item_id],
    )
    .map_err(|e| e.to_string())?;
    for (i, m) in mappings.iter().enumerate() {
        conn.execute(
            "INSERT INTO field_mapping_config (claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![claim_item_id, m.hosxp_column, m.excel_sheet_name, m.excel_column, i as i32],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ═══════════════════════════════════════════
// Compensation Diff Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_compensation_diff(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Option<CompensationDiffConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, claim_item_id, excel_sheet_name, excel_column, hosxp_column FROM compensation_diff_config WHERE claim_item_id = ?1")
        .map_err(|e| e.to_string())?;
    let result = stmt.query_row(params![claim_item_id], |row| {
        Ok(CompensationDiffConfig {
            id: Some(row.get(0)?),
            claim_item_id: row.get(1)?,
            excel_sheet_name: row.get(2)?,
            excel_column: row.get(3)?,
            hosxp_column: row.get(4)?,
        })
    });
    match result {
        Ok(c) => Ok(Some(c)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn save_compensation_diff(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    excel_sheet_name: String,
    excel_column: String,
    hosxp_column: String,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO compensation_diff_config (claim_item_id, excel_sheet_name, excel_column, hosxp_column) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(claim_item_id) DO UPDATE SET excel_sheet_name = ?2, excel_column = ?3, hosxp_column = ?4",
        params![claim_item_id, excel_sheet_name, excel_column, hosxp_column],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ═══════════════════════════════════════════
// Show Filename Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_show_filename(db: State<'_, AppDatabase>, claim_item_id: i64) -> Result<bool, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    // Ensure column exists (migration-safe)
    let _ = conn.execute(
        "ALTER TABLE compensation_diff_config ADD COLUMN show_filename INTEGER NOT NULL DEFAULT 0",
        [],
    );
    let result: rusqlite::Result<i64> = conn.query_row(
        "SELECT show_filename FROM compensation_diff_config WHERE claim_item_id = ?1",
        params![claim_item_id],
        |row| row.get(0),
    );
    match result {
        Ok(v) => Ok(v != 0),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn save_show_filename(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    show_filename: bool,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    // Ensure column exists (migration-safe)
    let _ = conn.execute(
        "ALTER TABLE compensation_diff_config ADD COLUMN show_filename INTEGER NOT NULL DEFAULT 0",
        [],
    );
    // Upsert: insert a row if none exists yet, then update show_filename
    conn.execute(
        "INSERT INTO compensation_diff_config (claim_item_id, excel_sheet_name, excel_column, hosxp_column, show_filename)
         VALUES (?1, '', '', '', ?2)
         ON CONFLICT(claim_item_id) DO UPDATE SET show_filename = ?2",
        params![claim_item_id, show_filename as i64],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ═══════════════════════════════════════════
// Sum Column Config
// ═══════════════════════════════════════════

#[tauri::command]
pub fn get_sum_columns(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
) -> Result<Vec<SumColumnConfig>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, claim_item_id, source_type, column_key, alias, sort_order \
             FROM sum_column_config WHERE claim_item_id = ?1 ORDER BY sort_order",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![claim_item_id], |row| {
            Ok(SumColumnConfig {
                id: Some(row.get(0)?),
                claim_item_id: row.get(1)?,
                source_type: row.get(2)?,
                column_key: row.get(3)?,
                alias: row.get(4)?,
                sort_order: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn save_sum_columns(
    db: State<'_, AppDatabase>,
    claim_item_id: i64,
    columns: Vec<SumColumnConfig>,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM sum_column_config WHERE claim_item_id = ?1",
        params![claim_item_id],
    )
    .map_err(|e| e.to_string())?;
    for (i, col) in columns.iter().enumerate() {
        conn.execute(
            "INSERT INTO sum_column_config (claim_item_id, source_type, column_key, alias, sort_order) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![claim_item_id, col.source_type, col.column_key, col.alias, i as i32],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ═══════════════════════════════════════════
// Excel Parsing
// ═══════════════════════════════════════════

fn data_to_string(data: &Data) -> String {
    match data {
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if *f == (*f as i64) as f64 {
                (*f as i64).to_string()
            } else {
                f.to_string()
            }
        }
        // Data::String(s) => s.trim().to_string(),
        Data::String(s) => {
            let bytes = s.as_bytes();

            // ── calamine 0.26 UTF-16-LE bug ──────────────────────────────────────
            // When a .xls file stores strings as Unicode (UTF-16-LE), calamine 0.26
            // sometimes hands back a Rust &str whose *byte content* is the raw
            // UTF-16-LE data instead of properly re-encoding it as UTF-8.
            //
            // In UTF-16-LE every code unit is 2 bytes: (low_byte, high_byte).
            // • ASCII chars  → high byte = 0x00   e.g. 'R' = 0x52 0x00
            // • Thai chars   → high byte = 0x0E   e.g. 'ก' = 0x01 0x0E
            // All these high bytes are < 0x80, so the raw data is valid UTF-8 but
            // renders as garbled text (interleaved NULs and control chars).
            //
            // Detection heuristic:
            //   1. Byte length must be even and ≥ 4.
            //   2. Every odd-indexed byte (the "high byte") must be in {0x00, 0x0E, 0x0F}.
            //   3. At least one odd-indexed byte must be 0x00 (proves the NUL padding
            //      pattern typical of UTF-16-LE ASCII/Thai mix).
            //   4. No even-indexed byte (the "low byte") may be 0x00, which avoids
            //      treating genuine UTF-8 null-padded data as UTF-16-LE.
            //
            // When detected we re-interpret the bytes as UTF-16-LE.
            let is_utf16le = {
                let len = bytes.len();
                if len >= 4 && len % 2 == 0 {
                    let mut low_bytes = bytes.iter().step_by(2);
                    let high_bytes: Vec<u8> = bytes.iter().skip(1).step_by(2).copied().collect();
                    // All high bytes must be in the ASCII+Thai BMP range
                    let all_high_bmp = high_bytes.iter().all(|&b| matches!(b, 0x00 | 0x0e | 0x0f));
                    // Must have either Thai (0x0E/0x0F) OR null-padded ASCII (0x00)
                    // Thai-only strings have no 0x00 high bytes; ASCII-only have no 0x0E/0x0F
                    let has_thai_high = high_bytes.iter().any(|&b| matches!(b, 0x0e | 0x0f));
                    let has_null_high = high_bytes.iter().any(|&b| b == 0x00);
                    // Low bytes must not be 0x00 (avoids false-positives on genuine UTF-8)
                    let no_null_low = low_bytes.all(|&b| b != 0x00);
                    all_high_bmp && (has_thai_high || has_null_high) && no_null_low
                } else {
                    false
                }
            };

            if is_utf16le {
                // Re-decode the raw bytes as UTF-16-LE
                let u16_vec: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16_lossy(&u16_vec)
                    .replace('\n', " ")
                    .trim()
                    .to_string()
            } else if bytes.iter().any(|&b| b > 0x7f) && std::str::from_utf8(bytes).is_err() {
                // Legacy path: non-UTF-8 high bytes → try Windows-874 (Thai codepage)
                let (decoded, _, _) = encoding_rs::WINDOWS_874.decode(bytes);
                decoded.as_ref().replace('\n', " ").trim().to_string()
            } else {
                s.replace('\n', " ").trim().to_string()
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => {
            // Try converting to datetime (requires 'dates' feature)
            if let Some(dt_val) = dt.as_datetime() {
                if dt_val.time() == chrono::NaiveTime::MIN {
                    format!("{}", dt_val.format("%Y-%m-%d"))
                } else {
                    format!("{}", dt_val.format("%Y-%m-%d %H:%M:%S"))
                }
            } else {
                format!("{}", dt.as_f64())
            }
        }
        Data::DateTimeIso(s) => s.clone(),
        Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("Error: {:?}", e),
        Data::Empty => String::new(),
    }
}

/// Convert a 0-based column index to an Excel column letter (A, B, ..., Z, AA, AB, ...).
fn col_index_to_letter(mut index: usize) -> String {
    let mut result = String::new();
    loop {
        let rem = index % 26;
        result.insert(0, (b'A' + rem as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    result
}

/// Convert an Excel column letter (A, B, ..., Z, AA, AB, ...) to a 0-based index.
fn col_letter_to_index(letter: &str) -> Option<usize> {
    let upper = letter.trim().to_uppercase();
    if upper.is_empty() {
        return None;
    }
    let mut idx: usize = 0;
    for ch in upper.chars() {
        if !ch.is_ascii_alphabetic() {
            return None;
        }
        idx = idx * 26 + (ch as usize - 'A' as usize + 1);
    }
    Some(idx - 1)
}

#[tauri::command]
pub fn parse_excel(
    path: String,
    source_type: String,
) -> Result<HashMap<String, Vec<SheetColumnInfo>>, String> {
    // Returns sheet name -> list of SheetColumnInfo (letter, index, sample_values)
    let mut all_sheets: HashMap<String, Vec<SheetColumnInfo>> = HashMap::new();

    if source_type == "folder" {
        let dir = std::fs::read_dir(&path).map_err(|e| format!("Cannot read folder: {}", e))?;
        for entry in dir {
            let entry = entry.map_err(|e| e.to_string())?;
            let file_path = entry.path();
            if let Some(ext) = file_path.extension() {
                let ext_lower = ext.to_string_lossy().to_lowercase();
                if ext_lower == "xlsx" || ext_lower == "xls" {
                    if let Ok(sheets) =
                        parse_excel_file_column_letters(&file_path.to_string_lossy())
                    {
                        for (name, cols) in sheets {
                            all_sheets.entry(name).or_insert(cols);
                        }
                    }
                }
            }
        }
    } else {
        all_sheets = parse_excel_file_column_letters(&path)?;
    }

    Ok(all_sheets)
}

#[tauri::command]
pub fn get_excel_column_letters(
    path: String,
    source_type: String,
    sheet_name: String,
) -> Result<Vec<SheetColumnInfo>, String> {
    if source_type == "folder" {
        let dir = std::fs::read_dir(&path).map_err(|e| format!("Cannot read folder: {}", e))?;
        let mut entries: Vec<_> = dir
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|x| {
                        let lo = x.to_string_lossy().to_lowercase();
                        lo == "xlsx" || lo == "xls"
                    })
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        });
        entries.reverse();
        for entry in entries {
            let fp = entry.path();
            if let Ok(mut wb) = open_workbook_auto(fp.to_string_lossy().as_ref()) {
                let names: Vec<String> = wb.sheet_names().to_vec();
                if names.iter().any(|n| n == &sheet_name) {
                    if let Ok(range) = wb.worksheet_range(&sheet_name) {
                        return Ok(build_sheet_column_infos(&range));
                    }
                }
            }
        }
        Err(format!(
            "Sheet '{}' not found in any file in folder",
            sheet_name
        ))
    } else {
        let mut wb = open_workbook_auto(&path)
            .map_err(|e| format!("Cannot open Excel file '{}': {}", path, e))?;
        let range = wb
            .worksheet_range(&sheet_name)
            .map_err(|e| format!("Cannot read sheet '{}': {}", sheet_name, e))?;
        Ok(build_sheet_column_infos(&range))
    }
}

#[tauri::command]
pub fn get_excel_sheet_names(path: String, source_type: String) -> Result<Vec<String>, String> {
    let mut unique_names: Vec<String> = Vec::new();

    if source_type == "folder" {
        let dir = std::fs::read_dir(&path).map_err(|e| format!("Cannot read folder: {}", e))?;
        let mut entries: Vec<_> = dir
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|x| {
                        let lo = x.to_string_lossy().to_lowercase();
                        lo == "xlsx" || lo == "xls"
                    })
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        });
        entries.reverse();
        for entry in entries {
            let fp = entry.path();
            if let Ok(wb) = open_workbook_auto(fp.to_string_lossy().as_ref()) {
                for name in wb.sheet_names() {
                    if !unique_names.contains(&name) {
                        unique_names.push(name.clone());
                    }
                }
            }
        }
    } else {
        let wb = open_workbook_auto(&path)
            .map_err(|e| format!("Cannot open Excel file '{}': {}", path, e))?;
        unique_names = wb.sheet_names().to_vec();
    }

    Ok(unique_names)
}

/// Build SheetColumnInfo list from a calamine Range.
fn build_sheet_column_infos(range: &calamine::Range<Data>) -> Vec<SheetColumnInfo> {
    let rows: Vec<Vec<Data>> = range.rows().map(|r| r.to_vec()).collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let num_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut result = Vec::with_capacity(num_cols);
    for col_idx in 0..num_cols {
        let letter = col_index_to_letter(col_idx);
        // Collect up to 3 non-empty sample values from the first rows
        let mut samples: Vec<String> = Vec::new();
        for row in &rows {
            if samples.len() >= 3 {
                break;
            }
            if col_idx < row.len() {
                let s = data_to_string(&row[col_idx]);
                if !s.is_empty() {
                    samples.push(s);
                }
            }
        }
        result.push(SheetColumnInfo {
            letter,
            index: col_idx,
            sample_values: samples,
        });
    }
    result
}

fn parse_excel_file_column_letters(
    file_path: &str,
) -> Result<HashMap<String, Vec<SheetColumnInfo>>, String> {
    let mut workbook =
        open_workbook_auto(file_path).map_err(|e| format!("Cannot open Excel file: {}", e))?;

    let sheet_names: Vec<String> = workbook.sheet_names().to_vec();
    let mut result: HashMap<String, Vec<SheetColumnInfo>> = HashMap::new();

    for sheet_name in &sheet_names {
        if let Ok(range) = workbook.worksheet_range(sheet_name) {
            let infos = build_sheet_column_infos(&range);
            if !infos.is_empty() {
                result.insert(sheet_name.clone(), infos);
            }
        }
    }

    Ok(result)
}

/// Parse a specific sheet from an Excel file using column letters and a 1-based start_row.
/// Returns rows as Vec<Map> where keys are column letters (e.g. "A", "D", "F").
/// Optionally embeds `__source_file__` key with the basename of file_path.
fn parse_excel_file_by_columns(
    file_path: &str,
    sheet_name: &str,
    column_letters: &[String],
    start_row: usize, // 1-based sheet row; rows before this are skipped
) -> Result<Vec<Map<String, Value>>, String> {
    let mut workbook = open_workbook_auto(file_path)
        .map_err(|e| format!("Cannot open Excel file '{}': {}", file_path, e))?;

    let range = workbook
        .worksheet_range(sheet_name)
        .map_err(|e| format!("Cannot read sheet '{}': {}", sheet_name, e))?;

    // ── Calamine range-offset correction ────────────────────────────────────
    // calamine clips the range to the "used area" of the sheet.
    // For XLS files whose first row(s) are completely empty, the range starts
    // at the first non-empty row (e.g. row 1 instead of row 0).
    //
    // Without this correction, `skip = start_row - 1` is off by
    // `range_start_row`, causing the first N data rows to be silently skipped.
    //
    // Example (bug trigger):
    //   Sheet "Data Drug" — row 0 is entirely empty, row 1 has a title cell.
    //   calamine returns range starting at row 1.
    //   header_row = 7  →  skip = 6  →  rows[0..5] skipped.
    //   rows[0] = sheet-row 1, rows[5] = sheet-row 6 (first data row) → SKIPPED!
    //   rows[6] = sheet-row 7 (second data row) → first row actually processed.
    //   Result: the very first data row is never indexed → found = "No".
    //
    // Fix: subtract range_start_row from skip so the offset is always relative
    // to the actual sheet row numbers the user specified.
    let (range_start_row, range_start_col) = {
        let (r, c) = range.start().unwrap_or((0, 0));
        (r as usize, c as usize)
    };

    let rows: Vec<Vec<Data>> = range.rows().map(|r| r.to_vec()).collect();
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    // Convert absolute column letters to range-relative (local) indices.
    // If a requested column falls before the range start column it is simply
    // unavailable and filtered out (yields empty string for that field).
    let col_indices: Vec<(String, usize)> = column_letters
        .iter()
        .filter_map(|letter| {
            col_letter_to_index(letter).and_then(|abs_idx| {
                if abs_idx >= range_start_col {
                    Some((letter.to_uppercase(), abs_idx - range_start_col))
                } else {
                    None // column is before the range — treat as unavailable
                }
            })
        })
        .collect();

    // start_row is 1-based absolute sheet row.
    // Compute skip relative to where the range actually starts.
    let sheet_0based = if start_row > 0 { start_row - 1 } else { 0 };
    let skip = sheet_0based.saturating_sub(range_start_row);

    // Extract basename of file for __source_file__ annotation
    let source_file_name = std::path::Path::new(file_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut result: Vec<Map<String, Value>> = Vec::new();
    for row in rows.iter().skip(skip) {
        let mut map = Map::new();
        let mut has_data = false;
        for (letter, col_idx) in &col_indices {
            let s = if *col_idx < row.len() {
                let v = data_to_string(&row[*col_idx]);
                if !v.is_empty() {
                    has_data = true;
                }
                v
            } else {
                String::new()
            };
            map.insert(letter.clone(), Value::String(s));
        }
        if has_data {
            // Embed source file name so we can report it in results
            map.insert(
                "__source_file__".to_string(),
                Value::String(source_file_name.clone()),
            );
            result.push(map);
        }
    }

    Ok(result)
}

// ═══════════════════════════════════════════
// Reconciliation Engine
// ═══════════════════════════════════════════

// ── Compile Regex once at startup ──
static RE_ISO: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^(\d{4})[/\-](\d{1,2})[/\-](\d{1,2})").unwrap());
static RE_DMY: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^(\d{1,2})[/\-](\d{1,2})[/\-](\d{4})").unwrap());

#[inline]
fn be_to_ce(y: i32) -> i32 {
    if y > 2400 {
        y - 543
    } else {
        y
    }
}

fn parse_date_flexible(s: &str) -> Option<NaiveDate> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Try ISO-like formats first (YYYY-MM-DD or YYYY/MM/DD), handling BE year
    if let Some(caps) = RE_ISO.captures(trimmed) {
        let y: i32 = caps[1].parse().ok()?;
        let m: u32 = caps[2].parse().ok()?;
        let d: u32 = caps[3].parse().ok()?;
        let year = be_to_ce(y);
        if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
            return Some(date);
        }
    }

    // Try DD/MM/YYYY or DD-MM-YYYY, handling BE year
    if let Some(caps) = RE_DMY.captures(trimmed) {
        let d: u32 = caps[1].parse().ok()?;
        let m: u32 = caps[2].parse().ok()?;
        let y: i32 = caps[3].parse().ok()?;
        let year = be_to_ce(y);
        return NaiveDate::from_ymd_opt(year, m, d);
    }

    // Try standard chrono formats (handles YYYY-MM-DD HH:MM:SS etc.)
    let formats = [
        "%Y-%m-%d",
        "%Y-%m-%d %H:%M:%S",
        "%d/%m/%Y",
        "%d-%m-%Y",
        "%Y/%m/%d",
    ];
    for fmt in &formats {
        if let Ok(d) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Some(d);
        }
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(dt.date());
        }
    }

    None
}

fn parse_number(s: &str) -> Option<f64> {
    let cleaned = s.replace(",", "").replace(" ", "").trim().to_string();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

/// Convert a JSON value to a comparable string (used for rep-no extraction).
fn json_value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// Rank a candidate Excel row by its REP NO. value.
///
/// If the rep column is on the candidate row's own sheet, use the row value.
/// Otherwise use the max REP NO. seen in the same source file (eClaim files
/// carry one REP NO. per file, so this scopes correctly across folder mode).
fn rep_rank(
    row: &Map<String, Value>,
    sheet_name: &str,
    rep_column: &Option<(String, String)>,
    file_rep: &std::collections::HashMap<String, f64>,
) -> f64 {
    let Some((rep_sheet, rep_letter)) = rep_column else {
        return f64::NEG_INFINITY;
    };
    if rep_sheet == sheet_name {
        return row
            .get(rep_letter.as_str())
            .map(json_value_text)
            .and_then(|s| parse_number(&s))
            .unwrap_or(f64::NEG_INFINITY);
    }
    let source_file = row
        .get("__source_file__")
        .map(json_value_text)
        .unwrap_or_default();
    file_rep
        .get(&source_file)
        .copied()
        .unwrap_or(f64::NEG_INFINITY)
}

/// Pick the candidate row with the highest REP NO. while preserving the
/// original "first row" behaviour when no REP NO. column is configured.
fn pick_latest_rep_row<'a>(
    indices: &[usize],
    rows: &'a [Map<String, Value>],
    sheet_name: &str,
    rep_column: &Option<(String, String)>,
    file_rep: &std::collections::HashMap<String, f64>,
) -> Option<&'a Map<String, Value>> {
    let mut best: Option<&Map<String, Value>> = None;
    let mut best_rank = f64::NEG_INFINITY;
    for &i in indices {
        let Some(row) = rows.get(i) else {
            continue;
        };
        let rank = rep_rank(row, sheet_name, rep_column, file_rep);
        if best.is_none() || rank > best_rank {
            best = Some(row);
            best_rank = rank;
        }
    }
    best
}

/// Normalize a single raw string value to a canonical form used as a hash-key component.
/// - Dates  → "YYYY-MM-DD"
/// - Integers (no fractional part) → "1234"
/// - Floats → "1234.56" (2 dp)
/// - Everything else → trimmed lowercase
#[inline]
fn fast_coerce_single(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some(d) = parse_date_flexible(t) {
        return d.format("%Y-%m-%d").to_string();
    }
    if let Some(n) = parse_number(t) {
        if n == n.floor() && n.abs() < 1e15 {
            return (n as i64).to_string();
        }
        return format!("{:.2}", n);
    }
    t.to_lowercase()
}

/// Build a composite key for an **Excel** row from a single sheet.
/// Only uses mappings that belong to `sheet_name`.
/// Returns `None` if every component is empty (skip fully-empty rows).
fn build_excel_key_for_sheet(
    row: &Map<String, Value>,
    mappings: &[FieldMappingConfig],
    sheet_name: &str,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for m in mappings {
        if m.excel_sheet_name != sheet_name {
            continue;
        }
        let raw = row
            .get(&m.excel_column)
            .map(|v| match v {
                Value::String(s) => s.as_str(),
                _ => "",
            })
            .unwrap_or("");
        parts.push(fast_coerce_single(raw));
    }
    if parts.is_empty() || parts.iter().all(|p| p.is_empty()) {
        return None;
    }
    Some(parts.join("\x00"))
}

/// Build the composite matching key for a **HOSxP** row.
/// Parts are ordered by field_mapping sort_order (already sorted when loaded).
#[allow(dead_code)]
fn build_hosxp_key(row: &Map<String, Value>, mappings: &[FieldMappingConfig]) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(mappings.len());
    for m in mappings {
        let raw_owned: String;
        let raw_str = match row.get(&m.hosxp_column) {
            Some(Value::String(s)) => s.as_str(),
            Some(Value::Number(n)) => {
                raw_owned = n.to_string();
                raw_owned.as_str()
            }
            _ => "",
        };
        parts.push(fast_coerce_single(raw_str));
    }
    parts.join("\x00")
}

fn coerce_value(hosxp_val: &str, excel_val: &str) -> (String, String, Option<String>) {
    let h = hosxp_val.trim().to_string();
    let e = excel_val.trim().to_string();

    // Try date coercion
    if let Some(h_date) = parse_date_flexible(&h) {
        if let Some(e_date) = parse_date_flexible(&e) {
            return (
                h_date.format("%Y-%m-%d").to_string(),
                e_date.format("%Y-%m-%d").to_string(),
                None,
            );
        } else {
            return (
                h_date.format("%Y-%m-%d").to_string(),
                e.clone(),
                Some(format!("type mismatch: expected DATE, got '{}'", e)),
            );
        }
    }

    // Try number coercion
    let h_num = parse_number(&h);
    let e_num = parse_number(&e);
    if let (Some(hn), Some(en)) = (h_num, e_num) {
        if hn == hn.floor() {
            return ((hn as i64).to_string(), (en as i64).to_string(), None);
        }
        return (format!("{:.2}", hn), format!("{:.2}", en), None);
    }

    // String comparison
    (h, e, None)
}

/// Build a per-sheet composite HOSxP key using only the mappings for `sheet_name`.
fn build_hosxp_key_for_sheet(
    row: &Map<String, Value>,
    mappings: &[FieldMappingConfig],
    sheet_name: &str,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    for m in mappings {
        if m.excel_sheet_name != sheet_name {
            continue;
        }
        let raw_owned: String;
        let raw_str = match row.get(&m.hosxp_column) {
            Some(Value::String(s)) => s.as_str(),
            Some(Value::Number(n)) => {
                raw_owned = n.to_string();
                raw_owned.as_str()
            }
            _ => "",
        };
        parts.push(fast_coerce_single(raw_str));
    }
    parts.join("\x00")
}

fn emit_progress(app: &tauri::AppHandle, step: &str, label: &str, current: usize, total: usize) {
    let percent = if total > 0 {
        ((current * 100) / total).min(100) as u8
    } else {
        0
    };
    let _ = app.emit(
        "reconcile_progress",
        ReconcileProgress {
            step: step.to_string(),
            step_label: label.to_string(),
            current,
            total,
            percent,
        },
    );
}

#[tauri::command]
pub fn cancel_reconcile(cancel: State<'_, CancelFlag>) -> Result<(), String> {
    cancel.0.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn reconcile(
    app: tauri::AppHandle,
    db: State<'_, AppDatabase>,
    cancel: State<'_, CancelFlag>,
    session: State<'_, SessionState>,
    claim_item_id: i64,
    date_from: String,
    date_to: String,
    show_filename: bool,
) -> Result<ReconcileResult, String> {
    session.require()?;

    // Reset cancel flag at start
    cancel.0.store(false, Ordering::SeqCst);
    emit_progress(&app, "sql", "กำลังเตรียมข้อมูล...", 0, 3);

    // 1. Get all configs
    let (
        sql_text,
        excel_source,
        field_mappings,
        comp_diff,
        sheet_configs,
        sheet_joins,
        column_configs,
    ) = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;

        let sql_text: String = conn
            .query_row(
                "SELECT sql_text FROM sql_config WHERE claim_item_id = ?1",
                rusqlite::params![claim_item_id],
                |row| row.get(0),
            )
            .map_err(|_| "ไม่พบการตั้งค่า SQL สำหรับรายการนี้".to_string())?;

        let excel_source = conn
            .query_row(
                "SELECT id, source_type, source_path FROM excel_source_config WHERE claim_item_id = ?1",
                rusqlite::params![claim_item_id],
                |row| {
                    Ok(ExcelSourceConfig {
                        id: Some(row.get(0)?),
                        claim_item_id,
                        source_type: row.get(1)?,
                        source_path: row.get(2)?,
                    })
                },
            )
            .map_err(|_| "ไม่พบการตั้งค่า Excel สำหรับรายการนี้".to_string())?;

        let mut stmt = conn
            .prepare("SELECT id, claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order FROM field_mapping_config WHERE claim_item_id = ?1 ORDER BY sort_order")
            .map_err(|e| e.to_string())?;
        let field_mappings: Vec<FieldMappingConfig> = stmt
            .query_map(rusqlite::params![claim_item_id], |row| {
                Ok(FieldMappingConfig {
                    id: Some(row.get(0)?),
                    claim_item_id: row.get(1)?,
                    hosxp_column: row.get(2)?,
                    excel_sheet_name: row.get(3)?,
                    excel_column: row.get(4)?,
                    sort_order: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let comp_diff: Option<CompensationDiffConfig> = conn
            .query_row(
                "SELECT id, claim_item_id, excel_sheet_name, excel_column, hosxp_column FROM compensation_diff_config WHERE claim_item_id = ?1",
                rusqlite::params![claim_item_id],
                |row| {
                    Ok(CompensationDiffConfig {
                        id: Some(row.get(0)?),
                        claim_item_id: row.get(1)?,
                        excel_sheet_name: row.get(2)?,
                        excel_column: row.get(3)?,
                        hosxp_column: row.get(4)?,
                    })
                },
            )
            .ok();

        let source_id = excel_source.id.unwrap();
        let mut stmt2 = conn
            .prepare("SELECT id, excel_source_id, sheet_name, header_row FROM excel_sheet_config WHERE excel_source_id = ?1")
            .map_err(|e| e.to_string())?;
        let sheet_configs: Vec<ExcelSheetConfig> = stmt2
            .query_map(rusqlite::params![source_id], |row| {
                Ok(ExcelSheetConfig {
                    id: Some(row.get(0)?),
                    excel_source_id: row.get(1)?,
                    sheet_name: row.get(2)?,
                    header_row: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut stmt3 = conn
            .prepare("SELECT id, claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column FROM sheet_join_config WHERE claim_item_id = ?1")
            .map_err(|e| e.to_string())?;
        let sheet_joins: Vec<SheetJoinConfig> = stmt3
            .query_map(rusqlite::params![claim_item_id], |row| {
                Ok(SheetJoinConfig {
                    id: Some(row.get(0)?),
                    claim_item_id: row.get(1)?,
                    left_sheet_config_id: row.get(2)?,
                    left_column: row.get(3)?,
                    right_sheet_config_id: row.get(4)?,
                    right_column: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        // Get column configs for selected columns
        let mut column_configs: Vec<(i64, ExcelColumnConfig)> = Vec::new();
        for sc in &sheet_configs {
            let sc_id = sc.id.unwrap();
            let mut stmt4 = conn
                .prepare("SELECT id, sheet_config_id, column_name, display_name FROM excel_column_config WHERE sheet_config_id = ?1")
                .map_err(|e| e.to_string())?;
            let cols: Vec<ExcelColumnConfig> = stmt4
                .query_map(rusqlite::params![sc_id], |row| {
                    Ok(ExcelColumnConfig {
                        id: Some(row.get(0)?),
                        sheet_config_id: row.get(1)?,
                        column_name: row.get(2)?,
                        display_name: row.get(3)?,
                    })
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            for c in cols {
                column_configs.push((sc_id, c));
            }
        }

        (
            sql_text,
            excel_source,
            field_mappings,
            comp_diff,
            sheet_configs,
            sheet_joins,
            column_configs,
        )
    };

    // 2. Query HOSxP
    let conn_config = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        load_connection_config(&conn)?
    };

    use mysql_async::prelude::*;

    let pool = mysql_async::Pool::new(build_mysql_opts(&conn_config));
    emit_progress(&app, "sql", "กำลังดึงข้อมูลจาก HOSxP...", 0, 3);

    let mut mysql_conn = pool
        .get_conn()
        .await
        .map_err(|e| format!("เชื่อมต่อฐานข้อมูล HOSxP ล้มเหลว: {}", e))?;

    // Replace date placeholders - look for BETWEEN 'date1' AND 'date2' pattern
    let date_re = Regex::new(r"BETWEEN\s+'(\d{4}-\d{2}-\d{2})'\s+AND\s+'(\d{4}-\d{2}-\d{2})'")
        .map_err(|e| e.to_string())?;
    let final_sql = if date_re.is_match(&sql_text) {
        date_re
            .replace(
                &sql_text,
                format!("BETWEEN '{}' AND '{}'", date_from, date_to).as_str(),
            )
            .to_string()
    } else {
        sql_text.clone()
    };

    let hosxp_rows: Vec<mysql_async::Row> = mysql_conn
        .query(&final_sql)
        .await
        .map_err(|e| format!("ดึงข้อมูลจาก HOSxP ล้มเหลว: {}", e))?;

    let mut hosxp_data: Vec<Map<String, Value>> = Vec::new();
    let mut hosxp_columns: Vec<String> = Vec::new();

    for (idx, row) in hosxp_rows.iter().enumerate() {
        let mut map = Map::new();
        {
            let columns = row.columns_ref();
            if idx == 0 {
                hosxp_columns = columns
                    .iter()
                    .map(|c: &mysql_async::Column| c.name_str().to_string())
                    .collect();
            }
            for (i, col) in columns.iter().enumerate() {
                let col_name: String = col.name_str().to_string();
                let val: Value = match row.as_ref(i) {
                    Some(mysql_async::Value::NULL) => Value::Null,
                    Some(mysql_async::Value::Bytes(b)) => Value::String(decode_mysql_bytes(b)),
                    Some(mysql_async::Value::Int(n)) => json!(*n),
                    Some(mysql_async::Value::UInt(n)) => json!(*n),
                    Some(mysql_async::Value::Float(f)) => {
                        if f.is_finite() && *f == f.floor() && f.abs() < 1e15_f32 {
                            json!(*f as i64)
                        } else {
                            json!(*f)
                        }
                    }
                    Some(mysql_async::Value::Double(f)) => {
                        if f.is_finite() && *f == f.floor() && f.abs() < 1e15_f64 {
                            json!(*f as i64)
                        } else {
                            json!(*f)
                        }
                    }
                    Some(mysql_async::Value::Date(y, m, d, h, mi, s, _us)) => {
                        if *h == 0 && *mi == 0 && *s == 0 {
                            Value::String(format!("{:04}-{:02}-{:02}", y, m, d))
                        } else {
                            Value::String(format!(
                                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                                y, m, d, h, mi, s
                            ))
                        }
                    }
                    Some(mysql_async::Value::Time(neg, d, h, m, s, _us)) => {
                        let sign = if *neg { "-" } else { "" };
                        Value::String(format!("{}{} {:02}:{:02}:{:02}", sign, d, h, m, s))
                    }
                    _ => Value::Null,
                };
                map.insert(col_name, val);
            }
        }
        hosxp_data.push(map);
    }

    drop(mysql_conn);
    pool.disconnect().await.map_err(|e| e.to_string())?;

    if hosxp_data.is_empty() {
        return Err("ไม่มีข้อมูลจาก HOSxP (0 แถว) — ลองตรวจสอบ SQL และช่วงวันที่".to_string());
    }

    emit_progress(&app, "excel", "กำลังอ่านไฟล์ Excel...", 1, 3);

    // 3. Load Excel data using column-letter based parsing
    let mut all_excel_data: HashMap<String, Vec<Map<String, Value>>> = HashMap::new();

    // Build per-sheet info: (sheet_name -> (column_letters, start_row))
    let mut sheet_parse_params: HashMap<String, (Vec<String>, usize)> = HashMap::new();
    // Collect diagnostic info for columns_used
    let mut columns_used_diag: Vec<String> = Vec::new();

    for sc in &sheet_configs {
        let letters: Vec<String> = column_configs
            .iter()
            .filter(|(sc_id, _)| *sc_id == sc.id.unwrap_or(-1))
            .map(|(_, col)| col.column_name.to_uppercase())
            .collect();
        for letter in &letters {
            columns_used_diag.push(format!("{}::{}", sc.sheet_name, letter));
        }
        // header_row in DB now stores data_start_row directly (1-based).
        // Frontend saves the row number where actual data begins.
        // If header_row <= 0, default to starting from row 1.
        let start_row = if sc.header_row > 0 {
            sc.header_row as usize
        } else {
            1
        };
        if !letters.is_empty() {
            sheet_parse_params.insert(sc.sheet_name.clone(), (letters, start_row));
        }
    }

    // Ensure join key columns are included in parse params even if the user did not
    // select them as display columns.  The left_column must be readable from the
    // left sheet (so we can extract the join key value after a primary match), and
    // the right_column must be readable from the right sheet (so we can build the
    // join lookup index).
    for join in &sheet_joins {
        if let Some(left_sc) = sheet_configs
            .iter()
            .find(|s| s.id == Some(join.left_sheet_config_id))
        {
            let left_col = join.left_column.to_uppercase();
            if let Some((letters, _)) = sheet_parse_params.get_mut(&left_sc.sheet_name) {
                if !letters.contains(&left_col) {
                    letters.push(left_col);
                }
            }
        }
        if let Some(right_sc) = sheet_configs
            .iter()
            .find(|s| s.id == Some(join.right_sheet_config_id))
        {
            let right_col = join.right_column.to_uppercase();
            let start_row = if right_sc.header_row > 0 {
                right_sc.header_row as usize
            } else {
                1
            };
            let entry = sheet_parse_params
                .entry(right_sc.sheet_name.clone())
                .or_insert_with(|| (Vec::new(), start_row));
            if !entry.0.contains(&right_col) {
                entry.0.push(right_col);
            }
        }
    }

    let mut sheets_loaded_diag: Vec<String> = Vec::new();

    if excel_source.source_type == "folder" {
        let dir = std::fs::read_dir(&excel_source.source_path)
            .map_err(|e| format!("Cannot read folder: {}", e))?;
        let mut entries: Vec<_> = dir
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|x| {
                        let lo = x.to_string_lossy().to_lowercase();
                        lo == "xlsx" || lo == "xls"
                    })
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        });
        entries.reverse();
        for entry in entries {
            let fp = entry.path();
            let fp_str = fp.to_string_lossy().to_string();
            for (sheet_name, (letters, start_row)) in &sheet_parse_params {
                if let Ok(rows) =
                    parse_excel_file_by_columns(&fp_str, sheet_name, letters, *start_row)
                {
                    if !rows.is_empty() {
                        if !sheets_loaded_diag.contains(sheet_name) {
                            sheets_loaded_diag.push(sheet_name.clone());
                        }
                        all_excel_data
                            .entry(sheet_name.clone())
                            .or_insert_with(Vec::new)
                            .extend(rows);
                    }
                }
            }
        }
    } else {
        for (sheet_name, (letters, start_row)) in &sheet_parse_params {
            match parse_excel_file_by_columns(
                &excel_source.source_path,
                sheet_name,
                letters,
                *start_row,
            ) {
                Ok(rows) => {
                    if !sheets_loaded_diag.contains(sheet_name) {
                        sheets_loaded_diag.push(sheet_name.clone());
                    }
                    all_excel_data.insert(sheet_name.clone(), rows);
                }
                Err(e) => {
                    return Err(format!(
                        "ไม่พบคอลัมน์ที่เลือกใน Excel sheet '{}': {}",
                        sheet_name, e
                    ));
                }
            }
        }
    }

    let excel_total_rows: usize = all_excel_data.values().map(|v| v.len()).sum();
    if excel_total_rows == 0 {
        return Err("ไม่มีข้อมูลจาก Excel (0 แถว) — ตรวจสอบ path และ sheet/column ที่เลือก".to_string());
    }

    // ════════════════════════════════════════════════════════════════════════
    // 4. Build per-sheet indexes
    //
    // Design:
    //   • Every sheet keeps its data separate in all_excel_data[sheet_name].
    //     Rows are plain maps: key = column letter (e.g. "C"), value = string.
    //   • For matching we build one AHashMap index PER SHEET, keyed on the
    //     coerced value of that sheet's field_mapping excel_column(s).
    //   • At reconcile time we look up each sheet independently and pull the
    //     display columns straight from that sheet's matched row.
    //   • If a sheet is missing from a file (folder mode) or has no data, we
    //     simply emit empty strings for its display columns — no error.
    // ════════════════════════════════════════════════════════════════════════

    // Per-sheet index: sheet_name → { index: composite_key→row_indices, rows }
    struct SheetIndex {
        rows: Vec<Map<String, Value>>,
        // composite_key (only this sheet's mapping columns) → row indices
        index: AHashMap<String, Vec<usize>>,
        // source file name is embedded in each row as __source_file__ (set during parse)
    }
    let mut sheet_indexes: HashMap<String, SheetIndex> = HashMap::new();

    for sc in &sheet_configs {
        // Check if this sheet has any field_mapping entries (needed for matching)
        let has_mapping = field_mappings
            .iter()
            .any(|m| m.excel_sheet_name == sc.sheet_name);
        if !has_mapping {
            // Sheet has no mapping key — still load its rows for display columns,
            // but we cannot build a match index. Store with empty index.
            if let Some(rows) = all_excel_data.get(&sc.sheet_name) {
                sheet_indexes.insert(
                    sc.sheet_name.clone(),
                    SheetIndex {
                        rows: rows.clone(),
                        index: AHashMap::new(),
                    },
                );
            }
            continue;
        }

        if let Some(rows) = all_excel_data.get(&sc.sheet_name) {
            let mut idx: AHashMap<String, Vec<usize>> = AHashMap::with_capacity(rows.len());
            for (i, row) in rows.iter().enumerate() {
                if let Some(key) = build_excel_key_for_sheet(row, &field_mappings, &sc.sheet_name) {
                    idx.entry(key).or_default().push(i);
                }
            }
            sheet_indexes.insert(
                sc.sheet_name.clone(),
                SheetIndex {
                    rows: rows.clone(),
                    index: idx,
                },
            );
        }
        // If the sheet is missing from all_excel_data (e.g. that file has no such sheet)
        // we simply don't insert — lookups will return empty strings gracefully.
    }

    // ── 4b. Build Join Indexes ────────────────────────────────────────────────────
    // Resolve each SheetJoinConfig to concrete sheet names, then build a lookup
    // index for every right-sheet keyed on its right_column value.
    //
    // join_infos[i]  = (left_sheet_name, left_column, right_sheet_name, right_column)
    // join_indexes[i] = AHashMap< "right_column_value\x00source_file" → Vec<row_indices> >
    //                   (parallel to join_infos — same index i → same join rule)
    //                   The composite key scopes every lookup to the SAME source file,
    //                   preventing cross-file data leakage in folder mode.
    let join_infos: Vec<(String, String, String, String)> = sheet_joins
        .iter()
        .filter_map(|j| {
            let left_name = sheet_configs
                .iter()
                .find(|s| s.id == Some(j.left_sheet_config_id))
                .map(|s| s.sheet_name.clone())?;
            let right_name = sheet_configs
                .iter()
                .find(|s| s.id == Some(j.right_sheet_config_id))
                .map(|s| s.sheet_name.clone())?;
            Some((
                left_name,
                j.left_column.to_uppercase(),
                right_name,
                j.right_column.to_uppercase(),
            ))
        })
        .collect();

    let join_indexes: Vec<AHashMap<String, Vec<usize>>> = join_infos
        .iter()
        .map(|(_, _, right_sheet, right_col)| {
            let mut idx: AHashMap<String, Vec<usize>> = AHashMap::new();
            if let Some(sh_idx) = sheet_indexes.get(right_sheet.as_str()) {
                idx = AHashMap::with_capacity(sh_idx.rows.len());
                for (i, row) in sh_idx.rows.iter().enumerate() {
                    let val = row
                        .get(right_col.as_str())
                        .map(|v| match v {
                            Value::String(s) => fast_coerce_single(s.as_str()),
                            Value::Number(n) => fast_coerce_single(&n.to_string()),
                            _ => String::new(),
                        })
                        .unwrap_or_default();
                    if !val.is_empty() {
                        // Include source file in the composite key so that join
                        // lookups are always scoped to the same file.
                        let source_file = row
                            .get("__source_file__")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let composite = format!("{}\x00{}", val, source_file);
                        idx.entry(composite).or_default().push(i);
                    }
                }
            }
            idx
        })
        .collect();

    // 5. Build excel columns list
    // Ordering: mapping-sheet columns FIRST (sheets referenced in field_mapping),
    //           join-only sheet columns SECOND.
    // Header format: "[SheetName] DisplayName" so the user can identify which sheet
    // each column originates from.
    let mapping_sheet_names_set: std::collections::HashSet<&str> = field_mappings
        .iter()
        .map(|m| m.excel_sheet_name.as_str())
        .collect();

    let mut excel_columns: Vec<String> = Vec::new();
    let mut excel_col_sources: Vec<(String, String)> = Vec::new(); // (sheet_name, column_letter)
    let mut seen_col_keys: std::collections::HashSet<(i64, String)> =
        std::collections::HashSet::new();

    // Two passes: pass 0 → mapping sheets only, pass 1 → join-only sheets only.
    for pass in 0..2usize {
        for (sc_id, col_config) in &column_configs {
            let sc_name = sheet_configs
                .iter()
                .find(|s| s.id == Some(col_config.sheet_config_id))
                .map(|s| s.sheet_name.clone())
                .unwrap_or_default();

            let is_mapping_sheet = mapping_sheet_names_set.contains(sc_name.as_str());
            // In pass 0 skip join-only sheets; in pass 1 skip mapping sheets.
            if pass == 0 && !is_mapping_sheet {
                continue;
            }
            if pass == 1 && is_mapping_sheet {
                continue;
            }

            let base_display = if col_config.display_name.is_empty() {
                col_config.column_name.clone()
            } else {
                col_config.display_name.clone()
            };
            // Prefix with sheet name so the user can tell which sheet each column
            // comes from at a glance.
            let display = format!("[{}] {}", sc_name, base_display);

            // Skip columns used as the matching key (field_mapping columns)
            let is_mapped = field_mappings
                .iter()
                .any(|m| m.excel_column == col_config.column_name && m.excel_sheet_name == sc_name);
            if !is_mapped {
                let col_key = (*sc_id, col_config.column_name.to_uppercase());
                if !seen_col_keys.contains(&col_key) {
                    seen_col_keys.insert(col_key);
                    excel_columns.push(display);
                    excel_col_sources.push((sc_name, col_config.column_name.to_uppercase()));
                }
            }
        }
    }

    // Optionally append "File Name" column (sentinel: sheet_name = "", letter = "__source_file__")
    if show_filename {
        excel_columns.push("File Name".to_string());
        excel_col_sources.push((String::new(), "__source_file__".to_string()));
    }

    // ── 4c. Detect the "REP NO." column for latest-row selection ─────────────
    // When folder mode contains the same visit/drug in more than one eClaim
    // file, the same HOSxP key matches every file. The candidate with the
    // highest REP NO. (the newest claim) must win.
    let rep_column: Option<(String, String)> = column_configs.iter().find_map(|(sc_id, col)| {
        let sheet = sheet_configs
            .iter()
            .find(|s| s.id == Some(*sc_id))?
            .sheet_name
            .clone();
        let label = format!("{} {}", col.display_name, col.column_name).to_lowercase();
        if label.contains("rep") && label.contains("no") {
            Some((sheet, col.column_name.to_uppercase()))
        } else {
            None
        }
    });

    // source_file → highest REP NO. found in that file
    let mut file_rep: HashMap<String, f64> = HashMap::new();
    if let Some((rep_sheet, rep_letter)) = &rep_column {
        if let Some(rows) = all_excel_data.get(rep_sheet.as_str()) {
            for row in rows {
                let source_file = row
                    .get("__source_file__")
                    .map(json_value_text)
                    .unwrap_or_default();
                if source_file.is_empty() {
                    continue;
                }
                if let Some(rep) = row
                    .get(rep_letter.as_str())
                    .map(json_value_text)
                    .and_then(|s| parse_number(&s))
                {
                    let entry = file_rep.entry(source_file).or_insert(rep);
                    if rep > *entry {
                        *entry = rep;
                    }
                }
            }
        }
    }

    let hosxp_total = hosxp_data.len();
    emit_progress(&app, "reconcile", "กำลังกระทบยอด...", 0, hosxp_total);

    // 6. Reconcile — parallel over HOSxP rows via Rayon
    //
    // Matching logic:
    //   • A HOSxP row is considered "found" when at least ONE sheet that has a
    //     field_mapping produces a match in that sheet's per-sheet index.
    //   • Display columns are looked up from the sheet they belong to.
    //   • If a sheet has no data (file missing that sheet) its columns show "".

    let cancel_flag = cancel.0.clone();
    let processed = Arc::new(AtomicUsize::new(0));
    let emit_interval = (hosxp_total / 100).max(10);

    // Each element is Some(row) on success or None when cancelled.
    let result_opts: Vec<Option<ReconcileResultRow>> = hosxp_data
        .par_iter()
        .map(|hosxp_row| -> Option<ReconcileResultRow> {
            if cancel_flag.load(Ordering::Relaxed) {
                return None;
            }
            let count = processed.fetch_add(1, Ordering::Relaxed);
            if count % emit_interval == 0 {
                emit_progress(&app, "reconcile", "กำลังกระทบยอด...", count, hosxp_total);
            }

            // Try to match in each sheet that has a mapping.
            // We use the FIRST sheet that has a match as the "primary" matched sheet
            // for the found/not-found flag and for the __source_file__ value.
            // All sheets' display columns are always looked up independently.

            // Build per-sheet hosxp keys once
            let mut sheet_matched_row: HashMap<String, Option<&Map<String, Value>>> =
                HashMap::new();
            let mut found = false;
            let mut source_file = String::new();

            for sc in &sheet_configs {
                let has_mapping = field_mappings
                    .iter()
                    .any(|m| m.excel_sheet_name == sc.sheet_name);
                if !has_mapping {
                    sheet_matched_row.insert(sc.sheet_name.clone(), None);
                    continue;
                }
                if let Some(sh_idx) = sheet_indexes.get(&sc.sheet_name) {
                    let hosxp_key =
                        build_hosxp_key_for_sheet(hosxp_row, &field_mappings, &sc.sheet_name);
                    let matched = sh_idx
                        .index
                        .get(&hosxp_key)
                        .and_then(|idxs| {
                            pick_latest_rep_row(
                                idxs,
                                &sh_idx.rows,
                                &sc.sheet_name,
                                &rep_column,
                                &file_rep,
                            )
                        });
                    if matched.is_some() {
                        found = true;
                        if source_file.is_empty() {
                            source_file = matched
                                .and_then(|r| r.get("__source_file__"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                        }
                    }
                    sheet_matched_row.insert(sc.sheet_name.clone(), matched);
                } else {
                    sheet_matched_row.insert(sc.sheet_name.clone(), None);
                }
            }

            // ── Process Sheet Joins ───────────────────────────────────────────────────
            // For every configured join: if the left sheet produced a primary match,
            // extract the join-key value from the matched left-sheet row (left_column),
            // then look it up in the right sheet's pre-built join index and store the
            // result in sheet_matched_row so that display-column extraction below works
            // exactly the same way as for directly-mapped sheets.
            for ((left_sheet, left_col, right_sheet, _right_col), right_idx) in
                join_infos.iter().zip(join_indexes.iter())
            {
                let left_row_opt = sheet_matched_row
                    .get(left_sheet.as_str())
                    .and_then(|mr| *mr);

                if let Some(left_row) = left_row_opt {
                    // Extract the join key from the matched left-sheet row.
                    let join_key = left_row
                        .get(left_col.as_str())
                        .map(|v| match v {
                            Value::String(s) => fast_coerce_single(s.as_str()),
                            Value::Number(n) => fast_coerce_single(&n.to_string()),
                            _ => String::new(),
                        })
                        .unwrap_or_default();

                    // The join must stay within the same source file: use the
                    // same composite key format used when building join_indexes.
                    let left_source_file = left_row
                        .get("__source_file__")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let composite_key = format!("{}\x00{}", join_key, left_source_file);

                    if !join_key.is_empty() {
                        if let Some(right_sh_idx) = sheet_indexes.get(right_sheet.as_str()) {
                            let matched = right_idx
                                .get(&composite_key)
                                .and_then(|idxs| {
                                    pick_latest_rep_row(
                                        idxs,
                                        &right_sh_idx.rows,
                                        right_sheet.as_str(),
                                        &rep_column,
                                        &file_rep,
                                    )
                                });
                            sheet_matched_row.insert(right_sheet.clone(), matched);
                            // Propagate source file name from join result when not yet known.
                            if source_file.is_empty() {
                                if let Some(r) = matched {
                                    source_file = r
                                        .get("__source_file__")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                }
                            }
                        }
                    }
                }
            }

            // Build excel_data: look up each display column from its own sheet
            let mut excel_data = Map::new();
            for (col_display, (src_sheet, src_letter)) in
                excel_columns.iter().zip(excel_col_sources.iter())
            {
                let val = if src_sheet.is_empty() && src_letter == "__source_file__" {
                    // File Name sentinel
                    Value::String(source_file.clone())
                } else if let Some(maybe_row) = sheet_matched_row.get(src_sheet.as_str()) {
                    maybe_row
                        .and_then(|r| r.get(src_letter.as_str()))
                        .cloned()
                        .unwrap_or(Value::String(String::new()))
                } else {
                    Value::String(String::new())
                };
                excel_data.insert(col_display.clone(), val);
            }

            // Compensation diff — look up from its configured sheet
            let compensation_diff = if found {
                if let Some(ref diff_config) = comp_diff {
                    let excel_val = sheet_matched_row
                        .get(&diff_config.excel_sheet_name)
                        .and_then(|mr| *mr)
                        .and_then(|r| r.get(&diff_config.excel_column))
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            _ => String::new(),
                        })
                        .unwrap_or_default();

                    let hosxp_val = hosxp_row
                        .get(&diff_config.hosxp_column)
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            _ => String::new(),
                        })
                        .unwrap_or_default();

                    match (parse_number(&excel_val), parse_number(&hosxp_val)) {
                        (Some(e), Some(h)) => Some(e - h),
                        _ => None,
                    }
                } else {
                    None
                }
            } else {
                None
            };

            Some(ReconcileResultRow {
                hosxp_data: hosxp_row.clone(),
                excel_data,
                found: if found {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                },
                warning: None,
                compensation_diff,
            })
        })
        .collect();

    // If any element is None the user cancelled (or a panic occurred)
    let was_cancelled = result_opts.iter().any(|r| r.is_none());
    if was_cancelled {
        return Err("ยกเลิกการประมวลผลโดยผู้ใช้".to_string());
    }

    let rows: Vec<ReconcileResultRow> = result_opts.into_iter().flatten().collect();
    let matched_count = rows.iter().filter(|r| r.found == "Yes").count();
    let unmatched_count = rows.iter().filter(|r| r.found == "No").count();
    let total = rows.len();

    emit_progress(&app, "done", "เสร็จสิ้น", total, total);

    Ok(ReconcileResult {
        hosxp_columns,
        excel_columns,
        total_rows: total,
        matched_count,
        unmatched_count,
        diagnostic: ReconcileDiagnostic {
            hosxp_row_count: hosxp_total,
            excel_row_count: excel_total_rows,
            sheets_loaded: sheets_loaded_diag,
            columns_used: columns_used_diag,
        },
        rows,
    })
}

// ═══════════════════════════════════════════
// Export Excel
// ═══════════════════════════════════════════

#[tauri::command]
pub fn export_result_excel(
    session: State<'_, SessionState>,
    result: ReconcileResult,
    save_path: String,
) -> Result<(), String> {
    session.require()?;
    use rust_xlsxwriter::*;

    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet
        .set_name("ผลลัพธ์กระทบยอด")
        .map_err(|e| e.to_string())?;

    // Header format
    let header_format = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x2F3E46))
        .set_font_color(Color::White)
        .set_border(FormatBorder::Thin);

    let yes_format = Format::new()
        .set_background_color(Color::RGB(0x8FD4C1))
        .set_border(FormatBorder::Thin);

    let no_format = Format::new()
        .set_background_color(Color::RGB(0xD94F3D))
        .set_font_color(Color::White)
        .set_border(FormatBorder::Thin);

    let cell_format = Format::new().set_border(FormatBorder::Thin);

    // Write headers
    let mut col: u16 = 0;

    for h_col in &result.hosxp_columns {
        worksheet
            .write_string_with_format(0, col, h_col, &header_format)
            .map_err(|e| e.to_string())?;
        col += 1;
    }
    for e_col in &result.excel_columns {
        worksheet
            .write_string_with_format(0, col, e_col, &header_format)
            .map_err(|e| e.to_string())?;
        col += 1;
    }
    worksheet
        .write_string_with_format(0, col, "พบข้อมูล", &header_format)
        .map_err(|e| e.to_string())?;
    col += 1;
    worksheet
        .write_string_with_format(0, col, "ส่วนต่างการชดเชย", &header_format)
        .map_err(|e| e.to_string())?;

    // Write data
    for (row_idx, row) in result.rows.iter().enumerate() {
        let r = (row_idx + 1) as u32;
        let mut c: u16 = 0;

        for h_col in &result.hosxp_columns {
            let val = row.hosxp_data.get(h_col).unwrap_or(&Value::Null);
            write_cell(worksheet, r, c, val, &cell_format).map_err(|e| e.to_string())?;
            c += 1;
        }

        for e_col in &result.excel_columns {
            let val = row.excel_data.get(e_col).unwrap_or(&Value::Null);
            write_cell(worksheet, r, c, val, &cell_format).map_err(|e| e.to_string())?;
            c += 1;
        }

        let found_format = if row.found == "Yes" {
            &yes_format
        } else {
            &no_format
        };
        worksheet
            .write_string_with_format(r, c, &row.found, found_format)
            .map_err(|e| e.to_string())?;
        c += 1;

        if let Some(diff) = row.compensation_diff {
            worksheet
                .write_number_with_format(r, c, diff, &cell_format)
                .map_err(|e| e.to_string())?;
        } else {
            worksheet
                .write_string_with_format(r, c, "", &cell_format)
                .map_err(|e| e.to_string())?;
        }
    }

    // Auto-fit columns
    for i in 0..col + 1 {
        worksheet
            .set_column_width(i, 15)
            .map_err(|e| e.to_string())?;
    }

    workbook
        .save(&save_path)
        .map_err(|e| format!("Cannot save Excel: {}", e))?;
    Ok(())
}

fn write_cell(
    worksheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    col: u16,
    val: &Value,
    format: &rust_xlsxwriter::Format,
) -> Result<(), String> {
    match val {
        Value::String(s) => {
            worksheet
                .write_string_with_format(row, col, s, format)
                .map_err(|e| e.to_string())?;
        }
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                worksheet
                    .write_number_with_format(row, col, f, format)
                    .map_err(|e| e.to_string())?;
            } else {
                worksheet
                    .write_string_with_format(row, col, n.to_string(), format)
                    .map_err(|e| e.to_string())?;
            }
        }
        Value::Null => {
            worksheet
                .write_string_with_format(row, col, "", format)
                .map_err(|e| e.to_string())?;
        }
        _ => {
            worksheet
                .write_string_with_format(row, col, val.to_string(), format)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ═══════════════════════════════════════════
// Config Import / Export
// ═══════════════════════════════════════════

#[tauri::command]
pub fn export_config(
    db: State<'_, AppDatabase>,
    claim_item_ids: Vec<i64>,
    save_path: String,
) -> Result<(), String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut items: Vec<ExportItem> = Vec::new();

    for item_id in &claim_item_ids {
        let item: ClaimItem = conn
            .query_row(
                "SELECT id, name, description FROM claim_item WHERE id = ?1",
                params![item_id],
                |row| {
                    Ok(ClaimItem {
                        id: Some(row.get(0)?),
                        name: row.get(1)?,
                        description: row.get(2)?,
                        created_at: None,
                        updated_at: None,
                    })
                },
            )
            .map_err(|e| format!("Item not found: {}", e))?;

        // SQL config
        let sql_config: Option<SqlConfigExport> = conn
            .query_row(
                "SELECT sql_text FROM sql_config WHERE claim_item_id = ?1",
                params![item_id],
                |row| {
                    Ok(SqlConfigExport {
                        sql_text: row.get(0)?,
                    })
                },
            )
            .ok();

        // Excel source
        let excel_source: Option<ExcelSourceExport> = conn
            .query_row(
                "SELECT source_type, source_path FROM excel_source_config WHERE claim_item_id = ?1",
                params![item_id],
                |row| {
                    Ok(ExcelSourceExport {
                        source_type: row.get(0)?,
                        source_path: row.get(1)?,
                    })
                },
            )
            .ok();

        // Sheet configs
        let source_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM excel_source_config WHERE claim_item_id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .ok();

        let mut sheet_configs: Vec<ExcelSheetExport> = Vec::new();
        let mut column_configs: Vec<ExcelColumnExport> = Vec::new();
        let mut join_configs: Vec<SheetJoinExport> = Vec::new();
        let mut sheet_id_to_name: HashMap<i64, String> = HashMap::new();

        if let Some(src_id) = source_id {
            let mut stmt = conn
                .prepare("SELECT id, sheet_name, header_row FROM excel_sheet_config WHERE excel_source_id = ?1")
                .map_err(|e| e.to_string())?;
            let sheets: Vec<(i64, String, i32)> = stmt
                .query_map(params![src_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;

            for (sid, sname, hrow) in &sheets {
                sheet_id_to_name.insert(*sid, sname.clone());
                sheet_configs.push(ExcelSheetExport {
                    sheet_name: sname.clone(),
                    header_row: *hrow,
                });

                let mut stmt2 = conn
                    .prepare("SELECT column_name, display_name FROM excel_column_config WHERE sheet_config_id = ?1")
                    .map_err(|e| e.to_string())?;
                let cols: Vec<(String, String)> = stmt2
                    .query_map(params![sid], |row| Ok((row.get(0)?, row.get(1)?)))
                    .map_err(|e| e.to_string())?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?;

                for (cn, dn) in cols {
                    column_configs.push(ExcelColumnExport {
                        sheet_name: sname.clone(),
                        column_name: cn,
                        display_name: dn,
                    });
                }
            }

            let mut stmt3 = conn
                .prepare("SELECT left_sheet_config_id, left_column, right_sheet_config_id, right_column FROM sheet_join_config WHERE claim_item_id = ?1")
                .map_err(|e| e.to_string())?;
            let joins: Vec<(i64, String, i64, String)> = stmt3
                .query_map(params![item_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;

            for (l_id, l_col, r_id, r_col) in joins {
                join_configs.push(SheetJoinExport {
                    left_sheet_name: sheet_id_to_name.get(&l_id).cloned().unwrap_or_default(),
                    left_column: l_col,
                    right_sheet_name: sheet_id_to_name.get(&r_id).cloned().unwrap_or_default(),
                    right_column: r_col,
                });
            }
        }

        // Field mappings
        let mut stmt4 = conn
            .prepare("SELECT hosxp_column, excel_sheet_name, excel_column, sort_order FROM field_mapping_config WHERE claim_item_id = ?1 ORDER BY sort_order")
            .map_err(|e| e.to_string())?;
        let field_mappings: Vec<FieldMappingExport> = stmt4
            .query_map(params![item_id], |row| {
                Ok(FieldMappingExport {
                    hosxp_column: row.get(0)?,
                    excel_sheet_name: row.get(1)?,
                    excel_column: row.get(2)?,
                    sort_order: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        // Compensation diff
        let comp_diff: Option<CompensationDiffExport> = conn
            .query_row(
                "SELECT excel_sheet_name, excel_column, hosxp_column FROM compensation_diff_config WHERE claim_item_id = ?1",
                params![item_id],
                |row| {
                    Ok(CompensationDiffExport {
                        excel_sheet_name: row.get(0)?,
                        excel_column: row.get(1)?,
                        hosxp_column: row.get(2)?,
                    })
                },
            )
            .ok();

        items.push(ExportItem {
            name: item.name,
            description: item.description,
            sql_config,
            excel_source_config: excel_source,
            excel_sheet_configs: sheet_configs,
            excel_column_configs: column_configs,
            sheet_join_configs: join_configs,
            field_mapping_configs: field_mappings,
            compensation_diff_config: comp_diff,
        });
    }

    let export_data = ExportData {
        schema_version: 1,
        exported_at: chrono::Local::now().to_rfc3339(),
        items,
    };

    let json = serde_json::to_string_pretty(&export_data).map_err(|e| e.to_string())?;
    std::fs::write(&save_path, json).map_err(|e| format!("Cannot save config: {}", e))?;
    Ok(())
}

#[tauri::command]
pub fn import_config(
    db: State<'_, AppDatabase>,
    file_path: String,
) -> Result<ImportSummary, String> {
    let content =
        std::fs::read_to_string(&file_path).map_err(|e| format!("Cannot read file: {}", e))?;
    let export_data: ExportData =
        serde_json::from_str(&content).map_err(|e| format!("Invalid JSON: {}", e))?;

    if export_data.schema_version != 1 {
        return Err(format!(
            "Unsupported schema version: {}",
            export_data.schema_version
        ));
    }

    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let mut imported = 0;
    let mut skipped: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for item in &export_data.items {
        // Check if name exists
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM claim_item WHERE name = ?1",
                params![item.name],
                |row| row.get(0),
            )
            .ok();

        if existing.is_some() {
            skipped.push(format!("{} (already exists)", item.name));
            continue;
        }

        // Insert claim item
        if let Err(e) = conn.execute(
            "INSERT INTO claim_item (name, description) VALUES (?1, ?2)",
            params![item.name, item.description],
        ) {
            errors.push(format!("{}: {}", item.name, e));
            continue;
        }
        let item_id = conn.last_insert_rowid();

        // SQL config
        if let Some(ref sql) = item.sql_config {
            conn.execute(
                "INSERT INTO sql_config (claim_item_id, sql_text) VALUES (?1, ?2)",
                params![item_id, sql.sql_text],
            )
            .ok();
        }

        // Excel source
        if let Some(ref excel) = item.excel_source_config {
            conn.execute(
                "INSERT INTO excel_source_config (claim_item_id, source_type, source_path) VALUES (?1, ?2, ?3)",
                params![item_id, excel.source_type, excel.source_path],
            )
            .ok();

            let source_id = conn.last_insert_rowid();
            let mut sheet_name_to_id: HashMap<String, i64> = HashMap::new();

            for sheet in &item.excel_sheet_configs {
                conn.execute(
                    "INSERT INTO excel_sheet_config (excel_source_id, sheet_name, header_row) VALUES (?1, ?2, ?3)",
                    params![source_id, sheet.sheet_name, sheet.header_row],
                )
                .ok();
                let sheet_id = conn.last_insert_rowid();
                sheet_name_to_id.insert(sheet.sheet_name.clone(), sheet_id);
            }

            for col in &item.excel_column_configs {
                if let Some(sheet_id) = sheet_name_to_id.get(&col.sheet_name) {
                    conn.execute(
                        "INSERT INTO excel_column_config (sheet_config_id, column_name, display_name) VALUES (?1, ?2, ?3)",
                        params![sheet_id, col.column_name, col.display_name],
                    )
                    .ok();
                }
            }

            for join in &item.sheet_join_configs {
                let left_id = sheet_name_to_id
                    .get(&join.left_sheet_name)
                    .copied()
                    .unwrap_or(0);
                let right_id = sheet_name_to_id
                    .get(&join.right_sheet_name)
                    .copied()
                    .unwrap_or(0);
                if left_id > 0 && right_id > 0 {
                    conn.execute(
                        "INSERT INTO sheet_join_config (claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![item_id, left_id, join.left_column, right_id, join.right_column],
                    )
                    .ok();
                }
            }
        }

        // Field mappings
        for (i, m) in item.field_mapping_configs.iter().enumerate() {
            conn.execute(
                "INSERT INTO field_mapping_config (claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![item_id, m.hosxp_column, m.excel_sheet_name, m.excel_column, i as i32],
            )
            .ok();
        }

        // Compensation diff
        if let Some(ref diff) = item.compensation_diff_config {
            conn.execute(
                "INSERT INTO compensation_diff_config (claim_item_id, excel_sheet_name, excel_column, hosxp_column) VALUES (?1, ?2, ?3, ?4)",
                params![item_id, diff.excel_sheet_name, diff.excel_column, diff.hosxp_column],
            )
            .ok();
        }

        imported += 1;
    }

    Ok(ImportSummary {
        imported_count: imported,
        skipped,
        errors,
    })
}

// ═══════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::FieldMappingConfig;

    #[test]
    fn pick_latest_rep_row_prefers_newest_file() {
        let mut old_row = Map::new();
        old_row.insert("__source_file__".into(), Value::String("old.xls".into()));
        let mut new_row = Map::new();
        new_row.insert("__source_file__".into(), Value::String("new.xls".into()));
        let rows = vec![old_row, new_row];

        let mut file_rep = std::collections::HashMap::new();
        file_rep.insert("old.xls".to_string(), 691100025.0_f64);
        file_rep.insert("new.xls".to_string(), 691100035.0_f64);

        let rep_col = Some(("Detail".to_string(), "A".to_string()));
        let picked =
            pick_latest_rep_row(&[0, 1], &rows, "Data Drug", &rep_col, &file_rep).unwrap();
        assert_eq!(
            picked.get("__source_file__").and_then(|v| v.as_str()),
            Some("new.xls")
        );
    }

    #[test]
    fn pick_latest_rep_row_keeps_first_when_no_rep_column() {
        let mut first = Map::new();
        first.insert("__source_file__".into(), Value::String("first.xls".into()));
        let mut second = Map::new();
        second.insert("__source_file__".into(), Value::String("second.xls".into()));
        let rows = vec![first, second];
        let file_rep = std::collections::HashMap::new();
        let picked = pick_latest_rep_row(&[0, 1], &rows, "Data Drug", &None, &file_rep).unwrap();
        assert_eq!(
            picked.get("__source_file__").and_then(|v| v.as_str()),
            Some("first.xls")
        );
    }

    /// Helper: try a few candidate paths for the test XLS file.
    fn find_test_xls() -> Option<String> {
        let candidates = [
            // when `cargo test` runs from claimtrack/src-tauri
            "../REP/eclaim_10794_OP_25690309_151032753.xls",
            // absolute path on the developer machine
            "/Users/achiraya/Desktop/claimtrack/REP/eclaim_10794_OP_25690309_151032753.xls",
            "/Users/achiraya/Desktop/HDClaim2.0.0 แผนไทย/REP/eclaim_10794_OP_25690309_151032753.xls",
        ];
        for p in &candidates {
            if std::path::Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
        None
    }

    /// Regression test: after the range-offset fix, parse_excel_file_by_columns
    /// must include the FIRST data row (ฟ้าทะลายโจร icode=1580004) which
    /// previously was silently skipped because Data Drug row 0 is empty and
    /// calamine clips the range to start at row 1, making the skip count
    /// land one row too far.
    #[test]
    fn test_data_drug_first_row_included() {
        let file_path = match find_test_xls() {
            Some(p) => p,
            None => {
                eprintln!("SKIP: test XLS not found — run from claimtrack/src-tauri");
                return;
            }
        };

        let letters = vec![
            "C".to_string(), // HN
            "E".to_string(), // visit_date
            "I".to_string(), // icode
            "T".to_string(), // ชดเชย สปสช.
        ];

        // header_row = 7 (data starts at sheet row 7, 1-based)
        let rows = parse_excel_file_by_columns(&file_path, "Data Drug", &letters, 7)
            .expect("parse_excel_file_by_columns failed");

        let icodes: Vec<String> = rows
            .iter()
            .filter_map(|r| r.get("I").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();

        assert!(
            icodes.contains(&"1580004".to_string()),
            "ฟ้าทะลายโจร (icode=1580004) is missing from parsed rows.\n\
             First 10 icodes seen: {:?}\n\
             This is the range-offset bug: row 0 of Data Drug is empty so \
             calamine starts the range at row 1, making skip land one row too far.",
            &icodes[..icodes.len().min(10)]
        );

        // The remaining four drugs for the same patient must also be present
        for (icode, name) in &[
            ("1620004", "ยาประคบ"),
            ("1650044", "ยาแก้ลมแก้เส้น"),
            ("1660007", "ยาไพล"),
            ("1660013", "ประสะมะแว้ง"),
        ] {
            assert!(
                icodes.contains(&icode.to_string()),
                "{} (icode={}) missing from parsed rows",
                name,
                icode
            );
        }
    }

    /// Verify that the composite matching key built from the Excel index matches
    /// the key that would be built from HosXP data for every drug in the patient
    /// group — including the formerly-missing first-row drug 1580004.
    #[test]
    fn test_matching_key_covers_all_drugs() {
        let file_path = match find_test_xls() {
            Some(p) => p,
            None => {
                eprintln!("SKIP: test XLS not found");
                return;
            }
        };

        let letters = vec![
            "C".to_string(),
            "E".to_string(),
            "I".to_string(),
            "T".to_string(),
        ];

        let rows = parse_excel_file_by_columns(&file_path, "Data Drug", &letters, 7)
            .expect("parse_excel_file_by_columns failed");

        // Replicate the field_mapping_config used in production
        let mappings = vec![
            FieldMappingConfig {
                id: None,
                claim_item_id: 1,
                hosxp_column: "hn".to_string(),
                excel_sheet_name: "Data Drug".to_string(),
                excel_column: "C".to_string(),
                sort_order: 0,
            },
            FieldMappingConfig {
                id: None,
                claim_item_id: 1,
                hosxp_column: "visit_date".to_string(),
                excel_sheet_name: "Data Drug".to_string(),
                excel_column: "E".to_string(),
                sort_order: 1,
            },
            FieldMappingConfig {
                id: None,
                claim_item_id: 1,
                hosxp_column: "icode".to_string(),
                excel_sheet_name: "Data Drug".to_string(),
                excel_column: "I".to_string(),
                sort_order: 2,
            },
        ];

        // Build the Excel index exactly as the reconcile engine does
        let mut index: ahash::AHashMap<String, Vec<usize>> =
            ahash::AHashMap::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            if let Some(key) = build_excel_key_for_sheet(row, &mappings, "Data Drug") {
                index.entry(key).or_default().push(i);
            }
        }

        // These are the HosXP values as they would arrive after decode_mysql_bytes
        // and JSON serialisation (visit_date from a MySQL DATE column → "2026-02-23").
        let expected: &[(&str, &str, &str, &str)] = &[
            ("5500572", "2026-02-23", "1580004", "ฟ้าทะลายโจร"),
            ("5500572", "2026-02-23", "1620004", "ยาประคบ"),
            ("5500572", "2026-02-23", "1650044", "ยาแก้ลมแก้เส้น"),
            ("5500572", "2026-02-23", "1660007", "ยาไพล"),
            ("5500572", "2026-02-23", "1660013", "ประสะมะแว้ง"),
        ];

        for (hn, date, icode, name) in expected {
            let lookup_key = format!(
                "{}\x00{}\x00{}",
                fast_coerce_single(hn),
                fast_coerce_single(date),
                fast_coerce_single(icode)
            );
            assert!(
                index.contains_key(&lookup_key),
                "Drug '{}' (icode={}) not found in Excel index.\n\
                 lookup_key = {:?}",
                name,
                icode,
                lookup_key
            );
        }
    }

    #[test]
    fn connection_password_is_encrypted_and_migrated() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE connection_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                host TEXT NOT NULL DEFAULT '',
                port INTEGER NOT NULL DEFAULT 3306,
                database_name TEXT NOT NULL DEFAULT '',
                username TEXT NOT NULL DEFAULT '',
                password_enc TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );
            INSERT INTO connection_config
                (id, host, port, database_name, username, password_enc)
                VALUES (1, '10.0.0.5', 3307, 'hos', 'root', 'plain-secret');
            ",
        )
        .unwrap();

        // First read: plaintext password is still usable and gets migrated.
        let config = load_connection_config(&conn).unwrap();
        assert_eq!(config.password, "plain-secret");
        assert!(config.has_saved_password);

        let stored: String = conn
            .query_row(
                "SELECT password_enc FROM connection_config WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(SettingCipher::is_encrypted(&stored));
        assert!(stored.starts_with("enc:v2:"));
        assert!(!stored.contains("plain-secret"));

        // Second read: decrypts the keychain envelope back to the same value.
        let config = load_connection_config(&conn).unwrap();
        assert_eq!(config.password, "plain-secret");
        assert_eq!(config.host, "10.0.0.5");
        assert_eq!(config.port, 3307);
    }

    #[test]
    fn duplicate_claim_item_copies_all_config() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE claim_item (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                description TEXT DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );
            CREATE TABLE sql_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                sql_text TEXT NOT NULL DEFAULT '',
                tested_at TEXT,
                test_result_preview TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );
            CREATE TABLE excel_source_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                source_type TEXT NOT NULL DEFAULT 'file',
                source_path TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );
            CREATE TABLE excel_sheet_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                excel_source_id INTEGER NOT NULL,
                sheet_name TEXT NOT NULL DEFAULT '',
                header_row INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE excel_column_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sheet_config_id INTEGER NOT NULL,
                column_name TEXT NOT NULL DEFAULT '',
                display_name TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE sheet_join_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                left_sheet_config_id INTEGER NOT NULL,
                left_column TEXT NOT NULL DEFAULT '',
                right_sheet_config_id INTEGER NOT NULL,
                right_column TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE field_mapping_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                hosxp_column TEXT NOT NULL DEFAULT '',
                excel_sheet_name TEXT NOT NULL DEFAULT '',
                excel_column TEXT NOT NULL DEFAULT '',
                sort_order INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE compensation_diff_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL UNIQUE,
                excel_sheet_name TEXT NOT NULL DEFAULT '',
                excel_column TEXT NOT NULL DEFAULT '',
                hosxp_column TEXT NOT NULL DEFAULT '',
                show_filename INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE sum_column_config (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                claim_item_id INTEGER NOT NULL,
                source_type TEXT NOT NULL DEFAULT 'hosxp',
                column_key TEXT NOT NULL DEFAULT '',
                alias TEXT NOT NULL DEFAULT '',
                sort_order INTEGER NOT NULL DEFAULT 0
            );
            ",
        )
        .unwrap();

        conn.execute(
            "INSERT INTO claim_item (id, name, description) VALUES (1, 'REP A', 'desc A')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sql_config (claim_item_id, sql_text, tested_at) VALUES (1, 'SELECT 1', '2026-01-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO excel_source_config (id, claim_item_id, source_type, source_path) VALUES (3, 1, 'folder', 'C:\\REP')",
            [],
        )
        .unwrap();
        conn.execute_batch(
            "
            INSERT INTO excel_sheet_config (id, excel_source_id, sheet_name, header_row)
                VALUES (10, 3, 'Data Drug', 7), (20, 3, 'Detail', 9);
            INSERT INTO excel_column_config (sheet_config_id, column_name, display_name)
                VALUES (10, 'C', 'HN'), (20, 'A', 'REP No.');
            INSERT INTO sheet_join_config
                (claim_item_id, left_sheet_config_id, left_column, right_sheet_config_id, right_column)
                VALUES (1, 10, 'C', 20, 'D');
            INSERT INTO field_mapping_config
                (claim_item_id, hosxp_column, excel_sheet_name, excel_column, sort_order)
                VALUES (1, 'hn', 'Data Drug', 'C', 0), (1, 'icode', 'Data Drug', 'I', 1);
            INSERT INTO compensation_diff_config
                (claim_item_id, excel_sheet_name, excel_column, hosxp_column, show_filename)
                VALUES (1, 'Data Drug', 'T', 'nhso_price', 1);
            INSERT INTO sum_column_config
                (claim_item_id, source_type, column_key, alias, sort_order)
                VALUES (1, 'hosxp', 'nhso_price', 'คาดหวังชดเชย', 0),
                       (1, 'excel', '[Data Drug] ชดเชยจาก สปสช.', 'ชดเชย', 1);
            ",
        )
        .unwrap();

        let created =
            duplicate_claim_item_impl(&mut conn, 1, "REP A (copy)".to_string(), String::new())
                .expect("duplicate failed");

        let new_id = created.id.unwrap();
        assert_ne!(new_id, 1);
        assert_eq!(created.name, "REP A (copy)");
        assert_eq!(created.description, "คัดลอกจาก REP A");

        let count = |sql: &str, id: i64| -> i64 {
            conn.query_row(sql, params![id], |row| row.get(0)).unwrap()
        };
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM sql_config WHERE claim_item_id = ?1",
                new_id
            ),
            1
        );
        let new_source_id: i64 = conn
            .query_row(
                "SELECT id FROM excel_source_config WHERE claim_item_id = ?1",
                params![new_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM excel_sheet_config WHERE excel_source_id = ?1",
                new_source_id
            ),
            2
        );
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM excel_column_config
                 WHERE sheet_config_id IN (SELECT id FROM excel_sheet_config WHERE excel_source_id = ?1)",
                new_source_id
            ),
            2
        );
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM sheet_join_config WHERE claim_item_id = ?1",
                new_id
            ),
            1
        );
        // Join must point to the copied sheets, not the original ones.
        let join_ids: (i64, i64) = conn
            .query_row(
                "SELECT left_sheet_config_id, right_sheet_config_id
                 FROM sheet_join_config WHERE claim_item_id = ?1",
                params![new_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(join_ids.0 > 20 && join_ids.1 > 20);
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM field_mapping_config WHERE claim_item_id = ?1",
                new_id
            ),
            2
        );
        let (diff_sheet, show_filename): (String, i64) = conn
            .query_row(
                "SELECT excel_sheet_name, show_filename FROM compensation_diff_config
                 WHERE claim_item_id = ?1",
                params![new_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(diff_sheet, "Data Drug");
        assert_eq!(show_filename, 1);
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM sum_column_config WHERE claim_item_id = ?1",
                new_id
            ),
            2
        );

        // Original data must remain untouched.
        let original_sheets: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM excel_sheet_config WHERE excel_source_id = 3",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(original_sheets, 2);
    }

    #[test]
    fn duplicate_claim_item_rejects_duplicate_name() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE claim_item (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                description TEXT DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
            );
            CREATE TABLE sql_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, sql_text TEXT);
            CREATE TABLE excel_source_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, source_type TEXT, source_path TEXT);
            CREATE TABLE excel_sheet_config (id INTEGER PRIMARY KEY, excel_source_id INTEGER, sheet_name TEXT, header_row INTEGER);
            CREATE TABLE excel_column_config (id INTEGER PRIMARY KEY, sheet_config_id INTEGER, column_name TEXT, display_name TEXT);
            CREATE TABLE sheet_join_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, left_sheet_config_id INTEGER, left_column TEXT, right_sheet_config_id INTEGER, right_column TEXT);
            CREATE TABLE field_mapping_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, hosxp_column TEXT, excel_sheet_name TEXT, excel_column TEXT, sort_order INTEGER);
            CREATE TABLE compensation_diff_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, excel_sheet_name TEXT, excel_column TEXT, hosxp_column TEXT);
            CREATE TABLE sum_column_config (id INTEGER PRIMARY KEY, claim_item_id INTEGER, source_type TEXT, column_key TEXT, alias TEXT, sort_order INTEGER);
            INSERT INTO claim_item (id, name, description) VALUES (1, 'REP A', '');
            ",
        )
        .unwrap();

        let err = duplicate_claim_item_impl(&mut conn, 1, "REP A".to_string(), String::new())
            .unwrap_err();
        assert!(err.contains("มีอยู่แล้ว"), "unexpected error: {}", err);
    }
}
