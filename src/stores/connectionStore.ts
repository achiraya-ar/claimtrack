import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface ConnectionConfig {
  host: string;
  port: number;
  database_name: string;
  username: string;
  password: string;
}

export const useConnectionStore = defineStore("connection", () => {
  const config = ref<ConnectionConfig>({
    host: "",
    port: 3306,
    database_name: "",
    username: "",
    password: "",
  });
  const isConnected = ref(false);
  const loading = ref(false);
  const error = ref<string | null>(null);

  async function loadConfig() {
    try {
      const result = await invoke<ConnectionConfig>("get_connection");
      config.value = result;
    } catch (e: any) {
      error.value = e.toString();
    }
  }

  async function saveConfig(cfg: ConnectionConfig) {
    loading.value = true;
    error.value = null;
    try {
      await invoke("save_connection", { config: cfg });
      config.value = cfg;
    } catch (e: any) {
      error.value = e.toString();
      throw e;
    } finally {
      loading.value = false;
    }
  }

  async function testConnection(cfg: ConnectionConfig): Promise<string> {
    loading.value = true;
    error.value = null;
    try {
      const result = await invoke<string>("test_connection", { config: cfg });
      isConnected.value = true;
      return result;
    } catch (e: any) {
      isConnected.value = false;
      error.value = e.toString();
      throw e;
    } finally {
      loading.value = false;
    }
  }

  return { config, isConnected, loading, error, loadConfig, saveConfig, testConnection };
});
