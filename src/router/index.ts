import { createRouter, createWebHashHistory } from "vue-router";
import WorkspaceView from "../views/WorkspaceView.vue";
import SqlFilesView from "../views/SqlFilesView.vue";
import PackagesView from "../views/PackagesView.vue";
import HistoryView from "../views/HistoryView.vue";
import ConnectionsView from "../views/ConnectionsView.vue";
import SettingsView from "../views/SettingsView.vue";

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/workspace" },
    { path: "/workspace/:id?", name: "workspace", component: WorkspaceView },
    { path: "/files", name: "files", component: SqlFilesView },
    { path: "/packages", name: "packages", component: PackagesView },
    { path: "/history", name: "history", component: HistoryView },
    { path: "/connections", name: "connections", component: ConnectionsView },
    { path: "/settings", name: "settings", component: SettingsView },
  ],
});
