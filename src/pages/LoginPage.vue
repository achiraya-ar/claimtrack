<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
    AlertCircle,
    ArrowRight,
    Eye,
    EyeOff,
    Settings2,
} from "lucide-vue-next";
import logoUrl from "../assets/logo.svg";
import { useAuthStore } from "../stores/authStore";
import { useConnectionStore } from "../stores/connectionStore";

const auth = useAuthStore();
const connection = useConnectionStore();
const router = useRouter();
const route = useRoute();

const username = ref("");
const password = ref("");
const showPassword = ref(false);
const busy = ref(false);
const error = ref("");
const connectionTrouble = ref(false);
const checkingConnection = ref(true);
const usernameInput = ref<HTMLInputElement | null>(null);
const year = new Date().getFullYear();

const configured = computed(() => connection.configured);

onMounted(async () => {
    await connection.checkConfigured();
    checkingConnection.value = false;
    usernameInput.value?.focus();
});

function clearError() {
    if (error.value) error.value = "";
    connectionTrouble.value = false;
}

async function handleSubmit() {
    if (busy.value) return;
    error.value = "";

    if (username.value.trim() === "") {
        error.value = "กรุณากรอกชื่อผู้ใช้";
        usernameInput.value?.focus();
        return;
    }
    if (password.value === "") {
        error.value = "กรุณากรอกรหัสผ่าน";
        return;
    }
    if (!configured.value) {
        error.value = "ยังไม่ได้ตั้งค่าการเชื่อมต่อ HOSxP";
        return;
    }

    busy.value = true;
    await new Promise<void>((resolve) => {
        requestAnimationFrame(() => resolve());
    });

    try {
        await auth.login(username.value.trim(), password.value);
        password.value = "";
        const requested =
            typeof route.query.redirect === "string"
                ? route.query.redirect
                : "";
        const redirect = requested.startsWith("/") ? requested : "/process";
        router.push(redirect);
    } catch (e: unknown) {
        const message = e instanceof Error ? e.message : String(e);
        error.value = message;
        connectionTrouble.value =
            /เชื่อมต่อ|connection|connect|ถอดรหัส|crypto|keychain/i.test(
                message,
            );
    } finally {
        busy.value = false;
    }
}

function goConnectionSettings() {
    router.push("/settings/connection");
}
</script>

<template>
    <div class="login">
        <div class="login__bg" aria-hidden="true">
            <span class="bg-glow bg-glow--teal"></span>
            <span class="bg-glow bg-glow--crab"></span>
            <span class="bg-grid"></span>
        </div>

        <main class="login__main">
            <section class="receipt" :aria-busy="busy">
                <span class="receipt__stamp" aria-hidden="true">
                    <span>CLAIMTRACK</span>
                    <strong>ตรวจสอบแล้ว</strong>
                </span>

                <header class="receipt__head">
                    <img :src="logoUrl" alt="" class="receipt__logo" />
                    <div class="receipt__brand">
                        <strong>CLAIMTRACK</strong>
                        <span>RECONCILIATION RECEIPT</span>
                    </div>
                </header>

                <div class="receipt__divider" aria-hidden="true">
                    <span class="notch notch--left"></span>
                    <span class="notch notch--right"></span>
                </div>

                <h1 class="receipt__title">เข้าสู่ระบบ</h1>

                <div
                    v-if="!checkingConnection && !configured"
                    class="receipt__notice"
                    role="status"
                >
                    <b>ยังไม่ได้ตั้งค่าการเชื่อมต่อ HOSxP</b>
                    <button
                        type="button"
                        class="receipt__notice-action"
                        @click="goConnectionSettings"
                    >
                        <Settings2 :size="13" />
                        ตั้งค่าการเชื่อมต่อ
                    </button>
                </div>

                <form
                    class="receipt__form"
                    novalidate
                    @submit.prevent="handleSubmit"
                >
                    <label class="receipt__field">
                        <span>ชื่อผู้ใช้</span>
                        <input
                            ref="usernameInput"
                            v-model="username"
                            class="receipt__input"
                            type="text"
                            autocomplete="username"
                            autocapitalize="off"
                            spellcheck="false"
                            :disabled="busy"
                            @input="clearError"
                        />
                    </label>

                    <label class="receipt__field">
                        <span>รหัสผ่าน</span>
                        <span class="receipt__password">
                            <input
                                v-model="password"
                                class="receipt__input"
                                :type="showPassword ? 'text' : 'password'"
                                autocomplete="current-password"
                                :disabled="busy"
                                @input="clearError"
                            />
                            <button
                                type="button"
                                class="receipt__eye"
                                :aria-label="
                                    showPassword
                                        ? 'ซ่อนรหัสผ่าน'
                                        : 'แสดงรหัสผ่าน'
                                "
                                :title="
                                    showPassword
                                        ? 'ซ่อนรหัสผ่าน'
                                        : 'แสดงรหัสผ่าน'
                                "
                                @click="showPassword = !showPassword"
                            >
                                <EyeOff v-if="showPassword" :size="16" />
                                <Eye v-else :size="16" />
                            </button>
                        </span>
                    </label>

                    <Transition name="notice">
                        <p v-if="error" class="receipt__error" role="alert">
                            <AlertCircle :size="15" />
                            <span>{{ error }}</span>
                        </p>
                    </Transition>

                    <button
                        v-if="connectionTrouble"
                        type="button"
                        class="receipt__recovery"
                        @click="goConnectionSettings"
                    >
                        <Settings2 :size="14" />
                        เปิดการตั้งค่าการเชื่อมต่อ
                    </button>

                    <button
                        type="submit"
                        class="receipt__submit"
                        :class="{ 'is-busy': busy }"
                        :disabled="busy || checkingConnection || !configured"
                    >
                        <span v-if="busy" class="receipt__spinner"></span>
                        <ArrowRight v-else :size="18" />
                        <span>{{
                            busy ? "กำลังเข้าสู่ระบบ..." : "เข้าสู่ระบบ"
                        }}</span>
                    </button>
                </form>

                <div
                    class="receipt__divider receipt__divider--bottom"
                    aria-hidden="true"
                >
                    <span class="notch notch--left"></span>
                    <span class="notch notch--right"></span>
                </div>

                <div class="receipt__barcode" aria-hidden="true"></div>
                <p class="receipt__serial">CLAIMTRACK · {{ year }}</p>
            </section>

            <p class="login__foot">© {{ year }} งานแพทย์แผนไทย</p>
        </main>
    </div>
</template>

<style scoped>
.login {
    --paper: #f2ede4;
    --paper-card: #fffdf7;
    --paper-line: #e4dac8;
    --ink: #2f3e46;
    --muted: #8a7f6d;
    --teal: #568c7f;
    --crab: #d94f3d;

    position: relative;
    display: grid;
    place-items: center;
    min-height: 100vh;
    overflow-x: hidden;
    overflow-y: auto;
    background:
        radial-gradient(
            640px 480px at 12% -6%,
            rgba(143, 212, 193, 0.28),
            transparent 64%
        ),
        radial-gradient(
            520px 420px at 96% 104%,
            rgba(217, 79, 61, 0.12),
            transparent 66%
        ),
        var(--paper);
}

.login__bg {
    position: fixed;
    inset: 0;
    pointer-events: none;
}

.bg-grid {
    position: absolute;
    inset: 0;
    background-image: radial-gradient(
        rgba(70, 58, 40, 0.1) 0.7px,
        transparent 0.8px
    );
    background-size: 22px 22px;
    -webkit-mask-image: radial-gradient(
        ellipse at 50% 46%,
        #000 2%,
        transparent 68%
    );
    mask-image: radial-gradient(ellipse at 50% 46%, #000 2%, transparent 68%);
}

.bg-glow {
    position: absolute;
    border-radius: 50%;
    filter: blur(90px);
}

.bg-glow--teal {
    top: -24%;
    left: 8%;
    width: 520px;
    height: 520px;
    background: rgba(143, 212, 193, 0.32);
}

.bg-glow--crab {
    right: -10%;
    bottom: -26%;
    width: 440px;
    height: 440px;
    background: rgba(217, 79, 61, 0.14);
}

.login__main {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    max-width: 560px;
    padding: 40px 22px;
}

/* ── Receipt ───────────────────────────────────────────────────────────── */
.receipt {
    position: relative;
    width: 100%;
    padding: 34px 40px 24px;
    border: 1px solid var(--paper-line);
    border-radius: 8px;
    background:
        linear-gradient(
            180deg,
            rgba(255, 255, 255, 0.55),
            rgba(255, 253, 247, 0) 26%
        ),
        var(--paper-card);
    box-shadow:
        rgba(70, 52, 30, 0.16) 0 26px 60px,
        rgba(70, 52, 30, 0.06) 0 4px 12px;
    animation: receipt-in 0.6s cubic-bezier(0.2, 0.8, 0.2, 1) both;
}

.receipt::after {
    content: "";
    position: absolute;
    inset: 5px;
    border: 1px dashed rgba(138, 127, 109, 0.16);
    border-radius: 5px;
    pointer-events: none;
}

.receipt__stamp {
    position: absolute;
    top: 22px;
    right: 26px;
    z-index: 1;
    display: grid;
    place-items: center;
    width: 94px;
    height: 94px;
    border: 2px solid rgba(217, 79, 61, 0.22);
    border-radius: 50%;
    box-shadow: inset 0 0 0 3px rgba(217, 79, 61, 0.07);
    color: rgba(217, 79, 61, 0.32);
    font-family: var(--font-mono);
    text-align: center;
    line-height: 1.35;
    transform: rotate(12deg);
    pointer-events: none;
}

.receipt__stamp span {
    display: block;
    font-size: 8px;
    font-weight: 700;
    letter-spacing: 1.3px;
}

.receipt__stamp strong {
    display: block;
    font-size: 8.5px;
    font-weight: 700;
    letter-spacing: 0.4px;
}

.receipt__head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 94px;
}

.receipt__logo {
    width: 36px;
    height: 36px;
    object-fit: contain;
    flex-shrink: 0;
}

.receipt__brand {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
}

.receipt__brand strong {
    font-family: var(--font-mono);
    font-size: 15px;
    font-weight: 700;
    letter-spacing: 2.6px;
    color: var(--ink);
}

.receipt__brand span {
    font-family: var(--font-mono);
    font-size: 8.5px;
    font-weight: 500;
    letter-spacing: 1.2px;
    color: var(--muted);
    white-space: nowrap;
}

.receipt__divider {
    position: relative;
    height: 1px;
    margin: 22px -40px 20px;
    border-top: 1px dashed rgba(138, 127, 109, 0.34);
}

.receipt__divider--bottom {
    margin: 22px -40px 18px;
}

.notch {
    position: absolute;
    top: 50%;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--paper);
    border: 1px solid var(--paper-line);
    transform: translateY(-50%);
}

.notch--left {
    left: -10px;
    clip-path: inset(0 0 0 50%);
}

.notch--right {
    right: -10px;
    clip-path: inset(0 50% 0 0);
}

.receipt__title {
    margin: 0 0 24px;
    font-size: 31px;
    font-weight: 700;
    letter-spacing: -0.8px;
    color: var(--ink);
}

.receipt__notice {
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-bottom: 18px;
    padding: 12px 14px;
    border: 1px dashed #e2c98f;
    border-radius: 6px;
    background: #fffaf0;
    color: #8a6420;
}

.receipt__notice b {
    display: block;
    font-size: 13px;
    font-weight: 600;
}

.receipt__notice-action {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 6px 12px;
    border: 1px solid #e9c46a;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.8);
    color: #7a5700;
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.15s ease;
}

.receipt__notice-action:hover {
    background: #fff;
}

/* ── Form ──────────────────────────────────────────────────────────────── */
.receipt__form {
    display: flex;
    flex-direction: column;
    gap: 20px;
}

.receipt__field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.3px;
    color: var(--muted);
}

.receipt__input {
    width: 100%;
    height: 44px;
    padding: 0 2px;
    border: none;
    border-bottom: 1px dashed rgba(138, 127, 109, 0.5);
    border-radius: 0;
    background: transparent;
    color: var(--ink);
    font-family: inherit;
    font-size: 16px;
    font-weight: 500;
    outline: none;
    transition:
        border-color 0.15s ease,
        box-shadow 0.15s ease;
}

.receipt__input:focus {
    border-bottom-style: solid;
    border-bottom-color: var(--teal);
    box-shadow: 0 1px 0 0 var(--teal);
}

.receipt__input:disabled {
    opacity: 0.6;
    cursor: not-allowed;
}

.receipt__password {
    position: relative;
    display: block;
}

.receipt__password .receipt__input {
    padding-right: 36px;
}

.receipt__eye {
    position: absolute;
    right: 0;
    bottom: 6px;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: #a99e8c;
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}

.receipt__eye:hover {
    background: rgba(143, 212, 193, 0.16);
    color: var(--teal);
}

.receipt__error {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    padding: 10px 12px;
    border: 1px dashed #e0a49c;
    border-radius: 6px;
    background: #fdf1ef;
    color: #b53c2f;
    font-size: 12.5px;
    line-height: 1.45;
}

.receipt__error svg {
    flex-shrink: 0;
    margin-top: 1px;
}

.receipt__recovery {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    align-self: flex-start;
    margin-top: -7px;
    padding: 7px 11px;
    border: 1px dashed #e2c98f;
    border-radius: 6px;
    background: #fffaf0;
    color: #8a6420;
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.15s ease;
}

.receipt__recovery:hover {
    background: #fff;
}

.receipt__submit {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    height: 52px;
    margin-top: 3px;
    border: none;
    border-radius: 7px;
    background: var(--crab);
    color: #fff;
    font-family: inherit;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 0.2px;
    cursor: pointer;
    box-shadow:
        0 10px 22px rgba(217, 79, 61, 0.22),
        inset 0 1px 0 rgba(255, 255, 255, 0.18);
    transition:
        background 0.15s ease,
        box-shadow 0.15s ease,
        transform 0.15s ease;
}

.receipt__submit:hover:not(:disabled) {
    background: #c64535;
    box-shadow:
        0 12px 26px rgba(217, 79, 61, 0.28),
        inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

.receipt__submit:active:not(:disabled) {
    transform: translateY(1px);
}

.receipt__submit:disabled {
    background: #e3ddd1;
    color: #a79d8c;
    box-shadow: none;
    cursor: not-allowed;
}

.receipt__submit.is-busy {
    cursor: progress;
}

.receipt__spinner {
    width: 17px;
    height: 17px;
    border: 2px solid rgba(255, 255, 255, 0.4);
    border-top-color: #fff;
    border-radius: 50%;
    animation: receipt-spin 0.8s linear infinite;
}

/* ── Barcode footer ────────────────────────────────────────────────────── */
.receipt__barcode {
    height: 28px;
    border-radius: 2px;
    background-image:
        repeating-linear-gradient(
            90deg,
            rgba(47, 62, 70, 0.78) 0 2px,
            transparent 2px 5px
        ),
        repeating-linear-gradient(
            90deg,
            rgba(47, 62, 70, 0.62) 0 1px,
            transparent 1px 7px
        );
    opacity: 0.72;
}

.receipt__serial {
    margin-top: 8px;
    text-align: center;
    font-family: var(--font-mono);
    font-size: 8.5px;
    letter-spacing: 1.8px;
    color: #b3a898;
}

.login__foot {
    margin-top: 20px;
    font-size: 11px;
    color: #a89e8e;
}

/* ── Effects ───────────────────────────────────────────────────────────── */
.notice-enter-active,
.notice-leave-active {
    transition:
        opacity 0.18s ease,
        transform 0.18s ease;
}

.notice-enter-from,
.notice-leave-to {
    opacity: 0;
    transform: translateY(-4px);
}

@keyframes receipt-in {
    from {
        opacity: 0;
        transform: translateY(18px) scale(0.985);
    }
    to {
        opacity: 1;
        transform: translateY(0) scale(1);
    }
}

@keyframes receipt-spin {
    to {
        transform: rotate(360deg);
    }
}

@media (max-width: 480px) {
    .login__main {
        padding: 28px 14px;
    }

    .receipt {
        padding: 24px 22px 18px;
    }

    .receipt__divider {
        margin-left: -22px;
        margin-right: -22px;
    }

    .receipt__stamp {
        top: 14px;
        right: 14px;
        width: 72px;
        height: 72px;
    }

    .receipt__head {
        padding-right: 64px;
    }

    .receipt__brand strong {
        font-size: 13px;
        letter-spacing: 2px;
    }

    .receipt__brand span {
        font-size: 7px;
        letter-spacing: 0.9px;
    }

    .receipt__title {
        font-size: 27px;
    }
}

@media (prefers-reduced-motion: reduce) {
    .receipt {
        animation: none;
    }

    .notice-enter-active,
    .notice-leave-active {
        transition: none;
    }
}
</style>
