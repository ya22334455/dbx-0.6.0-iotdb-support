export interface MqMessageMeta {
  label: string;
  value: unknown;
  monospace?: boolean;
}

export interface MqMessageEntry {
  id: string;
  title: string;
  subtitle?: string;
  payload?: string | null;
  encoding?: string | null;
  timestamp?: string | number | null;
  meta: MqMessageMeta[];
  headers?: unknown;
  properties?: unknown;
  raw?: unknown;
}

export function displayValue(value: unknown): string {
  if (value === null || value === undefined || value === "") return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean" || typeof value === "bigint") return String(value);
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

export function formatTimestamp(value: string | number | null | undefined): string {
  if (value === null || value === undefined || value === "") return "";
  if (typeof value === "number") {
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? String(value) : date.toISOString();
  }
  return value;
}
