<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { NButton, NCheckbox, NInput, NModal, useDialog, useMessage } from "naive-ui";
import SqlEditor from "../components/SqlEditor.vue";
import ExecutionPanel from "../components/ExecutionPanel.vue";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import { useWorkspaceStore } from "../stores/workspace";
import type { ExecuteResponse } from "../types/ipc";

const app = useAppStore();
const workspace = useWorkspaceStore();
const route = useRoute();
const router = useRouter();
const message = useMessage();
const dialog = useDialog();
const confirmOpen = ref(false);
const acceptedRisk = ref(false);
const pending = ref<ExecuteResponse | null>(null);
let skipRoute = false;

const saveText = computed(() => {
  if (workspace.saving) return "保存中";
  if (workspace.dirty) return "未保存";
  if (workspace.fileId) return "已保存";
  return "未保存";
});

function askLeave(): Promise<boolean> {
  return new Promise((resolve) => {
    dialog.warning({
      title: "放弃未保存的修改？",
      content: "当前编辑器里的 SQL 还没有保存。",
      positiveText: "放弃",
      negativeText: "继续编辑",
      onPositiveClick: () => resolve(true),
      onNegativeClick: () => resolve(false),
      onClose: () => resolve(false),
    });
  });
}

async function openFile(id: string) {
  if (workspace.dirty && workspace.fileId !== id) {
    const leave = await askLeave();
    if (!leave) {
      skipRoute = true;
      await router.replace(workspace.fileId ? `/workspace/${workspace.fileId}` : "/workspace");
      return;
    }
  }
  workspace.loading = true;
  try {
    const detail = await api.getSqlFile(id, app.selectedConnectionId);
    workspace.applyDetail(detail);
  } catch (error) {
    message.error(errorText(error));
  } finally {
    workspace.loading = false;
  }
}

watch(
  () => route.params.id,
  (value) => {
    if (skipRoute) {
      skipRoute = false;
      return;
    }
    if (typeof value === "string" && value && value !== workspace.fileId) {
      void openFile(value);
    }
  },
  { immediate: true },
);

async function createNew() {
  if (workspace.dirty) {
    const leave = await askLeave();
    if (!leave) return;
  }
  workspace.reset();
  await router.push("/workspace");
}

async function save() {
  if (!workspace.content.trim()) {
    message.warning("SQL 内容为空");
    return;
  }
  workspace.saving = true;
  try {
    const file = await api.saveSqlFile({
      fileId: workspace.fileId,
      title: workspace.title,
      content: workspace.content,
    });
    workspace.markSaved(file);
    message.success("已保存");
    if (route.params.id !== file.id) {
      skipRoute = true;
      await router.replace(`/workspace/${file.id}`);
    }
  } catch (error) {
    message.error(errorText(error));
  } finally {
    workspace.saving = false;
  }
}

async function run(confirmed = false) {
  if (!app.selectedConnectionId) {
    message.warning("请先选择数据库连接");
    return;
  }
  if (!workspace.content.trim()) {
    message.warning("SQL 内容为空");
    return;
  }
  workspace.running = true;
  try {
    const response = await api.executeSql({
      connectionId: app.selectedConnectionId,
      sql: workspace.content,
      title: workspace.title,
      fileId: workspace.fileId,
      confirmed,
    });
    if (response.file) {
      workspace.markSaved(response.file);
      if (route.params.id !== response.file.id) {
        skipRoute = true;
        await router.replace(`/workspace/${response.file.id}`);
      }
    }
    if (response.needsConfirmation) {
      pending.value = response;
      acceptedRisk.value = false;
      confirmOpen.value = true;
      return;
    }
    workspace.result = response.result;
    if (response.result?.status === "success") {
      message.success("执行成功");
    } else {
      message.error(response.result?.errorMessage || response.message || "执行失败");
    }
  } catch (error) {
    message.error(errorText(error));
  } finally {
    workspace.running = false;
  }
}

async function confirmRun() {
  if ((pending.value?.risks.length ?? 0) > 0 && !acceptedRisk.value) {
    message.warning("请确认高风险语句");
    return;
  }
  confirmOpen.value = false;
  await run(true);
}
</script>

<template>
  <div class="workspace">
    <div class="editor-toolbar">
      <n-input v-model:value="workspace.title" class="title-input" placeholder="变更说明，例如 add_user_nickname" />
      <span class="meta">{{ workspace.filename || "尚未保存" }}</span>
      <span class="meta">{{ saveText }}</span>
      <span v-if="workspace.loading" class="meta">正在读取…</span>
      <div class="spacer"></div>
      <span class="meta">Ctrl+Enter 执行</span>
      <n-button @click="createNew">新建</n-button>
      <n-button :loading="workspace.saving" @click="save">保存</n-button>
      <n-button type="primary" :loading="workspace.running" @click="run(false)">执行</n-button>
    </div>
    <div class="editor-host">
      <SqlEditor
        :model-value="workspace.content"
        :theme="app.theme"
        @update:model-value="workspace.content = $event"
        @save="save"
        @run="run(false)"
      />
    </div>
    <ExecutionPanel :result="workspace.result" :running="workspace.running" />
    <n-modal v-model:show="confirmOpen" preset="card" title="确认执行 SQL" style="width: 640px">
      <div class="stack" v-if="pending">
        <p>
          目标数据库：{{ pending.target.connectionName }}（{{ pending.target.username }}@{{ pending.target.host }}:{{
            pending.target.port
          }}/{{ pending.target.databaseName }}）
        </p>
        <p class="hint">
          这些语句不会自动放在一个事务里。部分 DDL 执行后无法回滚。如果中途失败，失败点之前的语句已经生效。
        </p>
        <div v-if="pending.risks.length">
          <strong class="bad">高风险语句</strong>
          <p v-for="item in pending.risks" :key="`risk-${item.index}`">{{ item.message }}：{{ item.preview }}</p>
          <n-checkbox v-model:checked="acceptedRisk">我确认要在该数据库执行以上高风险语句</n-checkbox>
        </div>
        <div v-if="pending.warnings.length">
          <strong class="warn">警告</strong>
          <p v-for="item in pending.warnings" :key="`warn-${item.index}`">{{ item.message }}：{{ item.preview }}</p>
        </div>
        <div class="row">
          <n-button @click="confirmOpen = false">取消</n-button>
          <n-button type="primary" @click="confirmRun">执行</n-button>
        </div>
      </div>
    </n-modal>
  </div>
</template>
