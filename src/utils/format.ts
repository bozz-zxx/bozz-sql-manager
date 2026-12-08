export function formatTime(value: string | null | undefined): string {
  if (!value) {
    return "—";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function executionLabel(status: string): string {
  switch (status) {
    case "success":
      return "执行成功";
    case "failed":
      return "执行失败";
    case "content_changed":
      return "内容已修改";
    case "no_connection":
      return "未选择连接";
    case "skipped":
      return "未执行";
    default:
      return "未执行";
  }
}

export function packageLabel(status: string): string {
  return status === "packed" ? "已打包" : "未打包";
}

export function statusType(status: string): "success" | "error" | "warning" | "info" | "default" {
  switch (status) {
    case "success":
      return "success";
    case "failed":
      return "error";
    case "content_changed":
      return "warning";
    case "packed":
      return "info";
    default:
      return "default";
  }
}

export function joinPath(dir: string, name: string): string {
  const separator = dir.includes("\\") ? "\\" : "/";
  return `${dir.replace(/[\\/]+$/, "")}${separator}${name}`;
}

export function stampForFile(): string {
  const now = new Date();
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}_${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
}
