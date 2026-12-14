<script setup lang="ts">
import { onMounted, ref, computed } from "vue";
import { useRouter } from "vue-router";
import { useItemStore, type ClaimItem } from "../stores/itemStore";
import {
    Plus,
    Settings,
    Pencil,
    Trash2,
    LayoutList,
    FileSpreadsheet,
    Search,
    Save,
    Copy,
    ArrowUpDown,
    ArrowUp,
    ArrowDown,
} from "lucide-vue-next";

const router = useRouter();
const store = useItemStore();

const showAddModal = ref(false);
const showEditModal = ref(false);
const showDeleteModal = ref(false);
const showCopyModal = ref(false);
const newName = ref("");
const newDesc = ref("");
const editItem = ref<ClaimItem | null>(null);
const deleteItemTarget = ref<ClaimItem | null>(null);
const copySource = ref<ClaimItem | null>(null);
const copyName = ref("");
const copyDesc = ref("");
const copySaving = ref(false);
const saveError = ref<string | null>(null);
const searchQuery = ref("");

onMounted(() => {
    store.loadItems();
});

const filteredItems = computed(() => {
    const q = searchQuery.value.trim().toLowerCase();
    if (!q) return store.items;
    return store.items.filter(
        (item) =>
            item.name.toLowerCase().includes(q) ||
            (item.description && item.description.toLowerCase().includes(q)),
    );
});

// ── Sorting ──
type SortKey = "name" | "description" | "created_at";
const sortKey = ref<SortKey | null>(null);
const sortDir = ref<"asc" | "desc">("asc");

function toggleSort(key: SortKey) {
    if (sortKey.value === key) {
        sortDir.value = sortDir.value === "asc" ? "desc" : "asc";
    } else {
        sortKey.value = key;
        sortDir.value = "asc";
    }
}

const sortedItems = computed(() => {
    const items = [...filteredItems.value];
    if (!sortKey.value) return items;
    const key = sortKey.value;
    const dir = sortDir.value === "asc" ? 1 : -1;
    return items.sort((a, b) => {
        const av = (a[key] ?? "").toString().toLowerCase();
        const bv = (b[key] ?? "").toString().toLowerCase();
        return av < bv ? -dir : av > bv ? dir : 0;
    });
});

async function handleAdd() {
    saveError.value = null;
    try {
        await store.createItem(newName.value.trim(), newDesc.value.trim());
        showAddModal.value = false;
        newName.value = "";
        newDesc.value = "";
    } catch (e: any) {
        saveError.value = e.toString();
    }
}

function openEdit(item: ClaimItem) {
    editItem.value = { ...item };
    showEditModal.value = true;
    saveError.value = null;
}

async function handleEdit() {
    if (!editItem.value?.id) return;
    saveError.value = null;
    try {
        await store.updateItem(
            editItem.value.id,
            editItem.value.name.trim(),
            editItem.value.description.trim(),
        );
        showEditModal.value = false;
    } catch (e: any) {
        saveError.value = e.toString();
    }
}

function openDelete(item: ClaimItem) {
    deleteItemTarget.value = item;
    showDeleteModal.value = true;
}

async function handleDelete() {
    if (!deleteItemTarget.value?.id) return;
    await store.deleteItem(deleteItemTarget.value.id);
    showDeleteModal.value = false;
}

function openCopy(item: ClaimItem) {
    copySource.value = item;
    copyName.value = `${item.name} (คัดลอก)`;
    copyDesc.value = item.description || "";
    showCopyModal.value = true;
    saveError.value = null;
}

async function handleCopy() {
    if (!copySource.value?.id) return;
    const name = copyName.value.trim();
    if (!name) {
        saveError.value = "กรุณากรอกชื่อรายการใหม่";
        return;
    }
    copySaving.value = true;
    saveError.value = null;
    try {
        const created = await store.duplicateItem(
            copySource.value.id,
            name,
            copyDesc.value.trim(),
        );
        showCopyModal.value = false;
        // พาเข้าหน้าตั้งค่าของรายการใหม่ทันที เพื่อให้แก้ไขค่าต่าง ๆ ได้
        if (created.id) router.push(`/items/${created.id}/config`);
    } catch (e: any) {
        saveError.value = e.toString();
    } finally {
        copySaving.value = false;
    }
}

function goConfig(id: number) {
    router.push(`/items/${id}/config`);
}
</script>

<template>
    <div class="page-container">
        <!-- ══ Page Header ══ -->
        <div class="page-header flex-between">
            <div>
                <div class="flex-center">
                    <LayoutList :size="28" style="color: var(--color-brand)" />
                    <h1>รายการกระทบยอด</h1>
                </div>
                <p>จัดการรายการสำหรับตรวจสอบและกระทบยอดข้อมูล</p>
            </div>
            <button
                class="btn btn-primary"
                @click="
                    showAddModal = true;
                    saveError = null;
                "
            >
                <Plus :size="16" />
                เพิ่มรายการ
            </button>
        </div>

        <!-- ══ Search Bar ══ -->
        <div class="search-card mb-3">
            <Search :size="15" class="search-icon" />
            <input
                v-model="searchQuery"
                class="search-input"
                placeholder="ค้นหาชื่อรายการหรือคำอธิบาย..."
                type="text"
            />
            <span v-if="searchQuery" class="search-count">
                {{ filteredItems.length }} / {{ store.items.length }} รายการ
            </span>
        </div>

        <!-- ══ Empty State: no items ══ -->
        <div
            v-if="!store.loading && store.items.length === 0"
            class="empty-state card"
        >
            <FileSpreadsheet :size="48" />
            <h3>ยังไม่มีรายการ</h3>
            <p>คลิก "เพิ่มรายการ" เพื่อเริ่มสร้างรายการกระทบยอด</p>
        </div>

        <!-- ══ Empty State: no search results ══ -->
        <div
            v-else-if="
                !store.loading &&
                store.items.length > 0 &&
                filteredItems.length === 0
            "
            class="empty-state card"
        >
            <Search :size="48" />
            <h3>ไม่พบรายการ</h3>
            <p>ไม่มีรายการที่ตรงกับ "{{ searchQuery }}"</p>
        </div>

        <!-- ══ Items Table ══ -->
        <div v-else-if="filteredItems.length > 0" class="list-card">
            <!-- Table header -->
            <div class="list-header">
                <span class="lh-no">#</span>
                <span class="lh-name th-sortable" @click="toggleSort('name')">
                    ชื่อรายการ
                    <ArrowUp
                        v-if="sortKey === 'name' && sortDir === 'asc'"
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowDown
                        v-else-if="sortKey === 'name' && sortDir === 'desc'"
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowUpDown
                        v-else
                        :size="12"
                        class="sort-icon sort-icon-idle"
                    />
                </span>
                <span
                    class="lh-desc th-sortable"
                    @click="toggleSort('description')"
                >
                    คำอธิบาย
                    <ArrowUp
                        v-if="sortKey === 'description' && sortDir === 'asc'"
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowDown
                        v-else-if="
                            sortKey === 'description' && sortDir === 'desc'
                        "
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowUpDown
                        v-else
                        :size="12"
                        class="sort-icon sort-icon-idle"
                    />
                </span>
                <span
                    class="lh-date th-sortable"
                    @click="toggleSort('created_at')"
                >
                    วันที่สร้าง
                    <ArrowUp
                        v-if="sortKey === 'created_at' && sortDir === 'asc'"
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowDown
                        v-else-if="
                            sortKey === 'created_at' && sortDir === 'desc'
                        "
                        :size="12"
                        class="sort-icon"
                    />
                    <ArrowUpDown
                        v-else
                        :size="12"
                        class="sort-icon sort-icon-idle"
                    />
                </span>
                <span class="lh-actions">การจัดการ</span>
            </div>

            <!-- Item rows -->
            <div
                v-for="(item, index) in sortedItems"
                :key="item.id!"
                class="list-row"
            >
                <!-- Index badge -->
                <span class="lr-no">
                    <span class="index-badge">{{ index + 1 }}</span>
                </span>

                <!-- Name -->
                <span class="lr-name">
                    <span class="item-name">{{ item.name }}</span>
                </span>

                <!-- Description -->
                <span class="lr-desc">
                    <span
                        v-if="item.description"
                        class="item-desc"
                        :title="item.description"
                    >
                        {{ item.description }}
                    </span>
                    <span v-else class="item-desc-empty">—</span>
                </span>

                <!-- Date -->
                <span class="lr-date">
                    <span class="item-date">{{ item.created_at || "—" }}</span>
                </span>

                <!-- Actions -->
                <span class="lr-actions">
                    <div class="action-group">
                        <button
                            class="btn-config"
                            @click="goConfig(item.id!)"
                            title="ตั้งค่า"
                        >
                            <Settings :size="13" />
                            ตั้งค่า
                        </button>
                        <button
                            class="btn-copy"
                            @click="openCopy(item)"
                            title="คัดลอกรายการพร้อมการตั้งค่า"
                        >
                            <Copy :size="13" />
                            คัดลอก
                        </button>
                        <button
                            class="btn-icon"
                            @click="openEdit(item)"
                            title="แก้ไข"
                        >
                            <Pencil :size="14" />
                        </button>
                        <button
                            class="btn-icon btn-icon-danger"
                            @click="openDelete(item)"
                            title="ลบ"
                        >
                            <Trash2 :size="14" />
                        </button>
                    </div>
                </span>
            </div>
        </div>

        <!-- ══ Add Modal ══ -->
        <div
            v-if="showAddModal"
            class="modal-overlay"
            @click.self="showAddModal = false"
        >
            <div class="modal-content">
                <div class="modal-header">
                    <h2>เพิ่มรายการใหม่</h2>
                </div>
                <div class="form-group mb-2">
                    <label class="form-label">ชื่อรายการ</label>
                    <input
                        v-model="newName"
                        class="form-input"
                        placeholder="เช่น REP. ยาสมุนไพร"
                        @keyup.enter="handleAdd"
                    />
                </div>
                <div class="form-group mb-2">
                    <label class="form-label">คำอธิบาย (ไม่จำเป็น)</label>
                    <textarea
                        v-model="newDesc"
                        class="form-textarea"
                        placeholder="รายละเอียดเพิ่มเติม"
                    ></textarea>
                </div>
                <div
                    v-if="saveError"
                    style="
                        color: var(--color-error-red);
                        font-size: 13px;
                        margin-bottom: 8px;
                    "
                >
                    {{ saveError }}
                </div>
                <div class="modal-footer">
                    <button
                        class="btn btn-secondary"
                        @click="showAddModal = false"
                    >
                        ยกเลิก
                    </button>
                    <button
                        class="btn btn-primary"
                        @click="handleAdd"
                        :disabled="!newName.trim()"
                    >
                        <Plus :size="14" />
                        เพิ่ม
                    </button>
                </div>
            </div>
        </div>

        <!-- ══ Edit Modal ══ -->
        <div
            v-if="showEditModal && editItem"
            class="modal-overlay"
            @click.self="showEditModal = false"
        >
            <div class="modal-content">
                <div class="modal-header"><h2>แก้ไขรายการ</h2></div>
                <div class="form-group mb-2">
                    <label class="form-label">ชื่อรายการ</label>
                    <input v-model="editItem.name" class="form-input" />
                </div>
                <div class="form-group mb-2">
                    <label class="form-label">คำอธิบาย</label>
                    <textarea
                        v-model="editItem.description"
                        class="form-textarea"
                    ></textarea>
                </div>
                <div
                    v-if="saveError"
                    style="
                        color: var(--color-error-red);
                        font-size: 13px;
                        margin-bottom: 8px;
                    "
                >
                    {{ saveError }}
                </div>
                <div class="modal-footer">
                    <button
                        class="btn btn-secondary"
                        @click="showEditModal = false"
                    >
                        ยกเลิก
                    </button>
                    <button class="btn btn-primary" @click="handleEdit">
                        <Save :size="14" />
                        บันทึก
                    </button>
                </div>
            </div>
        </div>

        <!-- ══ Copy Modal ══ -->
        <div
            v-if="showCopyModal && copySource"
            class="modal-overlay"
            @click.self="showCopyModal = false"
        >
            <div class="modal-content">
                <div class="modal-header"><h2>คัดลอกรายการ</h2></div>
                <p
                    style="
                        font-size: 13px;
                        color: var(--gray-500);
                        margin-bottom: 12px;
                        line-height: 1.5;
                    "
                >
                    คัดลอกการตั้งค่าทั้งหมดของ
                    <strong>"{{ copySource.name }}"</strong>
                    ได้แก่ SQL, Excel, Mapping, Join, ส่วนต่างการชดเชย
                    และยอดรวม แล้วเปิดหน้าตั้งค่าให้แก้ไขต่อ
                </p>
                <div class="form-group mb-2">
                    <label class="form-label">ชื่อรายการใหม่</label>
                    <input
                        v-model="copyName"
                        class="form-input"
                        placeholder="เช่น REP. ยาสมุนไพร (คัดลอก)"
                        @keyup.enter="handleCopy"
                    />
                </div>
                <div class="form-group mb-2">
                    <label class="form-label">คำอธิบาย (ไม่จำเป็น)</label>
                    <textarea
                        v-model="copyDesc"
                        class="form-textarea"
                        placeholder="รายละเอียดเพิ่มเติม"
                    ></textarea>
                </div>
                <div
                    v-if="saveError"
                    style="
                        color: var(--color-error-red);
                        font-size: 13px;
                        margin-bottom: 8px;
                    "
                >
                    {{ saveError }}
                </div>
                <div class="modal-footer">
                    <button
                        class="btn btn-secondary"
                        @click="showCopyModal = false"
                        :disabled="copySaving"
                    >
                        ยกเลิก
                    </button>
                    <button
                        class="btn btn-primary"
                        @click="handleCopy"
                        :disabled="!copyName.trim() || copySaving"
                    >
                        <Copy :size="14" />
                        {{ copySaving ? "กำลังคัดลอก..." : "คัดลอก" }}
                    </button>
                </div>
            </div>
        </div>

        <!-- ══ Delete Modal ══ -->
        <div
            v-if="showDeleteModal && deleteItemTarget"
            class="modal-overlay"
            @click.self="showDeleteModal = false"
        >
            <div class="modal-content">
                <div class="modal-header"><h2>ยืนยันการลบ</h2></div>
                <p>
                    คุณต้องการลบรายการ
                    <strong>"{{ deleteItemTarget.name }}"</strong> หรือไม่?
                </p>
                <p
                    style="
                        color: var(--color-error-red);
                        font-size: 13px;
                        margin-top: 8px;
                    "
                >
                    การลบจะลบข้อมูลการตั้งค่าทั้งหมดที่เกี่ยวข้อง
                    และไม่สามารถกู้คืนได้
                </p>
                <div class="modal-footer">
                    <button
                        class="btn btn-secondary"
                        @click="showDeleteModal = false"
                    >
                        ยกเลิก
                    </button>
                    <button class="btn btn-danger" @click="handleDelete">
                        <Trash2 :size="14" />
                        ลบ
                    </button>
                </div>
            </div>
        </div>
    </div>
</template>

<style scoped>
/* ══════════════════════════════════════════
   Search Bar
══════════════════════════════════════════ */
.search-card {
    display: flex;
    align-items: center;
    gap: 10px;
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    padding: 12px 18px;
    box-shadow: var(--shadow-card);
}
.search-icon {
    color: var(--gray-500);
    flex-shrink: 0;
}
.search-input {
    flex: 1;
    border: none;
    outline: none;
    background: transparent;
    font-size: 14px;
    color: var(--color-deep-sea);
    font-family: inherit;
}
.search-input::placeholder {
    color: var(--gray-400);
}
.search-count {
    font-size: 12px;
    color: var(--gray-500);
    white-space: nowrap;
    background: var(--gray-100);
    padding: 2px 10px;
    border-radius: 9999px;
    font-weight: 500;
}

/* ══════════════════════════════════════════
   List Card Container
══════════════════════════════════════════ */
.list-card {
    background: #fff;
    border: 1px solid var(--border-subtle);
    border-radius: 18px;
    box-shadow: var(--shadow-card);
    overflow: hidden;
}

/* ══════════════════════════════════════════
   List Header Row
══════════════════════════════════════════ */
.list-header {
    display: flex;
    align-items: center;
    padding: 10px 22px;
    background: var(--gray-50);
    border-bottom: 1px solid var(--border-subtle);
    gap: 0;
}
.list-header span {
    font-size: 11px;
    font-weight: 700;
    color: var(--gray-500);
    text-transform: uppercase;
    letter-spacing: 0.6px;
    white-space: nowrap;
}
.lh-no {
    width: 44px;
    flex-shrink: 0;
    text-align: center;
}
.lh-name {
    flex: 0 0 220px;
    padding-left: 4px;
}
.lh-desc {
    flex: 1;
    padding-left: 4px;
}
.lh-date {
    flex: 0 0 160px;
    text-align: left;
}
.lh-actions {
    flex: 0 0 270px;
    text-align: right;
}

/* ══════════════════════════════════════════
   Individual Item Row
══════════════════════════════════════════ */
.list-row {
    display: flex;
    align-items: center;
    padding: 14px 22px;
    border-bottom: 1px solid var(--border-subtle);
    gap: 0;
    transition: background 0.12s;
}
.list-row:last-child {
    border-bottom: none;
}
.list-row:hover {
    background: var(--gray-50);
}

/* Column widths mirror header */
.lr-no {
    width: 44px;
    flex-shrink: 0;
    text-align: center;
}
.lr-name {
    flex: 0 0 220px;
    padding-left: 4px;
}
.lr-desc {
    flex: 1;
    padding-left: 4px;
    min-width: 0;
}
.lr-date {
    flex: 0 0 160px;
}
.lr-actions {
    flex: 0 0 270px;
    display: flex;
    justify-content: flex-end;
}

/* ── Index badge ── */
.index-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--gray-100);
    color: var(--gray-500);
    font-size: 11px;
    font-weight: 600;
    font-family: var(--font-mono);
}

/* ── Item name ── */
.item-name {
    font-size: 14px;
    font-weight: 600;
    color: var(--color-deep-sea);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
}

/* ── Description ── */
.item-desc {
    font-size: 13px;
    color: var(--gray-500);
    display: -webkit-box;
    -webkit-line-clamp: 1;
    -webkit-box-orient: vertical;
    overflow: hidden;
}
.item-desc-empty {
    font-size: 13px;
    color: var(--gray-300);
}

/* ── Date ── */
.item-date {
    font-size: 12px;
    color: var(--gray-500);
    font-family: var(--font-mono);
    background: var(--gray-100);
    padding: 3px 8px;
    border-radius: 6px;
    white-space: nowrap;
    display: inline-block;
}

/* ══════════════════════════════════════════
   Action Buttons
══════════════════════════════════════════ */
.action-group {
    display: flex;
    align-items: center;
    gap: 6px;
}

/* Config / Settings button */
.btn-config {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    background: var(--color-brand);
    color: #fff;
    border: none;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition:
        background 0.15s,
        box-shadow 0.15s;
    box-shadow: 0 1px 4px rgba(217, 79, 61, 0.25);
    white-space: nowrap;
}
.btn-config:hover {
    background: var(--color-error-red);
    box-shadow: 0 2px 8px rgba(217, 79, 61, 0.35);
}

/* Copy button */
.btn-copy {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 6px 10px;
    background: var(--gray-100);
    color: var(--color-deep-sea);
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition:
        background 0.15s,
        color 0.15s;
    white-space: nowrap;
}
.btn-copy:hover {
    background: var(--gray-200);
    color: var(--color-brand);
}

/* Danger icon button */
.btn-icon-danger {
    color: var(--gray-400);
}
.btn-icon-danger:hover {
    background: rgba(217, 79, 61, 0.08);
    color: var(--color-error-red);
    border-color: rgba(217, 79, 61, 0.2);
}

/* ══════════════════════════════════════════
   Sortable Headers
══════════════════════════════════════════ */
.th-sortable {
    cursor: pointer;
    user-select: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border-radius: 5px;
    padding: 2px 4px;
    transition:
        color 0.12s,
        background 0.12s;
}
.th-sortable:hover {
    color: var(--color-deep-sea);
    background: var(--gray-100);
}
.sort-icon {
    display: inline;
    vertical-align: middle;
    color: var(--color-brand);
    flex-shrink: 0;
}
.sort-icon-idle {
    opacity: 0.3;
    color: var(--gray-500);
}
</style>
