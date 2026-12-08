<script setup lang="ts">
import { ref, watch } from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { NButton, NInput, useDialog, useMessage } from "naive-ui";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import { joinPath, stampForFile } from "../utils/format";

const app = useAppStore();
const message = useMessage();
const dialog = useDialog();
const author = ref("");
const saving = ref(false);
const working = ref(false);

watch(
  () => app.settings,
  (settings) => {
    author.value = settings?.author ?? "";
  },
  { immediate: true },
);

async function saveAuthor() {
  if (!app.settings) return;
  saving.value = true;
  try {
    await app.saveSettings(author.value, app.settings.theme);
    message.success("已保存");
  } catch (error) {
    message.error(errorText(error));
  } finally {
    saving.value = false;
  }
}

async function openDir() {
  if (!app.settings) return;
  try {
    await api.openPath(app.settings.dataDir);
  } catch (error) {
    message.error(errorText(error));
  }
}

async function backup() {
  if (!app.settings) return;
  const outputPath = await save({
    defaultPath: joinPath(app.settings.dataDir, `sql-manager-backup-${stampForFile()}.zip`),
    filters: [{ name: "Zip", extensions: ["zip"] }],
  });
  if (!outputPath) return;
  working.value = true;
  try {
    message.success(await api.backupData(outputPath));
  } catch (error) {
    message.error(errorText(error));
  } finally {
    working.value = false;
  }
}

async function restore() {
  const zipPath = await open({
    multiple: false,
    filters: [{ name: "Zip", extensions: ["zip"] }],
  });
  if (typeof zipPath !== "string") return;
  dialog.warning({
    title: "恢复本地数据",
    content: "将用备份替换当前的数据库、SQL 文件和导出目录。恢复前的数据会移动到 backups。密码不会从备份中恢复。",
    positiveText: "恢复",
    negativeText: "取消",
    onPositiveClick: async () => {
      working.value = true;
      try {
        message.success(await api.restoreData(zipPath));
        await app.bootstrap();
        author.value = app.settings?.author ?? author.value;
      } catch (error) {
        message.error(errorText(error));
      } finally {
        working.value = false;
      }
    },
  });
}
</script>

<template>
  <div class="page">
    <section class="card">
      <div class="card-head"><strong>作者与数据目录</strong></div>
      <div class="card-body stack">
        <label>默认作者</label>
        <div class="row">
          <n-input v-model:value="author" style="max-width: 320px" />
          <n-button :loading="saving" type="primary" @click="saveAuthor">保存</n-button>
        </div>
        <p class="hint">新建 SQL 文件时使用这个作者名。</p>
        <label>数据目录</label>
        <div class="row">
          <span>{{ app.settings?.dataDir }}</span>
          <n-button @click="openDir">打开目录</n-button>
        </div>
        <p class="hint">{{ app.settings?.credentialNote }}</p>
        <div class="row">
          <n-button :loading="working" @click="backup">备份数据</n-button>
          <n-button :loading="working" @click="restore">从备份恢复</n-button>
        </div>
        <p class="hint">备份包含 SQLite 元数据和 SQL 文件，不包含密码。</p>
      </div>
    </section>
  </div>
</template>
