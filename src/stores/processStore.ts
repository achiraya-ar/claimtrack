import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface ReconcileResultRow {
  hosxp_data: Record<string, any>;
  excel_data: Record<string, any>;
  found: string;
  warning: string | null;
  compensation_diff: number | null;
}

export interface ReconcileDiagnostic {
  hosxp_row_count: number;
  excel_row_count: number;
  sheets_loaded: string[];
  columns_used: string[];
}

export interface ReconcileResult {
  hosxp_columns: string[];
  excel_columns: string[];
  rows: ReconcileResultRow[];
  total_rows: number;
  matched_count: number;
  unmatched_count: number;
  diagnostic: ReconcileDiagnostic;
}

export interface ReconcileProgress {
  step: string; // "sql" | "excel" | "reconcile" | "done"
  step_label: string;
  current: number;
  total: number;
  percent: number; // 0-100
}

export interface ImportSummary {
  imported_count: number;
  skipped: string[];
  errors: string[];
}

export const useProcessStore = defineStore("process", () => {
  const result = ref<ReconcileResult | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const cancelled = ref(false);
  const formSelectedItemId = ref<number | null>(null);
  const formDateFrom = ref<string>("");
  const formDateTo = ref<string>("");

  // Progress state
  const progress = ref<ReconcileProgress | null>(null);

  let _unlisten: UnlistenFn | null = null;

  async function _startListening() {
    // Clean up previous listener
    if (_unlisten) {
      _unlisten();
      _unlisten = null;
    }
    _unlisten = await listen<ReconcileProgress>(
      "reconcile_progress",
      (event) => {
        progress.value = event.payload;
      },
    );
  }

  function _stopListening() {
    if (_unlisten) {
      _unlisten();
      _unlisten = null;
    }
  }

  async function reconcile(
    claimItemId: number,
    dateFrom: string,
    dateTo: string,
    showFilename: boolean = false,
  ) {
    loading.value = true;
    error.value = null;
    result.value = null;
    cancelled.value = false;
    progress.value = {
      step: "sql",
      step_label: "กำลังเตรียมข้อมูล...",
      current: 0,
      total: 3,
      percent: 0,
    };

    await _startListening();

    try {
      result.value = await invoke<ReconcileResult>("reconcile", {
        claimItemId,
        dateFrom,
        dateTo,
        showFilename,
      });
    } catch (e: any) {
      const msg: string = e?.toString() ?? "เกิดข้อผิดพลาดที่ไม่ทราบสาเหตุ";
      if (msg.includes("ยกเลิก")) {
        cancelled.value = true;
        error.value = "ยกเลิกการประมวลผลแล้ว";
      } else {
        error.value = msg;
      }
      throw e;
    } finally {
      loading.value = false;
      _stopListening();
    }
  }

  async function cancelReconcile() {
    try {
      await invoke("cancel_reconcile");
      cancelled.value = true;
    } catch (_) {
      // ignore
    }
  }

  function resetProgress() {
    progress.value = null;
    error.value = null;
    cancelled.value = false;
  }

  async function exportExcel(data: ReconcileResult, savePath: string) {
    await invoke("export_result_excel", { result: data, savePath });
  }

  async function exportConfig(claimItemIds: number[], savePath: string) {
    await invoke("export_config", { claimItemIds, savePath });
  }

  async function importConfig(filePath: string): Promise<ImportSummary> {
    return await invoke<ImportSummary>("import_config", { filePath });
  }

  return {
    result,
    loading,
    error,
    cancelled,
    formSelectedItemId,
    formDateFrom,
    formDateTo,
    progress,
    reconcile,
    cancelReconcile,
    resetProgress,
    exportExcel,
    exportConfig,
    importConfig,
  };
});
