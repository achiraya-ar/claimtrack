import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface SheetColumnInfo {
  letter: string;
  index: number;
  sample_values: string[];
}

export interface ClaimItem {
  id: number | null;
  name: string;
  description: string;
  created_at?: string;
  updated_at?: string;
}

export interface SqlConfig {
  id?: number;
  claim_item_id: number;
  sql_text: string;
  tested_at?: string | null;
  test_result_preview?: string | null;
}

export interface ExcelSourceConfig {
  id?: number;
  claim_item_id: number;
  source_type: string;
  source_path: string;
}

export interface ExcelSheetConfig {
  id?: number;
  excel_source_id: number;
  sheet_name: string;
  header_row: number; // reused as data_start_row (1-based)
}

export interface ExcelColumnConfig {
  id?: number;
  sheet_config_id: number;
  column_name: string;
  display_name: string;
}

export interface SheetJoinConfig {
  id?: number;
  claim_item_id: number;
  left_sheet_config_id: number;
  left_column: string;
  right_sheet_config_id: number;
  right_column: string;
}

export interface FieldMappingConfig {
  id?: number;
  claim_item_id: number;
  hosxp_column: string;
  excel_sheet_name: string;
  excel_column: string;
  sort_order: number;
}

export interface SumColumnConfig {
  id?: number;
  claim_item_id: number;
  source_type: string; // "hosxp" | "excel"
  column_key: string; // exact key in hosxp_data or excel_data
  alias: string; // user-defined display name
  sort_order: number;
}

export interface CompensationDiffConfig {
  id?: number;
  claim_item_id: number;
  excel_sheet_name: string;
  excel_column: string;
  hosxp_column: string;
}

export interface SqlValidation {
  safe: boolean;
  reason?: string;
}

export interface ShowFilenameConfig {
  show_filename: boolean;
}

export const useItemStore = defineStore("item", () => {
  const items = ref<ClaimItem[]>([]);
  const loading = ref(false);
  const error = ref<string | null>(null);

  async function loadItems() {
    loading.value = true;
    try {
      items.value = await invoke<ClaimItem[]>("get_claim_items");
    } catch (e: any) {
      error.value = e.toString();
    } finally {
      loading.value = false;
    }
  }

  async function createItem(
    name: string,
    description: string,
  ): Promise<ClaimItem> {
    const result = await invoke<ClaimItem>("create_claim_item", {
      name,
      description,
    });
    await loadItems();
    return result;
  }

  async function updateItem(id: number, name: string, description: string) {
    await invoke("update_claim_item", { id, name, description });
    await loadItems();
  }

  async function deleteItem(id: number) {
    await invoke("delete_claim_item", { id });
    await loadItems();
  }

  async function duplicateItem(
    sourceId: number,
    name: string,
    description: string,
  ): Promise<ClaimItem> {
    const result = await invoke<ClaimItem>("duplicate_claim_item", {
      sourceId,
      name,
      description,
    });
    await loadItems();
    return result;
  }

  // SQL Config
  async function getSqlConfig(claimItemId: number): Promise<SqlConfig | null> {
    return await invoke<SqlConfig | null>("get_sql_config", { claimItemId });
  }

  async function saveSqlConfig(
    claimItemId: number,
    sqlText: string,
    testedAt: string | null,
    testResultPreview: string | null,
  ) {
    await invoke("save_sql_config", {
      claimItemId,
      sqlText,
      testedAt,
      testResultPreview,
    });
  }

  async function validateSql(sql: string): Promise<SqlValidation> {
    return await invoke<SqlValidation>("validate_sql", { sql });
  }

  async function runSqlPreview(
    sql: string,
    dateFrom: string,
    dateTo: string,
  ): Promise<Record<string, any>[]> {
    return await invoke<Record<string, any>[]>("run_sql_preview", {
      sql,
      dateFrom,
      dateTo,
    });
  }

  // Excel Source
  async function getExcelSource(
    claimItemId: number,
  ): Promise<ExcelSourceConfig | null> {
    return await invoke<ExcelSourceConfig | null>("get_excel_source", {
      claimItemId,
    });
  }

  async function saveExcelSource(
    claimItemId: number,
    sourceType: string,
    sourcePath: string,
  ): Promise<number> {
    return await invoke<number>("save_excel_source", {
      claimItemId,
      sourceType,
      sourcePath,
    });
  }

  // Excel Sheets
  async function getExcelSheets(
    excelSourceId: number,
  ): Promise<ExcelSheetConfig[]> {
    return await invoke<ExcelSheetConfig[]>("get_excel_sheets", {
      excelSourceId,
    });
  }

  async function saveExcelSheets(
    excelSourceId: number,
    sheets: ExcelSheetConfig[],
  ): Promise<ExcelSheetConfig[]> {
    return await invoke<ExcelSheetConfig[]>("save_excel_sheets", {
      excelSourceId,
      sheets,
    });
  }

  // Excel Columns
  async function getExcelColumns(
    sheetConfigId: number,
  ): Promise<ExcelColumnConfig[]> {
    return await invoke<ExcelColumnConfig[]>("get_excel_columns", {
      sheetConfigId,
    });
  }

  async function saveExcelColumns(
    sheetConfigId: number,
    columns: ExcelColumnConfig[],
  ) {
    await invoke("save_excel_columns", { sheetConfigId, columns });
  }

  // Sheet Joins
  async function getSheetJoins(
    claimItemId: number,
  ): Promise<SheetJoinConfig[]> {
    return await invoke<SheetJoinConfig[]>("get_sheet_joins", { claimItemId });
  }

  async function saveSheetJoins(claimItemId: number, joins: SheetJoinConfig[]) {
    await invoke("save_sheet_joins", { claimItemId, joins });
  }

  // Field Mappings
  async function getFieldMappings(
    claimItemId: number,
  ): Promise<FieldMappingConfig[]> {
    return await invoke<FieldMappingConfig[]>("get_field_mappings", {
      claimItemId,
    });
  }

  async function saveFieldMappings(
    claimItemId: number,
    mappings: FieldMappingConfig[],
  ) {
    await invoke("save_field_mappings", { claimItemId, mappings });
  }

  // Compensation Diff
  async function getCompensationDiff(
    claimItemId: number,
  ): Promise<CompensationDiffConfig | null> {
    return await invoke<CompensationDiffConfig | null>(
      "get_compensation_diff",
      { claimItemId },
    );
  }

  async function saveCompensationDiff(
    claimItemId: number,
    excelSheetName: string,
    excelColumn: string,
    hosxpColumn: string,
  ) {
    await invoke("save_compensation_diff", {
      claimItemId,
      excelSheetName,
      excelColumn,
      hosxpColumn,
    });
  }

  // Show Filename
  async function getShowFilename(claimItemId: number): Promise<boolean> {
    return await invoke<boolean>("get_show_filename", { claimItemId });
  }

  async function saveShowFilename(
    claimItemId: number,
    showFilename: boolean,
  ): Promise<void> {
    await invoke("save_show_filename", { claimItemId, showFilename });
  }

  // Sum Columns
  async function getSumColumns(
    claimItemId: number,
  ): Promise<SumColumnConfig[]> {
    return await invoke<SumColumnConfig[]>("get_sum_columns", { claimItemId });
  }

  async function saveSumColumns(
    claimItemId: number,
    columns: SumColumnConfig[],
  ) {
    await invoke("save_sum_columns", { claimItemId, columns });
  }

  // Parse Excel - returns sheet -> column info list
  async function parseExcel(
    path: string,
    sourceType: string,
  ): Promise<Record<string, SheetColumnInfo[]>> {
    return await invoke<Record<string, SheetColumnInfo[]>>("parse_excel", {
      path,
      sourceType,
    });
  }

  // Get sheet names only
  async function getExcelSheetNames(
    path: string,
    sourceType: string,
  ): Promise<string[]> {
    return await invoke<string[]>("get_excel_sheet_names", {
      path,
      sourceType,
    });
  }

  // Get column letters for a specific sheet
  async function getExcelColumnLetters(
    path: string,
    sourceType: string,
    sheetName: string,
  ): Promise<SheetColumnInfo[]> {
    return await invoke<SheetColumnInfo[]>("get_excel_column_letters", {
      path,
      sourceType,
      sheetName,
    });
  }

  return {
    items,
    loading,
    error,
    loadItems,
    createItem,
    updateItem,
    deleteItem,
    duplicateItem,
    getSqlConfig,
    saveSqlConfig,
    validateSql,
    runSqlPreview,
    getExcelSource,
    saveExcelSource,
    getExcelSheets,
    saveExcelSheets,
    getExcelColumns,
    saveExcelColumns,
    getSheetJoins,
    saveSheetJoins,
    getFieldMappings,
    saveFieldMappings,
    getCompensationDiff,
    saveCompensationDiff,
    getShowFilename,
    saveShowFilename,
    parseExcel,
    getExcelSheetNames,
    getExcelColumnLetters,
    getSumColumns,
    saveSumColumns,
  };
});
