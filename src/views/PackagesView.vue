<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { save } from "@tauri-apps/plugin-dialog";
import { NButton, NCheckbox, NInput, NSelect, useMessage } from "naive-ui";
import StatusTag from "../components/StatusTag.vue";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import type { DeploymentPackage, SqlFile } from "../types/ipc";
import { formatTime, joinPath, stampForFile } from "../utils/format";

const app = useAppStore();
const message = useMessage();
const files = ref<SqlFile[]>([]);
const packages = ref<DeploymentPackage[]>([]);
const selected = ref<SqlFile[]>([]);
const search = ref("");
const executionStatus = ref<string | null>(null);
const packageStatus = ref<string | null>(null);
const packageName = ref("");
const loading = ref(false);
const creating = ref(false);
const dragIndex = ref<number | null>(null);
const openedId = ref<string | null>(null);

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

const opened = computed(() => packages.value.find((item) => item.id === openedId.value) ?? null);

function selectedIds() {
  return new Set(selected.value.map((item) => item.id));
}

function toggle(file: SqlFile, checked: boolean) {
  if (checked) {
    if (!selectedIds().has(file.id)) selected.value.push(file);
  } else {
    selected.value = selected.value.filter((item) => item.id !== file.id);
  }
}

function toggleAll(checked: boolean) {
  if (checked) {
    const ids = selectedIds();
    for (const file of files.value) {
      if (!ids.has(file.id)) selected.value.push(file);
    }
  } else {
    const visible = new Set(files.value.map((item) => item.id));
    selected.value = selected.value.filter((item) => !visible.has(item.id));
  }
}

function onDrop(index: number) {
  if (dragIndex.value === null || dragIndex.value === index) return;
  const next = [...selected.value];
  const [moved] = next.splice(dragIndex.value, 1);
  next.splice(index, 0, moved);
  selected.value = next;
  dragIndex.value = null;
}

async function load() {
  loading.value = true;
  try {
    const [fileRows, packageRows] = await Promise.all([
      api.listSqlFiles({
        connectionId: app.selectedConnectionId,
        search: search.value,
        executionStatus: executionStatus.value,
        packageStatus: packageStatus.value,
        sortBy: "created_at",
        sortDir: "desc",
      }),
      api.listPackages(),
    ]);
    files.value = fileRows;
    packages.value = packageRows;
    const byId = new Map(fileRows.map((item) => [item.id, item]));
    selected.value = selected.value.map((item) => byId.get(item.id) ?? item);
  } catch (error) {
    message.error(errorText(error));
  } finally {
    loading.value = false;
  }
}

async function generate() {
  if (!selected.value.length) {
    message.warning("请选择 SQL 文件");
    return;
  }
  const name = packageName.value.trim() || `deploy_${stampForFile()}`;
  const base = app.settings?.dataDir ? joinPath(joinPath(app.settings.dataDir, "exports"), `${name}.sql`) : `${name}.sql`;
  const outputPath = await save({
    defaultPath: base,
    filters: [{ name: "SQL", extensions: ["sql"] }],
  });
  if (!outputPath) return;
  creating.value = true;
  try {
    const created = await api.createPackage({
      packageName: name,
      sqlFileIds: selected.value.map((item) => item.id),
      outputPath,
    });
    message.success(`已生成 ${created.filePath}`);
    openedId.value = created.id;
    await load();
  } catch (error) {
    message.error(errorText(error));
  } finally {
    creating.value = false;
  }
}

watch([search, executionStatus, packageStatus, () => app.selectedConnectionId], () => void load());
onMounted(() => void load());
</script>

<template>
  <div class="page">
    <div class="toolbar">
      <n-input v-model:value="search" class="grow" placeholder="搜索文件" clearable />
      <n-select v-model:value="executionStatus" :options="executionOptions" style="width: 150px" />
      <n-select v-model:value="packageStatus" :options="packageOptions" style="width: 140px" />
      <span class="meta">共 {{ files.length }} 个，已选 {{ selected.length }} 个</span>
      <n-button :loading="loading" @click="load">刷新</n-button>
    </div>
    <div class="split">
      <section class="card">
        <div class="card-head">
          <strong>SQL 文件</strong>
          <n-checkbox
            :checked="files.length > 0 && files.every((file) => selectedIds().has(file.id))"
            @update:checked="toggleAll"
          >
            全选当前列表
          </n-checkbox>
        </div>
        <div class="card-body">
          <p v-if="!files.length" class="hint">没有匹配的 SQL 文件。</p>
          <label v-for="file in files" :key="file.id" class="order-item">
            <n-checkbox :checked="selectedIds().has(file.id)" @update:checked="(value) => toggle(file, value)" />
            <div class="grow">
              <strong>{{ file.filename }}</strong>
              <span class="meta">{{ file.title }} · {{ file.author }} · {{ formatTime(file.createdAt) }}</span>
            </div>
            <StatusTag kind="execution" :value="file.executionStatus" />
            <StatusTag kind="package" :value="file.packageStatus" :stale="file.packageStale" />
          </label>
        </div>
      </section>
      <section class="card">
        <div class="card-head"><strong>执行顺序</strong></div>
        <div class="card-body">
          <p v-if="!selected.length" class="hint">勾选文件后，可以拖拽调整顺序。生成结果会严格按这个顺序合并。</p>
          <div
            v-for="(file, index) in selected"
            :key="file.id"
            class="order-item"
            draggable="true"
            @dragstart="dragIndex = index"
            @dragover.prevent
            @drop="onDrop(index)"
          >
            <span class="meta">{{ index + 1 }}</span>
            <div class="grow">
              <strong>{{ file.filename }}</strong>
              <span class="meta">{{ file.title }} · {{ file.author }}</span>
            </div>
            <n-button size="tiny" quaternary @click="selected.splice(index, 1)">移除</n-button>
          </div>
          <div class="stack" style="margin-top: 12px">
            <n-input v-model:value="packageName" placeholder="部署包名称，可留空自动生成" />
            <n-button type="primary" :loading="creating" @click="generate">生成部署包</n-button>
          </div>
        </div>
      </section>
    </div>
    <section class="card" style="max-height: 220px">
      <div class="card-head"><strong>部署包历史</strong></div>
      <div class="card-body">
        <p v-if="!packages.length" class="hint">还没有部署包。</p>
        <button
          v-for="item in packages"
          :key="item.id"
          class="order-item"
          type="button"
          @click="openedId = item.id"
        >
          <div class="grow">
            <strong>{{ item.packageName }}</strong>
            <span class="meta">{{ formatTime(item.createdAt) }} · {{ item.filePath }}</span>
          </div>
          <span :class="item.stale ? 'warn' : 'ok'">{{ item.stale ? "内容已过期" : "与源文件一致" }}</span>
        </button>
        <div v-if="opened" class="hint">
          <div v-for="item in opened.items" :key="item.id">
            {{ item.sortOrder }}. {{ item.filename }} · {{ item.author }}
            <span v-if="item.missing" class="bad">文件已删除</span>
            <span v-else-if="item.stale" class="warn">哈希不一致</span>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>
