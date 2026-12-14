<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import {
    useConnectionStore,
    type ConnectionConfig,
} from "../stores/connectionStore";
import { useAuthStore } from "../stores/authStore";
import {
    ArrowLeft,
    Database,
    CheckCircle,
    AlertCircle,
    Save,
    Wifi,
    ShieldCheck,
    Eye,
    EyeOff,
} from "lucide-vue-next";

const store = useConnectionStore();
const auth = useAuthStore();
const router = useRouter();

const form = reactive<ConnectionConfig>({
    host: "",
    port: 3306,
    database_name: "",
    username: "",
    password: "",
    has_saved_password: false,
    password_error: null,
});

const showPassword = ref(false);
const testResult = ref<string | null>(null);
const testError = ref<string | null>(null);
const loadError = ref<string | null>(null);
const loadFailed = ref(false);
const saveSuccess = ref(false);

const hasSavedPassword = computed(
    () =>
        form.has_saved_password === true &&
        form.password.length === 0 &&
        !form.password_error,
);

onMounted(async () => {
    loadError.value = null;
    loadFailed.value = false;
    await store.loadConfig();
    if (store.error) {
        loadError.value = store.error;
        loadFailed.value = true;
    }
    await store.checkConfigured();
    Object.assign(form, store.config);
    // The backend never returns the stored password.
    form.password = "";
    form.password_error = store.config.password_error ?? null;
});

async function handleTest() {
    testResult.value = null;
    testError.value = null;
    try {
        const msg = await store.testConnection(form);
        testResult.value = msg;
    } catch (e: any) {
        testError.value = e.toString();
    }
}

async function handleSave() {
    saveSuccess.value = false;
    testError.value = null;

    if (
        !form.host.trim() ||
        !form.database_name.trim() ||
        !form.username.trim()
    ) {
        testError.value =
            "กรุณากรอก Host, Database Name และ Username ให้ครบก่อนบันทึก";
        return;
    }

    if (form.password_error && form.password.trim() === "") {
        testError.value =
            "รหัสผ่านเดิมถอดรหัสไม่ได้ กรุณากรอกรหัสผ่านใหม่ก่อนบันทึก";
        return;
    }

    try {
        await store.saveConfig(form);
        await store.checkConfigured();
        form.password = "";
        form.password_error = null;
        form.has_saved_password = store.config.has_saved_password === true;
        testResult.value = null;
        saveSuccess.value = true;
        setTimeout(() => (saveSuccess.value = false), 3000);
    } catch (e: any) {
        testError.value = e.toString();
    }
}

function backToLogin() {
    router.push("/login");
}
</script>

<template>
    <div class="page-container">
        <div class="page-header flex-between">
            <div>
                <div class="flex-center">
                    <Database :size="28" style="color: var(--color-brand)" />
                    <h1>เชื่อมต่อฐานข้อมูล</h1>
                </div>
                <p>ตั้งค่าการเชื่อมต่อ HOSxP Database (MySQL/MariaDB)</p>
            </div>
            <button
                v-if="!auth.session && store.configured"
                class="btn btn-secondary"
                @click="backToLogin"
            >
                <ArrowLeft :size="15" />
                กลับไปหน้าเข้าสู่ระบบ
            </button>
        </div>

        <div class="card" style="max-width: 640px">
            <div class="encryption-note">
                <ShieldCheck :size="20" />
                <div>
                    <strong>รหัสผ่านถูกเข้ารหัสก่อนบันทึก</strong>
                    <span>
                        ใช้กุญแจจาก OS keychain ของเครื่องนี้
                        และไม่แสดงรหัสผ่านที่บันทึกไว้กลับมาบนหน้าจอ
                    </span>
                </div>
            </div>

            <div v-if="loadError" class="load-error">
                <AlertCircle :size="18" />
                <div>
                    <strong>โหลดการตั้งค่าเดิมไม่สำเร็จ</strong>
                    <span>{{ loadError }}</span>
                </div>
            </div>

            <div v-if="form.password_error && !form.password" class="load-error">
                <AlertCircle :size="18" />
                <div>
                    <strong>ไม่สามารถถอดรหัสผ่านที่บันทึกไว้ได้</strong>
                    <span>
                        กรุณากรอกรหัสผ่านใหม่เพื่อแทนที่รหัสผ่านเดิม
                        แล้วกดบันทึก
                    </span>
                </div>
            </div>

            <div class="form-group mb-2">
                <label class="form-label">Host</label>
                <input
                    v-model="form.host"
                    class="form-input"
                    placeholder="เช่น 192.168.1.100 หรือ localhost"
                />
            </div>

            <div class="grid-2 mb-2">
                <div class="form-group">
                    <label class="form-label">Port</label>
                    <input
                        v-model.number="form.port"
                        type="number"
                        class="form-input"
                        placeholder="3306"
                    />
                </div>
                <div class="form-group">
                    <label class="form-label">Database Name</label>
                    <input
                        v-model="form.database_name"
                        class="form-input"
                        placeholder="hos"
                    />
                </div>
            </div>

            <div class="grid-2 mb-2">
                <div class="form-group">
                    <label class="form-label">Username</label>
                    <input
                        v-model="form.username"
                        class="form-input"
                        placeholder="username"
                    />
                </div>
                <div class="form-group">
                    <label class="form-label">Password</label>
                    <div class="password-wrap">
                        <input
                            v-model="form.password"
                            :type="showPassword ? 'text' : 'password'"
                            class="form-input"
                            :placeholder="
                                hasSavedPassword
                                    ? '•••••••• (บันทึกไว้แล้ว)'
                                    : 'password'
                            "
                            autocomplete="new-password"
                        />
                        <button
                            type="button"
                            class="password-eye"
                            :title="
                                showPassword ? 'ซ่อนรหัสผ่าน' : 'แสดงรหัสผ่าน'
                            "
                            @click="showPassword = !showPassword"
                        >
                            <EyeOff v-if="showPassword" :size="16" />
                            <Eye v-else :size="16" />
                        </button>
                    </div>
                    <span v-if="hasSavedPassword" class="password-hint">
                        เว้นว่างไว้เพื่อใช้รหัสผ่านเดิม หรือพิมพ์ใหม่เพื่อเปลี่ยน
                    </span>
                </div>
            </div>

            <!-- Test Result -->
            <div
                v-if="testResult"
                class="mt-2"
                style="
                    display: flex;
                    align-items: center;
                    gap: 8px;
                    color: #2a8f6f;
                "
            >
                <CheckCircle :size="18" />
                <span style="font-weight: 500">{{ testResult }}</span>
            </div>
            <div
                v-if="testError"
                class="mt-2"
                style="
                    display: flex;
                    align-items: center;
                    gap: 8px;
                    color: var(--color-error-red);
                "
            >
                <AlertCircle :size="18" />
                <span style="font-weight: 500">{{ testError }}</span>
            </div>

            <div class="flex-gap mt-3">
                <button
                    class="btn btn-secondary"
                    @click="handleTest"
                    :disabled="store.loading || loadFailed"
                >
                    <Wifi :size="16" />
                    <span
                        v-if="store.loading"
                        class="spinner"
                        style="width: 16px; height: 16px"
                    ></span>
                    <span v-else>ทดสอบการเชื่อมต่อ</span>
                </button>
                <button
                    class="btn btn-primary"
                    @click="handleSave"
                    :disabled="store.loading || loadFailed"
                >
                    <Save :size="16" />
                    บันทึก
                </button>
            </div>
        </div>

        <!-- Save success toast -->
        <div v-if="saveSuccess" class="toast toast-success">
            <CheckCircle
                :size="16"
                style="display: inline; vertical-align: middle; margin-right: 8px"
            />
            บันทึกการตั้งค่าสำเร็จ — รหัสผ่านถูกเข้ารหัสแล้ว
        </div>
    </div>
</template>

<style scoped>
.encryption-note {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    margin-bottom: 18px;
    padding: 12px 14px;
    border: 1px solid rgba(143, 212, 193, 0.45);
    border-radius: 12px;
    background: rgba(143, 212, 193, 0.12);
    color: #3c6f63;
}

.encryption-note svg {
    flex-shrink: 0;
    margin-top: 1px;
    color: #568c7f;
}

.encryption-note strong {
    display: block;
    font-size: 12.5px;
    font-weight: 600;
    color: #2f5d53;
}

.encryption-note span {
    display: block;
    margin-top: 2px;
    font-size: 11.5px;
    line-height: 1.5;
    color: #5c8079;
}

.load-error {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-bottom: 16px;
    padding: 11px 13px;
    border: 1px solid #f2b9b3;
    border-radius: 10px;
    background: #fdf1ef;
    color: #c64535;
}

.load-error svg {
    flex-shrink: 0;
    margin-top: 1px;
}

.load-error strong {
    display: block;
    font-size: 12.5px;
    font-weight: 600;
}

.load-error span {
    display: block;
    margin-top: 2px;
    font-size: 11.5px;
    line-height: 1.5;
    word-break: break-word;
}

.password-wrap {
    position: relative;
}

.password-wrap .form-input {
    padding-right: 42px;
}

.password-eye {
    position: absolute;
    top: 50%;
    right: 6px;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--gray-500);
    cursor: pointer;
    transform: translateY(-50%);
    transition:
        background 0.15s ease,
        color 0.15s ease;
}

.password-eye:hover {
    background: var(--gray-100);
    color: var(--color-brand);
}

.password-hint {
    display: block;
    margin-top: 5px;
    font-size: 11.5px;
    color: var(--gray-500);
}
</style>
