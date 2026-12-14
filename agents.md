# ClaimTrack — agents.md

> **Design reference:** ดู `design.md` สำหรับ UI component, color system, typography และ layout ทั้งหมด

---

## 1. Project Overview

**ClaimTrack** คือ Desktop application สำหรับกระทบยอดข้อมูลทางการเงิน (Financial Reconciliation) ระหว่างข้อมูลจากฐานข้อมูล HOSxP และไฟล์ Excel โดยทุก logic การกระทบยอดขึ้นอยู่กับการตั้งค่าของผู้ใช้ทั้งหมด ไม่มี hardcode ใด ๆ

**Stack:**
- **Frontend + Shell:** Tauri 2.5 (Rust) + Vue 3.5 (TypeScript) + Vite
- **Icons:** lucide-vue-next
- **Local Storage:** SQLite (via Tauri plugin หรือ rusqlite)
- **Excel parsing:** คาดการณ์ใช้ `calamine` (Rust crate) ฝั่ง Tauri command
- **DB Connection:** MySQL/MariaDB (HOSxP) via Rust crate `mysql_async`
- **Encryption:** `encryptman-keyring` (AES-256-GCM + OS keychain) สำหรับรหัสผ่าน connection
- **Authentication:** บัญชี `officer` ของ HOSxP ตรวจด้วย MD5 (`md-5` crate)

---

## 2. Architecture Overview

```
┌─────────────────────────────────────┐
│          Vue 3.5 Frontend           │
│  (Pages, Components, Composables)   │
└──────────────┬──────────────────────┘
               │ Tauri invoke()
┌──────────────▼──────────────────────┐
│          Tauri Commands (Rust)      │
│  - db_connect / db_query            │
│  - excel_parse / excel_join         │
│  - reconcile                        │
│  - config CRUD (SQLite)             │
│  - export_excel                     │
│  - import_config / export_config    │
└──────────────┬──────────────────────┘
               │
   ┌───────────┼───────────┐
   ▼           ▼           ▼
HOSxP DB    SQLite      Excel files
(MySQL)   (local cfg)  (file/folder)
```

---

## 3. Data Model (SQLite)

### 3.1 `connection_config`
เก็บการตั้งค่าการเชื่อมต่อ HOSxP (1 row เท่านั้น ตั้งค่าครั้งเดียว ไม่ export ออกไปพร้อม config รายการ)

| column | type | note |
|---|---|---|
| id | INTEGER PK | always 1 |
| host | TEXT | |
| port | INTEGER | default 3306 |
| database_name | TEXT | |
| username | TEXT | |
| password_enc | TEXT | เข้ารหัสด้วย AES-256-GCM ผ่าน OS keychain (`enc:v2:`); ไม่ส่งค่ากลับไปยัง webview |
| updated_at | DATETIME | |

> **การเข้ารหัสรหัสผ่าน:** ใช้ `encryptman-keyring` เก็บ master key ใน OS keychain
> (Windows Credential Manager / macOS Keychain / Secret Service) ด้วย service
> `com.achiraya.claimtrack` และ target `hosxp-settings-master-key` แยกจาก PayPerCase
> โดยสิ้นเชิง ค่าเดิมที่เป็น plaintext จะถูกเข้ารหัสและเขียนกลับอัตโนมัติเมื่ออ่านครั้งแรก
> (migration) และเมื่อผู้ใช้เว้นช่องรหัสผ่านว่างตอนบันทึก ระบบจะคงรหัสผ่านเดิมไว้

### 3.2 `claim_item`
รายการกระทบยอด 1 แถว = 1 รายการ

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| name | TEXT | ชื่อรายการ เช่น "REP. ยาสมุนไพร" |
| description | TEXT | nullable |
| created_at | DATETIME | |
| updated_at | DATETIME | |

### 3.3 `sql_config`
SQL Query ต่อ 1 รายการ (1 รายการ = 1 SQL)

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| claim_item_id | INTEGER FK | → claim_item.id |
| sql_text | TEXT | SQL ที่ผ่าน safety check แล้ว |
| tested_at | DATETIME | nullable; NULL = ยังไม่ผ่านการทดสอบ |
| test_result_preview | TEXT | JSON array ของ 5 แถวแรก |
| created_at | DATETIME | |

### 3.4 `excel_source_config`
การตั้งค่าแหล่งข้อมูล Excel ต่อ 1 รายการ

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| claim_item_id | INTEGER FK | → claim_item.id |
| source_type | TEXT | `"file"` หรือ `"folder"` |
| source_path | TEXT | absolute path |
| created_at | DATETIME | |

### 3.5 `excel_sheet_config`
Sheet ที่ใช้งานใน Excel source นั้น ๆ (หลาย sheet ต่อ 1 source)

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| excel_source_id | INTEGER FK | → excel_source_config.id |
| sheet_name | TEXT | ชื่อ sheet ใน Excel |
| header_row | INTEGER | row ที่เป็น header (default 1) |

### 3.6 `excel_column_config`
Column ที่เลือกแสดงผลจากแต่ละ sheet

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| sheet_config_id | INTEGER FK | → excel_sheet_config.id |
| column_name | TEXT | ชื่อ column ใน Excel (หลัง unmerge) |
| display_name | TEXT | ชื่อที่ต้องการแสดงใน result |

### 3.7 `sheet_join_config`
Join key ระหว่าง sheet (กรณีมีหลาย sheet)

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| claim_item_id | INTEGER FK | → claim_item.id |
| left_sheet_config_id | INTEGER FK | → excel_sheet_config.id |
| left_column | TEXT | |
| right_sheet_config_id | INTEGER FK | → excel_sheet_config.id |
| right_column | TEXT | |

> ตัวอย่าง: `Data Drug.HN = Detail.HN`

### 3.8 `field_mapping_config`
Mapping เงื่อนไขกระทบยอด HOSxP ↔ Excel (AND ทุก field)

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| claim_item_id | INTEGER FK | → claim_item.id |
| hosxp_column | TEXT | ชื่อ column จาก SQL result |
| excel_sheet_name | TEXT | ชื่อ sheet ใน Excel |
| excel_column | TEXT | ชื่อ column ใน sheet นั้น |
| sort_order | INTEGER | ลำดับ field สำหรับแสดงผล |

> ตัวอย่าง:
> - `visit_date` = Sheet: `Data Drug` → `"วันเข้ารักษา"`
> - `hn` = Sheet: `Data Drug` → `"HN"`
> - `cid` = Sheet: `Detail` → `"PID"`
> - `icode` = Sheet: `Data Drug` → `"รหัสยา"`

### 3.9 `compensation_diff_config`
ตั้งค่าคำนวณ "ส่วนต่างการชดเชย"

| column | type | note |
|---|---|---|
| id | INTEGER PK | |
| claim_item_id | INTEGER FK | → claim_item.id |
| excel_sheet_name | TEXT | sheet ของ column ตัวตั้ง |
| excel_column | TEXT | column จาก Excel (ตัวตั้ง) |
| hosxp_column | TEXT | column จาก HOSxP (ตัวลบ) |

> สูตร: `ส่วนต่าง = Excel value − HOSxP value`
> ถ้า `พบข้อมูล = No` → ไม่คำนวณ ปล่อยว่าง

---

## 4. Security

### 4.1 SQL Safety Rule

ทุก SQL ที่ผู้ใช้กรอกต้องผ่าน safety check ก่อน `tested_at` จึงจะถูกบันทึกได้

**Allow:** `SELECT` เท่านั้น (case-insensitive, strip leading whitespace/comments)

**Block (reject ทันที):**
```
INSERT | UPDATE | DELETE | DROP | ALTER
```

**วิธี implement (Rust):**
```rust
fn is_safe_sql(sql: &str) -> bool {
    let normalized = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();

    let trimmed = normalized.trim();

    // Must start with SELECT
    if !trimmed.starts_with("SELECT") {
        return false;
    }

    // Block dangerous keywords
    let blocked = ["INSERT", "UPDATE", "DELETE", "DROP", "ALTER"];
    !blocked.iter().any(|kw| {
        // Match as whole word to avoid false positives (e.g. column named "drop_date")
        let pattern = format!(r"\b{}\b", kw);
        regex::Regex::new(&pattern).unwrap().is_match(trimmed)
    })
}
```

การทดสอบ SQL ต้อง **run จริงกับ HOSxP** โดยใช้ช่วงวันที่ placeholder ที่ระบบกำหนด (เช่น ช่วง 1 วัน) และ **limit 5 แถว** เพื่อ preview ก่อน บันทึกผล preview ลง `test_result_preview`

### 4.2 Connection Settings Encryption
- รหัสผ่าน HOSxP ถูกเข้ารหัสก่อนเขียนลง `connection_config.password_enc`
- master key เก็บใน OS keychain ผ่าน `encryptman-keyring` (service `com.achiraya.claimtrack`)
- ค่าเข้ารหัสมี prefix `enc:v2:` และใช้ nonce ใหม่ทุกครั้ง
- `get_connection` ไม่ส่งรหัสผ่านจริงกลับไปยัง frontend; ส่งเพียง `has_saved_password`
- ถ้าผู้ใช้เว้นช่องรหัสผ่านว่าง ระบบจะใช้รหัสผ่านเดิมที่บันทึกไว้ (ทั้งการทดสอบเชื่อมต่อและการบันทึก)
- ค่า plaintext จากเวอร์ชันเดิมจะถูก migrate เป็น `enc:v2:` อัตโนมัติเมื่ออ่านครั้งแรก
- ถ้าถอดรหัสด้วย key ปัจจุบันไม่สำเร็จ ระบบจะลอง keychain service เดิม (`com.claimtrack.app`)
  และ re-encrypt ด้วย key ปัจจุบันให้อัตโนมัติ
- ถ้ายังถอดรหัสไม่ได้ (`password_error`) หน้าเชื่อมต่อจะแจ้งให้กรอกรหัสผ่านใหม่
  และบันทึกทับค่าเดิม; หน้า login จะแสดงปุ่มเปิดการตั้งค่าการเชื่อมต่อเมื่อเจอ error นี้

### 4.3 Authentication & Session
- หน้าล็อกอิน `/login` ใช้บัญชีเจ้าหน้าที่จากตาราง `officer` ของ HOSxP
- ตรวจรหัสผ่านด้วย MD5 hex เทียบกับ `officer_login_password_md5` (เหมือน PayPerCase)
- ตรวจ `officer_active = 'Y'` และรองรับเฉพาะ `officer_authentication_type_id = 1` (local password)
- session เก็บในหน่วยความจำของแอป (`SessionState`) และถูกล้างเมื่อปิดโปรแกรม
- route guard บังคับให้เข้าสู่ระบบก่อนใช้งานทุกหน้าของแอป ยกเว้น `/login` และ `/settings/connection`
- **ครั้งแรกที่ยังไม่มี connection:** ระบบพาไป `/settings/connection` อัตโนมัติ และซ่อนปุ่มกลับหน้า login จนกว่าจะบันทึกสำเร็จ
- **หลังตั้งค่า connection แล้ว:** ซ่อนเมนู "เชื่อมต่อฐานข้อมูล" จาก sidebar และซ่อนลิงก์ตั้งค่าจากหน้า login (หน้า route ยังเข้าถึงได้โดยตรงสำหรับผู้ดูแลเพื่อกู้คืนระบบ)
- คำสั่งที่เข้าถึงข้อมูลจริง (`run_sql_preview`, `reconcile`, `export_result_excel`) ตรวจ session ฝั่ง Rust ด้วย
- ปุ่มออกจากระบบอยู่ใน sidebar พร้อมชื่อผู้ใช้ที่ล็อกอิน

---

## 5. Excel Parsing Strategy

### 5.1 Folder mode
เมื่อ `source_type = "folder"` ระบบจะ scan ไฟล์ `.xlsx` และ `.xls` ทั้งหมดใน folder นั้น แล้ว **union ข้อมูลจากทุกไฟล์อัตโนมัติ** โดยใช้ sheet name และ column name เดิมตามที่ตั้งค่าไว้ ไฟล์ใดใน folder ที่ไม่มี sheet หรือ column ตามที่กำหนด จะ skip พร้อม log warning

### 5.1.1 เปลี่ยนโฟลเดอร์โดยไม่ล้างการตั้งค่า
เมื่อผู้ใช้เลือก source path ใหม่:
- ระบบจะคง `excel_sheet_config`, `excel_column_config`, join, field mapping, compensation diff และ sum columns เดิมไว้
- โหลดรายชื่อ sheet/column จากโฟลเดอร์ใหม่มา refresh เฉพาะ metadata
- ถ้า sheet/column ชื่อเดิมยังมีอยู่ การตั้งค่าเดิมจะใช้งานต่อได้ทันที
- ถ้าไม่พบ sheet/column ที่เคยเลือก จะแสดง warning แต่จะไม่ลบการตั้งค่าเดิมโดยอัตโนมัติ

### 5.2 Merged Cells
ใช้ `calamine` อ่านไฟล์ Excel แล้ว **unmerge + forward-fill** ทุก merged cell ก่อน process:
- Vertical merge: ค่าในแถวบนสุด fill ลงแถวด้านล่าง
- Horizontal merge: ค่าในคอลัมน์ซ้ายสุด fill ไปคอลัมน์ขวา

### 5.3 Data Type Coercion
HOSxP เป็น source of truth ระบบ infer type จาก SQL result แล้วพยายาม cast Excel ให้ตรง:

| HOSxP type | กลยุทธ์ cast Excel |
|---|---|
| DATE | parse string ด้วย format ทั่วไป (YYYY-MM-DD, DD/MM/YYYY, Buddhist year) |
| INTEGER / DECIMAL | strip comma/space แล้ว parse เป็น number |
| TEXT | trim whitespace, normalize to string |

**ถ้า cast ไม่ได้:** ถือว่า match ไม่ได้ → แสดง `พบข้อมูล = No` พร้อม warning badge บน row นั้น ระบุเหตุผล เช่น `"type mismatch: expected DATE, got 'N/A'"`

---

## 6. Reconciliation Engine

### 6.1 Flow
```
1. ดึง SQL result จาก HOSxP (กรองด้วยช่วงวันที่)
2. โหลด Excel (file/folder) → unmerge → forward-fill
3. Join Excel sheets ด้วย sheet_join_config (LEFT JOIN ระหว่าง sheet)
4. Coerce data types ของ Excel ให้ตรงกับ HOSxP
5. สำหรับแต่ละแถวใน HOSxP:
   a. หา row ใน Excel ที่ตรงกัน field_mapping_config ทุก field (AND)
      - ถ้าพบหลาย row ที่ match key เดียวกัน ให้เลือก row ที่คอลัมน์ REP No. มีค่ามากที่สุด (ใหม่สุด)
      - ใช้ REP No. จาก sheet ที่ตั้งค่าไว้ เช่น Detail → REP No.
   b. ถ้าพบ → พบข้อมูล = Yes
   c. ถ้าไม่พบ หรือ type mismatch → พบข้อมูล = No + warning
6. คำนวณ "ส่วนต่างการชดเชย" เฉพาะ row ที่ พบข้อมูล = Yes
7. ข้อมูลที่มีใน Excel แต่ไม่มีใน HOSxP → ไม่นำมาแสดง
```

### 6.2 Result Schema

| กลุ่ม | column | หมายเหตุ |
|---|---|---|
| HOSxP columns | ทุก column จาก SQL | ตามลำดับ SELECT |
| Excel columns | column ที่เลือกใน excel_column_config | ถ้าซ้อนกับ mapping field → ใช้ค่าจาก HOSxP แสดงเพียงครั้งเดียว |
| สถานะ | `พบข้อมูล` | `Yes` / `No` |
| สถานะ | `warning` | nullable; เหตุผล type mismatch หรืออื่น ๆ |
| การเงิน | `ส่วนต่างการชดเชย` | nullable; แสดงเฉพาะ Yes |

---

## 7. Config Import / Export

**Export:** serialize `claim_item` + ทุก config ที่เกี่ยวข้อง (sql_config, excel_source_config, excel_sheet_config, excel_column_config, sheet_join_config, field_mapping_config, compensation_diff_config) เป็น **JSON file** ที่มี schema version กำกับ

**Import:** อ่าน JSON → validate schema version → upsert ลง SQLite ด้วย `claim_item.name` เป็น key (ถามผู้ใช้ก่อนถ้าชื่อซ้ำ: overwrite หรือ rename)

**ไม่รวม `connection_config`** ในไฟล์ import/export เนื่องจากการตั้งค่า DB connection ขึ้นกับเครื่องที่ติดตั้ง ผู้ใช้ต้องตั้งค่าใหม่เองเมื่อย้ายเครื่อง

```json
{
  "schema_version": 1,
  "exported_at": "2025-10-01T10:00:00Z",
  "items": [
    {
      "name": "REP. ยาสมุนไพร",
      "description": "...",
      "sql_config": { ... },
      "excel_source_config": { ... },
      "excel_sheet_configs": [ ... ],
      "excel_column_configs": [ ... ],
      "sheet_join_configs": [ ... ],
      "field_mapping_configs": [ ... ],
      "compensation_diff_config": { ... }
    }
  ]
}
```

---

## 8. Pages & Components

### 8.1 Pages

| Page | Path | หน้าที่ |
|---|---|---|
| `LoginPage` | `/login` | ล็อกอินด้วยบัญชีเจ้าหน้าที่ HOSxP (ธีมโลโก้ ClaimTrack) |
| `ConnectionSetupPage` | `/settings/connection` | ตั้งค่า HOSxP connection ครั้งแรก (แสดงอัตโนมัติเมื่อยังไม่เชื่อมต่อ; หลังตั้งค่าแล้วซ่อนจากเมนู) |
| `ItemListPage` | `/items` | รายการทั้งหมด; เพิ่ม/ลบ/แก้ไข/คัดลอกรายการ (คัดลอกพร้อมการตั้งค่าทั้งหมด แล้วเปิดหน้าตั้งค่าให้แก้ไข) |
| `ItemConfigPage` | `/items/:id/config` | wizard ตั้งค่า SQL → Excel → Mapping |
| `ProcessPage` | `/process` | เลือกรายการ + ช่วงวันที่ + กดประมวลผล |
| `ResultPage` | `/result/:jobId` | preview ตาราง + export Excel |
| `ImportExportPage` | `/settings/import-export` | import/export config JSON |

### 8.2 Components หลัก

- **`SqlEditor.vue`** — textarea + ปุ่ม "ทดสอบ SQL" + preview 5 แถว + safety warning
- **`ExcelSourcePicker.vue`** — toggle file/folder + path picker (Tauri dialog)
- **`SheetColumnSelector.vue`** — เลือก sheet → preview column → tick column ที่ต้องการ
- **`SheetJoinBuilder.vue`** — UI drag-drop หรือ dropdown เพื่อกำหนด join key ระหว่าง sheet
- **`FieldMappingBuilder.vue`** — map HOSxP column ↔ Excel sheet/column (หลาย sheet ได้)
- **`ReconcileTable.vue`** — virtual scroll table แสดง result; highlight row `No` และ warning
- **`ExportButton.vue`** — export result เป็น `.xlsx` via Tauri command

---

## 9. Tauri Commands (Rust)

| command | input | output |
|---|---|---|
| `connection_configured` | – | `bool` (มี host + username แล้วหรือไม่; ไม่เปิดเผยรหัสผ่าน) |
| `login` | username, password | `SessionUser` (ตรวจกับตาราง officer ของ HOSxP) |
| `logout` | – | `Ok(())` (ล้าง session ในหน่วยความจำ) |
| `current_session` | – | `SessionUser \| null` |
| `test_connection` | ConnectionConfig | `Ok(())` / error message (ถ้ารหัสผ่านว่าง จะใช้ค่าที่บันทึกไว้) |
| `save_connection` | ConnectionConfig | `Ok(())` (เข้ารหัสรหัสผ่านก่อนบันทึก) |
| `run_sql_preview` | sql, date_from, date_to | `Vec<Map<String, Value>>` (5 rows) |
| `validate_sql` | sql | `{ safe: bool, reason?: String }` |
| `parse_excel` | path, source_type, sheet_configs | parsed data per sheet |
| `reconcile` | claim_item_id, date_from, date_to | job_id |
| `get_result` | job_id | `ReconcileResult` |
| `export_result_excel` | job_id, save_path | `Ok(())` |
| `duplicate_claim_item` | source_id, name, description | `ClaimItem` (คัดลอก config ทั้งหมด: SQL, Excel, joins, mappings, compensation diff, sum columns) |
| `export_config` | claim_item_ids, save_path | `Ok(())` |
| `import_config` | file_path | `ImportSummary` |

---

## 10. State Management (Vue)

ใช้ **Pinia** stores:

- `useConnectionStore` — สถานะการเชื่อมต่อ HOSxP
- `useItemStore` — รายการทั้งหมดและ config แต่ละรายการ
- `useProcessStore` — job queue, progress, result ปัจจุบัน

---

## 11. Error Handling

| สถานการณ์ | พฤติกรรม |
|---|---|
| SQL ไม่ผ่าน safety check | แสดง error inline ใน SqlEditor; ไม่ให้บันทึก |
| SQL run แล้ว error | แสดง DB error message; ไม่ให้บันทึก |
| Excel column ไม่พบ (ชื่อเปลี่ยน) | warning ตอน reconcile; แถวนั้น → No |
| Type mismatch cast ไม่ได้ | No + warning badge พร้อมข้อความเหตุผล |
| Excel file ใน folder ไม่มี sheet ที่กำหนด | skip file + log warning รายไฟล์ |
| HOSxP connection timeout | toast error + ให้ retry |

---

## 12. Development Notes

- **ไม่มี hardcode** ใด ๆ เกี่ยวกับ column name, table name, sheet name หรือ business logic ทุกอย่างมาจาก config ใน SQLite
- **SQL injection prevention:** SQL ที่ผู้ใช้กรอกคือ raw query ที่รัน read-only บน HOSxP เท่านั้น ตัวแปรวันที่ inject ผ่าน parameterized query (ไม่ใช่ string concat)
- **Performance:** result ที่มีหลายหมื่นแถวให้ใช้ virtual scroll ใน `ReconcileTable.vue` และ paginate Tauri result ถ้าจำเป็น
- **Buddhist year support:** วันที่จาก Excel บางไฟล์อาจเป็น พ.ศ. ให้ detect และแปลงเป็น ค.ศ. ก่อน compare
