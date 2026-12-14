<script setup lang="ts">
import { onMounted, ref, reactive } from "vue";
import { useConnectionStore, type ConnectionConfig } from "../stores/connectionStore";
import { Database, CheckCircle, AlertCircle, Save, Wifi } from "lucide-vue-next";

const store = useConnectionStore();

const form = reactive<ConnectionConfig>({
  host: "",
  port: 3306,
  database_name: "",
  username: "",
  password: "",
});

const testResult = ref<string | null>(null);
const testError = ref<string | null>(null);
const saveSuccess = ref(false);

onMounted(async () => {
  await store.loadConfig();
  Object.assign(form, store.config);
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
  try {
    await store.saveConfig(form);
    saveSuccess.value = true;
    setTimeout(() => (saveSuccess.value = false), 3000);
  } catch (e: any) {
    testError.value = e.toString();
  }
}
</script>

<template>
  <div class="page-container">
    <div class="page-header">
      <div class="flex-center">
        <Database :size="28" style="color: var(--color-brand)" />
        <h1>เชื่อมต่อฐานข้อมูล</h1>
      </div>
      <p>ตั้งค่าการเชื่อมต่อ HOSxP Database (MySQL/MariaDB)</p>
    </div>

    <div class="card" style="max-width: 600px">
      <div class="form-group mb-2">
        <label class="form-label">Host</label>
        <input v-model="form.host" class="form-input" placeholder="เช่น 192.168.1.100 หรือ localhost" />
      </div>

      <div class="grid-2 mb-2">
        <div class="form-group">
          <label class="form-label">Port</label>
          <input v-model.number="form.port" type="number" class="form-input" placeholder="3306" />
        </div>
        <div class="form-group">
          <label class="form-label">Database Name</label>
          <input v-model="form.database_name" class="form-input" placeholder="hos" />
        </div>
      </div>

      <div class="grid-2 mb-2">
        <div class="form-group">
          <label class="form-label">Username</label>
          <input v-model="form.username" class="form-input" placeholder="username" />
        </div>
        <div class="form-group">
          <label class="form-label">Password</label>
          <input v-model="form.password" type="password" class="form-input" placeholder="password" />
        </div>
      </div>

      <!-- Test Result -->
      <div v-if="testResult" class="mt-2" style="display: flex; align-items: center; gap: 8px; color: #2a8f6f">
        <CheckCircle :size="18" />
        <span style="font-weight: 500">{{ testResult }}</span>
      </div>
      <div v-if="testError" class="mt-2" style="display: flex; align-items: center; gap: 8px; color: var(--color-error-red)">
        <AlertCircle :size="18" />
        <span style="font-weight: 500">{{ testError }}</span>
      </div>

      <div class="flex-gap mt-3">
        <button class="btn btn-secondary" @click="handleTest" :disabled="store.loading">
          <Wifi :size="16" />
          <span v-if="store.loading" class="spinner" style="width:16px;height:16px"></span>
          <span v-else>ทดสอบการเชื่อมต่อ</span>
        </button>
        <button class="btn btn-primary" @click="handleSave" :disabled="store.loading">
          <Save :size="16" />
          บันทึก
        </button>
      </div>
    </div>

    <!-- Save success toast -->
    <div v-if="saveSuccess" class="toast toast-success">
      <CheckCircle :size="16" style="display:inline; vertical-align: middle; margin-right: 8px" />
      บันทึกการตั้งค่าสำเร็จ
    </div>
  </div>
</template>
