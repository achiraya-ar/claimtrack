<script setup lang="ts">
import { useRouter, useRoute } from "vue-router";
import { LayoutList, Play, Database, ArrowDownUp } from "lucide-vue-next";
import logoUrl from "./assets/logo.svg";

const router = useRouter();
const route = useRoute();

const navItems = [
    { path: "/process", label: "ประมวลผล", icon: Play },
    { path: "/items", label: "รายการ", icon: LayoutList },
    {
        path: "/settings/connection",
        label: "เชื่อมต่อฐานข้อมูล",
        icon: Database,
    },
    {
        path: "/settings/import-export",
        label: "นำเข้า / ส่งออก",
        icon: ArrowDownUp,
    },
];

function isActive(path: string) {
    return route.path.startsWith(path);
}
</script>

<template>
    <div class="app-layout">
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
                <span class="version-badge"
                    >@2026 งานแพทย์แผนไทย<br />โรงพยาบาลสระโบสถ์</span
                >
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
    padding: 16px 20px;
    border-top: 1px solid rgba(0, 0, 0, 0.05);
    text-align: center;
}
.version-badge {
    font-size: 11px;
    color: var(--gray-500);
    background: var(--gray-100);
    padding: 2px 10px;
    border-radius: 9999px;
    font-family: var(--font-mono);
    text-transform: uppercase;
    letter-spacing: 0.6px;
}
.main-content {
    flex: 1;
    overflow-y: auto;
    background: var(--color-near-white);
}
</style>
