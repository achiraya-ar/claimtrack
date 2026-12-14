<script setup lang="ts">
import {
    computed,
    ref,
    onMounted,
    onBeforeUnmount,
    watch,
    nextTick,
} from "vue";
import { useProcessStore } from "../stores/processStore";
import { useRouter, useRoute } from "vue-router";
import { useItemStore } from "../stores/itemStore";
import { save } from "@tauri-apps/plugin-dialog";
import {
    Download,
    ArrowLeft,
    Filter,
    CheckCircle,
    XCircle,
    BarChart3,
    AlertTriangle,
} from "lucide-vue-next";

const router = useRouter();
const route = useRoute();
const processStore = useProcessStore();
const itemStore = useItemStore();

const result = computed(() => processStore.result);
const filter = ref<"all" | "yes" | "no">("all");
const exporting = ref(false);
const exportSuccess = ref(false);

const filteredRows = computed(() => {
    if (!result.value) return [];
    if (filter.value === "yes")
        return result.value.rows.filter((r) => r.found === "Yes");
    if (filter.value === "no")
        return result.value.rows.filter((r) => r.found === "No");
    return result.value.rows;
});

// ── Column sort ─────────────────────────────────────────────────────────────
// sortKey format: "h::column_name" | "e::column_name" | "meta::found" | "meta::diff"
const sortKey = ref<string | null>(null);
const sortDir = ref<"asc" | "desc">("asc");

function toggleSort(key: string) {
    if (sortKey.value === key) {
        if (sortDir.value === "asc") {
            sortDir.value = "desc";
        } else {
            // third click clears sort
            sortKey.value = null;
            sortDir.value = "asc";
        }
    } else {
        sortKey.value = key;
        sortDir.value = "asc";
    }
}

const sortedRows = computed(() => {
    const rows = filteredRows.value;
    if (!sortKey.value) return rows;

    const key = sortKey.value;
    const dir = sortDir.value === "asc" ? 1 : -1;

    return [...rows].sort((a, b) => {
        let av: unknown, bv: unknown;

        if (key.startsWith("h::")) {
            const col = key.slice(3);
            av = a.hosxp_data[col] ?? "";
            bv = b.hosxp_data[col] ?? "";
        } else if (key.startsWith("e::")) {
            const col = key.slice(3);
            av = a.excel_data[col] ?? "";
            bv = b.excel_data[col] ?? "";
        } else if (key === "meta::found") {
            av = a.found;
            bv = b.found;
        } else if (key === "meta::diff") {
            av = a.compensation_diff ?? 0;
            bv = b.compensation_diff ?? 0;
        } else {
            return 0;
        }

        // Numeric comparison first
        const an = Number(av);
        const bn = Number(bv);
        if (!isNaN(an) && !isNaN(bn)) return (an - bn) * dir;

        // String comparison
        return String(av).localeCompare(String(bv), "th") * dir;
    });
});

// ── Virtual scroll ──────────────────────────────────────────────────────────
// Only ~30-40 rows are rendered in the DOM at any given time.
// Two spacer <tr> elements above and below maintain the correct scroll height.
// This fixes: slow initial render, slow scroll, and slow navigation-back.
// ────────────────────────────────────────────────────────────────────────────
const ROW_HEIGHT = 40; // px – must match actual rendered row height
const OVERSCAN = 15; // extra rows rendered outside the visible viewport

const scrollEl = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewportH = ref(600); // updated by ResizeObserver
let _ro: ResizeObserver | null = null;

onMounted(async () => {
    itemStore.loadItems();
    await nextTick();
    if (scrollEl.value) {
        viewportH.value = scrollEl.value.clientHeight || 600;
        _ro = new ResizeObserver(() => {
            viewportH.value = scrollEl.value?.clientHeight ?? 600;
        });
        _ro.observe(scrollEl.value);
    }
});

onBeforeUnmount(() => {
    _ro?.disconnect();
});

// Reset scroll position whenever the filter changes
watch(filter, () => {
    if (scrollEl.value) scrollEl.value.scrollTop = 0;
    scrollTop.value = 0;
    sortKey.value = null;
    sortDir.value = "asc";
});

function onScroll() {
    scrollTop.value = scrollEl.value?.scrollTop ?? 0;
}

const startIdx = computed(() =>
    Math.max(0, Math.floor(scrollTop.value / ROW_HEIGHT) - OVERSCAN),
);

const endIdx = computed(() =>
    Math.min(
        sortedRows.value.length,
        Math.ceil((scrollTop.value + viewportH.value) / ROW_HEIGHT) + OVERSCAN,
    ),
);

const virtualRows = computed(() =>
    sortedRows.value.slice(startIdx.value, endIdx.value),
);

// Height of the invisible spacer blocks above and below the rendered window
const topPad = computed(() => startIdx.value * ROW_HEIGHT);
const bottomPad = computed(() =>
    Math.max(0, (sortedRows.value.length - endIdx.value) * ROW_HEIGHT),
);

// Total column span used by spacer rows
const colSpan = computed(() => {
    if (!result.value) return 5;
    // # column + hosxp columns + excel columns + found + compensation_diff
    return (
        3 +
        result.value.hosxp_columns.length +
        result.value.excel_columns.length
    );
});

// ── Export ──────────────────────────────────────────────────────────────────
function getExportFileName(): string {
    const jobId = Number(route.params.jobId);
    const item = itemStore.items.find((i) => i.id === jobId);
    const rawName = item?.name ?? "result";
    const safeName = rawName.replace(/[/\\?%*:|"<>]/g, "_").trim();
    const now = new Date();
    const y = now.getFullYear();
    const m = String(now.getMonth() + 1).padStart(2, "0");
    const d = String(now.getDate()).padStart(2, "0");
    return `${safeName}_ClaimTrack_${y}${m}${d}.xlsx`;
}

async function handleExport() {
    if (!result.value) return;
    exporting.value = true;
    try {
        const path = await save({
            title: "ส่งออกผลลัพธ์ Excel",
            filters: [{ name: "Excel", extensions: ["xlsx"] }],
            defaultPath: getExportFileName(),
        });
        if (path) {
            await processStore.exportExcel(result.value, path);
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
    <div class="page-container" style="max-width: 100%; padding: 24px">
        <!-- ══ Header ══ -->
        <div class="page-header flex-between">
            <div>
                <div class="flex-center">
                    <button
                        class="btn-icon"
                        @click="router.push('/process')"
                        title="กลับ"
                    >
                        <ArrowLeft :size="18" />
                    </button>
                    <h1>ผลลัพธ์กระทบยอด</h1>
                </div>
            </div>
            <div class="flex-gap">
                <button
                    class="btn btn-primary"
                    @click="handleExport"
                    :disabled="exporting || !result"
                >
                    <Download :size="16" />
                    {{ exporting ? "กำลังส่งออก..." : "ส่งออก Excel" }}
                </button>
            </div>
        </div>

        <!-- ══ Empty state ══ -->
        <div v-if="!result" class="empty-state card">
            <BarChart3 :size="48" />
            <h3>ยังไม่มีผลลัพธ์</h3>
            <p>กรุณาไปที่หน้า "ประมวลผล" เพื่อเริ่มกระทบยอดข้อมูล</p>
            <button
                class="btn btn-secondary mt-2"
                @click="router.push('/process')"
            >
                ไปหน้าประมวลผล
            </button>
        </div>

        <template v-else>
            <!-- ══ Stats ══ -->
            <div class="grid-3 mb-3">
                <div class="stat-card">
                    <div class="stat-value">
                        {{ result.total_rows.toLocaleString() }}
                    </div>
                    <div class="stat-label">จำนวนทั้งหมด</div>
                </div>
                <div class="stat-card">
                    <div class="stat-value" style="color: #2a8f6f">
                        {{ result.matched_count.toLocaleString() }}
                    </div>
                    <div class="stat-label">พบข้อมูล (YES)</div>
                </div>
                <div class="stat-card">
                    <div
                        class="stat-value"
                        style="color: var(--color-error-red)"
                    >
                        {{ result.unmatched_count.toLocaleString() }}
                    </div>
                    <div class="stat-label">ไม่พบข้อมูล (NO)</div>
                </div>
            </div>

            <!-- ══ Filter buttons ══ -->
            <div class="flex-gap mb-2">
                <button
                    class="btn btn-sm"
                    :class="filter === 'all' ? 'btn-primary' : 'btn-secondary'"
                    @click="filter = 'all'"
                >
                    <Filter :size="14" />
                    ทั้งหมด ({{ result.total_rows.toLocaleString() }})
                </button>
                <button
                    class="btn btn-sm"
                    :class="filter === 'yes' ? 'btn-primary' : 'btn-secondary'"
                    @click="filter = 'yes'"
                >
                    <CheckCircle :size="14" />
                    พบ ({{ result.matched_count.toLocaleString() }})
                </button>
                <button
                    class="btn btn-sm"
                    :class="filter === 'no' ? 'btn-primary' : 'btn-secondary'"
                    @click="filter = 'no'"
                >
                    <XCircle :size="14" />
                    ไม่พบ ({{ result.unmatched_count.toLocaleString() }})
                </button>

                <!-- Row count indicator -->
                <span class="row-count-badge">
                    แสดง {{ sortedRows.length.toLocaleString() }} แถว
                    <template v-if="startIdx > 0 || endIdx < sortedRows.length">
                        · บรรทัด {{ (startIdx + 1).toLocaleString() }}–{{
                            Math.min(endIdx, sortedRows.length).toLocaleString()
                        }}
                    </template>
                </span>
            </div>

            <!-- ══ Virtual-scroll table ══ -->
            <!--
                Only `virtualRows` (30-40 rows) live in the DOM at once.
                Two spacer <tr> elements maintain the correct total scroll height
                so the scrollbar thumb accurately reflects the data position.
            -->
            <div
                class="preview-container vscroll-container"
                ref="scrollEl"
                @scroll="onScroll"
            >
                <table class="data-table vscroll-table">
                    <thead>
                        <tr>
                            <th class="col-index">#</th>
                            <th
                                v-for="col in result.hosxp_columns"
                                :key="'h-' + col"
                                class="th-sort"
                                :class="{
                                    'th-active': sortKey === 'h::' + col,
                                }"
                                @click="toggleSort('h::' + col)"
                            >
                                <span class="th-content">
                                    {{ col }}
                                    <span class="th-sort-icon">
                                        <svg
                                            v-if="
                                                sortKey === 'h::' + col &&
                                                sortDir === 'asc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 5v14M5 12l7-7 7 7" />
                                        </svg>
                                        <svg
                                            v-else-if="
                                                sortKey === 'h::' + col &&
                                                sortDir === 'desc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 19V5M5 12l7 7 7-7" />
                                        </svg>
                                        <svg
                                            v-else
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                            style="opacity: 0.35"
                                        >
                                            <path
                                                d="M7 15l5 5 5-5M7 9l5-5 5 5"
                                            />
                                        </svg>
                                    </span>
                                </span>
                            </th>
                            <th
                                v-for="col in result.excel_columns"
                                :key="'e-' + col"
                                class="col-excel th-sort"
                                :class="{
                                    'th-active': sortKey === 'e::' + col,
                                }"
                                @click="toggleSort('e::' + col)"
                            >
                                <span class="th-content">
                                    {{ col }}
                                    <span class="th-sort-icon">
                                        <svg
                                            v-if="
                                                sortKey === 'e::' + col &&
                                                sortDir === 'asc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 5v14M5 12l7-7 7 7" />
                                        </svg>
                                        <svg
                                            v-else-if="
                                                sortKey === 'e::' + col &&
                                                sortDir === 'desc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 19V5M5 12l7 7 7-7" />
                                        </svg>
                                        <svg
                                            v-else
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                            style="opacity: 0.35"
                                        >
                                            <path
                                                d="M7 15l5 5 5-5M7 9l5-5 5 5"
                                            />
                                        </svg>
                                    </span>
                                </span>
                            </th>
                            <th
                                class="th-sort"
                                :class="{
                                    'th-active': sortKey === 'meta::found',
                                }"
                                @click="toggleSort('meta::found')"
                            >
                                <span class="th-content">
                                    พบข้อมูล
                                    <span class="th-sort-icon">
                                        <svg
                                            v-if="
                                                sortKey === 'meta::found' &&
                                                sortDir === 'asc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 5v14M5 12l7-7 7 7" />
                                        </svg>
                                        <svg
                                            v-else-if="
                                                sortKey === 'meta::found' &&
                                                sortDir === 'desc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 19V5M5 12l7 7 7-7" />
                                        </svg>
                                        <svg
                                            v-else
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                            style="opacity: 0.35"
                                        >
                                            <path
                                                d="M7 15l5 5 5-5M7 9l5-5 5 5"
                                            />
                                        </svg>
                                    </span>
                                </span>
                            </th>
                            <th
                                class="th-sort"
                                :class="{
                                    'th-active': sortKey === 'meta::diff',
                                }"
                                @click="toggleSort('meta::diff')"
                            >
                                <span class="th-content">
                                    ส่วนต่างการชดเชย
                                    <span class="th-sort-icon">
                                        <svg
                                            v-if="
                                                sortKey === 'meta::diff' &&
                                                sortDir === 'asc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 5v14M5 12l7-7 7 7" />
                                        </svg>
                                        <svg
                                            v-else-if="
                                                sortKey === 'meta::diff' &&
                                                sortDir === 'desc'
                                            "
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2.5"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path d="M12 19V5M5 12l7 7 7-7" />
                                        </svg>
                                        <svg
                                            v-else
                                            width="10"
                                            height="10"
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                            style="opacity: 0.35"
                                        >
                                            <path
                                                d="M7 15l5 5 5-5M7 9l5-5 5 5"
                                            />
                                        </svg>
                                    </span>
                                </span>
                            </th>
                        </tr>
                    </thead>
                    <tbody>
                        <!-- Top spacer: pushes rendered rows to the correct vertical offset -->
                        <tr
                            v-if="topPad > 0"
                            class="vrow-spacer"
                            :style="{ height: topPad + 'px' }"
                            aria-hidden="true"
                        >
                            <td :colspan="colSpan"></td>
                        </tr>

                        <!-- Visible window of rows -->
                        <tr
                            v-for="(row, i) in virtualRows"
                            :key="startIdx + i"
                            :class="{
                                'row-no': row.found === 'No',
                                'row-stripe': (startIdx + i) % 2 === 1,
                            }"
                        >
                            <!-- Row number (logical, 1-based) -->
                            <td class="col-index">
                                {{ (startIdx + i + 1).toLocaleString() }}
                            </td>

                            <!-- HOSxP columns -->
                            <td
                                v-for="col in result.hosxp_columns"
                                :key="'h-' + col"
                            >
                                <span
                                    class="cell-truncate"
                                    :title="String(row.hosxp_data[col] ?? '')"
                                >
                                    {{ row.hosxp_data[col] ?? "" }}
                                </span>
                            </td>

                            <!-- Excel columns -->
                            <td
                                v-for="col in result.excel_columns"
                                :key="'e-' + col"
                                class="cell-excel-bg"
                            >
                                <span
                                    class="cell-truncate"
                                    :title="String(row.excel_data[col] ?? '')"
                                >
                                    {{ row.excel_data[col] ?? "" }}
                                </span>
                            </td>

                            <!-- Found -->
                            <td>
                                <span
                                    :class="
                                        row.found === 'Yes'
                                            ? 'badge badge-success'
                                            : 'badge badge-error'
                                    "
                                >
                                    {{ row.found }}
                                </span>
                                <span
                                    v-if="row.warning"
                                    class="badge badge-warning"
                                    style="margin-left: 4px"
                                    :title="row.warning"
                                >
                                    <AlertTriangle :size="10" />
                                </span>
                            </td>

                            <!-- Compensation diff -->
                            <td>
                                <template
                                    v-if="
                                        row.compensation_diff !== null &&
                                        row.compensation_diff !== undefined
                                    "
                                >
                                    <span
                                        :style="{
                                            color:
                                                row.compensation_diff < 0
                                                    ? 'var(--color-error-red)'
                                                    : row.compensation_diff > 0
                                                      ? '#2a8f6f'
                                                      : '',
                                            fontWeight:
                                                row.compensation_diff !== 0
                                                    ? '600'
                                                    : '',
                                        }"
                                    >
                                        {{ row.compensation_diff.toFixed(2) }}
                                    </span>
                                </template>
                            </td>
                        </tr>

                        <!-- Bottom spacer: fills the remaining scroll area -->
                        <tr
                            v-if="bottomPad > 0"
                            class="vrow-spacer"
                            :style="{ height: bottomPad + 'px' }"
                            aria-hidden="true"
                        >
                            <td :colspan="colSpan"></td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </template>

        <!-- ══ Export success toast ══ -->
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
/* ══════════════════════════════════════════
   Virtual-scroll container
══════════════════════════════════════════ */
.vscroll-container {
    /* Fill the remaining vertical space in the viewport */
    max-height: calc(100vh - 300px);
    overflow-y: auto;
    border-radius: 16px;
    border: 1px solid var(--border-subtle);
    /* GPU-accelerated scrolling on Webkit */
    -webkit-overflow-scrolling: touch;
}

/* ══════════════════════════════════════════
   Table overrides for virtual scroll
   (scoped rules have higher specificity than
    the global .data-table rules in main.css)
══════════════════════════════════════════ */

/* 1. Reset the global nth-child striping – we handle it manually */
.vscroll-table tr:nth-child(even) td {
    background: transparent;
}

/* 2. Manual striping: applied based on the row's *logical* index */
.vscroll-table tr.row-stripe td {
    background: var(--color-alt-row);
}

/* 3. "Not found" rows always win over striping */
.vscroll-table tr.row-no td {
    background-color: rgba(217, 79, 61, 0.05) !important;
}

/* 4. Hover – works on top of stripe / row-no */
.vscroll-table tr:not(.vrow-spacer):hover td {
    background: #e8f3f6 !important;
}

/* 5. Spacer rows must be invisible – no border, no padding, no background */
.vrow-spacer td {
    padding: 0 !important;
    border: none !important;
    background: transparent !important;
    line-height: 0;
    font-size: 0;
}

/* ══════════════════════════════════════════
   Column helpers
══════════════════════════════════════════ */
.col-index {
    width: 52px;
    min-width: 52px;
    color: var(--gray-500);
    font-size: 12px;
}

.col-excel {
    background: #3d5a65 !important; /* slightly teal header for Excel columns */
}

.cell-excel-bg {
    background: rgba(61, 90, 101, 0.04);
}

/* ══════════════════════════════════════════
   Cell content
══════════════════════════════════════════ */
.cell-truncate {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: block;
    cursor: default;
}

/* ══════════════════════════════════════════
   Row count badge (live position indicator)
══════════════════════════════════════════ */
.row-count-badge {
    display: inline-flex;
    align-items: center;
    margin-left: auto;
    font-size: 12px;
    color: var(--gray-500);
    font-weight: 500;
    white-space: nowrap;
    background: var(--gray-100);
    padding: 3px 10px;
    border-radius: 9999px;
}

/* ══ Sortable column headers ══ */
.th-sort {
    cursor: pointer;
    user-select: none;
    transition: background 0.12s;
    white-space: nowrap;
}
.th-sort:hover {
    background: #445c6a;
}
.th-active {
    background: #3e5663;
}
.th-content {
    display: inline-flex;
    align-items: center;
    gap: 5px;
}
.th-sort-icon {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
}
</style>
