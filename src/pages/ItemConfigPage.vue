<script setup lang="ts">
import { onMounted, ref, computed, reactive, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
    useItemStore,
    type ExcelSheetConfig,
    type ExcelColumnConfig,
    type SheetJoinConfig,
    type FieldMappingConfig,
    type SheetColumnInfo,
    type SumColumnConfig,
} from "../stores/itemStore";
import { open } from "@tauri-apps/plugin-dialog";
import {
    ArrowLeft,
    ArrowRight,
    Save,
    Play,
    CheckCircle,
    AlertCircle,
    AlertTriangle,
    FileSpreadsheet,
    Database,
    GitMerge,
    Link2,
    Plus,
    Trash2,
    FolderOpen,
    FileUp,
    Table2,
    Settings,
    Hash,
    BarChart3,
} from "lucide-vue-next";

const route = useRoute();
const router = useRouter();
const store = useItemStore();

const itemId = computed(() => Number(route.params.id));
const step = ref(1);
const itemName = ref("");
const loading = ref(false);
const saveMsg = ref<string | null>(null);
const saveErr = ref<string | null>(null);

// ── Step 1: SQL ──
const sqlText = ref("");
const sqlValidation = ref<{ safe: boolean; reason?: string } | null>(null);
const sqlPreview = ref<Record<string, any>[] | null>(null);
const sqlTested = ref(false);
const sqlTestDate = ref({ from: "2025-10-01", to: "2025-10-31" });
const sqlLoading = ref(false);
const sqlError = ref<string | null>(null);

// ── Step 2: Excel ──
const sourceType = ref<"file" | "folder">("file");
const sourcePath = ref("");

// รายชื่อ sheets ทั้งหมดที่พบในไฟล์/folder
const availableSheetNames = ref<string[]>([]);

// ข้อมูล config ของแต่ละ sheet ที่ผู้ใช้เลือก
const selectedSheets = ref<
    Array<{
        sheet_name: string;
        data_start_row: number; // 1-based row ที่เริ่มอ่านข้อมูล
        columns: SheetColumnInfo[]; // คอลัมน์ทั้งหมดที่มีใน sheet
        selected_letters: string[]; // letters ที่ผู้ใช้เลือก เช่น ["A","D","F"]
        columns_loading: boolean;
        column_display_names: Record<string, string>; // letter → display name ที่ผู้ใช้ตั้ง
    }>
>([]);

const sheetJoins = ref<
    Array<{
        left_sheet: string;
        left_column: string;
        right_sheet: string;
        right_column: string;
    }>
>([]);
const excelLoading = ref(false);
const excelError = ref<string | null>(null);
const excelSourceId = ref<number | null>(null);
const savedSheetConfigs = ref<ExcelSheetConfig[]>([]);

// ── Excel dirty / structure confirmation ──────────────────────────────────
// Any change in the Excel step requires "บันทึก Excel" before moving to
// Mapping. Saving also confirms that the selected sheets/columns still exist
// in the folder; if they do not, dependent config is reset.
interface ExcelStructureSnapshot {
    sheet_name: string;
    letters: string[];
}
const excelDirty = ref(false);
const excelHydrating = ref(true);
const lastSavedExcelStructure = ref<ExcelStructureSnapshot[]>([]);

function snapshotExcelStructure(): ExcelStructureSnapshot[] {
    return selectedSheets.value
        .filter((s) => s.selected_letters.length > 0)
        .map((s) => ({
            sheet_name: s.sheet_name,
            letters: [...s.selected_letters]
                .map((l) => l.toUpperCase())
                .sort(),
        }));
}

watch(
    [sourcePath, sourceType, selectedSheets],
    () => {
        if (!excelHydrating.value) excelDirty.value = true;
    },
    { deep: true, flush: "sync" },
);

const excelConfigured = computed(() =>
    selectedSheets.value.some((s) => s.selected_letters.length > 0),
);

function goToStep(target: number) {
    if (target === 3) {
        if (excelDirty.value) {
            saveErr.value =
                "มีการเปลี่ยนแปลงการตั้งค่า Excel — กรุณากด “บันทึก Excel” ก่อนไปหน้าถัดไป";
            return;
        }
        if (!excelConfigured.value) {
            saveErr.value =
                "กรุณาเลือก sheet และ column แล้วกด “บันทึก Excel” ก่อนไปหน้าถัดไป";
            return;
        }
    }
    saveErr.value = null;
    step.value = target;
}

// ── Step 3: Mapping ──
const hosxpColumns = ref<string[]>([]);
const fieldMappings = ref<
    Array<{
        hosxp_column: string;
        excel_sheet_name: string;
        excel_column: string;
    }>
>([]);
const compDiff = reactive({
    excel_sheet_name: "",
    excel_column: "",
    hosxp_column: "",
});
const showFilename = ref(false);
const showCompDiff = ref(false);

// ── Sum Column Config ──
const sumColumns = ref<
    Array<{
        source_type: string;
        column_key: string;
        alias: string;
    }>
>([]);

onMounted(async () => {
    await loadItemData();
});

async function loadItemData() {
    loading.value = true;
    try {
        // Load item info
        await store.loadItems();
        const item = store.items.find((i) => i.id === itemId.value);
        if (item) itemName.value = item.name;

        // Load SQL config
        const sqlConfig = await store.getSqlConfig(itemId.value);
        if (sqlConfig) {
            sqlText.value = sqlConfig.sql_text;
            sqlTested.value = !!sqlConfig.tested_at;
            if (sqlConfig.test_result_preview) {
                try {
                    const preview = JSON.parse(sqlConfig.test_result_preview);
                    sqlPreview.value = preview;
                    if (preview.length > 0) {
                        hosxpColumns.value = Object.keys(preview[0]);
                    }
                } catch {}
            }
        }

        // Load Excel source
        const excelSrc = await store.getExcelSource(itemId.value);
        if (excelSrc) {
            sourceType.value = excelSrc.source_type as "file" | "folder";
            sourcePath.value = excelSrc.source_path;
            excelSourceId.value = excelSrc.id || null;

            // Load sheet names ที่มีในไฟล์
            if (sourcePath.value) {
                try {
                    availableSheetNames.value = await store.getExcelSheetNames(
                        sourcePath.value,
                        sourceType.value,
                    );
                } catch {}
            }

            // Load saved sheet configs
            if (excelSrc.id) {
                const sheets = await store.getExcelSheets(excelSrc.id);
                savedSheetConfigs.value = sheets;

                for (const sheet of sheets) {
                    const cols = await store.getExcelColumns(sheet.id!);
                    const selectedLetters = cols.map((c) =>
                        c.column_name.toUpperCase(),
                    );
                    const colDisplayNames: Record<string, string> = {};
                    cols.forEach((c) => {
                        colDisplayNames[c.column_name.toUpperCase()] =
                            c.display_name || "";
                    });

                    // โหลด column info จาก file เพื่อแสดง UI
                    let columnInfos: SheetColumnInfo[] = [];
                    if (sourcePath.value) {
                        try {
                            columnInfos = await store.getExcelColumnLetters(
                                sourcePath.value,
                                sourceType.value,
                                sheet.sheet_name,
                            );
                        } catch {}
                    }

                    selectedSheets.value.push({
                        sheet_name: sheet.sheet_name,
                        data_start_row: sheet.header_row, // header_row เก็บ data_start_row
                        columns: columnInfos,
                        selected_letters: selectedLetters,
                        columns_loading: false,
                        column_display_names: colDisplayNames,
                    });
                }

                // Load joins
                const joins = await store.getSheetJoins(itemId.value);
                const sheetIdToName: Record<number, string> = {};
                sheets.forEach((s) => {
                    if (s.id) sheetIdToName[s.id] = s.sheet_name;
                });
                sheetJoins.value = joins.map((j) => ({
                    left_sheet: sheetIdToName[j.left_sheet_config_id] || "",
                    left_column: j.left_column,
                    right_sheet: sheetIdToName[j.right_sheet_config_id] || "",
                    right_column: j.right_column,
                }));
            }
        }

        // Load field mappings
        const mappings = await store.getFieldMappings(itemId.value);
        fieldMappings.value = mappings.map((m) => ({
            hosxp_column: m.hosxp_column,
            excel_sheet_name: m.excel_sheet_name,
            excel_column: m.excel_column,
        }));

        // Load compensation diff
        const diff = await store.getCompensationDiff(itemId.value);
        if (diff) {
            compDiff.excel_sheet_name = diff.excel_sheet_name;
            compDiff.excel_column = diff.excel_column;
            compDiff.hosxp_column = diff.hosxp_column;
        }
        // Show comp diff if previously configured
        showCompDiff.value = !!(diff?.excel_column && diff?.hosxp_column);

        // Load show filename setting
        showFilename.value = await store.getShowFilename(itemId.value);

        // Load sum columns
        const sumCols = await store.getSumColumns(itemId.value);
        sumColumns.value = sumCols.map((c) => ({
            source_type: c.source_type,
            column_key: c.column_key,
            alias: c.alias,
        }));
    } finally {
        loading.value = false;
        excelHydrating.value = false;
        lastSavedExcelStructure.value = snapshotExcelStructure();
        excelDirty.value = false;
    }
}

// ─── Step 1: SQL ───

async function handleTestSql() {
    sqlLoading.value = true;
    sqlError.value = null;
    sqlPreview.value = null;
    try {
        const validation = await store.validateSql(sqlText.value);
        sqlValidation.value = validation;
        if (!validation.safe) {
            sqlError.value = validation.reason || "SQL ไม่ปลอดภัย";
            return;
        }
        const result = await store.runSqlPreview(
            sqlText.value,
            sqlTestDate.value.from,
            sqlTestDate.value.to,
        );
        sqlPreview.value = result;
        sqlTested.value = true;
        if (result.length > 0) {
            hosxpColumns.value = Object.keys(result[0]);
        }
    } catch (e: any) {
        sqlError.value = e.toString();
    } finally {
        sqlLoading.value = false;
    }
}

async function handleSaveSql() {
    saveMsg.value = null;
    saveErr.value = null;
    try {
        const previewJson = sqlPreview.value
            ? JSON.stringify(sqlPreview.value)
            : null;
        const testedAt = sqlTested.value ? new Date().toISOString() : null;
        await store.saveSqlConfig(
            itemId.value,
            sqlText.value,
            testedAt,
            previewJson,
        );
        saveMsg.value = "บันทึก SQL สำเร็จ";
        setTimeout(() => (saveMsg.value = null), 3000);
    } catch (e: any) {
        saveErr.value = e.toString();
    }
}

// ─── Step 2: Excel ───

async function handlePickPath() {
    try {
        if (sourceType.value === "folder") {
            const path = await open({
                directory: true,
                title: "เลือกโฟลเดอร์ Excel",
            });
            if (path) sourcePath.value = path as string;
        } else {
            const path = await open({
                title: "เลือกไฟล์ Excel",
                filters: [{ name: "Excel", extensions: ["xlsx", "xls"] }],
            });
            if (path) sourcePath.value = path as string;
        }
        if (sourcePath.value) {
            await handleLoadSheetNames();
        }
    } catch (e: any) {
        excelError.value = e.toString();
    }
}

// โหลดรายชื่อ sheet ทั้งหมด (ไม่โหลด column ยัง)
// สำคัญ: ถ้ามีการตั้งค่าเดิมอยู่แล้ว ให้คง sheet/column/mapping เดิมไว้
// แม้ผู้ใช้จะเลือกโฟลเดอร์ใหม่ — ถ้าโครงสร้างเหมือนเดิมจะใช้งานต่อได้ทันที
async function handleLoadSheetNames() {
    excelLoading.value = true;
    excelError.value = null;

    // Snapshot existing configuration before touching anything.
    const previousSheets = selectedSheets.value.map((s) => ({
        ...s,
        selected_letters: [...s.selected_letters],
        column_display_names: { ...s.column_display_names },
    }));

    try {
        const names = await store.getExcelSheetNames(
            sourcePath.value,
            sourceType.value,
        );
        availableSheetNames.value = names;

        // New item — nothing to preserve.
        if (previousSheets.length === 0) {
            selectedSheets.value = [];
            return;
        }

        const missingSheets: string[] = [];
        const missingColumns: string[] = [];
        const refreshed: typeof selectedSheets.value = [];

        for (const prev of previousSheets) {
            if (!names.includes(prev.sheet_name)) {
                // Keep the old config untouched; the user may have picked a
                // wrong folder and can switch back without losing anything.
                missingSheets.push(prev.sheet_name);
                refreshed.push({ ...prev, columns_loading: false });
                continue;
            }

            let columns: SheetColumnInfo[] = [];
            try {
                columns = await store.getExcelColumnLetters(
                    sourcePath.value,
                    sourceType.value,
                    prev.sheet_name,
                );
            } catch {
                // Keep previous column metadata if the new source cannot be read.
                columns = prev.columns;
            }

            const validLetters = new Set(
                columns.map((c) => c.letter.toUpperCase()),
            );
            const lost = prev.selected_letters.filter(
                (letter) => !validLetters.has(letter.toUpperCase()),
            );
            if (lost.length > 0) {
                missingColumns.push(
                    `${prev.sheet_name}: ${lost.join(", ")}`,
                );
            }

            refreshed.push({
                ...prev,
                columns,
                columns_loading: false,
                // Keep selected letters exactly as configured. If the folder
                // has the same structure every checkbox stays ticked.
                selected_letters: prev.selected_letters,
            });
        }

        selectedSheets.value = refreshed;

        if (missingSheets.length > 0) {
            excelError.value = `ไม่พบ sheet ในโฟลเดอร์ใหม่: ${missingSheets.join(
                ", ",
            )} — การตั้งค่าเดิมยังคงอยู่`;
        } else if (missingColumns.length > 0) {
            excelError.value = `พบคอลัมน์ไม่ครบในโฟลเดอร์ใหม่: ${missingColumns.join(
                "; ",
            )} — การตั้งค่าเดิมยังคงอยู่`;
        }
    } catch (e: any) {
        excelError.value = e.toString();
    } finally {
        excelLoading.value = false;
    }
}

// เมื่อผู้ใช้เพิ่ม sheet เข้า selectedSheets
async function addSheet(sheetName: string) {
    if (selectedSheets.value.find((s) => s.sheet_name === sheetName)) return;

    const entry = {
        sheet_name: sheetName,
        data_start_row: 1,
        columns: [] as SheetColumnInfo[],
        selected_letters: [] as string[],
        columns_loading: true,
        column_display_names: {} as Record<string, string>,
    };
    selectedSheets.value.push(entry);

    try {
        const cols = await store.getExcelColumnLetters(
            sourcePath.value,
            sourceType.value,
            sheetName,
        );
        entry.columns = cols;
    } catch (e: any) {
        excelError.value = e.toString();
    } finally {
        entry.columns_loading = false;
    }
}

function removeSheet(sheetName: string) {
    const idx = selectedSheets.value.findIndex(
        (s) => s.sheet_name === sheetName,
    );
    if (idx >= 0) selectedSheets.value.splice(idx, 1);
}

function toggleColumnLetter(
    ss: (typeof selectedSheets.value)[0],
    letter: string,
) {
    const idx = ss.selected_letters.indexOf(letter);
    if (idx >= 0) {
        ss.selected_letters.splice(idx, 1);
    } else {
        ss.selected_letters.push(letter);
    }
}

function isLetterSelected(
    ss: (typeof selectedSheets.value)[0],
    letter: string,
): boolean {
    return ss.selected_letters.includes(letter);
}

function addJoin() {
    sheetJoins.value.push({
        left_sheet: "",
        left_column: "",
        right_sheet: "",
        right_column: "",
    });
}

function removeJoin(idx: number) {
    sheetJoins.value.splice(idx, 1);
}

// คอลัมน์ที่เลือกแล้วของ sheet นั้นๆ (สำหรับ join และ mapping dropdown)
const activeSheetNames = computed(() =>
    selectedSheets.value
        .filter((s) => s.selected_letters.length > 0)
        .map((s) => s.sheet_name),
);

// Options for sum column selection - combines hosxp and excel columns
const sumColumnOptions = computed(() => {
    const opts: Array<{ key: string; source_type: string; label: string }> = [];
    // HOSxP columns
    for (const col of hosxpColumns.value) {
        opts.push({ key: col, source_type: "hosxp", label: `[HOSxP] ${col}` });
    }
    // Excel columns from selected sheets
    for (const sheet of selectedSheets.value) {
        for (const col of sheet.columns) {
            if (!sheet.selected_letters.includes(col.letter)) continue;
            const dn = sheet.column_display_names?.[col.letter] || col.letter;
            const key = `[${sheet.sheet_name}] ${dn}`;
            opts.push({ key, source_type: "excel", label: key });
        }
    }
    return opts;
});

// สำหรับ dropdown ใน mapping/join — return { letter, label } เพื่อแสดง "A — ตัวอย่างข้อมูล"
function getMappingColumnOptions(
    sheetName: string,
): Array<{ letter: string; label: string }> {
    const ss = selectedSheets.value.find((s) => s.sheet_name === sheetName);
    if (!ss) return [];
    return ss.columns.map((col) => {
        const displayName = ss.column_display_names?.[col.letter] || "";
        const sample =
            col.sample_values?.filter((v) => v.trim()).slice(0, 1)[0] ?? "";
        const label = displayName
            ? `${col.letter} — ${displayName}`
            : sample
              ? `${col.letter} — ${sample}`
              : col.letter;
        return { letter: col.letter, label };
    });
}

async function resetExcelDependentConfigs(srcId: number) {
    // Structure changed → clear everything that depends on the old sheets/
    // columns. SQL and the source path are kept.
    await store.saveExcelSheets(srcId, []);
    await store.saveSheetJoins(itemId.value, []);
    await store.saveFieldMappings(itemId.value, []);
    await store.saveCompensationDiff(itemId.value, "", "", "");
    await store.saveSumColumns(itemId.value, []);

    selectedSheets.value = [];
    savedSheetConfigs.value = [];
    sheetJoins.value = [];
    fieldMappings.value = [];
    compDiff.excel_sheet_name = "";
    compDiff.excel_column = "";
    compDiff.hosxp_column = "";
    showCompDiff.value = false;
    sumColumns.value = [];
    lastSavedExcelStructure.value = [];
    excelDirty.value = false;
}

async function handleSaveExcel() {
    saveMsg.value = null;
    saveErr.value = null;

    if (!sourcePath.value) {
        saveErr.value = "กรุณาเลือกไฟล์หรือโฟลเดอร์ Excel ก่อนบันทึก";
        return;
    }

    try {
        // ── 1. Validate the new folder structure against the last saved config ──
        const missingSheets: string[] = [];
        const missingColumns: string[] = [];

        for (const saved of lastSavedExcelStructure.value) {
            if (!availableSheetNames.value.includes(saved.sheet_name)) {
                missingSheets.push(saved.sheet_name);
                continue;
            }
            const current = selectedSheets.value.find(
                (s) => s.sheet_name === saved.sheet_name,
            );
            // If the user removed this sheet from the selection, that is an
            // intentional config change, not a folder structure change.
            if (!current) continue;
            const validLetters = new Set(
                current.columns.map((c) => c.letter.toUpperCase()),
            );
            for (const letter of saved.letters) {
                if (!validLetters.has(letter)) {
                    missingColumns.push(`${saved.sheet_name}: ${letter}`);
                }
            }
        }

        const structureChanged =
            missingSheets.length > 0 || missingColumns.length > 0;

        const srcId = await store.saveExcelSource(
            itemId.value,
            sourceType.value,
            sourcePath.value,
        );
        excelSourceId.value = srcId;

        if (structureChanged) {
            const detail = [
                missingSheets.length
                    ? `sheet ที่หายไป: ${missingSheets.join(", ")}`
                    : "",
                missingColumns.length
                    ? `column ที่หายไป: ${missingColumns.join(", ")}`
                    : "",
            ]
                .filter(Boolean)
                .join(" | ");

            await resetExcelDependentConfigs(srcId);
            excelError.value = `โครงสร้างโฟลเดอร์เปลี่ยน — รีเซตการตั้งค่าเดิมแล้ว (${detail}) กรุณาตั้งค่า sheet/column ใหม่`;
            saveMsg.value = `โครงสร้างโฟลเดอร์เปลี่ยน (${detail}) — รีเซตการตั้งค่า Excel/Mapping แล้ว กรุณาตั้งค่าใหม่`;
            setTimeout(() => (saveMsg.value = null), 8000);
            return;
        }

        if (selectedSheets.value.length === 0) {
            saveErr.value = "กรุณาเลือก sheet อย่างน้อย 1 sheet ก่อนบันทึก";
            return;
        }

        // ── 2. Structure is compatible → save as before ─────────────────────
        const sheetsToSave: ExcelSheetConfig[] = selectedSheets.value
            .filter((s) => s.selected_letters.length > 0)
            .map((s) => ({
                excel_source_id: srcId,
                sheet_name: s.sheet_name,
                header_row: s.data_start_row, // เก็บ data_start_row ใน header_row field
            }));

        const savedSheets = await store.saveExcelSheets(srcId, sheetsToSave);
        savedSheetConfigs.value = savedSheets;

        // บันทึก column letters ที่เลือกสำหรับแต่ละ sheet
        for (const savedSheet of savedSheets) {
            const matching = selectedSheets.value.find(
                (s) => s.sheet_name === savedSheet.sheet_name,
            );
            if (matching) {
                const colsToSave: ExcelColumnConfig[] =
                    matching.selected_letters.map((letter) => ({
                        sheet_config_id: savedSheet.id!,
                        column_name: letter.toUpperCase(),
                        display_name:
                            matching.column_display_names[letter] ||
                            letter.toUpperCase(),
                    }));
                await store.saveExcelColumns(savedSheet.id!, colsToSave);
            }
        }

        // Save joins
        const sheetNameToId: Record<string, number> = {};
        savedSheets.forEach((s) => {
            sheetNameToId[s.sheet_name] = s.id!;
        });

        const joinsToSave: SheetJoinConfig[] = sheetJoins.value
            .filter(
                (j) =>
                    j.left_sheet &&
                    j.right_sheet &&
                    j.left_column &&
                    j.right_column,
            )
            .map((j) => ({
                claim_item_id: itemId.value,
                left_sheet_config_id: sheetNameToId[j.left_sheet] || 0,
                left_column: j.left_column,
                right_sheet_config_id: sheetNameToId[j.right_sheet] || 0,
                right_column: j.right_column,
            }));
        await store.saveSheetJoins(itemId.value, joinsToSave);

        lastSavedExcelStructure.value = snapshotExcelStructure();
        excelDirty.value = false;
        saveMsg.value = "บันทึก Excel สำเร็จ";
        setTimeout(() => (saveMsg.value = null), 3000);
    } catch (e: any) {
        saveErr.value = e.toString();
    }
}

// ─── Step 3: Mapping ───

function addMapping() {
    fieldMappings.value.push({
        hosxp_column: "",
        excel_sheet_name: activeSheetNames.value[0] ?? "",
        excel_column: "",
    });
}

function removeMapping(idx: number) {
    fieldMappings.value.splice(idx, 1);
}

function addSumColumn() {
    sumColumns.value.push({
        source_type: "hosxp",
        column_key: "",
        alias: "",
    });
}

function removeSumColumn(idx: number) {
    sumColumns.value.splice(idx, 1);
}

function onSumColumnKeyChange(idx: number, key: string) {
    const opt = sumColumnOptions.value.find((o) => o.key === key);
    sumColumns.value[idx].source_type = opt?.source_type ?? "hosxp";
    sumColumns.value[idx].column_key = key;
    // Auto-fill alias if empty
    if (!sumColumns.value[idx].alias) {
        sumColumns.value[idx].alias = key.replace(/^\[.*?\]\s*/, "");
    }
}

async function handleSaveMapping() {
    saveMsg.value = null;
    saveErr.value = null;
    try {
        const mappingsToSave: FieldMappingConfig[] = fieldMappings.value.map(
            (m, i) => ({
                claim_item_id: itemId.value,
                hosxp_column: m.hosxp_column,
                excel_sheet_name: m.excel_sheet_name,
                excel_column: m.excel_column,
                sort_order: i,
            }),
        );
        await store.saveFieldMappings(itemId.value, mappingsToSave);

        if (
            showCompDiff.value &&
            compDiff.excel_sheet_name &&
            compDiff.excel_column &&
            compDiff.hosxp_column
        ) {
            await store.saveCompensationDiff(
                itemId.value,
                compDiff.excel_sheet_name,
                compDiff.excel_column,
                compDiff.hosxp_column,
            );
        } else if (!showCompDiff.value) {
            // Clear comp diff
            await store.saveCompensationDiff(itemId.value, "", "", "");
        }

        await store.saveShowFilename(itemId.value, showFilename.value);

        await store.saveSumColumns(
            itemId.value,
            sumColumns.value.map(
                (c, i): SumColumnConfig => ({
                    claim_item_id: itemId.value,
                    source_type: c.source_type,
                    column_key: c.column_key,
                    alias: c.alias,
                    sort_order: i,
                }),
            ),
        );

        saveMsg.value = "บันทึก Mapping สำเร็จ";
        setTimeout(() => (saveMsg.value = null), 3000);
    } catch (e: any) {
        saveErr.value = e.toString();
    }
}
</script>

<template>
    <div class="page-container">
        <!-- Header -->
        <div class="page-header">
            <div class="flex-center">
                <button
                    class="btn-icon"
                    @click="router.push('/items')"
                    title="กลับ"
                >
                    <ArrowLeft :size="18" />
                </button>
                <Settings :size="24" style="color: var(--color-brand)" />
                <h1>ตั้งค่า: {{ itemName }}</h1>
            </div>
        </div>

        <!-- Wizard Steps -->
        <div class="wizard-steps">
            <div
                class="wizard-step"
                :class="{ active: step === 1, completed: step > 1 }"
                @click="step = 1"
            >
                <span class="step-number">1</span>
                <Database :size="16" />
                <span>SQL Query</span>
            </div>
            <div
                class="wizard-step"
                :class="{ active: step === 2, completed: step > 2 }"
                @click="step = 2"
            >
                <span class="step-number">2</span>
                <FileSpreadsheet :size="16" />
                <span>Excel</span>
            </div>
            <div
                class="wizard-step"
                :class="{ active: step === 3 }"
                @click="goToStep(3)"
            >
                <span class="step-number">3</span>
                <Link2 :size="16" />
                <span>Mapping</span>
            </div>
        </div>

        <!-- Notifications -->
        <div v-if="saveMsg" class="toast toast-success">
            <CheckCircle
                :size="16"
                style="
                    display: inline;
                    vertical-align: middle;
                    margin-right: 8px;
                "
            />
            {{ saveMsg }}
        </div>
        <div
            v-if="saveErr"
            style="
                color: var(--color-error-red);
                margin-bottom: 16px;
                display: flex;
                align-items: center;
                gap: 8px;
            "
        >
            <AlertCircle :size="16" />
            {{ saveErr }}
        </div>

        <!-- ═══════ Step 1: SQL ═══════ -->
        <div v-show="step === 1">
            <div class="card mb-3">
                <h2 class="mb-2">
                    <Database
                        :size="20"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 8px;
                            color: var(--color-brand);
                        "
                    />
                    SQL Query
                </h2>
                <p class="mb-2" style="font-size: 14px; color: var(--gray-700)">
                    กรอก SQL สำหรับดึงข้อมูลจาก HOSxP ใช้เฉพาะ SELECT เท่านั้น
                </p>

                <textarea
                    v-model="sqlText"
                    class="code-editor"
                    placeholder="SELECT ... FROM ... WHERE o.vstdate BETWEEN '2025-10-01' AND '2026-09-30' ..."
                    rows="12"
                ></textarea>

                <!-- SQL Validation -->
                <div v-if="sqlValidation" class="mt-1">
                    <div
                        v-if="sqlValidation.safe"
                        class="flex-center"
                        style="color: #2a8f6f"
                    >
                        <CheckCircle :size="16" />
                        <span style="font-size: 13px; font-weight: 500"
                            >SQL ปลอดภัย</span
                        >
                    </div>
                    <div
                        v-else
                        class="flex-center"
                        style="color: var(--color-error-red)"
                    >
                        <AlertCircle :size="16" />
                        <span style="font-size: 13px; font-weight: 500">{{
                            sqlValidation.reason
                        }}</span>
                    </div>
                </div>

                <!-- Test Date Range -->
                <div class="grid-2 mt-2">
                    <div class="form-group">
                        <label class="form-label"
                            >วันที่เริ่มต้น (สำหรับทดสอบ)</label
                        >
                        <input
                            v-model="sqlTestDate.from"
                            type="date"
                            class="form-input"
                        />
                    </div>
                    <div class="form-group">
                        <label class="form-label"
                            >วันที่สิ้นสุด (สำหรับทดสอบ)</label
                        >
                        <input
                            v-model="sqlTestDate.to"
                            type="date"
                            class="form-input"
                        />
                    </div>
                </div>

                <div class="flex-gap mt-2">
                    <button
                        class="btn btn-secondary"
                        @click="handleTestSql"
                        :disabled="!sqlText.trim() || sqlLoading"
                    >
                        <span
                            v-if="sqlLoading"
                            class="spinner"
                            style="width: 14px; height: 14px"
                        ></span>
                        <Play v-else :size="14" />
                        ทดสอบ SQL
                    </button>
                    <button
                        class="btn btn-primary"
                        @click="handleSaveSql"
                        :disabled="!sqlTested"
                    >
                        <Save :size="14" />
                        บันทึก
                    </button>
                </div>

                <div
                    v-if="!sqlTested && sqlText.trim()"
                    class="mt-1"
                    style="font-size: 12px; color: var(--color-amber)"
                >
                    <AlertTriangle
                        :size="12"
                        style="display: inline; vertical-align: middle"
                    />
                    ต้องทดสอบ SQL ก่อนจึงจะบันทึกได้
                </div>

                <!-- SQL Error -->
                <div
                    v-if="sqlError"
                    class="mt-2"
                    style="color: var(--color-error-red); font-size: 13px"
                >
                    <AlertCircle
                        :size="14"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 4px;
                        "
                    />
                    {{ sqlError }}
                </div>

                <!-- Preview -->
                <div v-if="sqlPreview && sqlPreview.length > 0" class="mt-3">
                    <h3 class="mb-1">
                        ตัวอย่างผลลัพธ์ ({{ sqlPreview.length }} แถว)
                    </h3>
                    <div class="preview-container">
                        <table class="data-table">
                            <thead>
                                <tr>
                                    <th
                                        v-for="col in Object.keys(
                                            sqlPreview[0],
                                        )"
                                        :key="col"
                                    >
                                        {{ col }}
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr v-for="(row, idx) in sqlPreview" :key="idx">
                                    <td
                                        v-for="col in Object.keys(
                                            sqlPreview[0],
                                        )"
                                        :key="col"
                                    >
                                        {{ row[col] }}
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>

            <div class="flex-between">
                <div></div>
                <button class="btn btn-primary" @click="step = 2">
                    ถัดไป: Excel
                    <ArrowRight :size="14" />
                </button>
            </div>
        </div>

        <!-- ═══════ Step 2: Excel ═══════ -->
        <div v-show="step === 2">
            <!-- แหล่งข้อมูล -->
            <div class="card mb-3">
                <h2 class="mb-2">
                    <FileSpreadsheet
                        :size="20"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 8px;
                            color: var(--color-brand);
                        "
                    />
                    แหล่งข้อมูล Excel
                </h2>

                <!-- Source Type -->
                <div class="flex-gap mb-2">
                    <button
                        class="btn btn-sm"
                        :class="
                            sourceType === 'file'
                                ? 'btn-primary'
                                : 'btn-secondary'
                        "
                        @click="sourceType = 'file'"
                    >
                        <FileUp :size="14" />
                        ไฟล์เดียว
                    </button>
                    <button
                        class="btn btn-sm"
                        :class="
                            sourceType === 'folder'
                                ? 'btn-primary'
                                : 'btn-secondary'
                        "
                        @click="sourceType = 'folder'"
                    >
                        <FolderOpen :size="14" />
                        โฟลเดอร์
                    </button>
                </div>

                <!-- Path Picker -->
                <div class="form-group mb-2">
                    <label class="form-label">{{
                        sourceType === "folder" ? "โฟลเดอร์" : "ไฟล์ Excel"
                    }}</label>
                    <div style="display: flex; gap: 8px">
                        <input
                            v-model="sourcePath"
                            class="form-input"
                            :placeholder="
                                sourceType === 'folder'
                                    ? 'เลือกโฟลเดอร์...'
                                    : 'เลือกไฟล์...'
                            "
                            readonly
                        />
                        <button
                            class="btn btn-secondary"
                            @click="handlePickPath"
                            :disabled="excelLoading"
                        >
                            <span
                                v-if="excelLoading"
                                class="spinner"
                                style="width: 14px; height: 14px"
                            ></span>
                            <FolderOpen v-else :size="14" />
                            เลือก
                        </button>
                    </div>
                    <p
                        style="
                            font-size: 12px;
                            color: var(--gray-500);
                            margin-top: 4px;
                        "
                    >
                        หากโฟลเดอร์ใหม่มี sheet และ column เหมือนเดิม
                        ระบบจะคงการตั้งค่าเดิมไว้ ไม่ต้องเลือกใหม่ทั้งหมด
                    </p>
                </div>

                <div
                    v-if="excelError"
                    class="mt-1"
                    style="color: var(--color-error-red); font-size: 13px"
                >
                    <AlertCircle
                        :size="14"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 4px;
                        "
                    />
                    {{ excelError }}
                </div>
            </div>

            <!-- รายชื่อ Sheet ที่พบ -->
            <div v-if="availableSheetNames.length > 0" class="card mb-3">
                <h2 class="mb-2">
                    <Table2
                        :size="20"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 8px;
                            color: var(--color-brand);
                        "
                    />
                    เลือก Sheet
                </h2>
                <p
                    style="
                        font-size: 13px;
                        color: var(--gray-700);
                        margin-bottom: 12px;
                    "
                >
                    คลิกชื่อ Sheet เพื่อเพิ่มเข้าสู่การตั้งค่า
                    (สามารถเลือกได้หลาย Sheet)
                </p>
                <div class="sheet-name-list">
                    <button
                        v-for="name in availableSheetNames"
                        :key="name"
                        class="sheet-name-chip"
                        :class="{
                            'chip-active': selectedSheets.some(
                                (s) => s.sheet_name === name,
                            ),
                        }"
                        @click="
                            selectedSheets.some((s) => s.sheet_name === name)
                                ? removeSheet(name)
                                : addSheet(name)
                        "
                    >
                        <Table2 :size="13" style="flex-shrink: 0" />
                        {{ name }}
                        <span
                            v-if="
                                selectedSheets.some(
                                    (s) => s.sheet_name === name,
                                )
                            "
                            style="color: var(--color-brand); font-weight: 700"
                            >✓</span
                        >
                    </button>
                </div>
            </div>

            <!-- ตั้งค่าแต่ละ Sheet ที่เลือก -->
            <div
                v-for="ss in selectedSheets"
                :key="ss.sheet_name"
                class="card mb-3"
            >
                <!-- Sheet header -->
                <div class="flex-between mb-2">
                    <h2 style="color: var(--color-deep-sea)">
                        <Table2
                            :size="18"
                            style="
                                display: inline;
                                vertical-align: middle;
                                margin-right: 6px;
                                color: var(--color-brand);
                            "
                        />
                        {{ ss.sheet_name }}
                    </h2>
                    <button
                        class="btn-icon"
                        @click="removeSheet(ss.sheet_name)"
                        style="color: var(--color-error-red)"
                        title="ลบ Sheet นี้"
                    >
                        <Trash2 :size="16" />
                    </button>
                </div>

                <!-- Start row -->
                <div class="form-group mb-3" style="max-width: 240px">
                    <label
                        class="form-label"
                        style="display: flex; align-items: center; gap: 6px"
                    >
                        <Hash :size="14" style="color: var(--color-brand)" />
                        เริ่มอ่านข้อมูลตั้งแต่แถวที่
                    </label>
                    <input
                        v-model.number="ss.data_start_row"
                        type="number"
                        min="1"
                        class="form-input"
                        placeholder="เช่น 7"
                        style="text-align: center"
                    />
                    <p
                        style="
                            font-size: 12px;
                            color: var(--gray-500);
                            margin-top: 4px;
                        "
                    >
                        ระบุหมายเลขแถวที่มีข้อมูลจริงเริ่มต้น (นับจาก 1)
                    </p>
                </div>

                <!-- Columns -->
                <div>
                    <label
                        class="form-label"
                        style="margin-bottom: 8px; display: block"
                    >
                        เลือกคอลัมน์ที่ต้องการ (คลิกเพื่อเลือก/ยกเลิก)
                    </label>

                    <div
                        v-if="ss.columns_loading"
                        style="
                            text-align: center;
                            padding: 24px;
                            color: var(--gray-500);
                        "
                    >
                        <span
                            class="spinner"
                            style="
                                width: 20px;
                                height: 20px;
                                display: inline-block;
                            "
                        ></span>
                        <p style="margin-top: 8px; font-size: 13px">
                            กำลังโหลดคอลัมน์...
                        </p>
                    </div>

                    <div
                        v-else-if="ss.columns.length === 0"
                        style="
                            text-align: center;
                            padding: 16px;
                            color: var(--gray-500);
                            font-size: 13px;
                        "
                    >
                        ไม่พบข้อมูลคอลัมน์
                    </div>

                    <div v-else class="col-letter-grid">
                        <button
                            v-for="col in ss.columns"
                            :key="col.letter"
                            class="col-letter-chip"
                            :class="{
                                'col-selected': isLetterSelected(
                                    ss,
                                    col.letter,
                                ),
                            }"
                            @click="toggleColumnLetter(ss, col.letter)"
                            :title="
                                col.sample_values.length > 0
                                    ? 'ตัวอย่าง: ' +
                                      col.sample_values.join(' | ')
                                    : col.letter
                            "
                        >
                            <span class="col-letter-label">{{
                                col.letter
                            }}</span>
                            <span
                                v-if="col.sample_values.length > 0"
                                class="col-sample"
                            >
                                {{ col.sample_values[0] }}
                            </span>
                        </button>
                    </div>

                    <p
                        v-if="ss.selected_letters.length > 0"
                        style="
                            margin-top: 10px;
                            font-size: 13px;
                            color: var(--gray-700);
                        "
                    >
                        เลือกแล้ว:
                        <span
                            v-for="l in [...ss.selected_letters].sort()"
                            :key="l"
                            class="selected-letter-badge"
                            >{{ l }}</span
                        >
                    </p>

                    <!-- ตั้งชื่อแสดงผลคอลัมน์ -->
                    <div
                        v-if="ss.selected_letters.length > 0"
                        class="mt-3"
                        style="margin-top: 16px"
                    >
                        <label
                            class="form-label"
                            style="
                                margin-bottom: 8px;
                                display: block;
                                font-size: 13px;
                                color: var(--gray-700);
                            "
                        >
                            ตั้งชื่อแสดงผลคอลัมน์ (ใช้เป็นหัวตารางในผลลัพธ์)
                        </label>
                        <div style="display: flex; flex-wrap: wrap; gap: 8px">
                            <div
                                v-for="letter in ss.selected_letters"
                                :key="letter"
                                style="
                                    display: flex;
                                    flex-direction: column;
                                    gap: 4px;
                                    min-width: 120px;
                                "
                            >
                                <span
                                    style="
                                        font-size: 11px;
                                        color: var(--gray-500);
                                        font-weight: 600;
                                    "
                                    >{{ letter }}</span
                                >
                                <input
                                    type="text"
                                    class="form-input"
                                    :placeholder="letter"
                                    v-model="ss.column_display_names[letter]"
                                    style="font-size: 12px; padding: 4px 8px"
                                />
                            </div>
                        </div>
                    </div>
                </div>
            </div>

            <!-- Sheet Joins (เมื่อมีมากกว่า 1 sheet) -->
            <div v-if="activeSheetNames.length > 1" class="card mb-3">
                <div class="flex-between mb-2">
                    <h2>
                        <GitMerge
                            :size="20"
                            style="
                                display: inline;
                                vertical-align: middle;
                                margin-right: 8px;
                                color: var(--color-brand);
                            "
                        />
                        Sheet Join
                    </h2>
                    <button class="btn btn-sm btn-secondary" @click="addJoin">
                        <Plus :size="14" />
                        เพิ่ม Join
                    </button>
                </div>
                <p class="mb-2" style="font-size: 13px; color: var(--gray-700)">
                    กำหนด Key สำหรับ Join ข้อมูลระหว่าง Sheet
                    (ใช้เฉพาะคอลัมน์ที่เลือกแล้ว)
                </p>

                <div
                    v-for="(join, idx) in sheetJoins"
                    :key="idx"
                    class="join-row mb-1"
                >
                    <select
                        v-model="join.left_sheet"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">Sheet ซ้าย</option>
                        <option
                            v-for="s in activeSheetNames"
                            :key="s"
                            :value="s"
                        >
                            {{ s }}
                        </option>
                    </select>
                    <select
                        v-model="join.left_column"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">-- เลือกคอลัมน์ --</option>
                        <option
                            v-for="opt in getMappingColumnOptions(
                                join.left_sheet,
                            )"
                            :key="opt.letter"
                            :value="opt.letter"
                        >
                            {{ opt.label }}
                        </option>
                    </select>
                    <span style="font-weight: 600; color: var(--gray-500)"
                        >=</span
                    >
                    <select
                        v-model="join.right_sheet"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">Sheet ขวา</option>
                        <option
                            v-for="s in activeSheetNames"
                            :key="s"
                            :value="s"
                        >
                            {{ s }}
                        </option>
                    </select>
                    <select
                        v-model="join.right_column"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">-- เลือกคอลัมน์ --</option>
                        <option
                            v-for="opt in getMappingColumnOptions(
                                join.right_sheet,
                            )"
                            :key="opt.letter"
                            :value="opt.letter"
                        >
                            {{ opt.label }}
                        </option>
                    </select>
                    <button
                        class="btn-icon"
                        @click="removeJoin(idx)"
                        style="color: var(--color-error-red)"
                    >
                        <Trash2 :size="14" />
                    </button>
                </div>
            </div>

            <div class="flex-gap">
                <button
                    class="btn btn-secondary"
                    @click="handleSaveExcel"
                    :disabled="selectedSheets.length === 0"
                >
                    <Save :size="14" />
                    บันทึก Excel
                </button>
            </div>

            <p
                v-if="excelDirty"
                style="
                    margin-top: 8px;
                    color: var(--color-amber, #e07a00);
                    font-size: 12.5px;
                    font-weight: 600;
                "
            >
                <AlertTriangle
                    :size="14"
                    style="
                        display: inline;
                        vertical-align: middle;
                        margin-right: 4px;
                    "
                />
                มีการเปลี่ยนแปลง — กรุณากด “บันทึก Excel” ก่อนไปหน้า Mapping
            </p>
            <p
                v-else-if="!excelConfigured"
                style="
                    margin-top: 8px;
                    color: var(--gray-500);
                    font-size: 12.5px;
                "
            >
                กรุณาเลือก sheet และ column แล้วกด “บันทึก Excel”
                ก่อนไปหน้า Mapping
            </p>

            <div class="flex-between mt-3">
                <button class="btn btn-secondary" @click="step = 1">
                    <ArrowLeft :size="14" />
                    กลับ: SQL
                </button>
                <button
                    class="btn btn-primary"
                    @click="goToStep(3)"
                    :disabled="excelDirty || !excelConfigured"
                >
                    ถัดไป: Mapping
                    <ArrowRight :size="14" />
                </button>
            </div>
        </div>

        <!-- ═══════ Step 3: Mapping ═══════ -->
        <div v-show="step === 3">
            <div class="card mb-3">
                <div class="flex-between mb-2">
                    <h2>
                        <Link2
                            :size="20"
                            style="
                                display: inline;
                                vertical-align: middle;
                                margin-right: 8px;
                                color: var(--color-brand);
                            "
                        />
                        เปรียบเทียบข้อมูล (Field Mapping)
                    </h2>
                    <button
                        class="btn btn-sm btn-secondary"
                        @click="addMapping"
                    >
                        <Plus :size="14" />
                        เพิ่ม
                    </button>
                </div>
                <p class="mb-2" style="font-size: 13px; color: var(--gray-700)">
                    กำหนดเงื่อนไขเปรียบเทียบ: HOSxP column = Excel sheet
                    (column) — ทุก field ต้องตรงกัน (AND)
                </p>

                <div
                    v-for="(m, idx) in fieldMappings"
                    :key="idx"
                    class="mapping-row mb-1"
                >
                    <select
                        v-model="m.hosxp_column"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">HOSxP Column</option>
                        <option
                            v-for="col in hosxpColumns"
                            :key="col"
                            :value="col"
                        >
                            {{ col }}
                        </option>
                    </select>
                    <span style="font-weight: 600; color: var(--color-brand)"
                        >=</span
                    >
                    <select
                        v-model="m.excel_sheet_name"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">Sheet</option>
                        <option
                            v-for="s in activeSheetNames"
                            :key="s"
                            :value="s"
                        >
                            {{ s }}
                        </option>
                    </select>
                    <select
                        v-model="m.excel_column"
                        class="form-select"
                        style="border-radius: 8px"
                    >
                        <option value="">-- เลือกคอลัมน์ --</option>
                        <option
                            v-for="opt in getMappingColumnOptions(
                                m.excel_sheet_name,
                            )"
                            :key="opt.letter"
                            :value="opt.letter"
                        >
                            {{ opt.label }}
                        </option>
                    </select>
                    <button
                        class="btn-icon"
                        @click="removeMapping(idx)"
                        style="color: var(--color-error-red)"
                    >
                        <Trash2 :size="14" />
                    </button>
                </div>

                <div
                    v-if="fieldMappings.length === 0"
                    class="empty-state"
                    style="padding: 24px"
                >
                    <Link2 :size="32" style="opacity: 0.3" />
                    <p>ยังไม่มีเงื่อนไขเปรียบเทียบ คลิก "เพิ่ม" เพื่อกำหนด</p>
                </div>
            </div>

            <!-- Sum Columns for Card Display -->
            <div class="card mb-3">
                <div
                    style="
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        margin-bottom: 12px;
                    "
                >
                    <h2 style="margin: 0">
                        <BarChart3
                            :size="20"
                            style="
                                display: inline;
                                vertical-align: middle;
                                margin-right: 8px;
                                color: var(--color-brand);
                            "
                        />
                        การ์ดแสดงยอดรวม
                    </h2>
                    <button
                        class="btn btn-secondary btn-sm"
                        @click="addSumColumn"
                    >
                        <Plus :size="14" />
                        เพิ่มคอลัมน์
                    </button>
                </div>
                <p
                    style="
                        font-size: 13px;
                        color: var(--gray-700);
                        margin-bottom: 12px;
                    "
                >
                    เลือกคอลัมน์ที่ต้องการรวมยอด
                    จะแสดงเป็นการ์ดสรุปบนหน้าประมวลผล
                </p>
                <div
                    v-if="sumColumns.length === 0"
                    style="
                        color: var(--gray-500);
                        font-size: 13px;
                        padding: 12px 0;
                    "
                >
                    ยังไม่มีคอลัมน์ที่เลือก
                </div>
                <div
                    v-for="(col, idx) in sumColumns"
                    :key="idx"
                    class="mapping-row"
                    style="margin-bottom: 10px"
                >
                    <div class="form-group" style="flex: 2">
                        <label class="form-label">คอลัมน์</label>
                        <select
                            :value="col.column_key"
                            @change="
                                onSumColumnKeyChange(
                                    idx,
                                    ($event.target as HTMLSelectElement).value,
                                )
                            "
                            class="form-select"
                            style="border-radius: 8px"
                        >
                            <option value="">-- เลือกคอลัมน์ --</option>
                            <option
                                v-for="opt in sumColumnOptions"
                                :key="opt.key"
                                :value="opt.key"
                            >
                                {{ opt.label }}
                            </option>
                        </select>
                    </div>
                    <div class="form-group" style="flex: 1">
                        <label class="form-label">ชื่อย่อ (alias)</label>
                        <input
                            v-model="col.alias"
                            type="text"
                            class="form-input"
                            placeholder="เช่น รวมค่ายา"
                            style="border-radius: 8px"
                        />
                    </div>
                    <button
                        class="btn btn-secondary btn-sm"
                        @click="removeSumColumn(idx)"
                        style="align-self: flex-end; margin-bottom: 4px"
                    >
                        <Trash2 :size="14" />
                    </button>
                </div>
            </div>

            <!-- ตัวเลือกเพิ่มเติม -->
            <div class="card mb-3">
                <h2 class="mb-2" style="font-size: 15px">
                    <FileSpreadsheet
                        :size="18"
                        style="
                            display: inline;
                            vertical-align: middle;
                            margin-right: 8px;
                            color: var(--color-brand);
                        "
                    />
                    ตัวเลือกเพิ่มเติม
                </h2>

                <!-- Comp Diff toggle -->
                <label
                    style="
                        display: flex;
                        align-items: center;
                        gap: 10px;
                        cursor: pointer;
                        font-size: 14px;
                        color: var(--gray-800);
                        user-select: none;
                        margin-bottom: 14px;
                    "
                >
                    <input
                        type="checkbox"
                        v-model="showCompDiff"
                        style="width: 16px; height: 16px; cursor: pointer"
                    />
                    แสดงคอลัมน์ <strong>"ส่วนต่างการชดเชย"</strong>
                    <span style="font-size: 12px; color: var(--gray-500)"
                        >(คำนวณส่วนต่าง = Excel − HOSxP)</span
                    >
                </label>

                <!-- Comp Diff config — shown only when checked -->
                <div
                    v-if="showCompDiff"
                    class="mapping-row mb-3"
                    style="flex-wrap: wrap; gap: 8px"
                >
                    <div class="form-group" style="flex: 1; min-width: 140px">
                        <label class="form-label">Excel Sheet</label>
                        <select
                            v-model="compDiff.excel_sheet_name"
                            class="form-select"
                            style="border-radius: 8px"
                        >
                            <option value="">เลือก Sheet</option>
                            <option
                                v-for="s in activeSheetNames"
                                :key="s"
                                :value="s"
                            >
                                {{ s }}
                            </option>
                        </select>
                    </div>
                    <div class="form-group" style="flex: 1; min-width: 140px">
                        <label class="form-label">Excel Column (ตัวตั้ง)</label>
                        <select
                            v-model="compDiff.excel_column"
                            class="form-select"
                            style="border-radius: 8px"
                        >
                            <option value="">-- เลือกคอลัมน์ --</option>
                            <option
                                v-for="opt in getMappingColumnOptions(
                                    compDiff.excel_sheet_name,
                                )"
                                :key="opt.letter"
                                :value="opt.letter"
                            >
                                {{ opt.label }}
                            </option>
                        </select>
                    </div>
                    <span
                        style="
                            font-weight: 600;
                            color: var(--gray-500);
                            align-self: flex-end;
                            padding-bottom: 12px;
                        "
                        >−</span
                    >
                    <div class="form-group" style="flex: 1; min-width: 140px">
                        <label class="form-label">HOSxP Column (ตัวลบ)</label>
                        <select
                            v-model="compDiff.hosxp_column"
                            class="form-select"
                            style="border-radius: 8px"
                        >
                            <option value="">เลือก Column</option>
                            <option
                                v-for="col in hosxpColumns"
                                :key="col"
                                :value="col"
                            >
                                {{ col }}
                            </option>
                        </select>
                    </div>
                </div>

                <label
                    style="
                        display: flex;
                        align-items: center;
                        gap: 10px;
                        cursor: pointer;
                        font-size: 14px;
                        color: var(--gray-800);
                        user-select: none;
                    "
                >
                    <input
                        type="checkbox"
                        v-model="showFilename"
                        style="width: 16px; height: 16px; cursor: pointer"
                    />
                    แสดงคอลัมน์ <strong>"File Name"</strong>
                    &nbsp;
                    <span style="font-size: 12px; color: var(--gray-500)">
                        (แสดงชื่อไฟล์ Excel ที่นำข้อมูลมากระทบยอด)
                    </span>
                </label>
            </div>

            <div class="flex-gap">
                <button class="btn btn-primary" @click="handleSaveMapping">
                    <Save :size="14" />
                    บันทึก Mapping
                </button>
            </div>

            <div class="flex-between mt-3">
                <button class="btn btn-secondary" @click="step = 2">
                    <ArrowLeft :size="14" />
                    กลับ: Excel
                </button>
                <button
                    class="btn btn-primary"
                    @click="router.push('/process')"
                >
                    <Play :size="14" />
                    ไปหน้าประมวลผล
                </button>
            </div>
        </div>
    </div>
</template>

<style scoped>
/* ── Sheet name chip list ── */
.sheet-name-list {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
}
.sheet-name-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border-radius: 20px;
    border: 1.5px solid var(--border-medium);
    background: var(--gray-50);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
    color: var(--gray-700);
}
.sheet-name-chip:hover {
    border-color: var(--color-brand);
    color: var(--color-brand);
    background: rgba(217, 79, 61, 0.04);
}
.sheet-name-chip.chip-active {
    border-color: var(--color-brand);
    background: rgba(217, 79, 61, 0.08);
    color: var(--color-brand);
}

/* ── Column letter grid ── */
.col-letter-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
}
.col-letter-chip {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-width: 64px;
    max-width: 100px;
    padding: 8px 10px 6px;
    border-radius: 10px;
    border: 1.5px solid var(--border-medium);
    background: var(--gray-50);
    cursor: pointer;
    transition: all 0.15s;
    gap: 3px;
}
.col-letter-chip:hover {
    border-color: var(--color-brand);
    background: rgba(217, 79, 61, 0.04);
}
.col-letter-chip.col-selected {
    border-color: var(--color-brand);
    background: rgba(217, 79, 61, 0.1);
}
.col-letter-label {
    font-size: 15px;
    font-weight: 700;
    color: var(--color-deep-sea);
    letter-spacing: 0.5px;
}
.col-letter-chip.col-selected .col-letter-label {
    color: var(--color-brand);
}
.col-sample {
    font-size: 10px;
    color: var(--gray-500);
    max-width: 88px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
}
.col-letter-chip.col-selected .col-sample {
    color: var(--color-brand);
    opacity: 0.8;
}

/* ── Selected letter badges ── */
.selected-letter-badge {
    display: inline-block;
    background: var(--color-brand);
    color: #fff;
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 10px;
    margin-right: 4px;
}

/* ── Join / Mapping rows ── */
.join-row,
.mapping-row {
    display: flex;
    align-items: center;
    gap: 8px;
}
.join-row .form-select,
.mapping-row .form-select {
    flex: 1;
}
</style>
