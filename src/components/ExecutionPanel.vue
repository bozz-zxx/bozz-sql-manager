<script setup lang="ts">
import { ref } from "vue";
import type { ExecutionResult } from "../types/ipc";
import { executionLabel } from "../utils/format";

defineProps<{
  result: ExecutionResult | null;
  running: boolean;
}>();

const collapsed = ref(false);
const openIndex = ref(0);
</script>

<template>
  <section class="result-panel" :class="{ collapsed }">
    <div class="panel-bar">
      <button class="conn-item" type="button" @click="collapsed = !collapsed">
        {{ collapsed ? "展开结果" : "收起结果" }}
      </button>
      <template v-if="result">
        <strong :class="result.status === 'success' ? 'ok' : 'bad'">
          {{ executionLabel(result.status) }}
        </strong>
        <span class="meta">耗时 {{ result.durationMs }} ms</span>
        <span class="meta">
          影响行数 {{ result.affectedRows ?? "—" }}
        </span>
        <span class="meta">语句 {{ result.statementsTotal }}</span>
        <span v-if="result.statementIndex" class="bad">失败于第 {{ result.statementIndex }} 条</span>
      </template>
      <span v-else-if="running" class="meta">正在执行…</span>
      <span v-else class="meta">执行结果会显示在这里</span>
    </div>
    <div v-if="!collapsed" class="panel-body">
      <p v-if="result?.errorMessage" class="bad">{{ result.errorMessage }}</p>
      <article
        v-for="(statement, index) in result?.statements ?? []"
        :key="statement.index"
        class="stmt"
      >
        <div class="stmt-head" @click="openIndex = index">
          <strong :class="statement.status === 'success' ? 'ok' : statement.status === 'failed' ? 'bad' : 'meta'">
            {{ statement.index }}. {{ executionLabel(statement.status) }}
          </strong>
          <span class="meta">{{ statement.durationMs }} ms</span>
          <span class="meta">{{ statement.message }}</span>
          <span class="stmt-preview">{{ statement.preview }}</span>
        </div>
        <div v-if="openIndex === index" class="stmt-body">
          <p v-if="statement.error" class="bad">{{ statement.error }}</p>
          <p v-if="statement.truncated" class="warn">结果已截断，仅显示前 100 行。</p>
          <div v-if="statement.columns.length" style="overflow: auto; max-height: 140px">
            <table class="result-grid">
              <thead>
                <tr>
                  <th v-for="column in statement.columns" :key="column">{{ column }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(row, rowIndex) in statement.rows" :key="rowIndex">
                  <td v-for="(cell, cellIndex) in row" :key="cellIndex">{{ cell }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </article>
    </div>
  </section>
</template>
