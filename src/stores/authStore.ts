import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface SessionUser {
    officer_id: number;
    login_name: string;
    display_name: string;
    doctor_code?: string | null;
    role: string;
}

export const useAuthStore = defineStore("auth", () => {
    const session = ref<SessionUser | null>(null);
    const authChecked = ref(false);
    let bootstrapPromise: Promise<void> | null = null;

    async function bootstrap() {
        if (authChecked.value) return;
        if (!bootstrapPromise) {
            bootstrapPromise = (async () => {
                try {
                    session.value = await invoke<SessionUser | null>(
                        "current_session",
                    );
                } catch (e) {
                    console.warn("session bootstrap error:", e);
                    session.value = null;
                } finally {
                    authChecked.value = true;
                }
            })();
        }
        await bootstrapPromise;
    }

    async function login(
        username: string,
        password: string,
    ): Promise<SessionUser> {
        const user = await invoke<SessionUser>("login", {
            input: { username, password },
        });
        session.value = user;
        authChecked.value = true;
        return user;
    }

    async function logout() {
        try {
            await invoke("logout");
        } catch (e) {
            console.warn("logout error:", e);
        } finally {
            session.value = null;
        }
    }

    return { session, authChecked, bootstrap, login, logout };
});
