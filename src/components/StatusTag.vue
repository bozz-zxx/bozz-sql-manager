<script setup lang="ts">
import { NTag } from "naive-ui";
import { executionLabel, packageLabel, statusType } from "../utils/format";

const props = defineProps<{
  kind: "execution" | "package";
  value: string;
  stale?: boolean;
}>();

const label = () => (props.kind === "execution" ? executionLabel(props.value) : packageLabel(props.value));
</script>

<template>
  <span class="row">
    <n-tag size="small" :bordered="false" :type="statusType(value)">{{ label() }}</n-tag>
    <span v-if="stale" class="warn">内容已变化</span>
  </span>
</template>
