<script setup lang="ts">
import { computed } from "vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import { NButton } from "naive-ui";
import ConnectionSelector from "../components/ConnectionSelector.vue";
import { useAppStore } from "../stores/app";

const app = useAppStore();
const route = useRoute();
const links = [
  { label: "SQL 工作台", to: "/workspace" },
  { label: "SQL 文件", to: "/files" },
  { label: "部署打包", to: "/packages" },
  { label: "执行历史", to: "/history" },
  { label: "数据库连接", to: "/connections" },
  { label: "设置", to: "/settings" },
];

const dbText = computed(() => {
  const current = app.selectedConnection;
  if (!current) {
    return "未选择数据库连接";
  }
  return `${current.username}@${current.host}:${current.port} / ${current.databaseName}`;
});

function active(path: string) {
  return route.path === path || route.path.startsWith(`${path}/`);
}

async function toggleTheme() {
  const theme = app.theme === "dark" ? "light" : "dark";
  if (app.settings) {
    await app.saveSettings(app.settings.author, theme);
  } else {
    app.applyTheme(theme);
  }
}
</script>

<template>
  <div class="shell">
    <header class="topbar">
      <div class="brand">SQL Manager</div>
      <ConnectionSelector />
      <div class="db-info">{{ dbText }}</div>
      <div class="spacer"></div>
      <n-button quaternary @click="toggleTheme">{{ app.theme === "dark" ? "浅色" : "深色" }}</n-button>
    </header>
    <div class="body">
      <nav class="sidenav">
        <RouterLink
          v-for="link in links"
          :key="link.to"
          :to="link.to"
          class="nav-link"
          :class="{ active: active(link.to) }"
        >
          {{ link.label }}
        </RouterLink>
      </nav>
      <main class="main">
        <RouterView />
      </main>
    </div>
  </div>
</template>
