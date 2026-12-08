<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import * as monaco from "monaco-editor/editor/editor.api.js";
import editorWorker from "monaco-editor/editor/editor.worker.js?worker";
import "monaco-editor/languages/definitions/mysql/register.js";
import "monaco-editor/min/vs/editor/editor.main.css";

window.MonacoEnvironment = {
  getWorker() {
    return new editorWorker();
  },
};

const props = defineProps<{
  modelValue: string;
  theme: "dark" | "light";
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
  save: [];
  run: [];
}>();

const host = ref<HTMLElement | null>(null);
let editor: monaco.editor.IStandaloneCodeEditor | null = null;
let applying = false;

onMounted(() => {
  if (!host.value) {
    return;
  }
  editor = monaco.editor.create(host.value, {
    value: props.modelValue,
    language: "mysql",
    theme: props.theme === "light" ? "vs" : "vs-dark",
    automaticLayout: true,
    minimap: { enabled: false },
    fontSize: 13,
    fontFamily: "Consolas, 'Sarasa Mono SC', monospace",
    tabSize: 2,
    insertSpaces: true,
    folding: true,
    autoIndent: "full",
    formatOnPaste: true,
    scrollBeyondLastLine: false,
    wordWrap: "on",
    padding: { top: 12, bottom: 12 },
    renderLineHighlight: "line",
    smoothScrolling: false,
    cursorBlinking: "solid",
    overviewRulerLanes: 0,
    hideCursorInOverviewRuler: true,
    scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10 },
  });
  editor.onDidChangeModelContent(() => {
    if (!editor || applying) {
      return;
    }
    emit("update:modelValue", editor.getValue());
  });
  editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => emit("run"));
  editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => emit("save"));
});

watch(
  () => props.modelValue,
  (value) => {
    if (!editor || editor.getValue() === value) {
      return;
    }
    applying = true;
    editor.setValue(value);
    applying = false;
  },
);

watch(
  () => props.theme,
  (theme) => {
    monaco.editor.setTheme(theme === "light" ? "vs" : "vs-dark");
  },
);

onBeforeUnmount(() => {
  editor?.dispose();
  editor = null;
});
</script>

<template>
  <div ref="host" class="sql-editor"></div>
</template>
