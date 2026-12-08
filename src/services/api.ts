import { invoke } from "@tauri-apps/api/core";
import type {
  Connection,
  ConnectionInput,
  DeploymentPackage,
  ExecuteResponse,
  HistoryRecord,
  ImportResult,
  Settings,
  SqlFile,
  SqlFileDetail,
} from "../types/ipc";

export function errorText(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error && error.message) {
    return error.message;
  }
  return "操作失败";
}

export const api = {
  listConnections: () => invoke<Connection[]>("list_connections"),
  createConnection: (request: ConnectionInput) =>
    invoke<Connection>("create_connection", { request }),
  updateConnection: (request: ConnectionInput) =>
    invoke<Connection>("update_connection", { request }),
  deleteConnection: (id: string) => invoke<void>("delete_connection", { id }),
  testConnection: (request: ConnectionInput) =>
    invoke<string>("test_connection", { request }),
  listSqlFiles: (request: {
    connectionId?: string | null;
    search?: string | null;
    executionStatus?: string | null;
    packageStatus?: string | null;
    sortBy?: string | null;
    sortDir?: string | null;
  }) => invoke<SqlFile[]>("list_sql_files", { request }),
  getSqlFile: (id: string, connectionId?: string | null) =>
    invoke<SqlFileDetail>("get_sql_file", { id, connectionId }),
  saveSqlFile: (request: { fileId?: string | null; title: string; content: string }) =>
    invoke<SqlFile>("save_sql_file", { request }),
  deleteSqlFile: (id: string) => invoke<void>("delete_sql_file", { id }),
  importSqlFiles: (paths: string[]) =>
    invoke<ImportResult>("import_sql_files", { request: { paths } }),
  executeSql: (request: {
    connectionId: string;
    sql: string;
    title: string;
    fileId?: string | null;
    confirmed: boolean;
  }) => invoke<ExecuteResponse>("execute_sql", { request }),
  listHistory: (request: {
    sqlFileId?: string | null;
    connectionId?: string | null;
    search?: string | null;
    limit?: number | null;
  }) => invoke<HistoryRecord[]>("list_history", { request }),
  listPackages: () => invoke<DeploymentPackage[]>("list_packages"),
  getPackage: (id: string) => invoke<DeploymentPackage>("get_package", { id }),
  createPackage: (request: { packageName: string; sqlFileIds: string[]; outputPath: string }) =>
    invoke<DeploymentPackage>("create_package", { request }),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (request: { author: string; theme: string }) =>
    invoke<Settings>("update_settings", { request }),
  backupData: (outputPath: string) => invoke<string>("backup_data", { request: { outputPath } }),
  restoreData: (zipPath: string) => invoke<string>("restore_data", { request: { zipPath } }),
  openPath: (path: string) => invoke<void>("open_path", { request: { path } }),
};
