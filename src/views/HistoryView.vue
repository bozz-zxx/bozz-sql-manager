<script setup lang="ts">
import { h, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { NButton, NDataTable, NInput, useMessage } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import StatusTag from "../components/StatusTag.vue";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import type { HistoryRecord } from "../types/ipc";
import { formatTime } from "../utils/format";

const app = useAppStore();
const route = useRoute();
const message = useMessage();
const records = ref<HistoryRecord[]>([]);
const loading = ref(false);
const search = ref("");
const fileId = ref<string | null>(typeof route.query.fileId === "string" ? route.query.fileId : null);
const opened = ref<string | null>(null);

const columns: DataTableColumns<HistoryRecord> = [
  { title: "开始时间", key: "startedAt", width: 170, render: (row) => formatTime(row.startedAt) },
  { title: "SQL 文件", key: "sqlFilename", ellipsis: { tooltip: true } },
  { title: "连接", key: "connectionName", width: 140 },
  {
    title: "状态",
    key: "executionStatus",
    width: 120,
    render: (row) => h(StatusTag, { kind: "execution", value: row.executionStatus }),
  },
  { title: "耗时", key: "durationMs", width: 90, render: (row) => `${row.durationMs} ms` },
  { title: "影响行数", key: "affectedRows", width: 100, render: (row) => row.affectedRows ?? "—" },
  { title: "错误", key: "errorMessage", ellipsis: { tooltip: true }, render: (row) => row.errorMessage ?? "" },
  {
    title: "",
    key: "detail",
    width: 80,
    render: (row) =>
      h(NButton, { size: "small", quaternary: true, onClick: () => (opened.value = opened.value === row.id ? null : row.id) }, {
        default: () => (opened.value === row.id ? "收起" : "详情"),
      }),
  },
];

async function load() {
  loading.value = true;
  try {
    records.value = await api.listHistory({
      sqlFileId: fileId.value,
      connectionId: null,
      search: search.value,
      limit: 200,
    });
  } catch (error) {
    message.error(errorText(error));
  } finally {
    loading.value = false;
  }
}

watch(search, () => void load());
watch(
  () => route.query.fileId,
  (value) => {
    fileId.value = typeof value === "string" ? value : null;
    void load();
  },
);
onMounted(() => void load());
</script>

<template>
  <div class="page">
    <div class="toolbar">
      <n-input v-model:value="search" class="grow" placeholder="搜索文件名" clearable />
      <n-button v-if="fileId" @click="fileId = null">查看全部历史</n-button>
      <n-button @click="load">刷新</n-button>
      <span class="meta">当前连接：{{ app.selectedConnection?.name ?? "未选择" }}</span>
    </div>
    <n-data-table
      flex-height
      style="flex: 1"
      :columns="columns"
      :data="records"
      :loading="loading"
      :bordered="false"
    />
    <section v-if="records.find((item) => item.id === opened)" class="card" style="max-height: 220px">
      <div class="card-body">
        <div v-for="statement in records.find((item) => item.id === opened)?.statements ?? []" :key="statement.index">
          <span :class="statement.status === 'failed' ? 'bad' : 'meta'">
            {{ statement.index }}. {{ statement.message }}
          </span>
          <span class="meta"> {{ statement.preview }}</span>
          <div v-if="statement.error" class="bad">{{ statement.error }}</div>
        </div>
      </div>
    </section>
  </div>
</template>
