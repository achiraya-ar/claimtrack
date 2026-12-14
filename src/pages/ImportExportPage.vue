<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useItemStore } from "../stores/itemStore";
import { useProcessStore, type ImportSummary } from "../stores/processStore";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
    ArrowDownUp,
    Upload,
    Download,
    CheckCircle,
    AlertCircle,
    FileJson,
} from "lucide-vue-next";

const itemStore = useItemStore();
const processStore = useProcessStore();

const selectedIds = ref<number[]>([]);
const importResult = ref<ImportSummary | null>(null);
const importError = ref<string | null>(null);
const exportSuccess = ref(false);
const exporting = ref(false);
const importing = ref(false);

onMounted(() => {
    itemStore.loadItems();
});

function toggleSelect(id: number) {
    const idx = selectedIds.value.indexOf(id);
    if (idx >= 0) {
        selectedIds.value.splice(idx, 1);
    } else {
        selectedIds.value.push(id);
    }
}

function selectAll() {
    if (selectedIds.value.length === itemStore.items.length) {
        selectedIds.value = [];
    } else {
        selectedIds.value = itemStore.items.map((i) => i.id!);
    }
}

async function handleExport() {
    if (selectedIds.value.length === 0) return;
    exporting.value = true;
    try {
        const path = await save({
            title: "ส่งออกการตั้งค่า",
            filters: [{ name: "JSON", extensions: ["json"] }],
            defaultPath: "claimtrack_config.json",
        });
        if (path) {
            await processStore.exportConfig(selectedIds.value, path);
            exportSuccess.value = true;
            setTimeout(() => (exportSuccess.value = false), 3000);
        }
    } catch (e: any) {
        alert("ไม่สามารถส่งออกได้: " + e.toString());
    } finally {
        exporting.value = false;
    }
}

async function handleImport() {
    importResult.value = null;
    importError.value = null;
    importing.value = true;
    try {
        const path = await open({
            title: "เลือกไฟล์การตั้งค่า",
            filters: [{ name: "JSON", extensions: ["json"] }],
            multiple: false,
        });
        if (path) {
            importResult.value = await processStore.importConfig(
                path as string,
            );
            await itemStore.loadItems();
        }
    } catch (e: any) {
        importError.value = e.toString();
    } finally {
        importing.value = false;
    }
}
</script>

<template>
    <div class="page-container">
        <div class="page-header">
            <div class="flex-center">
                <ArrowDownUp :size="28" style="color: var(--color-brand)" />
                <h1>นำเข้า / ส่งออก</h1>
            </div>
            <p>
                จัดการการตั้งค่ารายการกระทบยอด สำหรับย้ายเครื่อง หรือ
                สำรองข้อมูล
            </p>
        </div>

        <div class="grid-2">
            <!-- Export -->
            <div class="card">
                <div class="flex-center mb-2">
                    <Download :size="20" style="color: var(--color-brand)" />
                    <h2>ส่งออกการตั้งค่า</h2>
                </div>
                <p class="mb-2" style="font-size: 14px">
                    เลือกรายการที่ต้องการส่งออกเป็นไฟล์ JSON
                    (ไม่รวมการตั้งค่าเชื่อมต่อ)
                </p>

                <div class="mb-2">
                    <label
                        class="flex-center"
                        style="cursor: pointer; margin-bottom: 8px"
                    >
                        <input
                            type="checkbox"
                            :checked="
                                selectedIds.length === itemStore.items.length &&
                                itemStore.items.length > 0
                            "
                            @change="selectAll"
                            style="accent-color: var(--color-brand)"
                        />
                        <span style="font-size: 14px; font-weight: 500"
                            >เลือกทั้งหมด</span
                        >
                    </label>
                    <div
                        v-for="item in itemStore.items"
                        :key="item.id ?? 0"
                        class="export-item"
                    >
                        <label class="flex-center" style="cursor: pointer">
                            <input
                                type="checkbox"
                                :checked="selectedIds.includes(item.id!)"
                                @change="toggleSelect(item.id!)"
                                style="accent-color: var(--color-brand)"
                            />
                            <span>{{ item.name }}</span>
                        </label>
                    </div>
                    <div
                        v-if="itemStore.items.length === 0"
                        class="empty-state"
                        style="padding: 24px"
                    >
                        <p>ยังไม่มีรายการ</p>
                    </div>
                </div>

                <button
                    class="btn btn-primary"
                    @click="handleExport"
                    :disabled="selectedIds.length === 0 || exporting"
                    style="width: 100%"
                >
                    <Download :size="16" />
                    {{
                        exporting
                            ? "กำลังส่งออก..."
                            : `ส่งออก (${selectedIds.length} รายการ)`
                    }}
                </button>
            </div>

            <!-- Import -->
            <div class="card">
                <div class="flex-center mb-2">
                    <Upload :size="20" style="color: var(--color-brand)" />
                    <h2>นำเข้าการตั้งค่า</h2>
                </div>
                <p class="mb-2" style="font-size: 14px">
                    เลือกไฟล์ JSON ที่ส่งออกจาก ClaimTrack เพื่อนำเข้าการตั้งค่า
                </p>

                <div class="import-area mb-2" @click="handleImport">
                    <FileJson :size="36" style="color: var(--gray-500)" />
                    <p
                        style="
                            font-size: 14px;
                            font-weight: 500;
                            color: var(--gray-700);
                        "
                    >
                        {{
                            importing
                                ? "กำลังนำเข้า..."
                                : "คลิกเพื่อเลือกไฟล์ JSON"
                        }}
                    </p>
                    <p style="font-size: 12px; color: var(--gray-500)">
                        รองรับไฟล์ .json จาก ClaimTrack
                    </p>
                </div>

                <!-- Import Result -->
                <div v-if="importResult" class="mt-2">
                    <div class="flex-center mb-1" style="color: #2a8f6f">
                        <CheckCircle :size="16" />
                        <span style="font-weight: 500"
                            >นำเข้าสำเร็จ
                            {{ importResult.imported_count }} รายการ</span
                        >
                    </div>
                    <div v-if="importResult.skipped.length > 0" class="mt-1">
                        <p
                            style="
                                font-size: 13px;
                                color: var(--color-amber);
                                font-weight: 500;
                            "
                        >
                            ข้าม:
                        </p>
                        <ul
                            style="
                                font-size: 13px;
                                color: var(--gray-700);
                                padding-left: 20px;
                            "
                        >
                            <li v-for="s in importResult.skipped" :key="s">
                                {{ s }}
                            </li>
                        </ul>
                    </div>
                    <div v-if="importResult.errors.length > 0" class="mt-1">
                        <p
                            style="
                                font-size: 13px;
                                color: var(--color-error-red);
                                font-weight: 500;
                            "
                        >
                            ข้อผิดพลาด:
                        </p>
                        <ul
                            style="
                                font-size: 13px;
                                color: var(--color-error-red);
                                padding-left: 20px;
                            "
                        >
                            <li v-for="e in importResult.errors" :key="e">
                                {{ e }}
                            </li>
                        </ul>
                    </div>
                </div>

                <div
                    v-if="importError"
                    class="mt-2 flex-center"
                    style="color: var(--color-error-red)"
                >
                    <AlertCircle :size="16" />
                    <span style="font-size: 13px">{{ importError }}</span>
                </div>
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
            ส่งออกสำเร็จ
        </div>
    </div>
</template>

<style scoped>
.export-item {
    padding: 8px 12px;
    border-radius: 8px;
    margin-bottom: 4px;
}
.export-item:hover {
    background: var(--gray-100);
}
.import-area {
    border: 2px dashed var(--border-medium);
    border-radius: 16px;
    padding: 32px;
    text-align: center;
    cursor: pointer;
    transition: all 0.2s;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
}
.import-area:hover {
    border-color: var(--color-brand);
    background: rgba(217, 79, 61, 0.03);
}
</style>
