import type { DatabaseType } from "@/types/database";
import * as api from "@/lib/api";

export type ExportCellValue = string | number | boolean | null;

export function formatCsv(columns: string[], rows: ExportCellValue[][]): string {
  const header = formatCsvRow(columns);
  const body = formatCsvRows(rows);
  return body ? `${header}\n${body}` : header;
}

export function formatCsvRow(values: Array<string | number | boolean | null | undefined>): string {
  const esc = (v: string) => `"${v.replace(/"/g, '""')}"`;
  return values.map((value) => esc(value == null ? "" : String(value))).join(",");
}

export function formatCsvRows(rows: ExportCellValue[][]): string {
  return rows.map((row) => formatCsvRow(row)).join("\n");
}

export interface FormatSqlInsertOptions {
  databaseType?: DatabaseType;
  schema?: string;
  tableName?: string;
  qualifiedTableName?: string;
  columns: string[];
  columnTypes?: Array<string | null | undefined>;
  rows: ExportCellValue[][];
}

export function formatSqlInsert(options: FormatSqlInsertOptions): Promise<string> {
  return api.buildExportSqlInsert({
    ...options,
    batchSize: 1,
  });
}

function escapeHtml(value: string): string {
  return value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

export function formatHtml(columns: string[], rows: ExportCellValue[][], options?: { title?: string }): string {
  const head = columns.map((column) => `<th>${escapeHtml(column)}</th>`).join("");
  const body = rows
    .map(
      (row) =>
        `<tr>${columns.map((_, index) => `<td>${escapeHtml(row[index] == null ? "" : String(row[index]))}</td>`).join("")}</tr>`,
    )
    .join("\n");
  const title = options?.title ? `<title>${escapeHtml(options.title)}</title>` : "";
  return `<!DOCTYPE html><html><head><meta charset="utf-8">${title}</head><body><table>\n<thead><tr>${head}</tr></thead>\n<tbody>\n${body}\n</tbody></table></body></html>\n`;
}
