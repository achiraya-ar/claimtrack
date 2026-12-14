import { createRouter, createWebHistory } from "vue-router";
import { useAuthStore } from "../stores/authStore";
import { useConnectionStore } from "../stores/connectionStore";

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: "/login",
      name: "Login",
      component: () => import("../pages/LoginPage.vue"),
    },
    {
      path: "/",
      redirect: "/process",
    },
    {
      path: "/settings/connection",
      name: "ConnectionSetup",
      component: () => import("../pages/ConnectionSetupPage.vue"),
    },
    {
      path: "/items",
      name: "ItemList",
      component: () => import("../pages/ItemListPage.vue"),
    },
    {
      path: "/items/:id/config",
      name: "ItemConfig",
      component: () => import("../pages/ItemConfigPage.vue"),
      props: true,
    },
    {
      path: "/process",
      name: "Process",
      component: () => import("../pages/ProcessPage.vue"),
    },
    {
      path: "/result/:jobId",
      name: "Result",
      component: () => import("../pages/ResultPage.vue"),
      props: true,
    },
    {
      path: "/settings/import-export",
      name: "ImportExport",
      component: () => import("../pages/ImportExportPage.vue"),
    },
  ],
});

router.beforeEach(async (to) => {
  const auth = useAuthStore();
  const connection = useConnectionStore();
  if (!auth.authChecked) await auth.bootstrap();
  await connection.checkConfigured();

  // First run: no connection saved yet → open connection setup immediately.
  if (
    !connection.configured &&
    !auth.session &&
    to.path !== "/settings/connection"
  ) {
    return "/settings/connection";
  }

  // Connection setup stays reachable before the first login. After that it
  // is intentionally hidden from the menu and login screen.
  if (to.path === "/settings/connection") {
    return true;
  }

  if (to.path === "/login") {
    return auth.session ? "/process" : true;
  }

  if (!auth.session) {
    return {
      path: "/login",
      query:
        to.fullPath && to.fullPath !== "/"
          ? { redirect: to.fullPath }
          : undefined,
    };
  }

  return true;
});

export default router;
