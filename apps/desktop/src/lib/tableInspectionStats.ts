import type { DatabaseType, QueryResult } from "@/types/database";

export interface TableInspectionStatistic {
  schema: string;
  tableName: string;
  rowEstimate: number;
}

export type StructureInspectFilter = "all" | "large" | "empty" | "no-pk" | "no-index" | "failed";

export interface StructureInspectLikeRow {
  name: string;
  schema?: string;
  columnCount: number;
  primaryKeyCount: number;
  indexCount: number;
  rowEstimate?: number;
  isEmpty: boolean;
  error?: string;
}

export function buildTableInspectionStatisticsSql(
  databaseType: DatabaseType | undefined,
  schema: string,
): string | null {
  const value = sqlLiteral(schema);
  if (databaseType === "mysql" || databaseType === "doris" || databaseType === "starrocks") {
    return `SELECT TABLE_SCHEMA AS table_schema, TABLE_NAME AS table_name, TABLE_ROWS AS row_estimate FROM information_schema.tables WHERE TABLE_TYPE = 'BASE TABLE' AND TABLE_SCHEMA = '${value}'`;
  }
  if (
    databaseType === "postgres" ||
    databaseType === "gaussdb" ||
    databaseType === "kwdb" ||
    databaseType === "opengauss" ||
    databaseType === "kingbase" ||
    databaseType === "highgo" ||
    databaseType === "vastbase" ||
    databaseType === "redshift"
  ) {
    return `SELECT schemaname AS table_schema, relname AS table_name, n_live_tup AS row_estimate FROM pg_stat_user_tables WHERE schemaname = '${value}'`;
  }
  if (databaseType === "sqlserver") {
    return `SELECT s.name AS table_schema, t.name AS table_name, SUM(p.rows) AS row_estimate FROM sys.tables t JOIN sys.schemas s ON s.schema_id = t.schema_id JOIN sys.partitions p ON p.object_id = t.object_id AND p.index_id IN (0, 1) WHERE s.name = N'${value}' GROUP BY s.name, t.name`;
  }
  if (databaseType === "oracle" || databaseType === "oceanbase-oracle") {
    return `SELECT owner AS table_schema, table_name, num_rows AS row_estimate FROM all_tables WHERE owner = '${value}'`;
  }
  if (databaseType === "clickhouse") {
    return `SELECT database AS table_schema, name AS table_name, total_rows AS row_estimate FROM system.tables WHERE database = '${value}' AND is_temporary = 0 AND engine NOT LIKE '%View%'`;
  }
  return null;
}

export function parseTableInspectionStatistics(result: QueryResult): TableInspectionStatistic[] {
  const columns = result.columns.map((column) => column.toLowerCase());
  const schemaIndex = columns.indexOf("table_schema");
  const tableIndex = columns.indexOf("table_name");
  const estimateIndex = columns.indexOf("row_estimate");
  if (schemaIndex < 0 || tableIndex < 0 || estimateIndex < 0) return [];

  return result.rows.flatMap((row) => {
    const schema = String(row[schemaIndex] ?? "").trim();
    const tableName = String(row[tableIndex] ?? "").trim();
    const estimateValue = row[estimateIndex];
    if (estimateValue == null) return [];
    const rowEstimate = Number(estimateValue);
    if (!schema || !tableName || !Number.isFinite(rowEstimate) || rowEstimate < 0) return [];
    return [{ schema, tableName, rowEstimate: Math.trunc(rowEstimate) }];
  });
}

export function tableInspectionStatisticKey(schema: string, tableName: string) {
  return `${schema.toLocaleLowerCase()}\0${tableName.toLocaleLowerCase()}`;
}

/** Prefer catalog estimate when available; otherwise trust the LIMIT 1 sample. */
export function resolveTableIsEmpty(sampleRowCount: number, rowEstimate?: number): boolean {
  if (rowEstimate != null && Number.isFinite(rowEstimate)) return rowEstimate === 0;
  return sampleRowCount === 0;
}

export function filterStructureInspectRows<T extends StructureInspectLikeRow>(
  rows: T[],
  filter: StructureInspectFilter,
): T[] {
  switch (filter) {
    case "large":
      return rows
        .filter((row) => !row.error && row.rowEstimate != null && row.rowEstimate > 0)
        .sort((left, right) => (right.rowEstimate ?? 0) - (left.rowEstimate ?? 0));
    case "empty":
      return rows.filter((row) => !row.error && row.isEmpty);
    case "no-pk":
      return rows.filter((row) => !row.error && row.primaryKeyCount === 0);
    case "no-index":
      return rows.filter((row) => !row.error && row.indexCount === 0);
    case "failed":
      return rows.filter((row) => !!row.error);
    case "all":
    default:
      return rows;
  }
}

export function topLargeStructureInspectRows<T extends StructureInspectLikeRow>(rows: T[], limit = 10): T[] {
  return filterStructureInspectRows(rows, "large").slice(0, Math.max(1, limit));
}

export function structureInspectSummaryCounts(rows: StructureInspectLikeRow[]) {
  return {
    checked: rows.length,
    empty: rows.filter((row) => !row.error && row.isEmpty).length,
    noPrimaryKey: rows.filter((row) => !row.error && row.primaryKeyCount === 0).length,
    noSecondaryIndex: rows.filter((row) => !row.error && row.indexCount === 0).length,
    failed: rows.filter((row) => !!row.error).length,
  };
}

function sqlLiteral(value: string) {
  return value.replace(/'/g, "''");
}
