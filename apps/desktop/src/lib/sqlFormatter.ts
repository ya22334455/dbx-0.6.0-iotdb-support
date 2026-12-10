import type { DatabaseType } from "@/types/database";

export type SqlFormatDialect =
  | "mysql"
  | "postgres"
  | "sqlite"
  | "sqlserver"
  | "plsql"
  | "hive"
  | "snowflake"
  | "trino"
  | "bigquery"
  | "redshift"
  | "generic";

export type EditorSqlDialect = "mysql" | "postgres" | "sqlserver";

const PG_EDITOR_TYPES = new Set<DatabaseType>([
  "postgres",
  "redshift",
  "gaussdb",
  "kwdb",
  "opengauss",
  "kingbase",
  "highgo",
  "vastbase",
  "duckdb",
]);

const MYSQL_FORMAT_TYPES = new Set<DatabaseType>([
  "mysql",
  "doris",
  "starrocks",
  "goldendb",
  "clickhouse",
  "tdengine",
  "databend",
  "h2",
]);

const POSTGRES_FORMAT_TYPES = new Set<DatabaseType>([
  "postgres",
  "gaussdb",
  "kwdb",
  "opengauss",
  "kingbase",
  "highgo",
  "vastbase",
  "duckdb",
]);

const ORACLE_FORMAT_TYPES = new Set<DatabaseType>(["oracle", "dameng", "oceanbase-oracle", "yashandb"]);

type FormatterLanguage =
  | "sql"
  | "mysql"
  | "postgresql"
  | "sqlite"
  | "transactsql"
  | "plsql"
  | "hive"
  | "snowflake"
  | "trino"
  | "bigquery"
  | "redshift";

function formatterLanguage(dialect: SqlFormatDialect): FormatterLanguage {
  switch (dialect) {
    case "mysql":
      return "mysql";
    case "postgres":
      return "postgresql";
    case "sqlite":
      return "sqlite";
    case "sqlserver":
      return "transactsql";
    case "plsql":
      return "plsql";
    case "hive":
      return "hive";
    case "snowflake":
      return "snowflake";
    case "trino":
      return "trino";
    case "bigquery":
      return "bigquery";
    case "redshift":
      return "redshift";
    default:
      return "sql";
  }
}

export function editorSqlDialectForDatabase(databaseType?: DatabaseType): EditorSqlDialect {
  if (!databaseType) return "mysql";
  if (databaseType === "sqlserver") return "sqlserver";
  if (PG_EDITOR_TYPES.has(databaseType)) return "postgres";
  return "mysql";
}

export function sqlFormatDialectForDatabase(databaseType?: DatabaseType): SqlFormatDialect {
  if (!databaseType) return "generic";
  if (MYSQL_FORMAT_TYPES.has(databaseType)) return "mysql";
  if (POSTGRES_FORMAT_TYPES.has(databaseType)) return "postgres";
  if (databaseType === "sqlite" || databaseType === "rqlite") return "sqlite";
  if (databaseType === "sqlserver") return "sqlserver";
  if (ORACLE_FORMAT_TYPES.has(databaseType)) return "plsql";
  if (databaseType === "hive") return "hive";
  if (databaseType === "snowflake") return "snowflake";
  if (databaseType === "trino") return "trino";
  if (databaseType === "bigquery") return "bigquery";
  if (databaseType === "redshift") return "redshift";
  return "generic";
}

const CLICKHOUSE_UNSAFE_FORMAT =
  /\bARRAY\s+JOIN\b|\bPREWHERE\b|\bSETTINGS\s+[A-Za-z_]|\bFORMAT\s+(Pretty|PrettyCompact|JSONEachRow|JSON|CSV|TSV|Native|Null|Vertical)\b/i;

export function shouldSkipSqlFormat(sql: string, databaseType?: DatabaseType): boolean {
  if (databaseType === "iotdb") return true;
  if (/\broot\.[A-Za-z0-9_.]+/.test(sql) && /\bALIGN\s+BY\b/i.test(sql)) return true;
  if (databaseType === "clickhouse" && CLICKHOUSE_UNSAFE_FORMAT.test(sql)) return true;
  if (!databaseType && /\bARRAY\s+JOIN\b/i.test(sql)) return true;
  return false;
}

export function inferSqlFormatDialect(sql: string): SqlFormatDialect {
  if (shouldSkipSqlFormat(sql) || /\broot\.[A-Za-z0-9_.]+/.test(sql) || /\bALIGN\s+BY\b/i.test(sql)) {
    return "generic";
  }
  if (/\bLATERAL\s+VIEW\b/i.test(sql) || /\bDISTRIBUTE\s+BY\b/i.test(sql) || /\bCLUSTER\s+BY\b/i.test(sql)) {
    return "hive";
  }
  if (/\bCONNECT\s+BY\b/i.test(sql) || /\bFROM\s+DUAL\b/i.test(sql) || /\bNVL\s*\(/i.test(sql)) {
    return "plsql";
  }
  if (/\bQUALIFY\b/i.test(sql) || /\bFLATTEN\s*\(/i.test(sql)) return "snowflake";
  if (/\bUNNEST\s*\(/i.test(sql) && /\bWITH\s+ORDINALITY\b/i.test(sql)) return "trino";
  if (/\bSAFE_CAST\b/i.test(sql) || /`[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+`/.test(sql)) {
    return "bigquery";
  }
  if (
    /\$\$/.test(sql) ||
    /\bjsonb\b/i.test(sql) ||
    /\s\?\s*'/.test(sql) ||
    /\$\d+\b/.test(sql) ||
    /\bILIKE\b/i.test(sql) ||
    /\bRETURNING\b/i.test(sql) ||
    /::[A-Za-z]/.test(sql)
  ) {
    return "postgres";
  }
  if (/\bTOP\s+\(?\d+/i.test(sql) || /\[dbo\]/i.test(sql) || /\bNVARCHAR\b/i.test(sql)) return "sqlserver";
  if (/`[A-Za-z_]/.test(sql) || /\bLIMIT\s+\d+\s*,\s*\d+/i.test(sql)) return "mysql";
  return "generic";
}

export function dialectForSqlFormat(sql: string, databaseType?: DatabaseType): SqlFormatDialect {
  if (databaseType) return sqlFormatDialectForDatabase(databaseType);
  return inferSqlFormatDialect(sql);
}

export function pickWorkspaceSqlFormatConnectionId(input: {
  tabs: Array<{ id: string; mode: string; connectionId?: string; resultAccessedAt?: number }>;
  activeTabId?: string | null;
  selectedConnectionId?: string;
}): string | undefined {
  const candidates = input.tabs.filter(
    (tab) =>
      !!tab.connectionId && tab.mode !== "format-tool" && tab.mode !== "network-tool",
  );
  const indexById = new Map(input.tabs.map((tab, index) => [tab.id, index]));
  candidates.sort((left, right) => {
    const leftActive = left.id === input.activeTabId ? 1 : 0;
    const rightActive = right.id === input.activeTabId ? 1 : 0;
    if (leftActive !== rightActive) return rightActive - leftActive;
    const accessed = (right.resultAccessedAt ?? 0) - (left.resultAccessedAt ?? 0);
    if (accessed !== 0) return accessed;
    return (indexById.get(right.id) ?? 0) - (indexById.get(left.id) ?? 0);
  });
  return candidates[0]?.connectionId || input.selectedConnectionId;
}

function formatterParamTypes(dialect: SqlFormatDialect) {
  if (dialect === "postgres" || dialect === "redshift") {
    return { positional: false as const, numbered: ["$"] as Array<"$">, named: [":"] as Array<":"> };
  }
  if (dialect === "plsql") {
    return { positional: false as const, numbered: [] as Array<"$">, named: [":"] as Array<":"> };
  }
  return undefined;
}

export function mapCursorThroughFormat(source: string, formatted: string, cursor: number): number {
  const clamped = Math.max(0, Math.min(cursor, source.length));
  let remaining = 0;
  for (let i = 0; i < clamped; i++) {
    if (!/\s/.test(source[i] ?? "")) remaining += 1;
  }
  if (remaining <= 0) return 0;
  let seen = 0;
  for (let i = 0; i < formatted.length; i++) {
    if (/\s/.test(formatted[i] ?? "")) continue;
    if (seen === remaining) return i;
    seen += 1;
  }
  return formatted.length;
}

export async function formatSqlText(
  sql: string,
  dialect: SqlFormatDialect = "generic",
  databaseType?: DatabaseType,
): Promise<string> {
  if (!sql.trim()) return sql;
  if (shouldSkipSqlFormat(sql, databaseType)) return sql;
  const { format } = await import("sql-formatter");
  const paramTypes = formatterParamTypes(dialect);
  return format(sql, {
    language: formatterLanguage(dialect),
    keywordCase: "upper",
    ...(paramTypes ? { paramTypes } : {}),
  });
}
