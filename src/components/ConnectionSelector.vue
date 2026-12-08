<script setup lang="ts">
import { computed } from "vue";
import { NSelect } from "naive-ui";
import { useAppStore } from "../stores/app";

const app = useAppStore();
const options = computed(() =>
  app.connections.map((item) => ({
    label: `${item.name} · ${item.databaseName}`,
    value: item.id,
  })),
);

function change(value: string | null) {
  app.selectConnection(value);
}
</script>

<template>
  <n-select
    :value="app.selectedConnectionId"
    :options="options"
    placeholder="选择数据库连接"
    clearable
    style="width: 280px"
    @update:value="change"
  />
</template>
