import type { ColumnInfo, ForeignKeyInfo, IndexInfo } from "@/types/database";
import { buildMultiSheetXlsxWorkbook, type XlsxWorksheetData } from "./xlsxExport";

export type DataDictionaryFormat = "markdown" | "xlsx";

export interface DataDictionaryTable {
  name: string;
  schema?: string;
  comment?: string;
  columns: ColumnInfo[];
  indexes?: IndexInfo[];
  foreignKeys?: ForeignKeyInfo[];
}

export interface DataDictionaryDocument {
  connectionName: string;
  database: string;
  schema?: string;
  generatedAt: string;
  includeIndexes: boolean;
  includeForeignKeys: boolean;
  tables: DataDictionaryTable[];
}

function escapeMarkdownCell(value: string | number | boolean | null | undefined): string {
  if (value == null || value === "") return "-";
  return String(value).replace(/\|/g, "\\|").replace(/\r?\n/g, " ");
}

function tableDisplayName(table: DataDictionaryTable): string {
  return table.schema ? `${table.schema}.${table.name}` : table.name;
}

export function renderDataDictionaryMarkdown(doc: DataDictionaryDocument): string {
  const scope = doc.schema ? `${doc.database} / ${doc.schema}` : doc.database;
  const lines: string[] = [
    `# 数据字典：${scope}`,
    "",
    `- 连接：${doc.connectionName}`,
    `- 数据库：${scope}`,
    `- 表数量：${doc.tables.length}`,
    `- 生成时间：${doc.generatedAt}`,
    "",
    "## 表概览",
    "",
    "| 序号 | 表名 | 注释 | 字段数 | 索引数 | 外键数 |",
    "| ---: | --- | --- | ---: | ---: | ---: |",
  ];

  doc.tables.forEach((table, index) => {
    lines.push(
      `| ${index + 1} | ${escapeMarkdownCell(tableDisplayName(table))} | ${escapeMarkdownCell(table.comment)} | ${table.columns.length} | ${table.indexes?.length ?? 0} | ${table.foreignKeys?.length ?? 0} |`,
    );
  });

  for (const table of doc.tables) {
    lines.push("", `## ${tableDisplayName(table)}`);
    if (table.comment?.trim()) {
      lines.push("", `> ${table.comment.trim()}`);
    }
    lines.push(
      "",
      "### 字段",
      "",
      "| 字段名 | 类型 | 主键 | 可空 | 默认值 | 附加属性 | 注释 |",
      "| --- | --- | --- | --- | --- | --- | --- |",
    );
    for (const col of table.columns) {
      lines.push(
        `| ${escapeMarkdownCell(col.name)} | ${escapeMarkdownCell(col.data_type)} | ${col.is_primary_key ? "PK" : ""} | ${col.is_nullable ? "YES" : "NO"} | ${escapeMarkdownCell(col.column_default)} | ${escapeMarkdownCell(col.extra)} | ${escapeMarkdownCell(col.comment)} |`,
      );
    }

    if (doc.includeIndexes && table.indexes && table.indexes.length > 0) {
      lines.push("", "### 索引", "", "| 索引名 | 类型 | 主键/唯一 | 字段 | 注释 |", "| --- | --- | --- | --- | --- |");
      for (const idx of table.indexes) {
        const flags = idx.is_primary ? "PRIMARY" : idx.is_unique ? "UNIQUE" : "INDEX";
        lines.push(
          `| ${escapeMarkdownCell(idx.name)} | ${escapeMarkdownCell(idx.index_type)} | ${flags} | ${escapeMarkdownCell(idx.columns.join(", "))} | ${escapeMarkdownCell(idx.comment)} |`,
        );
      }
    }

    if (doc.includeForeignKeys && table.foreignKeys && table.foreignKeys.length > 0) {
      lines.push("", "### 外键", "", "| 外键名 | 字段 | 引用表 | 引用字段 |", "| --- | --- | --- | --- |");
      for (const fk of table.foreignKeys) {
        const refTable = fk.ref_schema ? `${fk.ref_schema}.${fk.ref_table}` : fk.ref_table;
        lines.push(
          `| ${escapeMarkdownCell(fk.name)} | ${escapeMarkdownCell(fk.column)} | ${escapeMarkdownCell(refTable)} | ${escapeMarkdownCell(fk.ref_column)} |`,
        );
      }
    }
  }

  lines.push("");
  return lines.join("\n");
}

export function buildDataDictionaryXlsx(doc: DataDictionaryDocument): Uint8Array {
  const overviewRows = doc.tables.map((table, index) => [
    index + 1,
    tableDisplayName(table),
    table.comment ?? "",
    table.columns.length,
    table.indexes?.length ?? 0,
    table.foreignKeys?.length ?? 0,
  ]);

  const columnRows: Array<Array<string | number | boolean | null>> = [];
  for (const table of doc.tables) {
    const tName = tableDisplayName(table);
    for (const col of table.columns) {
      columnRows.push([
        tName,
        col.name,
        col.data_type,
        col.is_primary_key ? "PK" : "",
        col.is_nullable ? "YES" : "NO",
        col.column_default ?? "",
        col.extra ?? "",
        col.comment ?? "",
      ]);
    }
  }

  const sheets: XlsxWorksheetData[] = [
    {
      sheetName: "表概览",
      columns: ["序号", "表名", "表注释", "字段数", "索引数", "外键数"],
      rows: overviewRows,
    },
    {
      sheetName: "字段明细",
      columns: ["表名", "字段名", "数据类型", "主键", "可空", "默认值", "附加属性", "字段注释"],
      rows: columnRows,
    },
  ];

  if (doc.includeIndexes) {
    const indexRows: Array<Array<string | number | boolean | null>> = [];
    for (const table of doc.tables) {
      const tName = tableDisplayName(table);
      for (const idx of table.indexes ?? []) {
        indexRows.push([
          tName,
          idx.name,
          idx.index_type ?? "",
          idx.is_primary ? "PRIMARY" : idx.is_unique ? "UNIQUE" : "INDEX",
          idx.columns.join(", "),
          idx.comment ?? "",
        ]);
      }
    }
    sheets.push({
      sheetName: "索引明细",
      columns: ["表名", "索引名", "类型", "唯一性", "字段列表", "注释"],
      rows: indexRows,
    });
  }

  if (doc.includeForeignKeys) {
    const fkRows: Array<Array<string | number | boolean | null>> = [];
    for (const table of doc.tables) {
      const tName = tableDisplayName(table);
      for (const fk of table.foreignKeys ?? []) {
        fkRows.push([
          tName,
          fk.name,
          fk.column,
          fk.ref_schema ? `${fk.ref_schema}.${fk.ref_table}` : fk.ref_table,
          fk.ref_column,
        ]);
      }
    }
    sheets.push({
      sheetName: "外键明细",
      columns: ["表名", "外键名", "字段", "引用表", "引用字段"],
      rows: fkRows,
    });
  }

  return buildMultiSheetXlsxWorkbook(sheets);
}

export function suggestDataDictionaryFilename(
  database: string,
  schema: string | undefined,
  format: DataDictionaryFormat,
): string {
  const safe = (value: string) => value.replace(/[\\/:*?"<>|\s]+/g, "_").replace(/^_+|_+$/g, "") || "database";
  const base = schema ? `${safe(database)}_${safe(schema)}_dictionary` : `${safe(database)}_dictionary`;
  return format === "xlsx" ? `${base}.xlsx` : `${base}.md`;
}
