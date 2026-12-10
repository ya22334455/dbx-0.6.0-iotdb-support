import type { DatabaseType } from "@/types/database";
import { COMPONENT_TYPES, MESSAGE_MIDDLEWARE_TYPES } from "@/lib/databaseCapabilitySets";

/** Stable sidebar buckets for connection type classification. */
export type ConnectionCategoryId = "database" | "middleware" | "remote" | "component";

export const CONNECTION_CATEGORY_ORDER: readonly ConnectionCategoryId[] = [
  "database",
  "middleware",
  "remote",
  "component",
] as const;

export const CONNECTION_CATEGORY_LABELS: Record<ConnectionCategoryId, { zh: string; en: string }> = {
  database: { zh: "数据库", en: "Databases" },
  middleware: { zh: "消息中间件", en: "Message Middleware" },
  remote: { zh: "SSH / 文件", en: "SSH / Files" },
  component: { zh: "配置中心", en: "Config Services" },
};

export function systemCategoryGroupId(category: ConnectionCategoryId): string {
  return `cat:${category}`;
}

export function isSystemCategoryGroupId(groupId: string): boolean {
  return groupId.startsWith("cat:");
}

export function connectionCategoryId(dbType: DatabaseType | string | undefined | null): ConnectionCategoryId {
  const type = String(dbType || "").toLowerCase() as DatabaseType;
  if (MESSAGE_MIDDLEWARE_TYPES.has(type)) return "middleware";
  if (type === "ssh" || type === "ftp") return "remote";
  if (COMPONENT_TYPES.has(type)) return "component";
  return "database";
}

export function connectionCategoryLabel(category: ConnectionCategoryId, locale = "zh"): string {
  const labels = CONNECTION_CATEGORY_LABELS[category];
  return locale.toLowerCase().startsWith("zh") ? labels.zh : labels.en;
}
