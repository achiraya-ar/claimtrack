<script setup lang="ts">
import { onMounted, ref, computed, watch, onBeforeUnmount } from "vue";
import { useRouter } from "vue-router";
import { useItemStore, type SumColumnConfig } from "../stores/itemStore";
import { useProcessStore } from "../stores/processStore";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import {
    Play,
    Square,
    CheckCircle,
    XCircle,
    AlertCircle,
    BarChart3,
    ChevronRight,
    FileSpreadsheet,
    Database,
    RefreshCw,
    Info,
    Search,
    ChevronDown,
    X,
    Sigma,
    ArrowRight,
    CalendarDays,
    Download,
} from "lucide-vue-next";

const router = useRouter();
const itemStore = useItemStore();
const processStore = useProcessStore();

// ── Local UI state ──
const showDiagnostic = ref(false);
const exporting = ref(false);
const exportSuccess = ref(false);

// ── Searchable dropdown ──
const itemSearch = ref("");
const showDropdown = ref(false);
const dropdownRef = ref<HTMLElement | null>(null);
const searchInputRef = ref<HTMLInputElement | null>(null);

const filteredItems = computed(() => {
    const q = itemSearch.value.trim().toLowerCase();
    if (!q) return itemStore.items;
    return itemStore.items.filter(
        (i) =>
            i.name.toLowerCase().includes(q) ||
            (i.description || "").toLowerCase().includes(q),
    );
});

const selectedItem = computed(
    () =>
        itemStore.items.find((i) => i.id === processStore.formSelectedItemId) ??
        null,
);

function openDropdown() {
    showDropdown.value = true;
    itemSearch.value = "";
    setTimeout(() => searchInputRef.value?.focus(), 30);
}

function selectItem(item: (typeof itemStore.items)[0]) {
    processStore.formSelectedItemId = item.id;
    showDropdown.value = false;
    itemSearch.value = "";
}

function clearSelection(e: Event) {
    e.stopPropagation();
    processStore.formSelectedItemId = null;
    itemSearch.value = "";
    showDropdown.value = false;
}

function handleClickOutside(e: MouseEvent) {
    if (dropdownRef.value && !dropdownRef.value.contains(e.target as Node)) {
        showDropdown.value = false;
    }
}

onMounted(() => {
    itemStore.loadItems();
    document.addEventListener("mousedown", handleClickOutside);
});

onBeforeUnmount(() => {
    document.removeEventListener("mousedown", handleClickOutside);
});

// ── Sum columns ──
const sumColumnConfigs = ref<SumColumnConfig[]>([]);

watch(
    () => processStore.formSelectedItemId,
    async (id) => {
        if (id) {
            try {
                sumColumnConfigs.value = await itemStore.getSumColumns(id);
            } catch (_) {
                sumColumnConfigs.value = [];
            }
        } else {
            sumColumnConfigs.value = [];
        }
    },
    { immediate: true },
);

// ── Progress / result computed ──
const progressBarColor = computed(() => {
    const step = processStore.progress?.step;
    if (step === "done") return "#2a8f6f";
    if (processStore.cancelled) return "var(--color-amber, #e07a00)";
    return "var(--color-brand)";
});

const matchRate = computed(() => {
    const r = processStore.result;
    if (!r || r.total_rows === 0) return 0;
    return Math.round((r.matched_count / r.total_rows) * 100);
});

const matchRateColor = computed(() => {
    if (matchRate.value >= 90) return "#2a8f6f";
    if (matchRate.value >= 60) return "var(--color-amber, #e07a00)";
    return "var(--color-error-red)";
});

const sumValues = computed(() => {
    const result = processStore.result;
    if (!result || sumColumnConfigs.value.length === 0) return [];
    return sumColumnConfigs.value
        .filter((c) => c.column_key)
        .map((c) => {
            let total = 0;
            for (const row of result.rows) {
                const val =
                    c.source_type === "hosxp"
                        ? row.hosxp_data[c.column_key]
                        : row.excel_data[c.column_key];
                if (val !== null && val !== undefined && val !== "") {
                    const num = Number(String(val).replace(/,/g, ""));
                    if (!isNaN(num)) total += num;
                }
            }
            return {
                alias: c.alias || c.column_key,
                total,
                source_type: c.source_type,
            };
        });
});

// ── Actions ──
function formatDate(d: string) {
    return d ?? "";
}

async function handleProcess() {
    if (
        !processStore.formSelectedItemId ||
        !processStore.formDateFrom ||
        !processStore.formDateTo
    )
        return;
    showDiagnostic.value = false;
    try {
        let showFilename = false;
        try {
            showFilename = await invoke<boolean>("get_show_filename", {
                claimItemId: processStore.formSelectedItemId,
            });
        } catch (_) {}
        await processStore.reconcile(
            processStore.formSelectedItemId,
            formatDate(processStore.formDateFrom),
            formatDate(processStore.formDateTo),
            showFilename,
        );
    } catch (_) {}
}

async function handleCancel() {
    await processStore.cancelReconcile();
}

function handleReset() {
    processStore.resetProgress();
}

const canRun = computed(
    () =>
        !!processStore.formSelectedItemId &&
        !!processStore.formDateFrom &&
        !!processStore.formDateTo &&
        !processStore.loading,
);

// ── Export ──
function getExportFileName(): string {
    const item = selectedItem.value;
    const rawName = item?.name ?? "result";
    const safeName = rawName.replace(/[/\\?%*:|"<>]/g, "_").trim();
    const now = new Date();
    const y = now.getFullYear();
    const m = String(now.getMonth() + 1).padStart(2, "0");
    const d = String(now.getDate()).padStart(2, "0");
    return `${safeName}_ClaimTrack_${y}${m}${d}.xlsx`;
}

async function handleExport() {
    if (!processStore.result) return;
    exporting.value = true;
    try {
        const path = await save({
            title: "ส่งออกผลลัพธ์ Excel",
            filters: [{ name: "Excel", extensions: ["xlsx"] }],
            defaultPath: getExportFileName(),
        });
        if (path) {
            await processStore.exportExcel(processStore.result, path);
            exportSuccess.value = true;
            setTimeout(() => (exportSuccess.value = false), 3000);
        }
    } catch (e: any) {
        alert("ไม่สามารถส่งออกได้: " + e.toString());
    } finally {
        exporting.value = false;
    }
}
</script>

<template>
    <div class="page-container">
        <!-- ══ PAGE HEADER ══ -->
        <div class="page-header">
            <div class="flex-center">
                <Play :size="28" style="color: var(--color-brand)" />
                <h1>ประมวลผลกระทบยอด</h1>
            </div>
            <p>เลือกรายการและช่วงวันที่เพื่อเริ่มกระทบยอดข้อมูล</p>
        </div>

        <!-- ══ INPUT PANEL (single inline row) ══ -->
        <div class="input-card mb-3">
            <div class="inline-form">
                <!-- ── Item Selector ── -->
                <div class="if-col if-item">
                    <span class="if-label">
                        <Search :size="11" />
                        เลือกรายการ
                    </span>
                    <div
                        class="item-selector"
                        ref="dropdownRef"
                        :class="{
                            open: showDropdown,
                            disabled: processStore.loading,
                        }"
                    >
                        <div
                            class="selector-trigger"
                            @click="!processStore.loading && openDropdown()"
                        >
                            <Search
                                v-if="!selectedItem"
                                :size="15"
                                class="selector-icon"
                            />
                            <span v-if="selectedItem" class="selector-value">{{
                                selectedItem.name
                            }}</span>
                            <span v-else class="selector-placeholder">
                                ค้นหาหรือเลือกรายการ...
                            </span>
                            <div class="selector-actions">
                                <button
                                    v-if="selectedItem"
                                    class="clear-btn"
                                    @click="clearSelection"
                                    title="ล้างการเลือก"
                                >
                                    <X :size="13" />
                                </button>
                                <ChevronDown :size="14" class="chevron-icon" />
                            </div>
                        </div>

                        <div v-if="showDropdown" class="selector-dropdown">
                            <div class="dropdown-search">
                                <Search :size="14" class="ds-icon" />
                                <input
                                    ref="searchInputRef"
                                    v-model="itemSearch"
                                    type="text"
                                    placeholder="พิมพ์เพื่อค้นหา..."
                                    class="ds-input"
                                    @keydown.escape="showDropdown = false"
                                />
                                <span class="ds-count">
                                    {{ filteredItems.length }} รายการ
                                </span>
                            </div>
                            <div class="dropdown-list">
                                <div
                                    v-if="filteredItems.length === 0"
                                    class="dropdown-empty"
                                >
                                    ไม่พบรายการที่ค้นหา
                                </div>
                                <button
                                    v-for="item in filteredItems"
                                    :key="item.id!"
                                    class="dropdown-option"
                                    :class="{
                                        selected:
                                            processStore.formSelectedItemId ===
                                            item.id,
                                    }"
                                    @click="selectItem(item)"
                                >
                                    <span class="opt-name">{{
                                        item.name
                                    }}</span>
                                    <span
                                        v-if="item.description"
                                        class="opt-desc"
                                    >
                                        {{ item.description }}
                                    </span>
                                    <CheckCircle
                                        v-if="
                                            processStore.formSelectedItemId ===
                                            item.id
                                        "
                                        :size="14"
                                        class="opt-check"
                                    />
                                </button>
                            </div>
                        </div>
                    </div>
                </div>

                <!-- ── Separator ── -->
                <div class="if-sep"></div>

                <!-- ── Date Range ── -->
                <div class="if-col if-dates">
                    <span class="if-label">
                        <CalendarDays :size="11" />
                        ช่วงวันที่
                    </span>
                    <div class="if-date-row">
                        <input
                            type="date"
                            v-model="processStore.formDateFrom"
                            class="date-field if-date"
                            :disabled="processStore.loading"
                        />
                        <ArrowRight :size="13" class="if-arrow" />
                        <input
                            type="date"
                            v-model="processStore.formDateTo"
                            class="date-field if-date"
                            :disabled="processStore.loading"
                        />
                    </div>
                </div>

                <!-- ── Separator ── -->
                <div class="if-sep"></div>

                <!-- ── Action ── -->
                <div class="if-col if-action">
                    <span class="if-label" aria-hidden="true">&nbsp;</span>
                    <div class="if-btn-group">
                        <button
                            class="run-btn"
                            :class="{ loading: processStore.loading }"
                            :disabled="!canRun"
                            @click="handleProcess"
                        >
                            <span
                                v-if="processStore.loading"
                                class="spinner"
                                style="width: 14px; height: 14px"
                            ></span>
                            <Play v-else :size="14" />
                            {{
                                processStore.loading
                                    ? "กำลังประมวลผล..."
                                    : "เริ่มประมวลผล"
                            }}
                        </button>
                        <button
                            v-if="processStore.loading"
                            class="btn-cancel btn-cancel-compact"
                            @click="handleCancel"
                            title="หยุดการประมวลผล"
                        >
                            <Square :size="14" />
                            หยุด
                        </button>
                    </div>
                </div>
            </div>
        </div>

        <!-- ══ PROGRESS ══ -->
        <div
            v-if="
                processStore.loading ||
                (processStore.progress && processStore.progress.step !== 'done')
            "
            class="progress-panel"
        >
            <!-- Steps -->
            <div class="progress-steps">
                <div
                    class="step"
                    :class="{
                        active: processStore.progress?.step === 'sql',
                        done: ['excel', 'reconcile', 'done'].includes(
                            processStore.progress?.step ?? '',
                        ),
                    }"
                >
                    <div class="step-dot"><Database :size="12" /></div>
                    <span>HOSxP</span>
                </div>
                <div class="step-line"></div>
                <div
                    class="step"
                    :class="{
                        active: processStore.progress?.step === 'excel',
                        done: ['reconcile', 'done'].includes(
                            processStore.progress?.step ?? '',
                        ),
                    }"
                >
                    <div class="step-dot">
                        <FileSpreadsheet :size="12" />
                    </div>
                    <span>Excel</span>
                </div>
                <div class="step-line"></div>
                <div
                    class="step"
                    :class="{
                        active: processStore.progress?.step === 'reconcile',
                        done: processStore.progress?.step === 'done',
                    }"
                >
                    <div class="step-dot"><RefreshCw :size="12" /></div>
                    <span>กระทบยอด</span>
                </div>
                <div class="step-line"></div>
                <div
                    class="step"
                    :class="{ done: processStore.progress?.step === 'done' }"
                >
                    <div class="step-dot"><CheckCircle :size="12" /></div>
                    <span>เสร็จ</span>
                </div>
            </div>

            <!-- Bar + Label -->
            <div class="progress-label-row">
                <span class="progress-label-text">
                    {{ processStore.progress?.step_label ?? "กำลังเตรียม..." }}
                </span>
                <span class="progress-pct" :style="{ color: progressBarColor }">
                    {{ processStore.progress?.percent ?? 0 }}%
                </span>
            </div>
            <div class="progress-track">
                <div
                    class="progress-fill"
                    :style="{
                        width: (processStore.progress?.percent ?? 0) + '%',
                        background: progressBarColor,
                    }"
                ></div>
            </div>
            <div
                v-if="
                    processStore.progress?.step === 'reconcile' &&
                    processStore.progress.total > 0
                "
                class="progress-row-count"
            >
                {{ processStore.progress.current.toLocaleString() }} /
                {{ processStore.progress.total.toLocaleString() }} แถว
            </div>
        </div>

        <!-- ══ ERROR ══ -->
        <div
            v-if="processStore.error && !processStore.loading"
            class="error-panel"
        >
            <div class="error-header">
                <AlertCircle :size="18" />
                <span>{{
                    processStore.cancelled
                        ? "ยกเลิกการประมวลผล"
                        : "เกิดข้อผิดพลาด"
                }}</span>
            </div>
            <p class="error-msg">{{ processStore.error }}</p>
            <button class="btn btn-secondary btn-sm" @click="handleReset">
                <RefreshCw :size="13" />
                ล้างข้อผิดพลาด
            </button>
        </div>

        <!-- ══ RESULTS ══ -->
        <div
            v-if="processStore.result && !processStore.loading"
            class="results-section"
        >
            <!-- Match Rate Hero -->
            <div class="match-hero">
                <div class="match-left">
                    <span class="match-label">อัตราการพบข้อมูล</span>
                    <div class="match-track">
                        <div
                            class="match-fill"
                            :style="{
                                width: matchRate + '%',
                                background: matchRateColor,
                            }"
                        ></div>
                    </div>
                </div>
                <div class="match-pct" :style="{ color: matchRateColor }">
                    {{ matchRate }}<span class="match-pct-sym">%</span>
                </div>
            </div>

            <!-- Main Stats Row -->
            <div class="stats-row">
                <!-- Total -->
                <div class="stat-tile tile-neutral">
                    <div class="tile-icon-wrap tile-icon-neutral">
                        <BarChart3 :size="18" />
                    </div>
                    <div class="tile-body">
                        <div class="tile-value">
                            {{
                                processStore.result.total_rows.toLocaleString()
                            }}
                        </div>
                        <div class="tile-label">จำนวนทั้งหมด</div>
                    </div>
                </div>

                <!-- Found -->
                <div class="stat-tile tile-success">
                    <div class="tile-icon-wrap tile-icon-success">
                        <CheckCircle :size="18" />
                    </div>
                    <div class="tile-body">
                        <div class="tile-value tile-value-success">
                            {{
                                processStore.result.matched_count.toLocaleString()
                            }}
                        </div>
                        <div class="tile-label">พบข้อมูล</div>
                    </div>
                </div>

                <!-- Not Found -->
                <div class="stat-tile tile-error">
                    <div class="tile-icon-wrap tile-icon-error">
                        <XCircle :size="18" />
                    </div>
                    <div class="tile-body">
                        <div class="tile-value tile-value-error">
                            {{
                                processStore.result.unmatched_count.toLocaleString()
                            }}
                        </div>
                        <div class="tile-label">ไม่พบข้อมูล</div>
                    </div>
                </div>
            </div>

            <!-- Sum Cards -->
            <div v-if="sumValues.length > 0" class="sum-row">
                <div v-for="sv in sumValues" :key="sv.alias" class="sum-tile">
                    <div class="sum-tile-top">
                        <div class="sum-icon-wrap">
                            <Sigma :size="14" />
                        </div>
                        <span class="sum-source-badge">
                            {{ sv.source_type === "hosxp" ? "HOSxP" : "Excel" }}
                        </span>
                    </div>
                    <div class="sum-value">
                        {{
                            sv.total.toLocaleString(undefined, {
                                minimumFractionDigits: 2,
                                maximumFractionDigits: 2,
                            })
                        }}
                    </div>
                    <div class="sum-label">{{ sv.alias }}</div>
                </div>
            </div>

            <!-- Diagnostic (collapsible) -->
            <div class="diag-section">
                <button
                    class="diag-toggle"
                    @click="showDiagnostic = !showDiagnostic"
                >
                    <Info :size="13" />
                    {{ showDiagnostic ? "ซ่อน" : "แสดง" }} ข้อมูล Diagnostic
                    <ChevronDown
                        :size="13"
                        :style="{
                            transform: showDiagnostic
                                ? 'rotate(180deg)'
                                : 'rotate(0)',
                            transition: 'transform 0.2s',
                        }"
                    />
                </button>

                <div v-if="showDiagnostic" class="diag-body">
                    <div class="diag-grid">
                        <div class="diag-item">
                            <span class="diag-label">
                                <Database
                                    :size="12"
                                    style="
                                        display: inline;
                                        vertical-align: middle;
                                        margin-right: 4px;
                                    "
                                />
                                HOSxP rows
                            </span>
                            <span class="diag-val">
                                {{
                                    processStore.result.diagnostic.hosxp_row_count.toLocaleString()
                                }}
                            </span>
                        </div>
                        <div class="diag-item">
                            <span class="diag-label">
                                <FileSpreadsheet
                                    :size="12"
                                    style="
                                        display: inline;
                                        vertical-align: middle;
                                        margin-right: 4px;
                                    "
                                />
                                Excel rows
                            </span>
                            <span class="diag-val">
                                {{
                                    processStore.result.diagnostic.excel_row_count.toLocaleString()
                                }}
                            </span>
                        </div>
                        <div class="diag-item diag-full">
                            <span class="diag-label">Sheets ที่โหลด</span>
                            <div class="diag-chips">
                                <span
                                    v-for="s in processStore.result.diagnostic
                                        .sheets_loaded"
                                    :key="s"
                                    class="diag-chip"
                                    >{{ s }}</span
                                >
                                <span
                                    v-if="
                                        processStore.result.diagnostic
                                            .sheets_loaded.length === 0
                                    "
                                    class="diag-empty"
                                    >— ไม่มี</span
                                >
                            </div>
                        </div>
                        <div class="diag-item diag-full">
                            <span class="diag-label">Columns ที่ใช้</span>
                            <div class="diag-chips">
                                <span
                                    v-for="c in processStore.result.diagnostic
                                        .columns_used"
                                    :key="c"
                                    class="diag-chip diag-chip-col"
                                    >{{ c }}</span
                                >
                                <span
                                    v-if="
                                        processStore.result.diagnostic
                                            .columns_used.length === 0
                                    "
                                    class="diag-empty"
                                    >— ไม่มี</span
                                >
                            </div>
                        </div>
                    </div>
                </div>
            </div>

            <!-- Result Actions Row -->
            <div class="result-actions">
                <button
                    class="export-btn"
                    @click="handleExport"
                    :disabled="exporting || !processStore.result"
                >
                    <Download :size="15" />
                    {{ exporting ? "กำลังส่งออก..." : "ส่งออก Excel" }}
                </button>
                <button
                    class="view-full-btn"
                    @click="
                        router.push(
                            `/result/${processStore.formSelectedItemId}`,
                        )
                    "
                >
                    ดูผลลัพธ์แบบเต็ม
                    <ChevronRight :size="16" />
                </button>
            </div>
        </div>

        <!-- Export success toast -->
        <div v-if="exportSuccess" class="toast toast-success">
            <CheckCircle
                :size="16"
                style="
                    display: inline;
                    vertical-align: middle;
                    margin-right: 8px;
                "
            />
            ส่งออก Excel สำเร็จ
        </div>
    </div>
</template>

<style scoped>
/* ═══════════════════════════════════════
   INPUT CARD
═══════════════════════════════════════ */
.input-card {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 18px;
    box-shadow: var(--shadow-card);
    overflow: visible;
    padding: 0;
}

/* ── Inline single-row form ── */
.inline-form {
    display: flex;
    align-items: flex-end;
    padding: 18px 22px;
    gap: 0;
    flex-wrap: wrap;
}

.if-col {
    display: flex;
    flex-direction: column;
    gap: 7px;
}

.if-item {
    flex: 1 1 200px;
    min-width: 180px;
}

.if-dates {
    flex: 0 0 auto;
}

.if-action {
    flex: 0 0 auto;
}

.if-sep {
    width: 1px;
    background: var(--border-subtle);
    align-self: stretch;
    margin: 0 18px;
    flex-shrink: 0;
}

.if-label {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 700;
    color: var(--gray-500);
    text-transform: uppercase;
    letter-spacing: 0.7px;
    white-space: nowrap;
}

.if-date-row {
    display: flex;
    align-items: center;
    gap: 8px;
}

.if-date {
    width: 138px;
}

.if-arrow {
    color: var(--gray-300);
    flex-shrink: 0;
}

.if-btn-group {
    display: flex;
    gap: 8px;
    align-items: center;
}

/* ── Date field ── */
.date-field {
    width: 100%;
    padding: 9px 12px;
    border: 1.5px solid var(--border-medium);
    border-radius: 9px;
    font-size: 14px;
    color: var(--color-deep-sea);
    background: #fff;
    cursor: pointer;
    font-family: inherit;
    transition:
        border-color 0.15s,
        box-shadow 0.15s;
    outline: none;
}
.date-field:focus {
    border-color: var(--color-brand);
    box-shadow: 0 0 0 3px rgba(217, 79, 61, 0.08);
}
.date-field:disabled {
    background: var(--gray-50);
    cursor: not-allowed;
    opacity: 0.6;
}
.date-field::-webkit-calendar-picker-indicator {
    cursor: pointer;
    opacity: 0.45;
}

/* ── Run button ── */
.run-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 20px;
    background: var(--color-brand);
    color: #fff;
    border: none;
    border-radius: 10px;
    font-size: 14px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    letter-spacing: 0.1px;
    white-space: nowrap;
    transition:
        background 0.15s,
        transform 0.1s,
        opacity 0.15s,
        box-shadow 0.15s;
    box-shadow: 0 2px 8px rgba(217, 79, 61, 0.25);
}
.run-btn:hover:not(:disabled) {
    background: var(--color-error-red);
    box-shadow: 0 4px 12px rgba(217, 79, 61, 0.35);
}
.run-btn:active:not(:disabled) {
    transform: scale(0.99);
    box-shadow: none;
}
.run-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
    box-shadow: none;
}
.run-btn.loading {
    opacity: 0.85;
}

/* ── Cancel button ── */
.btn-cancel {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 14px;
    background: transparent;
    color: var(--color-error-red);
    border: 1.5px solid var(--color-error-red);
    border-radius: 10px;
    font-size: 14px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: background 0.15s;
    white-space: nowrap;
}
.btn-cancel:hover {
    background: rgba(217, 79, 61, 0.06);
}
.btn-cancel-compact {
    padding: 10px 12px;
}

/* ═══════════════════════════════════════
   SEARCHABLE DROPDOWN
═══════════════════════════════════════ */
.item-selector {
    position: relative;
}
.item-selector.disabled .selector-trigger {
    opacity: 0.6;
    cursor: not-allowed;
}

.selector-trigger {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 13px;
    border: 1.5px solid var(--border-medium);
    border-radius: 10px;
    background: #fff;
    cursor: pointer;
    transition:
        border-color 0.15s,
        box-shadow 0.15s;
    min-height: 40px;
    user-select: none;
}
.item-selector.open .selector-trigger,
.selector-trigger:hover {
    border-color: var(--color-brand);
}
.item-selector.open .selector-trigger {
    box-shadow: 0 0 0 3px rgba(217, 79, 61, 0.1);
    border-radius: 10px 10px 0 0;
    border-bottom-color: transparent;
}

.selector-icon {
    color: var(--gray-500);
    flex-shrink: 0;
}
.selector-value {
    flex: 1;
    font-size: 14px;
    font-weight: 500;
    color: var(--color-deep-sea);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.selector-placeholder {
    flex: 1;
    font-size: 14px;
    color: var(--gray-400);
}
.selector-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
}
.clear-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    background: var(--gray-100);
    border: none;
    border-radius: 50%;
    color: var(--gray-500);
    cursor: pointer;
    transition:
        background 0.15s,
        color 0.15s;
    padding: 0;
}
.clear-btn:hover {
    background: var(--gray-200);
    color: var(--color-error-red);
}
.chevron-icon {
    color: var(--gray-400);
    transition: transform 0.2s;
}
.item-selector.open .chevron-icon {
    transform: rotate(180deg);
}

/* ── Dropdown panel ── */
.selector-dropdown {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    z-index: 200;
    background: #fff;
    border: 1.5px solid var(--color-brand);
    border-top: none;
    border-radius: 0 0 12px 12px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.1);
    overflow: hidden;
}

.dropdown-search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 13px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--gray-50);
}
.ds-icon {
    color: var(--gray-500);
    flex-shrink: 0;
}
.ds-input {
    flex: 1;
    border: none;
    background: transparent;
    font-size: 14px;
    color: var(--color-deep-sea);
    font-family: inherit;
    outline: none;
}
.ds-input::placeholder {
    color: var(--gray-400);
}
.ds-count {
    font-size: 11px;
    color: var(--gray-400);
    white-space: nowrap;
    font-weight: 500;
}

.dropdown-list {
    max-height: 260px;
    overflow-y: auto;
}
.dropdown-empty {
    padding: 20px;
    text-align: center;
    font-size: 13px;
    color: var(--gray-400);
}
.dropdown-option {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 10px 13px;
    text-align: left;
    background: transparent;
    border: none;
    cursor: pointer;
    font-family: inherit;
    transition: background 0.1s;
    border-bottom: 1px solid var(--border-subtle);
}
.dropdown-option:last-child {
    border-bottom: none;
}
.dropdown-option:hover {
    background: var(--gray-50);
}
.dropdown-option.selected {
    background: rgba(217, 79, 61, 0.05);
}
.opt-name {
    flex: 1;
    font-size: 14px;
    font-weight: 500;
    color: var(--color-deep-sea);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.opt-desc {
    font-size: 12px;
    color: var(--gray-500);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 180px;
}
.opt-check {
    color: var(--color-brand);
    flex-shrink: 0;
}

/* ═══════════════════════════════════════
   PROGRESS PANEL
═══════════════════════════════════════ */
.progress-panel {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 16px;
    padding: 20px 22px;
    box-shadow: var(--shadow-card);
}

.progress-steps {
    display: flex;
    align-items: center;
    margin-bottom: 18px;
}
.step {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    flex: 1;
}
.step span {
    font-size: 11px;
    color: var(--gray-400);
    font-weight: 500;
}
.step.active span {
    color: var(--color-brand);
    font-weight: 600;
}
.step.done span {
    color: #2a8f6f;
}

.step-dot {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 2px solid var(--border-medium);
    background: var(--gray-50);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--gray-400);
    transition: all 0.25s;
}
.step.active .step-dot {
    border-color: var(--color-brand);
    background: rgba(217, 79, 61, 0.08);
    color: var(--color-brand);
}
.step.done .step-dot {
    border-color: #2a8f6f;
    background: rgba(42, 143, 111, 0.1);
    color: #2a8f6f;
}
.step-line {
    flex: 1;
    height: 2px;
    background: var(--border-subtle);
    margin-bottom: 20px;
}

.progress-label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
}
.progress-label-text {
    font-size: 13px;
    color: var(--gray-700);
    font-weight: 500;
}
.progress-pct {
    font-size: 15px;
    font-weight: 700;
}
.progress-track {
    width: 100%;
    height: 8px;
    background: var(--gray-100);
    border-radius: 99px;
    overflow: hidden;
}
.progress-fill {
    height: 100%;
    border-radius: 99px;
    transition:
        width 0.3s ease,
        background 0.3s ease;
    min-width: 4px;
}
.progress-row-count {
    font-size: 12px;
    color: var(--gray-500);
    text-align: right;
    margin-top: 6px;
}

/* ═══════════════════════════════════════
   ERROR PANEL
═══════════════════════════════════════ */
.error-panel {
    background: #fff;
    border: 1.5px solid rgba(217, 79, 61, 0.2);
    border-radius: 14px;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
}
.error-header {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--color-error-red);
    font-weight: 600;
    font-size: 15px;
}
.error-msg {
    font-size: 13px;
    color: var(--gray-700);
    background: var(--gray-50);
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    padding: 10px 13px;
    line-height: 1.6;
    word-break: break-word;
}

/* ═══════════════════════════════════════
   RESULTS SECTION
═══════════════════════════════════════ */
.results-section {
    display: flex;
    flex-direction: column;
    gap: 14px;
}

/* ── Match Rate Hero ── */
.match-hero {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 16px;
    padding: 18px 22px;
    display: flex;
    align-items: center;
    gap: 20px;
    box-shadow: var(--shadow-card);
}
.match-left {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 10px;
}
.match-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--gray-500);
    text-transform: uppercase;
    letter-spacing: 0.6px;
}
.match-track {
    width: 100%;
    height: 10px;
    background: var(--gray-100);
    border-radius: 99px;
    overflow: hidden;
}
.match-fill {
    height: 100%;
    border-radius: 99px;
    transition:
        width 0.6s ease,
        background 0.3s;
}
.match-pct {
    font-size: 2.6rem;
    font-weight: 800;
    letter-spacing: -2px;
    line-height: 1;
    white-space: nowrap;
}
.match-pct-sym {
    font-size: 1.4rem;
    font-weight: 700;
    letter-spacing: 0;
}

/* ── Main Stat Tiles ── */
.stats-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
}
.stat-tile {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    padding: 16px 18px;
    display: flex;
    align-items: center;
    gap: 14px;
    box-shadow: var(--shadow-card);
    transition: box-shadow 0.15s;
}
.stat-tile:hover {
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.07);
}

.tile-icon-wrap {
    width: 40px;
    height: 40px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
}
.tile-icon-neutral {
    background: rgba(47, 62, 70, 0.08);
    color: var(--color-deep-sea);
}
.tile-icon-success {
    background: rgba(42, 143, 111, 0.1);
    color: #2a8f6f;
}
.tile-icon-error {
    background: rgba(217, 79, 61, 0.1);
    color: var(--color-brand);
}

.tile-body {
    flex: 1;
    min-width: 0;
}
.tile-value {
    font-size: 1.55rem;
    font-weight: 700;
    letter-spacing: -0.5px;
    color: var(--color-deep-sea);
    line-height: 1.15;
}
.tile-value-success {
    color: #2a8f6f;
}
.tile-value-error {
    color: var(--color-brand);
}
.tile-label {
    font-size: 12px;
    color: var(--gray-500);
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-top: 2px;
}

/* ── Sum Tiles ── */
.sum-row {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
}
.sum-tile {
    flex: 1 1 170px;
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    padding: 14px 16px;
    box-shadow: var(--shadow-card);
    display: flex;
    flex-direction: column;
    gap: 4px;
}
.sum-tile-top {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 4px;
}
.sum-icon-wrap {
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: rgba(47, 62, 70, 0.08);
    color: var(--color-deep-sea);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
}
.sum-source-badge {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--gray-500);
    background: var(--gray-100);
    padding: 1px 7px;
    border-radius: 99px;
    letter-spacing: 0.3px;
    text-transform: uppercase;
}
.sum-value {
    font-size: 1.35rem;
    font-weight: 700;
    color: var(--color-deep-sea);
    letter-spacing: -0.4px;
    line-height: 1.2;
}
.sum-label {
    font-size: 12px;
    color: var(--gray-500);
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.5px;
}

/* ── Diagnostic ── */
.diag-section {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    overflow: hidden;
    box-shadow: var(--shadow-card);
}
.diag-toggle {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 12px 18px;
    background: transparent;
    border: none;
    font-size: 13px;
    font-weight: 500;
    color: var(--gray-700);
    cursor: pointer;
    font-family: inherit;
    text-align: left;
    transition: background 0.15s;
}
.diag-toggle:hover {
    background: var(--gray-50);
}
.diag-body {
    padding: 14px 18px;
    border-top: 1px solid var(--border-subtle);
    background: var(--gray-50);
}
.diag-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
}
.diag-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
}
.diag-full {
    grid-column: 1 / -1;
}
.diag-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--gray-500);
    text-transform: uppercase;
    letter-spacing: 0.5px;
}
.diag-val {
    font-size: 15px;
    font-weight: 600;
    color: var(--color-deep-sea);
}
.diag-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 2px;
}
.diag-chip {
    display: inline-block;
    background: var(--color-deep-sea);
    color: #fff;
    font-size: 11px;
    font-weight: 600;
    padding: 2px 9px;
    border-radius: 9px;
}
.diag-chip-col {
    background: var(--color-brand);
}
.diag-empty {
    font-size: 13px;
    color: var(--color-error-red);
}

/* ── Result Actions Row ── */
.result-actions {
    display: flex;
    gap: 10px;
    align-items: stretch;
}

.export-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 13px 22px;
    background: #fff;
    color: var(--color-deep-sea);
    border: 1.5px solid var(--border-medium);
    border-radius: 13px;
    font-size: 15px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    white-space: nowrap;
    transition:
        border-color 0.15s,
        color 0.15s,
        background 0.15s,
        box-shadow 0.15s;
}
.export-btn:hover:not(:disabled) {
    border-color: var(--color-brand);
    color: var(--color-brand);
    background: rgba(217, 79, 61, 0.04);
    box-shadow: 0 2px 8px rgba(217, 79, 61, 0.1);
}
.export-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
}

.view-full-btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 13px 24px;
    background: var(--color-deep-sea);
    color: #fff;
    border: none;
    border-radius: 13px;
    font-size: 15px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition:
        background 0.15s,
        transform 0.1s;
    letter-spacing: 0.1px;
}
.view-full-btn:hover {
    background: #1e2e35;
}
.view-full-btn:active {
    transform: scale(0.99);
}

/* ── Spinner ── */
.spinner {
    border: 2px solid rgba(255, 255, 255, 0.3);
    border-top-color: #fff;
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
}
@keyframes spin {
    to {
        transform: rotate(360deg);
    }
}
</style>
