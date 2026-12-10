import type { DatabaseType } from "@/types/database";
import { displayCellValue, type CellValue } from "@/lib/cellValue";
import { formatCsvRow, formatCsvRows, formatSqlInsert, type ExportCellValue } from "@/lib/exportFormats";
import { isTauriRuntime } from "@/lib/tauriRuntime";

export type QueryPageExportFormat = "csv" | "json" | "markdown" | "sql";

export interface QueryPageExportWriterOptions {
  filePath: string;
  format: QueryPageExportFormat;
  databaseType?: DatabaseType;
  schema?: string;
  tableName?: string;
  columnTypes?: Array<string | undefined>;
}

function toExportCells(rows: CellValue[][]): ExportCellValue[][] {
  return rows.map((row) => row.map((cell) => displayCellValue(cell) as ExportCellValue));
}

function formatMarkdownRow(values: string[]): string {
  return `| ${values.map((value) => value.replace(/\|/g, "\\|")).join(" | ")} |`;
}

function jsonObjects(columns: string[], rows: CellValue[][]): string {
  return rows
    .map((row) => {
      const record: Record<string, unknown> = {};
      for (let index = 0; index < columns.length; index += 1) {
        record[columns[index]] = row[index] ?? null;
      }
      return JSON.stringify(record);
    })
    .join(",\n");
}

export function formatQueryExportPage(options: {
  format: QueryPageExportFormat;
  columns: string[];
  rows: CellValue[][];
  firstPage: boolean;
  databaseType?: DatabaseType;
  schema?: string;
  tableName?: string;
  columnTypes?: Array<string | undefined>;
}): string | Promise<string> {
  const cells = toExportCells(options.rows);
  if (options.format === "csv") {
    if (options.firstPage) {
      const header = formatCsvRow(options.columns);
      const body = formatCsvRows(cells);
      return body ? `${header}\n${body}` : header;
    }
    return formatCsvRows(cells);
  }
  if (options.format === "json") {
    const body = jsonObjects(options.columns, options.rows);
    if (options.firstPage) return body ? `[\n${body}` : "[";
    return body ? `,\n${body}` : "";
  }
  if (options.format === "markdown") {
    const bodyRows = cells.map((row) => formatMarkdownRow(row.map((cell) => (cell == null ? "" : String(cell)))));
    if (options.firstPage) {
      const header = formatMarkdownRow(options.columns);
      const divider = formatMarkdownRow(options.columns.map(() => "---"));
      return [header, divider, ...bodyRows].join("\n");
    }
    return bodyRows.join("\n");
  }
  return formatSqlInsert({
    databaseType: options.databaseType,
    schema: options.schema,
    tableName: options.tableName || "table_name",
    columns: options.columns,
    columnTypes: options.columnTypes,
    rows: cells,
  });
}

export function finishQueryExportContent(format: QueryPageExportFormat, wroteAny: boolean): string {
  if (format === "json") return wroteAny ? "\n]\n" : "[]\n";
  return wroteAny ? "\n" : "";
}

async function appendFileChunk(filePath: string, chunk: string, first: boolean): Promise<void> {
  if (!chunk) return;
  if (!isTauriRuntime()) return;
  const { writeTextFile } = await import("@tauri-apps/plugin-fs");
  if (first) {
    await writeTextFile(filePath, chunk);
    return;
  }
  await writeTextFile(filePath, chunk, { append: true });
}

function downloadWebFile(filePath: string, content: string, format: QueryPageExportFormat): void {
  const mime =
    format === "json"
      ? "application/json;charset=utf-8"
      : format === "csv"
        ? "text/csv;charset=utf-8"
        : "text/plain;charset=utf-8";
  const fileName = filePath.split(/[\\/]/).pop() || `export.${format}`;
  const blob = new Blob([format === "json" ? content : `\uFEFF${content}`], { type: mime });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
}

export function createQueryPageExportWriter(options: QueryPageExportWriterOptions) {
  let first = true;
  let wroteAny = false;
  const webChunks: string[] = [];

  return {
    async writePage(columns: string[], rows: CellValue[][]): Promise<void> {
      if (!rows.length && !first) return;
      const chunk = await formatQueryExportPage({
        format: options.format,
        columns,
        rows,
        firstPage: first,
        databaseType: options.databaseType,
        schema: options.schema,
        tableName: options.tableName,
        columnTypes: options.columnTypes,
      });
      if (isTauriRuntime()) {
        await appendFileChunk(options.filePath, chunk, first);
      } else if (chunk) {
        webChunks.push(chunk);
      }
      if (rows.length) wroteAny = true;
      first = false;
    },
    async finish(): Promise<void> {
      const ending = finishQueryExportContent(options.format, wroteAny);
      if (isTauriRuntime()) {
        if (ending.trim()) await appendFileChunk(options.filePath, ending, first);
        return;
      }
      downloadWebFile(options.filePath, `${webChunks.join("")}${ending}`, options.format);
    },
  };
}
