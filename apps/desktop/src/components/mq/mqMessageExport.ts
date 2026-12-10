import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { displayValue, formatTimestamp } from "@/components/mq/mqMessage";
import { isTauriRuntime } from "@/lib/tauriRuntime";

export type MqMessageExportFormat = "json" | "jsonl" | "csv" | "payload-jsonl";

export interface MqMessageExportResult {
  kind: "saved" | "browser-download" | "cancelled";
  fileName: string;
  path?: string;
}

interface MqMessageExportRecord {
  index: number;
  title: string;
  subtitle: string | null;
  timestamp: string | null;
  encoding: string | null;
  payload: string;
  meta: Array<{
    label: string;
    value: unknown;
  }>;
  headers: unknown;
  properties: unknown;
  raw: unknown;
}

const FORMAT_EXTENSIONS: Record<MqMessageExportFormat, string> = {
  json: "json",
  jsonl: "jsonl",
  csv: "csv",
  "payload-jsonl": "jsonl",
};

const FORMAT_MIME_TYPES: Record<MqMessageExportFormat, string> = {
  json: "application/json;charset=utf-8",
  jsonl: "application/x-ndjson;charset=utf-8",
  csv: "text/csv;charset=utf-8",
  "payload-jsonl": "application/x-ndjson;charset=utf-8",
};

function timestampForFileName(): string {
  return new Date()
    .toISOString()
    .replace(/[-:]/g, "")
    .replace(/\.\d{3}Z$/, "Z");
}

function toExportRecord(message: MqMessageEntry, index: number): MqMessageExportRecord {
  return {
    index: index + 1,
    title: message.title,
    subtitle: message.subtitle ?? null,
    timestamp: formatTimestamp(message.timestamp) || null,
    encoding: message.encoding ?? null,
    payload: message.payload ?? "",
    meta: message.meta.map((item) => ({
      label: item.label,
      value: item.value ?? null,
    })),
    headers: message.headers ?? null,
    properties: message.properties ?? null,
    raw: message.raw ?? null,
  };
}

function stringifyUnknown(value: unknown): string {
  if (value === null || value === undefined || value === "") return "";
  if (typeof value === "string") return value;
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

function csvCell(value: unknown): string {
  const text = stringifyUnknown(value);
  if (!/[",\r\n]/.test(text)) return text;
  return `"${text.replace(/"/g, '""')}"`;
}

function recordsToCsv(records: MqMessageExportRecord[]): string {
  const headers = [
    "index",
    "title",
    "subtitle",
    "timestamp",
    "encoding",
    "payload",
    "meta",
    "headers",
    "properties",
    "raw",
  ];
  const rows = records.map((record) =>
    [
      record.index,
      record.title,
      record.subtitle,
      record.timestamp,
      record.encoding,
      record.payload,
      record.meta.map((item) => `${item.label}=${displayValue(item.value)}`).join("; "),
      record.headers,
      record.properties,
      record.raw,
    ]
      .map(csvCell)
      .join(","),
  );
  return `\uFEFF${[headers.join(","), ...rows].join("\r\n")}`;
}

function payloadToJsonlLine(message: MqMessageEntry): string {
  const payload = message.payload ?? "";
  const trimmed = payload.trim();
  if (!trimmed) return JSON.stringify("");
  try {
    return JSON.stringify(JSON.parse(trimmed));
  } catch {
    return JSON.stringify(payload);
  }
}

function buildExportContent(messages: MqMessageEntry[], format: MqMessageExportFormat): string {
  if (format === "payload-jsonl") return messages.map(payloadToJsonlLine).join("\n");
  const records = messages.map(toExportRecord);
  if (format === "jsonl") return records.map((record) => JSON.stringify(record)).join("\n");
  if (format === "csv") return recordsToCsv(records);
  return JSON.stringify(records, null, 2);
}

function exportFileBaseName(format: MqMessageExportFormat): string {
  return format === "payload-jsonl" ? "dbx-mq-payloads" : "dbx-mq-messages";
}

function browserDownload(content: string, fileName: string, mimeType: string): MqMessageExportResult {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
  return { kind: "browser-download", fileName };
}

export async function exportMqMessages(
  messages: MqMessageEntry[],
  format: MqMessageExportFormat,
): Promise<MqMessageExportResult> {
  const extension = FORMAT_EXTENSIONS[format];
  const fileName = `${exportFileBaseName(format)}-${timestampForFileName()}.${extension}`;
  const content = buildExportContent(messages, format);
  const mimeType = FORMAT_MIME_TYPES[format];

  if (!isTauriRuntime()) {
    return browserDownload(content, fileName, mimeType);
  }

  const [{ save }, { writeTextFile }] = await Promise.all([
    import("@tauri-apps/plugin-dialog"),
    import("@tauri-apps/plugin-fs"),
  ]);
  const path = await save({
    defaultPath: fileName,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
  if (!path) return { kind: "cancelled", fileName };
  await writeTextFile(path, content);
  return { kind: "saved", fileName, path };
}
