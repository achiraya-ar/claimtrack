<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useRouter, useRoute } from "vue-router";
import {
    LayoutList,
    Play,
    Database,
    ArrowDownUp,
    LogOut,
} from "lucide-vue-next";
import logoUrl from "./assets/logo.svg";
import { useAuthStore } from "./stores/authStore";
import { useConnectionStore } from "./stores/connectionStore";

const router = useRouter();
const route = useRoute();
const auth = useAuthStore();
const connection = useConnectionStore();

onMounted(async () => {
    await auth.bootstrap();
    await connection.checkConfigured();
});

const userInitial = computed(() => {
    const name = auth.session?.display_name?.trim() || "";
    return name ? name.charAt(0).toUpperCase() : "?";
});

async function handleLogout() {
    await auth.logout();
    router.push("/login");
}

const navItems = computed(() => {
    const items = [
        { path: "/process", label: "ประมวลผล", icon: Play },
        { path: "/items", label: "รายการ", icon: LayoutList },
    ];

    // Connection setup is a first-install step only. Hide it after the
    // connection has been saved so staff never change it by accident.
    if (!connection.configured) {
        items.push({
            path: "/settings/connection",
            label: "เชื่อมต่อฐานข้อมูล",
            icon: Database,
        });
    }

    items.push({
        path: "/settings/import-export",
        label: "นำเข้า / ส่งออก",
        icon: ArrowDownUp,
    });

    return items;
});

function isActive(path: string) {
    return route.path.startsWith(path);
}
</script>

<template>
    <div v-if="!auth.authChecked" class="boot-screen">
        <img :src="logoUrl" alt="ClaimTrack" />
        <span class="boot-spinner"></span>
    </div>

    <router-view v-else-if="!auth.session" />

    <div v-else class="app-layout">
        <aside class="sidebar">
            <div class="sidebar-brand" @click="router.push('/process')">
                <img :src="logoUrl" alt="ClaimTrack Logo" class="brand-logo" />
                <div>
                    <h1 class="brand-title">ClaimTrack</h1>
                    <span class="brand-subtitle">ระบบกระทบยอด</span>
                </div>
            </div>
            <nav class="sidebar-nav">
                <router-link
                    v-for="item in navItems"
                    :key="item.path"
                    :to="item.path"
                    class="nav-link"
                    :class="{ active: isActive(item.path) }"
                >
                    <component :is="item.icon" :size="18" />
                    <span>{{ item.label }}</span>
                </router-link>
            </nav>
            <div class="sidebar-footer">
                <div class="sidebar-user" v-if="auth.session">
                    <span class="user-avatar">{{ userInitial }}</span>
                    <div class="user-info">
                        <strong :title="auth.session.display_name">
                            {{ auth.session.display_name }}
                        </strong>
                        <span>{{ auth.session.login_name }}</span>
                    </div>
                    <button
                        class="logout-btn"
                        @click="handleLogout"
                        title="ออกจากระบบ"
                    >
                        <LogOut :size="15" />
                    </button>
                </div>
                <div class="hospital-signature">
                    <span>© 2026 งานแพทย์แผนไทย</span>
                    <span>โรงพยาบาลสระโบสถ์</span>
                </div>
            </div>
        </aside>
        <main class="main-content">
            <router-view />
        </main>
    </div>
</template>

<style scoped>
.app-layout {
    display: flex;
    min-height: 100vh;
}
.sidebar {
    width: 250px;
    min-width: 250px;
    background: #fff;
    border-right: 1px solid rgba(0, 0, 0, 0.05);
    display: flex;
    flex-direction: column;
    padding: 0;
}
.sidebar-brand {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 24px 20px;
    cursor: pointer;
    border-bottom: 1px solid rgba(0, 0, 0, 0.05);
}
.brand-logo {
    width: 36px;
    height: 36px;
    object-fit: contain;
    flex-shrink: 0;
}
.brand-title {
    font-size: 1.25rem;
    font-weight: 600;
    letter-spacing: -0.2px;
    line-height: 1.2;
    color: var(--color-deep-sea);
}
.brand-subtitle {
    font-size: 11px;
    color: var(--gray-500);
    letter-spacing: 0.5px;
    text-transform: uppercase;
    font-weight: 500;
}
.sidebar-nav {
    flex: 1;
    padding: 12px 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
}
.nav-link {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-radius: 12px;
    font-size: 14px;
    font-weight: 500;
    color: var(--gray-700);
    text-decoration: none;
    transition: all 0.15s ease;
}
.nav-link:hover {
    background: var(--gray-100);
    color: var(--color-deep-sea);
}
.nav-link.active {
    background: rgba(217, 79, 61, 0.08);
    color: var(--color-brand);
}
.sidebar-footer {
    padding: 14px 14px 16px;
    border-top: 1px solid rgba(0, 0, 0, 0.05);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
}
.sidebar-user {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 8px 9px;
    border-radius: 12px;
    background: var(--gray-50);
    border: 1px solid var(--border-subtle);
}
.user-avatar {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    border-radius: 10px;
    background: linear-gradient(
        135deg,
        var(--color-seafoam) 0%,
        var(--color-brand) 120%
    );
    color: #fff;
    font-size: 13px;
    font-weight: 700;
}
.user-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    line-height: 1.25;
}
.user-info strong {
    font-size: 12px;
    font-weight: 600;
    color: var(--color-deep-sea);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.user-info span {
    font-size: 10.5px;
    color: var(--gray-500);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.logout-btn {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    flex-shrink: 0;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--gray-500);
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease,
        border-color 0.15s ease;
}
.logout-btn:hover {
    background: rgba(217, 79, 61, 0.08);
    border-color: rgba(217, 79, 61, 0.18);
    color: var(--color-brand);
}
.hospital-signature {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    width: 100%;
    padding: 0 4px;
    color: var(--gray-500);
    font-size: 10px;
    font-weight: 400;
    line-height: 1.5;
    letter-spacing: 0.2px;
    text-align: center;
}
.main-content {
    flex: 1;
    overflow-y: auto;
    background: var(--color-near-white);
}

/* ── Boot screen ── */
.boot-screen {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 22px;
    min-height: 100vh;
    background:
        radial-gradient(
            620px 460px at 72% 16%,
            rgba(143, 212, 193, 0.28),
            transparent 62%
        ),
        radial-gradient(
            520px 400px at 24% 88%,
            rgba(217, 79, 61, 0.12),
            transparent 66%
        ),
        linear-gradient(160deg, #f7fafb 0%, #eef5f7 100%);
}
.boot-screen img {
    width: 78px;
    height: 78px;
    object-fit: contain;
    filter: drop-shadow(0 18px 34px rgba(47, 62, 70, 0.18));
    animation: boot-float 2.6s ease-in-out infinite;
}
.boot-spinner {
    width: 22px;
    height: 22px;
    border: 2px solid rgba(143, 212, 193, 0.35);
    border-top-color: var(--color-brand);
    border-radius: 50%;
    animation: boot-spin 0.8s linear infinite;
}
@keyframes boot-spin {
    to {
        transform: rotate(360deg);
    }
}
@keyframes boot-float {
    0%,
    100% {
        transform: translateY(0);
    }
    50% {
        transform: translateY(-6px);
    }
}
</style>
