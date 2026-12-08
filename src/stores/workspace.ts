import { defineStore } from "pinia";
import type { ExecutionResult, SqlFile, SqlFileDetail } from "../types/ipc";

export const useWorkspaceStore = defineStore("workspace", {
  state: () => ({
    fileId: null as string | null,
    title: "",
    filename: "",
    content: "",
    savedContent: "",
    savedTitle: "",
    result: null as ExecutionResult | null,
    loading: false,
    running: false,
    saving: false,
  }),
  getters: {
    dirty(state): boolean {
      return state.content !== state.savedContent || state.title !== state.savedTitle;
    },
  },
  actions: {
    reset() {
      this.fileId = null;
      this.title = "";
      this.filename = "";
      this.content = "";
      this.savedContent = "";
      this.savedTitle = "";
      this.result = null;
    },
    applyDetail(detail: SqlFileDetail) {
      this.fileId = detail.file.id;
      this.title = detail.file.title;
      this.filename = detail.file.filename;
      this.content = detail.content;
      this.savedContent = detail.content;
      this.savedTitle = detail.file.title;
    },
    markSaved(file: SqlFile) {
      this.fileId = file.id;
      this.title = file.title;
      this.filename = file.filename;
      this.savedContent = this.content;
      this.savedTitle = file.title;
    },
  },
});
