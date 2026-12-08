<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { darkTheme, dateZhCN, lightTheme, NConfigProvider, NDialogProvider, NMessageProvider, zhCN } from "naive-ui";
import type { GlobalThemeOverrides } from "naive-ui";
import AppShell from "./layouts/AppShell.vue";
import { errorText } from "./services/api";
import { useAppStore } from "./stores/app";

const app = useAppStore();
const bootError = ref("");

const theme = computed(() => (app.theme === "light" ? lightTheme : darkTheme));
const overrides = computed<GlobalThemeOverrides>(() => ({
  common: {
    primaryColor: "#007acc",
    primaryColorHover: "#1a8ad4",
    primaryColorPressed: "#0062a3",
    bodyColor: app.theme === "light" ? "#ffffff" : "#1e1e1e",
    cardColor: app.theme === "light" ? "#ffffff" : "#252526",
    modalColor: app.theme === "light" ? "#ffffff" : "#252526",
    popoverColor: app.theme === "light" ? "#ffffff" : "#2a2a2b",
    borderColor: app.theme === "light" ? "#e0e0e0" : "#3c3c3c",
    textColor1: app.theme === "light" ? "#1f1f1f" : "#cccccc",
    textColor2: app.theme === "light" ? "#444444" : "#bbbbbb",
    textColor3: app.theme === "light" ? "#6e6e6e" : "#8a8a8a",
    borderRadius: "4px",
    fontFamily: '"Segoe UI", "PingFang SC", "Noto Sans SC", sans-serif',
  },
}));

onMounted(async () => {
  try {
    await app.bootstrap();
  } catch (error) {
    bootError.value = errorText(error);
  }
});
</script>

<template>
  <n-config-provider :theme="theme" :theme-overrides="overrides" :locale="zhCN" :date-locale="dateZhCN">
    <n-message-provider>
      <n-dialog-provider>
        <p v-if="bootError" class="page bad">无法初始化本地数据：{{ bootError }}</p>
        <AppShell v-else />
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>
