import { createRouter, createWebHistory } from "vue-router";

const router = createRouter({
  history: createWebHistory(),
  routes: [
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

export default router;
