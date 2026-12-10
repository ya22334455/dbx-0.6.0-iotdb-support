import type { DatabaseType, QueryResult } from "@/types/database";

export type ActivityDatabaseType = "mysql" | "postgres" | "sqlserver" | "clickhouse";

export interface DatabaseActivityRow {
  id: string;
  user: string;
  host: string;
  databaseName: string;
  state: string;
  command: string;
  wait: string;
  elapsedSeconds: number | null;
  sqlText: string;
}

const SUPPORTED_ACTIVITY_TYPES = new Set<DatabaseType>(["mysql", "postgres", "sqlserver", "clickhouse"]);

export function activityDatabaseType(databaseType: DatabaseType | undefined): ActivityDatabaseType | null {
  if (!databaseType || !SUPPORTED_ACTIVITY_TYPES.has(databaseType)) return null;
  return databaseType as ActivityDatabaseType;
}

export function supportsDatabaseActivityMonitor(databaseType: DatabaseType | undefined): boolean {
  return activityDatabaseType(databaseType) !== null;
}

export function databaseActivityListSql(databaseType: ActivityDatabaseType): string {
  switch (databaseType) {
    case "mysql":
      return [
        "SELECT",
        "  ID AS id,",
        "  USER AS user,",
        "  HOST AS host,",
        "  DB AS database_name,",
        "  COMMAND AS command,",
        "  TIME AS elapsed_seconds,",
        "  STATE AS state,",
        "  INFO AS sql_text",
        "FROM information_schema.PROCESSLIST",
        "ORDER BY TIME DESC",
        "LIMIT 200",
      ].join("\n");
    case "postgres":
      return [
        "SELECT",
        "  pid::text AS id,",
        "  usename AS user,",
        "  client_addr::text AS host,",
        "  datname AS database_name,",
        "  state,",
        "  wait_event_type,",
        "  wait_event,",
        "  EXTRACT(EPOCH FROM now() - COALESCE(query_start, xact_start, backend_start))::bigint AS elapsed_seconds,",
        "  query AS sql_text",
        "FROM pg_stat_activity",
        "WHERE pid <> pg_backend_pid()",
        "ORDER BY COALESCE(query_start, xact_start, backend_start) ASC",
        "LIMIT 200",
      ].join("\n");
    case "sqlserver":
      return [
        "SELECT TOP 200",
        "  CAST(r.session_id AS varchar(32)) AS id,",
        "  s.login_name AS [user],",
        "  s.host_name AS host,",
        "  DB_NAME(r.database_id) AS database_name,",
        "  r.status AS state,",
        "  r.command AS command,",
        "  r.wait_type AS wait_event,",
        "  DATEDIFF(second, r.start_time, SYSDATETIME()) AS elapsed_seconds,",
        "  COALESCE(t.text, '') AS sql_text",
        "FROM sys.dm_exec_requests r",
        "JOIN sys.dm_exec_sessions s ON r.session_id = s.session_id",
        "OUTER APPLY sys.dm_exec_sql_text(r.sql_handle) t",
        "WHERE r.session_id <> @@SPID",
        "ORDER BY r.start_time ASC",
      ].join("\n");
    case "clickhouse":
      return [
        "SELECT",
        "  query_id AS id,",
        "  user,",
        "  address AS host,",
        "  database AS database_name,",
        "  elapsed AS elapsed_seconds,",
        "  query AS sql_text,",
        "  read_rows,",
        "  read_bytes,",
        "  memory_usage",
        "FROM system.processes",
        "ORDER BY elapsed DESC",
        "LIMIT 200",
      ].join("\n");
  }
}

export function databaseActivityTerminateSql(databaseType: ActivityDatabaseType, rawId: string): string {
  const id = rawId.trim();
  if (!id) throw new Error("活动 ID 为空，不能终止。");

  switch (databaseType) {
    case "mysql":
      assertNumericId(id, "MySQL process id");
      return `KILL QUERY ${id}`;
    case "postgres":
      assertNumericId(id, "PostgreSQL pid");
      return `SELECT pg_terminate_backend(${id})`;
    case "sqlserver":
      assertNumericId(id, "SQL Server session_id");
      return `KILL ${id}`;
    case "clickhouse":
      return `KILL QUERY WHERE query_id = '${id.replace(/'/g, "''")}' SYNC`;
  }
}

export function normalizeDatabaseActivityRows(result: QueryResult): DatabaseActivityRow[] {
  const columnIndex = new Map(result.columns.map((column, index) => [column.toLowerCase(), index]));
  const read = (row: QueryResult["rows"][number], ...names: string[]) => {
    for (const name of names) {
      const index = columnIndex.get(name.toLowerCase());
      if (index === undefined) continue;
      const value = row[index];
      if (value !== null && value !== undefined) return String(value);
    }
    return "";
  };

  return result.rows.map((row) => ({
    id: read(row, "id", "pid", "session_id", "query_id"),
    user: read(row, "user", "usename", "login_name"),
    host: read(row, "host", "client_addr", "host_name", "address"),
    databaseName: read(row, "database_name", "database", "datname", "db"),
    state: read(row, "state", "status"),
    command: read(row, "command"),
    wait: read(row, "wait_event", "wait_event_type", "wait_type"),
    elapsedSeconds: numericCell(read(row, "elapsed_seconds", "elapsed", "time")),
    sqlText: read(row, "sql_text", "query", "info", "text"),
  }));
}

function numericCell(value: string): number | null {
  if (!value.trim()) return null;
  const numeric = Number(value);
  return Number.isFinite(numeric) ? numeric : null;
}

function assertNumericId(id: string, label: string) {
  if (!/^\d+$/.test(id)) throw new Error(`${label} 必须是数字，实际为 ${id}`);
}
