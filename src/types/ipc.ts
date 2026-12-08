export interface Connection {
  id: string;
  name: string;
  dbType: string;
  host: string;
  port: number;
  username: string;
  databaseName: string;
  createdAt: string;
  updatedAt: string;
  hasPassword: boolean;
}

export interface ConnectionInput {
  id?: string | null;
  name: string;
  host: string;
  port: number;
  username: string;
  password: string;
  databaseName: string;
}

export interface SqlFile {
  id: string;
  filename: string;
  title: string;
  author: string;
  filePath: string;
  contentHash: string;
  createdAt: string;
  updatedAt: string;
  lastExecutedAt: string | null;
  executionStatus: string;
  packageStatus: string;
  packageStale: boolean;
}

export interface SqlFileDetail {
  file: SqlFile;
  content: string;
}

export interface StatementResult {
  index: number;
  status: string;
  preview: string;
  durationMs: number;
  affectedRows: number | null;
  rowsReturned: number | null;
  message: string;
  error: string | null;
  columns: string[];
  rows: string[][];
  truncated: boolean;
}

export interface ExecutionResult {
  id: string;
  status: string;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  affectedRows: number | null;
  errorMessage: string | null;
  statementIndex: number | null;
  statementsTotal: number;
  statements: StatementResult[];
}

export interface SafetyFinding {
  index: number;
  level: string;
  message: string;
  preview: string;
}

export interface TargetInfo {
  connectionId: string;
  connectionName: string;
  host: string;
  port: number;
  databaseName: string;
  username: string;
}

export interface ExecuteResponse {
  executed: boolean;
  needsConfirmation: boolean;
  message: string | null;
  target: TargetInfo;
  risks: SafetyFinding[];
  warnings: SafetyFinding[];
  file: SqlFile | null;
  result: ExecutionResult | null;
}

export interface HistoryRecord {
  id: string;
  sqlFileId: string | null;
  sqlFilename: string;
  connectionId: string | null;
  connectionName: string;
  executionStatus: string;
  contentHash: string;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  affectedRows: number | null;
  errorMessage: string | null;
  statementIndex: number | null;
  statementsTotal: number;
  statements: StatementResult[];
}

export interface PackageItem {
  id: string;
  sqlFileId: string | null;
  sortOrder: number;
  contentHash: string;
  filename: string;
  title: string;
  author: string;
  stale: boolean;
  missing: boolean;
}

export interface DeploymentPackage {
  id: string;
  packageName: string;
  filePath: string;
  packageHash: string;
  status: string;
  createdAt: string;
  stale: boolean;
  items: PackageItem[];
}

export interface Settings {
  author: string;
  theme: "dark" | "light";
  dataDir: string;
  credentialBackend: string;
  credentialNote: string;
}

export interface ImportResult {
  imported: SqlFile[];
  errors: string[];
}
