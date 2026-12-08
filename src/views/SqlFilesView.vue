<script setup lang="ts">
import { h, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { open } from "@tauri-apps/plugin-dialog";
import { NButton, NDataTable, NInput, NSelect, useDialog, useMessage } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import StatusTag from "../components/StatusTag.vue";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import type { SqlFile } from "../types/ipc";
import { formatTime } from "../utils/format";

const app = useAppStore();
const router = useRouter();
const message = useMessage();
const dialog = useDialog();
const files = ref<SqlFile[]>([]);
const loading = ref(false);
const search = ref("");
const executionStatus = ref<string | null>(null);
const packageStatus = ref<string | null>(null);
const sortBy = ref("created_at");

const executionOptions = [
  { label: "全部执行状态", value: "" },
  { label: "未执行", value: "not_executed" },
  { label: "执行成功", value: "success" },
  { label: "执行失败", value: "failed" },
  { label: "内容已修改", value: "content_changed" },
];
const packageOptions = [
  { label: "全部打包状态", value: "" },
  { label: "未打包", value: "not_packed" },
  { label: "已打包", value: "packed" },
];
const sortOptions = [
  { label: "创建时间", value: "created_at" },
  { label: "修改时间", value: "updated_at" },
  { label: "文件名", value: "filename" },
  { label: "变更说明", value: "title" },
];

const columns: DataTableColumns<SqlFile> = [
  { title: "文件名", key: "filename", ellipsis: { tooltip: true } },
  { title: "变更说明", key: "title", ellipsis: { tooltip: true } },
  { title: "作者", key: "author", width: 100 },
  { title: "创建时间", key: "createdAt", width: 160, render: (row) => formatTime(row.createdAt) },
  { title: "最近执行", key: "lastExecutedAt", width: 160, render: (row) => formatTime(row.lastExecutedAt) },
  {
    title: "执行状态",
    key: "executionStatus",
    width: 150,
    render: (row) => h(StatusTag, { kind: "execution", value: row.executionStatus }),
  },
  {
    title: "打包状态",
    key: "packageStatus",
    width: 150,
    render: (row) => h(StatusTag, { kind: "package", value: row.packageStatus, stale: row.packageStale }),
  },
  {
    title: "操作",
    key: "actions",
    width: 220,
    render: (row) =>
      h("div", { class: "row" }, [
        h(NButton, { size: "small", onClick: () => router.push(`/workspace/${row.id}`) }, { default: () => "编辑" }),
        h(
          NButton,
          { size: "small", onClick: () => router.push({ path: "/history", query: { fileId: row.id } }) },
          { default: () => "历史" },
        ),
        h(NButton, { size: "small", type: "error", quaternary: true, onClick: () => remove(row) }, { default: () => "删除" }),
      ]),
  },
];

async function load() {
  loading.value = true;
  try {
    files.value = await api.listSqlFiles({
      connectionId: app.selectedConnectionId,
      search: search.value,
      executionStatus: executionStatus.value,
      packageStatus: packageStatus.value,
      sortBy: sortBy.value,
      sortDir: "desc",
    });
  } catch (error) {
    message.error(errorText(error));
  } finally {
    loading.value = false;
  }
}

function remove(row: SqlFile) {
  dialog.warning({
    title: "删除 SQL 文件",
    content: `确定删除 ${row.filename}？文件会从磁盘移除，执行历史和部署包快照会保留。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await api.deleteSqlFile(row.id);
        message.success("已删除");
        await load();
      } catch (error) {
        message.error(errorText(error));
      }
    },
  });
}

async function importFiles() {
  const picked = await open({
    multiple: true,
    filters: [{ name: "SQL", extensions: ["sql"] }],
  });
  const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
  if (!paths.length) return;
  try {
    const result = await api.importSqlFiles(paths);
    if (result.errors.length) {
      message.warning(`导入 ${result.imported.length} 个，失败 ${result.errors.length} 个`);
    } else {
      message.success(`已导入 ${result.imported.length} 个文件`);
    }
    await load();
  } catch (error) {
    message.error(errorText(error));
  }
}

let timer = 0;
watch(search, () => {
  window.clearTimeout(timer);
  timer = window.setTimeout(() => void load(), 250);
});
watch([executionStatus, packageStatus, sortBy, () => app.selectedConnectionId], () => void load());
onMounted(() => void load());
</script>

<template>
  <div class="page">
    <div class="toolbar">
      <n-input v-model:value="search" class="grow" placeholder="搜索文件名或变更说明" clearable />
      <n-select v-model:value="executionStatus" :options="executionOptions" style="width: 150px" />
      <n-select v-model:value="packageStatus" :options="packageOptions" style="width: 140px" />
      <n-select v-model:value="sortBy" :options="sortOptions" style="width: 130px" />
      <n-button @click="importFiles">导入</n-button>
      <n-button @click="load">刷新</n-button>
    </div>
    <n-data-table
      flex-height
      style="flex: 1"
      :columns="columns"
      :data="files"
      :loading="loading"
      :bordered="false"
      :single-line="false"
    />
  </div>
</template>
