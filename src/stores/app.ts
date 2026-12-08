import { defineStore } from "pinia";
import { api } from "../services/api";
import type { Connection, Settings } from "../types/ipc";

const themeKey = "sql-manager.theme";
const connectionKey = "sql-manager.connectionId";

function storedTheme(): "dark" | "light" {
  return localStorage.getItem(themeKey) === "light" ? "light" : "dark";
}

export const useAppStore = defineStore("app", {
  state: () => ({
    theme: storedTheme(),
    settings: null as Settings | null,
    connections: [] as Connection[],
    selectedConnectionId: localStorage.getItem(connectionKey),
    ready: false,
  }),
  getters: {
    selectedConnection(state): Connection | null {
      return state.connections.find((item) => item.id === state.selectedConnectionId) ?? null;
    },
  },
  actions: {
    applyTheme(theme: "dark" | "light") {
      this.theme = theme;
      localStorage.setItem(themeKey, theme);
      document.documentElement.classList.toggle("light", theme === "light");
      document.documentElement.classList.toggle("dark", theme !== "light");
    },
    selectConnection(id: string | null) {
      this.selectedConnectionId = id;
      if (id) {
        localStorage.setItem(connectionKey, id);
      } else {
        localStorage.removeItem(connectionKey);
      }
    },
    async bootstrap() {
      this.applyTheme(this.theme);
      this.settings = await api.getSettings();
      if (this.settings.theme === "light" || this.settings.theme === "dark") {
        this.applyTheme(this.settings.theme);
      }
      await this.reloadConnections();
      this.ready = true;
    },
    async reloadConnections() {
      this.connections = await api.listConnections();
      if (
        this.selectedConnectionId &&
        !this.connections.some((item) => item.id === this.selectedConnectionId)
      ) {
        this.selectConnection(this.connections[0]?.id ?? null);
      } else if (!this.selectedConnectionId && this.connections.length === 1) {
        this.selectConnection(this.connections[0].id);
      }
    },
    async saveSettings(author: string, theme: "dark" | "light") {
      this.settings = await api.updateSettings({ author, theme });
      this.applyTheme(theme);
    },
  },
});
