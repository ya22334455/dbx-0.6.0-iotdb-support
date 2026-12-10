import type { DatabaseType, QueryResult } from "@/types/database";

export interface TableStorageQuery {
  sql: string;
  approximate: boolean;
}

export interface TableStorageStat {
  rowCount: string | null;
  dataBytes: string | null;
  indexBytes: string | null;
}

function sqlString(value: string): string {
  return `'${value.replaceAll("'", "''")}'`;
}

function sqliteIdent(value: string): string {
  return `"${value.replaceAll('"', '""')}"`;
}

export function tableStorageQuery(
  databaseType: DatabaseType | string | undefined,
  database: string,
  schema: string,
  table: string,
): TableStorageQuery | null {
  if (!table.trim()) return null;
  const mysqlLike = new Set(["mysql", "goldendb", "doris", "starrocks", "gbase"]);
  const postgresLike = new Set([
    "postgres",
    "redshift",
    "gaussdb",
    "kingbase",
    "highgo",
    "vastbase",
    "opengauss",
    "kwdb",
  ]);
  if (databaseType && mysqlLike.has(databaseType)) {
    const schemaName = database.trim() || schema.trim();
    if (!schemaName) return null;
    return {
      approximate: true,
      sql: `SELECT TABLE_ROWS AS row_count, DATA_LENGTH AS data_bytes, INDEX_LENGTH AS index_bytes FROM information_schema.TABLES WHERE TABLE_SCHEMA = ${sqlString(schemaName)} AND TABLE_NAME = ${sqlString(table)}`,
    };
  }
  if (databaseType && postgresLike.has(databaseType)) {
    const schemaName = schema.trim() || "public";
    return {
      approximate: true,
      sql: `SELECT c.reltuples::bigint AS row_count, pg_relation_size(c.oid) AS data_bytes, pg_indexes_size(c.oid) AS index_bytes FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ${sqlString(schemaName)} AND c.relname = ${sqlString(table)}`,
    };
  }
  if (databaseType === "sqlserver") {
    const schemaName = schema.trim() || "dbo";
    return {
      approximate: false,
      sql: `SELECT SUM(CASE WHEN p.index_id IN (0, 1) THEN p.rows ELSE 0 END) AS row_count, SUM(a.total_pages) * 8192 AS data_bytes, SUM(CASE WHEN p.index_id > 1 THEN a.used_pages ELSE 0 END) * 8192 AS index_bytes FROM sys.tables t INNER JOIN sys.schemas s ON s.schema_id = t.schema_id INNER JOIN sys.indexes i ON i.object_id = t.object_id INNER JOIN sys.partitions p ON p.object_id = t.object_id AND p.index_id = i.index_id INNER JOIN sys.allocation_units a ON a.container_id = p.partition_id WHERE s.name = ${sqlString(schemaName)} AND t.name = ${sqlString(table)}`,
    };
  }
  if (databaseType === "sqlite" || databaseType === "rqlite") {
    return {
      approximate: false,
      sql: `SELECT COUNT(*) AS row_count, NULL AS data_bytes, NULL AS index_bytes FROM ${sqliteIdent(table)}`,
    };
  }
  return null;
}

function cellText(value: string | number | boolean | null | undefined): string | null {
  if (value == null) return null;
  const text = String(value).trim();
  return text ? text : null;
}

export function readTableStorageStat(result: Pick<QueryResult, "columns" | "rows">): TableStorageStat {
  const row = result.rows[0] ?? [];
  const indexOf = (name: string) => result.columns.findIndex((column) => column.toLowerCase() === name);
  const read = (name: string) => cellText(row[indexOf(name)]);
  return {
    rowCount: read("row_count"),
    dataBytes: read("data_bytes"),
    indexBytes: read("index_bytes"),
  };
}

export function formatByteSize(value: string | null): string {
  if (!value) return "—";
  const bytes = Number(value);
  if (!Number.isFinite(bytes) || bytes < 0) return value;
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || size >= 100 ? 0 : size >= 10 ? 1 : 2;
  return `${size.toFixed(digits)} ${units[unit]}`;
}
