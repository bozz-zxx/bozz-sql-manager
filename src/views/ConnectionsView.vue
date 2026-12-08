<script setup lang="ts">
import { reactive, ref } from "vue";
import { NButton, NInput, NInputNumber, useDialog, useMessage } from "naive-ui";
import { api, errorText } from "../services/api";
import { useAppStore } from "../stores/app";
import type { Connection } from "../types/ipc";

const app = useAppStore();
const message = useMessage();
const dialog = useDialog();
const saving = ref(false);
const testing = ref(false);
const testMessage = ref("");
const editingId = ref<string | null>(null);
const form = reactive({
  name: "",
  host: "127.0.0.1",
  port: 3306,
  username: "root",
  password: "",
  databaseName: "",
});

function reset() {
  editingId.value = null;
  form.name = "";
  form.host = "127.0.0.1";
  form.port = 3306;
  form.username = "root";
  form.password = "";
  form.databaseName = "";
  testMessage.value = "";
}

function edit(item: Connection) {
  editingId.value = item.id;
  form.name = item.name;
  form.host = item.host;
  form.port = item.port;
  form.username = item.username;
  form.password = "";
  form.databaseName = item.databaseName;
  testMessage.value = "";
}

function payload() {
  return {
    id: editingId.value,
    name: form.name,
    host: form.host,
    port: form.port,
    username: form.username,
    password: form.password,
    databaseName: form.databaseName,
  };
}

async function test() {
  testing.value = true;
  testMessage.value = "";
  try {
    testMessage.value = await api.testConnection(payload());
    message.success("连接成功");
  } catch (error) {
    testMessage.value = errorText(error);
    message.error(testMessage.value);
  } finally {
    testing.value = false;
  }
}

async function save() {
  saving.value = true;
  try {
    const saved = editingId.value ? await api.updateConnection(payload()) : await api.createConnection(payload());
    message.success("已保存");
    await app.reloadConnections();
    app.selectConnection(saved.id);
    edit(saved);
  } catch (error) {
    message.error(errorText(error));
  } finally {
    saving.value = false;
  }
}

function remove(item: Connection) {
  dialog.warning({
    title: "删除数据库连接",
    content: `确定删除“${item.name}”？已保存的密码会一并删除，执行历史会保留连接名称。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await api.deleteConnection(item.id);
        if (editingId.value === item.id) reset();
        await app.reloadConnections();
        message.success("已删除");
      } catch (error) {
        message.error(errorText(error));
      }
    },
  });
}
</script>

<template>
  <div class="page">
    <div class="connection-layout">
      <section class="card">
        <div class="card-head">
          <strong>已保存的连接</strong>
          <n-button size="small" @click="reset">新建</n-button>
        </div>
        <div class="card-body stack">
          <p v-if="!app.connections.length" class="hint">还没有数据库连接。</p>
          <button
            v-for="item in app.connections"
            :key="item.id"
            type="button"
            class="conn-item"
            :class="{ active: editingId === item.id }"
            @click="edit(item)"
          >
            <strong>{{ item.name }}</strong>
            <div class="meta">{{ item.username }}@{{ item.host }}:{{ item.port }}/{{ item.databaseName }}</div>
          </button>
        </div>
      </section>
      <section class="card">
        <div class="card-head">
          <strong>{{ editingId ? "编辑连接" : "新建 MySQL 连接" }}</strong>
        </div>
        <div class="card-body">
          <div class="form-grid">
            <label>连接名称</label>
            <n-input v-model:value="form.name" placeholder="例如 本地开发库" />
            <label>主机地址</label>
            <n-input v-model:value="form.host" />
            <label>端口</label>
            <n-input-number v-model:value="form.port" :min="1" :max="65535" style="width: 160px" />
            <label>用户名</label>
            <n-input v-model:value="form.username" />
            <label>密码</label>
            <n-input
              v-model:value="form.password"
              type="password"
              show-password-on="click"
              :placeholder="editingId ? '留空则不修改密码' : '密码不会写入 SQLite'"
            />
            <label>数据库</label>
            <n-input v-model:value="form.databaseName" />
          </div>
          <p class="hint" style="margin-top: 12px">第一版只支持 MySQL。密码优先写入操作系统凭据库。</p>
          <p v-if="testMessage" class="hint">{{ testMessage }}</p>
          <div class="row" style="margin-top: 12px">
            <n-button :loading="testing" @click="test">测试连接</n-button>
            <n-button type="primary" :loading="saving" @click="save">保存</n-button>
            <n-button v-if="editingId" type="error" quaternary @click="remove(app.connections.find((item) => item.id === editingId)!)">
              删除
            </n-button>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
