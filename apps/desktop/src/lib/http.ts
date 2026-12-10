import type {
  ConnectionConfig,
  DatabaseInfo,
  TableInfo,
  ObjectInfo,
  ObjectSource,
  ObjectSourceKind,
  ColumnInfo,
  IndexInfo,
  ForeignKeyInfo,
  TriggerInfo,
  QueryResult,
  SqlReferenceAnalysis,
  DatabaseType,
  InstalledPlugin,
  JdbcDriverInfo,
  JdbcPluginStatus,
  SidebarLayout,
  SavedSqlFile,
  SavedSqlFolder,
  SavedSqlLibrary,
} from "@/types/database";
import type { AiConfig } from "@/stores/settingsStore";
import type {
  AgentDriverInfo,
  AiCompletionRequest,
  AiStreamChunk,
  AiConversation,
  AiModelInfo,
  DriverStoreUsage,
  DriverRuntimeSummary,
  UpgradeAllAgentDriversResult,
  AgentUpdateBlocker,
  DesktopSettings,
  DriverInstallProgress,
  JavaRuntimeConfig,
  UpdateInfo,
  RedisDatabaseInfo,
  RedisValue,
  RedisScanResult,
  RedisCommandResult,
  MongoDocumentResult,
  HistoryEntry,
  SqlFileRequest,
  SqlFilePreview,
  SqlFileProgress,
  TransferRequest,
  TransferProgress,
  TableImportPreview,
  TableImportRequest,
  TableImportSummary,
  TableImportProgress,
  DatabaseExportRequest,
  ExportProgress,
  TableExportRequest,
  TableExportProgress,
  TableCsvExportOptions,
  XlsxCellValue,
  QueryPaginationExecutionPlanOptions,
  QueryPaginationExecutionPlan,
  SortedQuerySqlOptions,
  QuerySqlBuildResult,
  BuildExplainSqlOptions,
  ExplainSqlBuildResult,
  DroppedFilePreviewSqlOptions,
  SshTerminalEvent,
  SshTerminalOpenResult,
  SshLocalForwardInfo,
  SshLocalForwardRequest,
  SshTunnelProbeRequest,
  SshTunnelProbeResult,
  NetworkDiagnoseRequest,
  NetworkDiagnoseResult,
} from "./tauri";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type { QueryEditability } from "@/lib/sqlAnalysis";
import type {
  DataGridColumnValueFilterConditionOptions,
  DataGridContextFilterConditionOptions,
  DataGridCountSqlOptions,
  DataGridCopyInsertStatementOptions,
  DataGridCopyUpdateStatementOptions,
  DataGridSaveStatementOptions,
  HiveTablePropertiesSqlOptions,
} from "@/lib/dataGridSql";
import type {
  BuildTableStructureChangeSqlOptions,
  BuildSingleColumnAlterSqlOptions,
  TableStructureChangeSql,
} from "@/lib/tableStructureEditorSql";
import type { BuildTableSelectSqlOptions } from "@/lib/tableSelectSql";
import type { DatabaseSearchSql, DatabaseSearchSqlOptions, SearchResultWhereOptions } from "@/lib/databaseSearch";
import type { BuildEditableObjectSourceSqlInput, BuildRoutineRenameObjectSourceInput } from "@/lib/objectSourceEditor";
import type { BuildViewDdlInput } from "@/lib/viewDdl";
import type { BuildRenameObjectSqlOptions } from "@/lib/objectRenameSql";
import type { CreateDatabaseSqlOptions } from "@/lib/createDatabaseSql";
import type {
  DatabaseNameSqlOptions,
  DropTableChildObjectSqlOptions,
  DropObjectSqlOptions,
  DuplicateTableStructureSqlOptions,
  SchemaNameSqlOptions,
  TableAdminSqlOptions,
} from "@/lib/dbAdminSql";
import type { BuildDatabaseSqlExportOptions, BuildExportInsertStatementsOptions } from "@/lib/databaseExport";
import type {
  DataCompareFromTablesOptions,
  DataCompareFromTablesPreparation,
  DataCompareSyncPlan,
  DataCompareSyncPlanOptions,
  DataComparePreparation,
  DataComparePreparationOptions,
} from "@/lib/dataCompare";
import type { SchemaDiffPreparation, SchemaDiffPreparationOptions, TableDiff } from "@/lib/schemaDiff";
import type { DataGridSavePreparation } from "./tauri";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async function post<T>(url: string, body: unknown): Promise<T> {
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

function desktopOnly(feature: string): never {
  throw new Error(`${feature} is only available in desktop mode`);
}

export async function sshTerminalOpen(
  _config: ConnectionConfig,
  _cols: number,
  _rows: number,
  _term = "xterm-256color",
): Promise<SshTerminalOpenResult> {
  return desktopOnly("SSH terminal");
}

export async function sshTerminalWrite(_sessionId: string, _data: string): Promise<void> {
  return desktopOnly("SSH terminal");
}

export async function sshTerminalResize(_sessionId: string, _cols: number, _rows: number): Promise<void> {
  return desktopOnly("SSH terminal");
}

export async function sshTerminalClose(_sessionId: string): Promise<boolean> {
  return desktopOnly("SSH terminal");
}

export type {
  DockerContainerInfo,
  DockerListOptions,
  DockerLogsOptions,
  DockerLogsResult,
  DockerContainerAction,
  DockerContainerActionRequest,
  DockerContainerActionResult,
  SshHostStats,
  SshHostProcessInfo,
  SshListeningPortInfo,
  SshHostInspection,
} from "./tauri";

export async function sshHostStats(connectionId: string): Promise<import("./tauri").SshHostStats> {
  return post("/api/ssh-host/stats", { connectionId });
}

export async function sshHostInspection(connectionId: string): Promise<import("./tauri").SshHostInspection> {
  return post("/api/ssh-host/inspection", { connectionId });
}

export async function sshDockerListContainers(
  connectionId: string,
  options: import("./tauri").DockerListOptions = { all: true },
): Promise<import("./tauri").DockerContainerInfo[]> {
  return post("/api/ssh-docker/list-containers", { connectionId, options });
}

export async function sshDockerContainerLogs(
  connectionId: string,
  options: import("./tauri").DockerLogsOptions,
): Promise<import("./tauri").DockerLogsResult> {
  return post("/api/ssh-docker/container-logs", { connectionId, options });
}

export async function sshDockerContainerAction(
  connectionId: string,
  request: import("./tauri").DockerContainerActionRequest,
): Promise<import("./tauri").DockerContainerActionResult> {
  return post("/api/ssh-docker/container-action", { connectionId, request });
}

export async function listenSshTerminalEvents(_handler: (event: SshTerminalEvent) => void): Promise<UnlistenFn> {
  return desktopOnly("SSH terminal");
}

export async function sshTunnelStart(
  _connectionId: string,
  _request: SshLocalForwardRequest,
): Promise<SshLocalForwardInfo> {
  return desktopOnly("SSH tunnel");
}

export async function sshTunnelList(_connectionId: string): Promise<SshLocalForwardInfo[]> {
  return desktopOnly("SSH tunnel");
}

export async function sshTunnelStop(_tunnelId: string): Promise<boolean> {
  return desktopOnly("SSH tunnel");
}

export async function sshTunnelProbe(
  _connectionId: string,
  _request: SshTunnelProbeRequest,
): Promise<SshTunnelProbeResult> {
  return desktopOnly("SSH tunnel");
}

async function get<T>(url: string): Promise<T> {
  const res = await fetch(url);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

async function del<T>(url: string): Promise<T> {
  const res = await fetch(url, { method: "DELETE" });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

function qs(params: Record<string, string | number | undefined>): string {
  const sp = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v !== undefined && v !== null) sp.set(k, String(v));
  }
  return sp.toString();
}

// ---------------------------------------------------------------------------
// Connection
// ---------------------------------------------------------------------------

export async function testConnection(config: ConnectionConfig): Promise<string> {
  return post("/api/connection/test", { config });
}

export async function connectDb(config: ConnectionConfig): Promise<string> {
  return post("/api/connection/connect", { config });
}

export async function connectionFinalProxyPort(config: ConnectionConfig): Promise<number> {
  return post("/api/connection/final-proxy-port", { config });
}

export async function disconnectDb(connectionId: string): Promise<void> {
  return post("/api/connection/disconnect", { connectionId });
}

export async function closeDatabaseConnection(connectionId: string, database: string): Promise<boolean> {
  return post("/api/connection/close-database", { connectionId, database });
}

export async function saveConnections(configs: ConnectionConfig[]): Promise<void> {
  return post("/api/connection/save", { configs });
}

export async function loadConnections(): Promise<ConnectionConfig[]> {
  return get("/api/connection/list");
}

export async function decryptConfig(payload: unknown, passphrase: string): Promise<string> {
  return post("/api/app-settings/config/decrypt", { payload, passphrase });
}

export async function listSystemFonts(): Promise<string[]> {
  return get("/api/system/fonts");
}

export async function listPlugins(): Promise<InstalledPlugin[]> {
  return get("/api/plugins");
}

export async function listJdbcDrivers(): Promise<JdbcDriverInfo[]> {
  return get("/api/jdbc/drivers");
}

export async function importJdbcDrivers(pathsOrFiles: (string | File)[]): Promise<JdbcDriverInfo[]> {
  const formData = new FormData();
  for (const item of pathsOrFiles) {
    if (item instanceof File) {
      formData.append("files", item, item.name);
    } else {
      const fileName = item.split("/").pop() || "driver.jar";
      const blob = await (await fetch(item)).blob();
      formData.append("files", blob, fileName);
    }
  }
  const res = await fetch("/api/jdbc/drivers", { method: "POST", body: formData });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function deleteJdbcDriver(path: string): Promise<JdbcDriverInfo[]> {
  const fileName = path.split("/").pop() || path;
  return del(`/api/jdbc/drivers/${encodeURIComponent(fileName)}`);
}

export async function jdbcPluginStatus(): Promise<JdbcPluginStatus> {
  return get("/api/jdbc/plugin/status");
}

export async function installJdbcPlugin(): Promise<JdbcPluginStatus> {
  return post("/api/jdbc/plugin/install", {});
}

export async function installJdbcPluginLocal(pathOrFile: string | File): Promise<JdbcPluginStatus> {
  let blob: Blob;
  let fileName: string;
  if (pathOrFile instanceof File) {
    blob = pathOrFile;
    fileName = pathOrFile.name;
  } else {
    fileName = pathOrFile.split("/").pop() || "plugin.zip";
    blob = await (await fetch(pathOrFile)).blob();
  }
  const formData = new FormData();
  formData.append("file", blob, fileName);
  const uploadRes = await fetch("/api/jdbc/plugin/install-local", { method: "POST", body: formData });
  if (!uploadRes.ok) throw new Error(await uploadRes.text());
  return uploadRes.json();
}

export async function uninstallJdbcPlugin(): Promise<JdbcPluginStatus> {
  return post("/api/jdbc/plugin/uninstall", {});
}

export async function listInstalledAgentsLocal(): Promise<AgentDriverInfo[]> {
  return get("/api/agents/installed-local");
}

export async function listInstalledAgents(): Promise<AgentDriverInfo[]> {
  return get("/api/agents/installed");
}

export async function getDriverStoreUsage(): Promise<DriverStoreUsage> {
  return get("/api/agents/storage-usage");
}

export async function getDriverRuntimeSummary(): Promise<DriverRuntimeSummary> {
  return get("/api/agents/runtime");
}

export async function stopDriverRuntime(runtimeId: string): Promise<void> {
  await post("/api/agents/runtime/stop", { runtimeId });
}

export async function restartDriverRuntime(runtimeId: string): Promise<void> {
  await post("/api/agents/runtime/restart", { runtimeId });
}

export async function installAgent(dbType: string): Promise<void> {
  await post("/api/agents/install", { dbType });
}

export async function upgradeAllAgents(): Promise<UpgradeAllAgentDriversResult> {
  return post("/api/agents/upgrade-all", {});
}

export async function checkAgentUpdateBlockers(_dbTypes: string[]): Promise<AgentUpdateBlocker[]> {
  return [];
}

export async function uninstallAgent(dbType: string): Promise<void> {
  await post("/api/agents/uninstall", { dbType });
}

export async function getAgentJavaRuntimeConfig(): Promise<JavaRuntimeConfig> {
  return get("/api/agents/java-runtime");
}

export async function setAgentJavaRuntimeConfig(config: JavaRuntimeConfig): Promise<JavaRuntimeConfig> {
  return post("/api/agents/java-runtime", { config });
}

export async function invalidateAgentRegistryCache(): Promise<void> {
  await post("/api/agents/invalidate-registry-cache", {});
}

export async function importAgentsFromZip(fileOrPath: string | File): Promise<number> {
  if (typeof fileOrPath === "string") {
    throw new Error("Offline ZIP import in web mode requires a File object, not a file path");
  }
  const formData = new FormData();
  formData.append("file", fileOrPath);
  const res = await fetch("/api/agents/import-offline", { method: "POST", body: formData });
  if (!res.ok) throw new Error(await res.text());
  const result: { count: number } = await res.json();
  return result.count;
}

export async function importAgentJar(dbType: string, pathOrFile: string | File): Promise<void> {
  let blob: Blob;
  let fileName: string;
  if (pathOrFile instanceof File) {
    blob = pathOrFile;
    fileName = pathOrFile.name;
  } else {
    fileName = pathOrFile.split("/").pop() || "driver.jar";
    blob = await (await fetch(pathOrFile)).blob();
  }
  const formData = new FormData();
  formData.append("dbType", dbType);
  formData.append("file", blob, fileName);
  const uploadRes = await fetch("/api/agents/import-jar", { method: "POST", body: formData });
  if (!uploadRes.ok) throw new Error(await uploadRes.text());
}

export async function reinstallJre(jreKey?: string): Promise<void> {
  await post("/api/agents/reinstall-jre", { jreKey });
}

export async function uninstallJre(jreKey: string): Promise<void> {
  await post("/api/agents/uninstall-jre", { jreKey });
}

export async function listenAgentInstallProgress(
  handler: (progress: DriverInstallProgress) => void,
): Promise<() => void> {
  const es = new EventSource("/api/agents/progress/global");
  es.onmessage = (event) => {
    try {
      handler(JSON.parse(event.data));
    } catch {
      /* ignore malformed progress events */
    }
  };
  return () => es.close();
}

export async function loadSavedSqlLibrary(): Promise<SavedSqlLibrary> {
  return get("/api/saved-sql");
}

export async function saveSavedSqlFolder(folder: SavedSqlFolder): Promise<SavedSqlFolder> {
  return post("/api/saved-sql/folders", folder);
}

export async function deleteSavedSqlFolder(id: string): Promise<void> {
  return del(`/api/saved-sql/folders/${encodeURIComponent(id)}`);
}

export async function saveSavedSqlFile(file: SavedSqlFile): Promise<SavedSqlFile> {
  return post("/api/saved-sql", file);
}

export async function deleteSavedSqlFile(id: string): Promise<void> {
  return del(`/api/saved-sql/${encodeURIComponent(id)}`);
}

// ---------------------------------------------------------------------------
// Schema
// ---------------------------------------------------------------------------

export async function listDatabases(connectionId: string): Promise<DatabaseInfo[]> {
  return get(`/api/schema/databases?${qs({ connection_id: connectionId })}`);
}

export async function saveSchemaCache(cacheKey: string, payload: unknown): Promise<void> {
  return post("/api/schema/cache", { cacheKey, payload });
}

export async function loadSchemaCache<T = unknown>(cacheKey: string): Promise<T | null> {
  return get(`/api/schema/cache?${qs({ cache_key: cacheKey })}`);
}

export async function deleteSchemaCachePrefix(prefix: string): Promise<void> {
  return del(`/api/schema/cache-prefix?${qs({ prefix })}`);
}

export async function listSchemas(connectionId: string, database: string): Promise<string[]> {
  return get(`/api/schema/schemas?${qs({ connection_id: connectionId, database })}`);
}

export async function listTables(
  connectionId: string,
  database: string,
  schema: string,
  filter?: string,
  limit?: number,
): Promise<TableInfo[]> {
  return get(`/api/schema/tables?${qs({ connection_id: connectionId, database, schema, filter, limit })}`);
}

export async function listObjects(connectionId: string, database: string, schema: string): Promise<ObjectInfo[]> {
  return get(`/api/schema/objects?${qs({ connection_id: connectionId, database, schema })}`);
}

export async function listCompletionObjects(
  connectionId: string,
  database: string,
  schema: string,
): Promise<ObjectInfo[]> {
  return get(`/api/schema/completion-objects?${qs({ connection_id: connectionId, database, schema })}`);
}

export async function getObjectSource(
  connectionId: string,
  database: string,
  schema: string,
  name: string,
  objectType: ObjectSourceKind,
): Promise<ObjectSource> {
  return get(
    `/api/schema/object-source?${qs({ connection_id: connectionId, database, schema, table: name, object_type: objectType })}`,
  );
}

export async function getColumns(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<ColumnInfo[]> {
  return get(`/api/schema/columns?${qs({ connection_id: connectionId, database, schema, table })}`);
}

export async function listIndexes(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<IndexInfo[]> {
  return get(`/api/schema/indexes?${qs({ connection_id: connectionId, database, schema, table })}`);
}

export async function listForeignKeys(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<ForeignKeyInfo[]> {
  return get(`/api/schema/foreign-keys?${qs({ connection_id: connectionId, database, schema, table })}`);
}

export async function listTriggers(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<TriggerInfo[]> {
  return get(`/api/schema/triggers?${qs({ connection_id: connectionId, database, schema, table })}`);
}

export async function getTableDdl(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<string> {
  return get(`/api/schema/ddl?${qs({ connection_id: connectionId, database, schema, table })}`);
}

export async function prepareSchemaDiff(options: SchemaDiffPreparationOptions): Promise<SchemaDiffPreparation> {
  return post("/api/schema-diff/prepare", options);
}

export async function generateSchemaSyncSql(
  diffs: TableDiff[],
  databaseType: DatabaseType,
  targetSchema?: string,
): Promise<string> {
  return post("/api/schema-diff/generate-sync-sql", { diffs, databaseType, targetSchema });
}

// ---------------------------------------------------------------------------
// Query
// ---------------------------------------------------------------------------

export async function executeQuery(
  connectionId: string,
  database: string,
  sql: string,
  schema?: string,
  executionId?: string,
  options?: {
    maxRows?: number;
    fetchSize?: number;
    pageSize?: number;
    resultSessionId?: string;
    clientSessionId?: string;
    timeoutSecs?: number;
  },
): Promise<QueryResult> {
  return post("/api/query/execute", { connectionId, database, sql, schema, executionId, ...options });
}

export async function executeMulti(
  connectionId: string,
  database: string,
  sql: string,
  schema?: string,
  executionId?: string,
  options?: {
    maxRows?: number;
    fetchSize?: number;
    pageSize?: number;
    resultSessionId?: string;
    clientSessionId?: string;
    timeoutSecs?: number;
  },
): Promise<QueryResult[]> {
  return post("/api/query/execute-multi", { connectionId, database, sql, schema, executionId, ...options });
}

export async function closeQuerySession(
  connectionId: string,
  database: string,
  sessionId: string,
  clientSessionId?: string,
): Promise<boolean> {
  return post("/api/query/close-session", { connectionId, database, sessionId, clientSessionId });
}

export async function closeClientConnectionSession(
  connectionId: string,
  database: string,
  clientSessionId: string,
): Promise<boolean> {
  return post("/api/query/close-client-session", { connectionId, database, clientSessionId });
}

export async function executeBatch(
  connectionId: string,
  database: string,
  statements: string[],
  schema?: string,
): Promise<QueryResult> {
  return post("/api/query/execute-batch", { connectionId, database, statements, schema });
}

export async function executeScript(
  connectionId: string,
  database: string,
  sql: string,
  schema?: string,
): Promise<QueryResult> {
  return post("/api/query/execute-script", { connectionId, database, sql, schema });
}

export async function executeInTransaction(
  connectionId: string,
  database: string,
  statements: string[],
  schema?: string,
): Promise<QueryResult> {
  return post("/api/query/execute-in-transaction", { connectionId, database, statements, schema });
}

export async function cancelQuery(executionId: string): Promise<boolean> {
  return post("/api/query/cancel", { executionId });
}

export async function analyzeSqlReferences(sql: string, dialect?: string): Promise<SqlReferenceAnalysis> {
  return post("/api/query/analyze-sql-references", { sql, dialect });
}

export async function findStatementAtCursor(
  sql: string,
  cursorPos: number,
  databaseType?: DatabaseType,
): Promise<string> {
  return post("/api/query/find-statement-at-cursor", { sql, cursorPos, databaseType });
}

export async function prepareQueryPaginationExecutionPlan(
  options: QueryPaginationExecutionPlanOptions,
): Promise<QueryPaginationExecutionPlan> {
  return post("/api/query/prepare-pagination-plan", { options });
}

export async function buildSortedQuerySql(options: SortedQuerySqlOptions): Promise<QuerySqlBuildResult> {
  return post("/api/query/build-sorted-sql", { options });
}

export async function buildExplainSql(options: BuildExplainSqlOptions): Promise<ExplainSqlBuildResult> {
  return post("/api/query/build-explain-sql", { options });
}

export async function buildDroppedFilePreviewSql(options: DroppedFilePreviewSqlOptions): Promise<string | undefined> {
  const result = await post<string | null>("/api/query/build-dropped-file-preview-sql", { options });
  return result ?? undefined;
}

export async function buildTableSelectSql(options: BuildTableSelectSqlOptions): Promise<string> {
  return post("/api/query/build-table-select-sql", { options });
}

export async function buildDatabaseSearchSql(options: DatabaseSearchSqlOptions): Promise<DatabaseSearchSql | null> {
  return post("/api/query/build-database-search-sql", { options });
}

export async function buildSearchResultWhere(options: SearchResultWhereOptions): Promise<string> {
  return post("/api/query/build-search-result-where", { options });
}

export async function buildRenameObjectSql(options: BuildRenameObjectSqlOptions): Promise<string> {
  return post("/api/query/build-rename-object-sql", { options });
}

export async function buildCreateDatabaseSql(options: CreateDatabaseSqlOptions): Promise<string> {
  return post("/api/query/build-create-database-sql", { options });
}

export async function buildDuckDbAttachDatabaseSql(path: string, name: string): Promise<string> {
  return post("/api/query/build-duckdb-attach-database-sql", { options: { path, name } });
}

export async function buildDropObjectSql(options: DropObjectSqlOptions): Promise<string> {
  return post("/api/query/build-drop-object-sql", { options });
}

export async function buildDropTableSql(options: TableAdminSqlOptions): Promise<string> {
  return post("/api/query/build-drop-table-sql", { options });
}

export async function buildDropTableChildObjectSql(options: DropTableChildObjectSqlOptions): Promise<string> {
  return post("/api/query/build-drop-table-child-object-sql", { options });
}

export async function buildEmptyTableSql(options: TableAdminSqlOptions): Promise<string> {
  return post("/api/query/build-empty-table-sql", { options });
}

export async function buildTruncateTableSql(options: TableAdminSqlOptions): Promise<string> {
  return post("/api/query/build-truncate-table-sql", { options });
}

export async function buildDropDatabaseSql(options: DatabaseNameSqlOptions): Promise<string> {
  return post("/api/query/build-drop-database-sql", { options });
}

export async function buildCreateSchemaSql(options: SchemaNameSqlOptions): Promise<string> {
  return post("/api/query/build-create-schema-sql", { options });
}

export async function buildDropSchemaSql(options: SchemaNameSqlOptions): Promise<string> {
  return post("/api/query/build-drop-schema-sql", { options });
}

export async function buildDuplicateTableStructureSql(options: DuplicateTableStructureSqlOptions): Promise<string> {
  return post("/api/query/build-duplicate-table-structure-sql", { options });
}

export async function buildExecutableObjectSourceStatements(
  input: BuildEditableObjectSourceSqlInput,
): Promise<string[]> {
  return post("/api/query/build-executable-object-source-statements", { input });
}

export async function buildExecutableObjectSourceSql(input: BuildEditableObjectSourceSqlInput): Promise<string> {
  return post("/api/query/build-executable-object-source-sql", { input });
}

export async function buildRoutineRenameObjectSourceStatements(
  input: BuildRoutineRenameObjectSourceInput,
): Promise<string[]> {
  return post("/api/query/build-routine-rename-object-source-statements", { input });
}

export async function buildViewDdlSql(input: BuildViewDdlInput): Promise<string> {
  return post("/api/query/build-view-ddl-sql", { input });
}

export async function buildTableStructureChangeSql(
  options: BuildTableStructureChangeSqlOptions,
): Promise<TableStructureChangeSql> {
  return post("/api/query/build-table-structure-change-sql", { options });
}

export async function buildCreateTableSql(
  options: BuildTableStructureChangeSqlOptions,
): Promise<TableStructureChangeSql> {
  return post("/api/query/build-create-table-sql", { options });
}

export async function buildSingleColumnAlterSql(
  options: BuildSingleColumnAlterSqlOptions,
): Promise<TableStructureChangeSql> {
  return post("/api/query/build-single-column-alter-sql", { options });
}

export async function analyzeEditableQueryEditability(sql: string): Promise<QueryEditability> {
  return post("/api/query/analyze-editability", { sql });
}

export async function prepareDataGridSave(options: DataGridSaveStatementOptions): Promise<DataGridSavePreparation> {
  return post("/api/query/prepare-data-grid-save", { options });
}

export async function buildDataGridCopyUpdateStatements(
  options: DataGridCopyUpdateStatementOptions,
): Promise<string[]> {
  return post("/api/query/build-data-grid-copy-update-statements", { options });
}

export async function buildDataGridCopyInsertStatement(
  options: DataGridCopyInsertStatementOptions,
): Promise<string | undefined> {
  const result = await post<string | null>("/api/query/build-data-grid-copy-insert-statement", { options });
  return result ?? undefined;
}

export async function buildDataGridContextFilterCondition(
  options: DataGridContextFilterConditionOptions,
): Promise<string | undefined> {
  const result = await post<string | null>("/api/query/build-data-grid-context-filter-condition", { options });
  return result ?? undefined;
}

export async function buildDataGridColumnValueFilterCondition(
  options: DataGridColumnValueFilterConditionOptions,
): Promise<string | undefined> {
  const result = await post<string | null>("/api/query/build-data-grid-column-value-filter-condition", { options });
  return result ?? undefined;
}

export async function buildDataGridCountSql(options: DataGridCountSqlOptions): Promise<string> {
  return post("/api/query/build-data-grid-count-sql", { options });
}

export async function buildHiveTablePropertiesSql(options: HiveTablePropertiesSqlOptions): Promise<string> {
  return post("/api/query/build-hive-table-properties-sql", { options });
}

export async function buildExportInsertStatements(options: BuildExportInsertStatementsOptions): Promise<string[]> {
  return post("/api/query/build-export-insert-statements", { options });
}

export async function buildExportSqlInsert(options: BuildExportInsertStatementsOptions): Promise<string> {
  return post("/api/query/build-export-sql-insert", { options });
}

export async function buildDatabaseSqlExport(options: BuildDatabaseSqlExportOptions): Promise<string> {
  return post("/api/query/build-database-sql-export", { options });
}

export async function prepareDataCompare(options: DataComparePreparationOptions): Promise<DataComparePreparation> {
  return post("/api/data-compare/prepare", options);
}

export async function prepareDataCompareFromTables(
  options: DataCompareFromTablesOptions,
): Promise<DataCompareFromTablesPreparation> {
  return post("/api/data-compare/prepare-from-tables", options);
}

export async function prepareDataCompareMissingTarget(
  options: import("@/lib/dataCompare").DataCompareMissingTargetOptions,
): Promise<DataCompareFromTablesPreparation> {
  return post("/api/data-compare/prepare-missing-target", options);
}

export async function buildDataCompareSyncPlan(options: DataCompareSyncPlanOptions): Promise<DataCompareSyncPlan> {
  return post("/api/data-compare/build-sync-plan", options);
}

// ---------------------------------------------------------------------------
// AI
// ---------------------------------------------------------------------------

export async function aiComplete(request: AiCompletionRequest): Promise<string> {
  return post("/api/ai/complete", { request });
}

export async function aiStream(
  sessionId: string,
  request: AiCompletionRequest,
  onChunk: (chunk: AiStreamChunk) => void,
): Promise<void> {
  const res = await fetch("/api/ai/stream", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ session_id: sessionId, request }),
  });
  if (!res.ok) throw new Error(await res.text());

  const reader = res.body!.getReader();
  const decoder = new TextDecoder();
  let buffer = "";

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });

    const lines = buffer.split("\n");
    buffer = lines.pop() || "";

    for (const line of lines) {
      if (line.startsWith("data:")) {
        const data = line.slice(5).trim();
        if (data && data !== "[DONE]") {
          try {
            const chunk: AiStreamChunk = JSON.parse(data);
            onChunk(chunk);
            if (chunk.done) return;
          } catch {
            // skip malformed JSON
          }
        }
      }
    }
  }
}

export async function aiCancelStream(sessionId: string): Promise<boolean> {
  return post("/api/ai/cancel-stream", { sessionId });
}

export async function aiTestConnection(config: AiConfig): Promise<string> {
  return post("/api/ai/test-connection", { config });
}

export async function aiListModels(config: AiConfig): Promise<AiModelInfo[]> {
  return post("/api/ai/models", { config });
}

export async function saveAiConfig(config: AiConfig): Promise<void> {
  return post("/api/ai/config", { config });
}

export async function loadAiConfig(): Promise<AiConfig | null> {
  return get("/api/ai/config");
}

export async function loadDesktopSettings(): Promise<DesktopSettings> {
  return { show_tray_icon: true, icon_theme: "default", ssh_command_favorites: {} };
}

export async function saveDesktopSettings(_settings: DesktopSettings): Promise<void> {
  return;
}

export interface WebDavConfig {
  endpoint: string;
  username?: string;
  password?: string;
  remotePath?: string;
}

export interface WebDavSyncSummary {
  remotePath: string;
  bytes: number;
  exportedAt?: string;
  appVersion?: string;
}

export interface WebDavDownloadResult {
  summary: WebDavSyncSummary;
  editorSettings?: unknown;
  desktopSettings: DesktopSettings;
  applySummary: {
    encryptedSecretsPresent: boolean;
    secretsApplied: boolean;
  };
}

export interface WebDavPasswordStatus {
  hasSavedPassword: boolean;
}

export async function webdavSyncTest(_config: WebDavConfig): Promise<void> {
  throw new Error("WebDAV sync is only available in the desktop app.");
}

export async function webdavPasswordStatus(_config: WebDavConfig): Promise<WebDavPasswordStatus> {
  return { hasSavedPassword: false };
}

export async function saveWebdavSavedPassword(_config: WebDavConfig, _password: string): Promise<void> {
  throw new Error("WebDAV sync is only available in the desktop app.");
}

export async function forgetWebdavSavedPassword(_config: WebDavConfig): Promise<void> {
  throw new Error("WebDAV sync is only available in the desktop app.");
}

export async function webdavSyncUpload(
  _config: WebDavConfig,
  _editorSettings?: unknown,
  _secretsPassphrase?: string,
): Promise<WebDavSyncSummary> {
  throw new Error("WebDAV sync is only available in the desktop app.");
}

export async function webdavSyncDownload(
  _config: WebDavConfig,
  _secretsPassphrase?: string,
): Promise<WebDavDownloadResult> {
  throw new Error("WebDAV sync is only available in the desktop app.");
}

export async function loadPinnedTreeNodeIds(): Promise<string[]> {
  return get("/api/app-settings/pinned-tree-node-ids");
}

export async function savePinnedTreeNodeIds(_ids: string[]): Promise<void> {
  return post("/api/app-settings/pinned-tree-node-ids", { ids: _ids });
}

// --- AI Conversations ---

export async function saveAiConversation(conversation: AiConversation): Promise<void> {
  return post("/api/ai/conversation", { conversation });
}

export async function loadAiConversations(): Promise<AiConversation[]> {
  return get("/api/ai/conversations");
}

export async function deleteAiConversation(id: string): Promise<void> {
  return del(`/api/ai/conversation/${id}`);
}

// ---------------------------------------------------------------------------
// SQL File Execution
// ---------------------------------------------------------------------------

export async function previewSqlFile(fileOrPath: string | File): Promise<SqlFilePreview> {
  if (typeof fileOrPath === "string") {
    // In web mode a raw path is not useful; throw a clear error
    throw new Error("previewSqlFile in web mode requires a File object, not a file path");
  }
  const formData = new FormData();
  formData.append("file", fileOrPath);
  const res = await fetch("/api/sql-file/preview", { method: "POST", body: formData });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function executeSqlFile(request: SqlFileRequest): Promise<void> {
  return post("/api/sql-file/execute", { request });
}

export async function inspectSqlImport(filePath: string): Promise<import("./tauri").SqlImportInspection> {
  return post("/api/sql-file/inspect", { filePath });
}

export async function materializeSqlImport(filePath: string, selectedTables: string[]): Promise<string> {
  return post("/api/sql-file/materialize", { filePath, selectedTables });
}

export async function cancelSqlFileExecution(executionId: string): Promise<boolean> {
  return post("/api/sql-file/cancel", { executionId });
}

export async function listenSqlFileProgress(_handler: (progress: SqlFileProgress) => void): Promise<() => void> {
  // For HTTP mode we need an executionId, but the tauri API does not take one.
  // The SSE endpoint requires a specific executionId. As a workaround we return
  // a no-op unlisten; callers that need progress in web mode should use
  // the web-specific SQL file progress listener instead.
  return () => {};
}

export async function pendingOpenSqlFiles(): Promise<string[]> {
  return [];
}

export async function pendingOpenDbFiles(): Promise<string[]> {
  return [];
}

export async function pendingOpenConnectionLinks(): Promise<string[]> {
  return [];
}

export async function readExternalSqlFile(_path: string): Promise<string> {
  throw new Error("Opening external SQL file paths is only available in the desktop app");
}

// ---------------------------------------------------------------------------
// Data Transfer
// ---------------------------------------------------------------------------

export async function startTransfer(
  request: TransferRequest,
  onProgress: (progress: TransferProgress) => void,
): Promise<void> {
  // 1. POST to start the transfer
  const res = await fetch("/api/transfer/start", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ request }),
  });
  if (!res.ok) throw new Error(await res.text());

  // 2. SSE to listen for progress
  return new Promise((resolve, reject) => {
    const es = new EventSource(`/api/transfer/progress/${request.transferId}`);
    es.onmessage = (e) => {
      const progress: TransferProgress = JSON.parse(e.data);
      onProgress(progress);
      if (progress.status === "done" || progress.status === "cancelled") {
        es.close();
        resolve();
      }
    };
    es.onerror = () => {
      es.close();
      reject(new Error("Transfer SSE connection failed"));
    };
  });
}

export async function cancelTransfer(transferId: string): Promise<void> {
  return post("/api/transfer/cancel", { transferId });
}

// ---------------------------------------------------------------------------
// Table File Import
// ---------------------------------------------------------------------------

export async function previewTableImportFile(
  fileOrPath: string | File,
  encoding?: string | null,
): Promise<TableImportPreview> {
  if (typeof fileOrPath === "string") {
    throw new Error("previewTableImportFile in web mode requires a File object, not a file path");
  }
  const formData = new FormData();
  formData.append("file", fileOrPath);
  if (encoding) formData.append("encoding", encoding);
  const res = await fetch("/api/import/preview", { method: "POST", body: formData });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export async function importTableFile(
  request: TableImportRequest,
  onProgress: (progress: TableImportProgress) => void,
): Promise<TableImportSummary> {
  // 1. POST to start the import
  const res = await fetch("/api/import/execute", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ request }),
  });
  if (!res.ok) throw new Error(await res.text());

  // 2. SSE to listen for progress
  return new Promise((resolve, reject) => {
    const es = new EventSource(`/api/import/progress/${request.importId}`);
    let summary: TableImportSummary | null = null;
    es.onmessage = (e) => {
      const progress: TableImportProgress = JSON.parse(e.data);
      onProgress(progress);
      if (progress.status === "done") {
        summary = {
          importId: progress.importId,
          rowsImported: progress.rowsImported,
          totalRows: progress.totalRows,
        };
        es.close();
        resolve(summary);
      } else if (progress.status === "error" || progress.status === "cancelled") {
        es.close();
        reject(new Error(progress.error || "Import failed"));
      }
    };
    es.onerror = () => {
      es.close();
      reject(new Error("Import SSE connection failed"));
    };
  });
}

export async function cancelTableImport(importId: string): Promise<boolean> {
  return post("/api/import/cancel", { importId });
}

// ---------------------------------------------------------------------------
// Database Export
// ---------------------------------------------------------------------------

export async function exportDatabaseSql(
  request: DatabaseExportRequest,
  onProgress: (progress: ExportProgress) => void,
): Promise<void> {
  // 1. POST to start the export
  const res = await fetch("/api/export/database", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ request }),
  });
  if (!res.ok) throw new Error(await res.text());

  // 2. SSE to listen for progress
  return new Promise((resolve, reject) => {
    const es = new EventSource(`/api/export/database/progress/${request.exportId}`);
    es.onmessage = (e) => {
      const progress: ExportProgress = JSON.parse(e.data);
      onProgress(progress);
      if (progress.status === "Done" || progress.status === "Error" || progress.status === "Cancelled") {
        es.close();
        resolve();
      }
    };
    es.onerror = () => {
      es.close();
      reject(new Error("Export SSE connection failed"));
    };
  });
}

export async function cancelDatabaseExport(exportId: string): Promise<void> {
  await post("/api/export/database/cancel", { exportId });
}

// --- Table Export ---

export async function startTableExport(
  request: TableExportRequest,
  onProgress: (progress: TableExportProgress) => void,
): Promise<TableExportProgress> {
  const { exportId } = request;

  return new Promise((resolve, reject) => {
    let started = false;
    let settled = false;
    const eventSource = new EventSource(`/api/export/table/progress/${exportId}`);

    const finish = (callback: () => void) => {
      if (settled) return;
      settled = true;
      eventSource.close();
      callback();
    };

    eventSource.onopen = () => {
      if (started) return;
      started = true;
      post("/api/export/table", { request }).catch((error) => {
        finish(() => reject(error));
      });
    };

    eventSource.onmessage = (event) => {
      const progress: TableExportProgress = JSON.parse(event.data);
      onProgress(progress);
      if (progress.status === "Done" || progress.status === "Error" || progress.status === "Cancelled") {
        if (progress.status === "Error") {
          finish(() => reject(new Error(progress.errorMessage || "Export failed")));
        } else if (progress.status === "Done") {
          // Trigger browser download
          downloadTableExportFile(exportId, request.format);
          finish(() => resolve(progress));
        } else {
          finish(() => resolve(progress));
        }
      }
    };

    eventSource.onerror = () => {
      finish(() => reject(new Error("Export progress connection lost")));
    };
  });
}

function downloadTableExportFile(exportId: string, format: string): void {
  const ext = format === "markdown" || format === "md" ? "md" : format;
  const a = document.createElement("a");
  a.href = `/api/export/table/download/${exportId}`;
  a.download = `table_export_${exportId}.${ext}`;
  a.click();
}

export async function cancelTableExport(exportId: string): Promise<void> {
  return post("/api/export/table/cancel", { exportId });
}

export async function exportQueryResultCsv(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  const { formatCsv } = await import("./exportFormats");
  const content = formatCsv(columns, rows as (string | number | boolean | null)[][]);
  const fileName = filePath.split(/[\\/]/).pop() || "export.csv";
  const blob = new Blob(["\uFEFF", content], { type: "text/csv;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

export async function exportTableDataCsv(_options: TableCsvExportOptions): Promise<number> {
  throw new Error("Streaming table CSV export is only available in the desktop runtime");
}

function downloadTextFile(filePath: string, fallbackFileName: string, content: string, mimeType: string): void {
  const fileName = filePath.split(/[\\/]/).pop() || fallbackFileName;
  const blob = new Blob(["\uFEFF", content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

export async function exportQueryResultXlsx(
  filePath: string,
  sheetName: string | undefined,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  const { buildXlsxWorkbook } = await import("./xlsxExport");
  const workbook = buildXlsxWorkbook({
    sheetName: sheetName || "Export",
    columns,
    rows,
  });
  const fileName = filePath.split(/[\\/]/).pop() || "export.xlsx";
  const blob = new Blob([new Uint8Array(workbook)], {
    type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  URL.revokeObjectURL(url);
}

export async function exportQueryResultJson(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  const result = await post<{ content: string }>("/api/export/query-result-json", { columns, rows });
  downloadTextFile(filePath, "export.json", result.content, "application/json;charset=utf-8");
}

export async function exportQueryResultMarkdown(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  const result = await post<{ content: string }>("/api/export/query-result-markdown", { columns, rows });
  downloadTextFile(filePath, "export.md", result.content, "text/markdown;charset=utf-8");
}

// ---------------------------------------------------------------------------
// Redis
// ---------------------------------------------------------------------------

export async function redisListDatabases(connectionId: string): Promise<RedisDatabaseInfo[]> {
  return post("/api/redis/list-databases", { connectionId });
}

export async function redisScanKeys(
  connectionId: string,
  db: number,
  cursor: number,
  pattern: string,
  count: number,
): Promise<RedisScanResult> {
  return post("/api/redis/scan-keys", { connectionId, db, cursor, pattern, count });
}

export async function redisScanValues(
  connectionId: string,
  db: number,
  cursor: number,
  pattern: string,
  query: string,
  count: number,
): Promise<RedisScanResult> {
  return post("/api/redis/scan-values", { connectionId, db, cursor, pattern, query, count });
}

export async function redisGetValue(connectionId: string, db: number, keyRaw: string): Promise<RedisValue> {
  return post("/api/redis/get-value", { connectionId, db, keyRaw });
}

export async function redisSetString(
  connectionId: string,
  db: number,
  keyRaw: string,
  value: string,
  ttl?: number,
): Promise<void> {
  return post("/api/redis/set-string", { connectionId, db, keyRaw, value, ttl });
}

export async function redisDeleteKey(connectionId: string, db: number, keyRaw: string): Promise<void> {
  return post("/api/redis/delete-key", { connectionId, db, keyRaw });
}

export async function redisRenameKey(
  connectionId: string,
  db: number,
  keyRaw: string,
  newKeyRaw: string,
): Promise<void> {
  return post("/api/redis/rename-key", { connectionId, db, keyRaw, newKeyRaw });
}

export async function redisHashSet(
  connectionId: string,
  db: number,
  keyRaw: string,
  field: string,
  value: string,
): Promise<void> {
  return post("/api/redis/hash-set", { connectionId, db, keyRaw, field, value });
}

export async function redisHashDel(connectionId: string, db: number, keyRaw: string, field: string): Promise<void> {
  return post("/api/redis/hash-del", { connectionId, db, keyRaw, field });
}

export async function redisListPush(connectionId: string, db: number, keyRaw: string, value: string): Promise<void> {
  return post("/api/redis/list-push", { connectionId, db, keyRaw, value });
}

export async function redisListSet(
  connectionId: string,
  db: number,
  keyRaw: string,
  index: number,
  value: string,
): Promise<void> {
  return post("/api/redis/list-set", { connectionId, db, keyRaw, index, value });
}

export async function redisListRemove(connectionId: string, db: number, keyRaw: string, index: number): Promise<void> {
  return post("/api/redis/list-remove", { connectionId, db, keyRaw, index });
}

export async function redisSetAdd(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return post("/api/redis/set-add", { connectionId, db, keyRaw, member });
}

export async function redisSetRemove(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return post("/api/redis/set-remove", { connectionId, db, keyRaw, member });
}

export async function redisZadd(
  connectionId: string,
  db: number,
  keyRaw: string,
  member: string,
  score: number,
): Promise<void> {
  return post("/api/redis/zadd", { connectionId, db, keyRaw, member, score });
}

export async function redisZrem(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return post("/api/redis/zrem", { connectionId, db, keyRaw, member });
}

export async function redisSetTtl(connectionId: string, db: number, keyRaw: string, ttl: number): Promise<void> {
  return post("/api/redis/set-ttl", { connectionId, db, keyRaw, ttl });
}

export async function redisDeleteKeys(connectionId: string, db: number, keyRaws: string[]): Promise<number> {
  return post("/api/redis/delete-keys", { connectionId, db, keyRaws });
}

export async function redisFlushDb(connectionId: string, db: number): Promise<void> {
  return post("/api/redis/flush-db", { connectionId, db });
}

export async function redisExecuteCommand(
  connectionId: string,
  db: number,
  command: string,
): Promise<RedisCommandResult> {
  return post("/api/redis/execute-command", { connectionId, db, command });
}

export async function redisMonitorSample(connectionId: string, seconds: number): Promise<string[]> {
  return post("/api/redis/monitor-sample", { connectionId, seconds });
}

export async function redisMonitorStart(
  connectionId: string,
  sessionId: string,
): Promise<import("./tauri").RedisLiveSessionInfo> {
  return post("/api/redis/monitor/start", { connectionId, sessionId });
}

export async function redisMonitorStop(sessionId: string): Promise<boolean> {
  const result = await post<{ stopped: boolean }>("/api/redis/monitor/stop", { sessionId });
  return result.stopped;
}

function listenRedisSse<T>(url: string, handler: (event: T) => void): UnlistenFn {
  const source = new EventSource(url);
  source.onmessage = (message) => {
    try {
      handler(JSON.parse(message.data) as T);
    } catch {
      // Ignore malformed live events and keep the stream open.
    }
  };
  return () => source.close();
}

export async function listenRedisMonitorEvents(
  sessionId: string,
  handler: (event: import("./tauri").RedisMonitorEvent) => void,
): Promise<UnlistenFn> {
  return listenRedisSse(`/api/redis/monitor/events/${encodeURIComponent(sessionId)}`, handler);
}

export async function redisPubsubStart(
  connectionId: string,
  sessionId: string,
  channels: string,
  patterns: string,
): Promise<import("./tauri").RedisLiveSessionInfo> {
  return post("/api/redis/pubsub/start", { connectionId, sessionId, channels, patterns });
}

export async function redisPubsubStop(sessionId: string): Promise<boolean> {
  const result = await post<{ stopped: boolean }>("/api/redis/pubsub/stop", { sessionId });
  return result.stopped;
}

export async function listenRedisPubsubEvents(
  sessionId: string,
  handler: (event: import("./tauri").RedisPubsubEvent) => void,
): Promise<UnlistenFn> {
  return listenRedisSse(`/api/redis/pubsub/events/${encodeURIComponent(sessionId)}`, handler);
}

export async function redisPublish(connectionId: string, channel: string, message: string): Promise<number> {
  return post("/api/redis/publish", { connectionId, channel, message });
}

export async function redisCopyKeys(
  sourceConnectionId: string,
  sourceDb: number,
  targetConnectionId: string,
  targetDb: number,
  keyRaws: string[],
  preserveTtl: boolean,
  overwrite: boolean,
): Promise<import("./tauri").RedisCopyKeysResult> {
  return post("/api/redis/copy-keys", {
    sourceConnectionId,
    sourceDb,
    targetConnectionId,
    targetDb,
    keyRaws,
    preserveTtl,
    overwrite,
  });
}

export async function redisLoadMore(
  connectionId: string,
  db: number,
  keyRaw: string,
  keyType: string,
  cursor: number,
  count: number,
): Promise<RedisValue> {
  return post("/api/redis/load-more", { connectionId, db, keyRaw, keyType, cursor, count });
}

// ---------------------------------------------------------------------------
// FTP
// ---------------------------------------------------------------------------

export async function redisSlowlogGet(
  connectionId: string,
  count: number,
): Promise<import("./tauri").RedisSlowlogEntry[]> {
  return post("/api/redis/slowlog-get", { connectionId, count });
}

export async function redisSlowlogLen(connectionId: string): Promise<number> {
  return post("/api/redis/slowlog-len", { connectionId });
}

export async function redisClientList(connectionId: string): Promise<import("./tauri").RedisClientEntry[]> {
  return post("/api/redis/client-list", { connectionId });
}

export async function redisClusterOverview(connectionId: string): Promise<import("./tauri").RedisClusterOverview> {
  return post("/api/redis/cluster-overview", { connectionId });
}

export type {
  FtpEntryKind,
  FtpEntry,
  FtpListOptions,
  FtpReadFileOptions,
  FtpWriteFileRequest,
  FtpDeleteRequest,
  FtpPathRequest,
  FtpRenameRequest,
  FtpFileContent,
} from "./tauri";

export async function s3ListBuckets(connectionId: string): Promise<import("./tauri").S3BucketInfo[]> {
  return post("/api/s3/list-buckets", { connectionId });
}

export async function s3ListObjects(
  connectionId: string,
  options: import("./tauri").S3ListObjectsOptions,
): Promise<import("./tauri").S3ListObjectsResult> {
  return post("/api/s3/list-objects", { connectionId, options });
}

export async function s3GetObject(
  connectionId: string,
  options: import("./tauri").S3GetObjectOptions,
): Promise<import("./tauri").S3ObjectContent> {
  return post("/api/s3/get-object", { connectionId, options });
}

export async function s3PresignGet(
  connectionId: string,
  request: import("./tauri").S3PresignGetRequest,
): Promise<import("./tauri").S3PresignGetResult> {
  return post("/api/s3/presign-get", { connectionId, request });
}

export async function s3PutObject(connectionId: string, request: import("./tauri").S3PutObjectRequest): Promise<void> {
  return post("/api/s3/put-object", { connectionId, request });
}

export async function s3DeleteObject(
  connectionId: string,
  request: import("./tauri").S3DeleteObjectRequest,
): Promise<void> {
  return post("/api/s3/delete-object", { connectionId, request });
}

export async function s3DownloadObject(
  connectionId: string,
  request: import("./tauri").S3DownloadObjectRequest,
): Promise<import("./tauri").S3DownloadObjectResult> {
  return post("/api/s3/download-object", { connectionId, request });
}

export async function s3CreatePrefix(
  connectionId: string,
  request: import("./tauri").S3CreatePrefixRequest,
): Promise<void> {
  await post("/api/s3/create-prefix", { connectionId, request });
}

export async function listenS3TransferProgress(
  _handler: (progress: import("./tauri").ObjectTransferProgress) => void,
): Promise<UnlistenFn> {
  return async () => {};
}

export async function ftpList(
  connectionId: string,
  options: import("./tauri").FtpListOptions,
): Promise<import("./tauri").FtpEntry[]> {
  return post("/api/ftp/list", { connectionId, options });
}

export async function ftpReadFile(
  connectionId: string,
  options: import("./tauri").FtpReadFileOptions,
): Promise<import("./tauri").FtpFileContent> {
  return post("/api/ftp/read-file", { connectionId, options });
}

export async function ftpDownloadFile(
  _connectionId: string,
  _request: import("./tauri").FtpDownloadRequest,
): Promise<import("./tauri").FtpDownloadSummary> {
  throw new Error("FTP native file download is only available in the desktop app");
}

export async function ftpWriteFile(
  connectionId: string,
  request: import("./tauri").FtpWriteFileRequest,
): Promise<void> {
  return post("/api/ftp/write-file", { connectionId, request });
}

export async function ftpDelete(connectionId: string, request: import("./tauri").FtpDeleteRequest): Promise<void> {
  return post("/api/ftp/delete", { connectionId, request });
}

export async function ftpMkdir(connectionId: string, request: import("./tauri").FtpPathRequest): Promise<void> {
  return post("/api/ftp/mkdir", { connectionId, request });
}

export async function ftpRename(connectionId: string, request: import("./tauri").FtpRenameRequest): Promise<void> {
  return post("/api/ftp/rename", { connectionId, request });
}

export async function listenFtpTransferProgress(
  _handler: (progress: import("./tauri").ObjectTransferProgress) => void,
): Promise<UnlistenFn> {
  return async () => {};
}

// ---------------------------------------------------------------------------
// SFTP
// ---------------------------------------------------------------------------

export type {
  SftpEntryKind,
  SftpEntry,
  SftpListOptions,
  SftpReadFileOptions,
  SftpSearchKind,
  SftpSearchOptions,
  SftpSearchResult,
  SftpWriteFileRequest,
  SftpDeleteRequest,
  SftpPathRequest,
  SftpRenameRequest,
  SftpFileContent,
  SftpTransferDirection,
  SftpTransferStatus,
  SftpTransferRequest,
  SftpTransferProgress,
  SftpTransferSummary,
} from "./tauri";

export async function sftpList(
  _connectionId: string,
  _options: import("./tauri").SftpListOptions,
): Promise<import("./tauri").SftpEntry[]> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpReadFile(
  _connectionId: string,
  _options: import("./tauri").SftpReadFileOptions,
): Promise<import("./tauri").SftpFileContent> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpReadLog(
  _connectionId: string,
  _options: import("./tauri").SftpReadLogOptions,
): Promise<import("./tauri").SftpLogContent> {
  throw new Error("SFTP log viewing is only available in the desktop app");
}

export async function sftpSearch(
  _connectionId: string,
  _searchId: string,
  _options: import("./tauri").SftpSearchOptions,
): Promise<import("./tauri").SftpSearchResult> {
  throw new Error("SFTP file search is only available in the desktop app");
}

export async function sftpCancelSearch(_searchId: string): Promise<boolean> {
  throw new Error("SFTP file search is only available in the desktop app");
}

export async function sftpWriteFile(
  _connectionId: string,
  _request: import("./tauri").SftpWriteFileRequest,
): Promise<void> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpDelete(_connectionId: string, _request: import("./tauri").SftpDeleteRequest): Promise<void> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpMkdir(_connectionId: string, _request: import("./tauri").SftpPathRequest): Promise<void> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpRename(_connectionId: string, _request: import("./tauri").SftpRenameRequest): Promise<void> {
  throw new Error("SFTP file browsing is only available in the desktop app");
}

export async function sftpDownloadFile(
  _connectionId: string,
  _request: import("./tauri").SftpTransferRequest,
): Promise<import("./tauri").SftpTransferSummary> {
  throw new Error("SFTP file transfer is only available in the desktop app");
}

export async function sftpUploadFile(
  _connectionId: string,
  _request: import("./tauri").SftpTransferRequest,
): Promise<import("./tauri").SftpTransferSummary> {
  throw new Error("SFTP file transfer is only available in the desktop app");
}

export async function sftpCancelTransfer(_transferId: string): Promise<boolean> {
  throw new Error("SFTP file transfer is only available in the desktop app");
}

export async function listenSftpTransferProgress(
  _handler: (progress: import("./tauri").SftpTransferProgress) => void,
): Promise<UnlistenFn> {
  throw new Error("SFTP file transfer is only available in the desktop app");
}

// ---------------------------------------------------------------------------
// Kafka
// ---------------------------------------------------------------------------

export type {
  KafkaTopicInfo,
  KafkaPartitionInfo,
  KafkaTopicMetadata,
  KafkaHeader,
  KafkaMessage,
  KafkaConsumeOptions,
  KafkaProduceRequest,
  KafkaProduceResult,
  KafkaCreateTopicRequest,
} from "./tauri";

export async function kafkaListTopics(connectionId: string): Promise<import("./tauri").KafkaTopicInfo[]> {
  return post("/api/kafka/list-topics", { connectionId });
}

export async function kafkaTopicMetadata(
  connectionId: string,
  topic: string,
): Promise<import("./tauri").KafkaTopicMetadata> {
  return post("/api/kafka/topic-metadata", { connectionId, topic });
}

export async function kafkaTopicConfigs(
  connectionId: string,
  topic: string,
): Promise<import("./tauri").KafkaTopicConfigEntry[]> {
  return post("/api/kafka/topic-configs", { connectionId, topic });
}

export async function kafkaConsumePreview(
  connectionId: string,
  options: import("./tauri").KafkaConsumeOptions,
): Promise<import("./tauri").KafkaMessage[]> {
  return post("/api/kafka/consume-preview", { connectionId, options });
}

export async function kafkaProduceMessage(
  connectionId: string,
  request: import("./tauri").KafkaProduceRequest,
): Promise<import("./tauri").KafkaProduceResult> {
  return post("/api/kafka/produce-message", { connectionId, request });
}

export async function kafkaCreateTopic(
  connectionId: string,
  request: import("./tauri").KafkaCreateTopicRequest,
): Promise<void> {
  return post("/api/kafka/create-topic", { connectionId, request });
}

export async function kafkaDeleteTopic(connectionId: string, topic: string): Promise<void> {
  return post("/api/kafka/delete-topic", { connectionId, topic });
}

export async function kafkaListConsumerGroups(
  connectionId: string,
): Promise<import("./tauri").KafkaConsumerGroupInfo[]> {
  return post("/api/kafka/list-consumer-groups", { connectionId });
}

export async function kafkaConsumerGroupLags(
  connectionId: string,
  query: import("./tauri").KafkaConsumerGroupLagQuery,
): Promise<import("./tauri").KafkaConsumerGroupLag[]> {
  return post("/api/kafka/consumer-group-lags", { connectionId, query });
}

export async function kafkaReplayMessages(
  connectionId: string,
  request: import("./tauri").KafkaReplayRequest,
): Promise<import("./tauri").KafkaReplayResult> {
  return post("/api/kafka/replay-messages", { connectionId, request });
}

export async function kafkaResetConsumerOffsets(
  connectionId: string,
  request: import("./tauri").KafkaOffsetResetRequest,
): Promise<import("./tauri").KafkaOffsetResetResult> {
  return post("/api/kafka/reset-consumer-offsets", { connectionId, request });
}

// ---------------------------------------------------------------------------
// Apache IoTDB
// ---------------------------------------------------------------------------

export async function kafkaListBrokers(connectionId: string): Promise<import("./tauri").KafkaBrokerInfo[]> {
  return post("/api/kafka/list-brokers", { connectionId });
}

export async function kafkaBrokerConfigs(
  connectionId: string,
  brokerId: number,
): Promise<import("./tauri").KafkaTopicConfigEntry[]> {
  return post("/api/kafka/broker-configs", { connectionId, brokerId });
}

export async function kafkaClusterHealth(
  connectionId: string,
  options: import("./tauri").KafkaClusterHealthOptions = {},
): Promise<import("./tauri").KafkaClusterHealth> {
  return post("/api/kafka/cluster-health", { connectionId, options });
}

export async function kafkaDescribeAcls(
  connectionId: string,
  request: import("./tauri").KafkaDescribeAclsRequest = {},
): Promise<import("./tauri").KafkaAclBinding[]> {
  return post("/api/kafka/describe-acls", { connectionId, request });
}

export type {
  IotdbDatabaseInfo,
  IotdbDeviceInfo,
  IotdbTimeseriesInfo,
  IotdbPreviewRequest,
  IotdbCreateTimeseriesRequest,
  IotdbMeasurementValue,
  IotdbInsertRecordRequest,
  IotdbDeleteDataRequest,
} from "./tauri";

export async function iotdbListDatabases(connectionId: string): Promise<import("./tauri").IotdbDatabaseInfo[]> {
  return post("/api/iotdb/list-databases", { connectionId });
}

export async function iotdbListDevices(
  connectionId: string,
  prefix?: string,
  limit?: number,
  offset?: number,
): Promise<import("./tauri").IotdbDeviceInfo[]> {
  return post("/api/iotdb/list-devices", { connectionId, prefix, limit, offset });
}

export async function iotdbListTimeseries(
  connectionId: string,
  prefix?: string,
  limit?: number,
  offset?: number,
): Promise<import("./tauri").IotdbTimeseriesInfo[]> {
  return post("/api/iotdb/list-timeseries", { connectionId, prefix, limit, offset });
}

export async function iotdbPreviewData(
  connectionId: string,
  request: import("./tauri").IotdbPreviewRequest,
): Promise<import("./tauri").IotdbPreviewResponse> {
  return post("/api/iotdb/preview-data", { connectionId, request });
}

export async function iotdbCreateTimeseries(
  connectionId: string,
  request: import("./tauri").IotdbCreateTimeseriesRequest,
): Promise<QueryResult> {
  return post("/api/iotdb/create-timeseries", { connectionId, request });
}

export async function iotdbDeleteTimeseries(connectionId: string, path: string): Promise<QueryResult> {
  return post("/api/iotdb/delete-timeseries", { connectionId, path });
}

export async function iotdbCreateAlignedTimeseries(
  connectionId: string,
  request: import("./tauri").IotdbCreateAlignedTimeseriesRequest,
): Promise<QueryResult> {
  return post("/api/iotdb/create-aligned-timeseries", { connectionId, request });
}

export async function iotdbInsertRecord(
  connectionId: string,
  request: import("./tauri").IotdbInsertRecordRequest,
): Promise<QueryResult> {
  return post("/api/iotdb/insert-record", { connectionId, request });
}

export async function iotdbDeleteData(
  connectionId: string,
  request: import("./tauri").IotdbDeleteDataRequest,
): Promise<QueryResult> {
  return post("/api/iotdb/delete-data", { connectionId, request });
}

export async function iotdbSetTtl(
  connectionId: string,
  request: import("./tauri").IotdbSetTtlRequest,
): Promise<QueryResult> {
  return post("/api/iotdb/set-ttl", { connectionId, request });
}

export async function iotdbImportCsv(
  connectionId: string,
  request: import("./tauri").IotdbCsvImportRequest,
): Promise<import("./tauri").IotdbCsvImportSummary> {
  return post("/api/iotdb/import-csv", { connectionId, request });
}

// ---------------------------------------------------------------------------
// RabbitMQ
// ---------------------------------------------------------------------------

export type {
  RabbitMqQueueInfo,
  RabbitMqExchangeInfo,
  RabbitMqMessage,
  RabbitMqHeader,
  RabbitMqPublishRequest,
  RabbitMqCreateQueueRequest,
  RabbitMqCreateExchangeRequest,
} from "./tauri";

export async function rabbitmqListQueues(connectionId: string): Promise<import("./tauri").RabbitMqQueueInfo[]> {
  return post("/api/rabbitmq/list-queues", { connectionId });
}

export async function rabbitmqListExchanges(connectionId: string): Promise<import("./tauri").RabbitMqExchangeInfo[]> {
  return post("/api/rabbitmq/list-exchanges", { connectionId });
}

export async function rabbitmqPeekMessages(
  connectionId: string,
  queue: string,
  count: number,
  requeue: boolean,
): Promise<import("./tauri").RabbitMqMessage[]> {
  return post("/api/rabbitmq/peek-messages", { connectionId, queue, count, requeue });
}

export async function rabbitmqPublishMessage(
  connectionId: string,
  request: import("./tauri").RabbitMqPublishRequest,
): Promise<void> {
  return post("/api/rabbitmq/publish-message", { connectionId, request });
}

export async function rabbitmqCreateQueue(
  connectionId: string,
  request: import("./tauri").RabbitMqCreateQueueRequest,
): Promise<void> {
  return post("/api/rabbitmq/create-queue", { connectionId, request });
}

export async function rabbitmqDeleteQueue(connectionId: string, queue: string): Promise<void> {
  return post("/api/rabbitmq/delete-queue", { connectionId, queue });
}

export async function rabbitmqPurgeQueue(connectionId: string, queue: string): Promise<number> {
  return post("/api/rabbitmq/purge-queue", { connectionId, queue });
}

export async function rabbitmqCreateExchange(
  connectionId: string,
  request: import("./tauri").RabbitMqCreateExchangeRequest,
): Promise<void> {
  return post("/api/rabbitmq/create-exchange", { connectionId, request });
}

export async function rabbitmqDeleteExchange(connectionId: string, exchange: string): Promise<void> {
  return post("/api/rabbitmq/delete-exchange", { connectionId, exchange });
}

export async function rabbitmqBindQueue(
  connectionId: string,
  queue: string,
  exchange: string,
  routingKey: string,
): Promise<void> {
  return post("/api/rabbitmq/bind-queue", { connectionId, queue, exchange, routingKey });
}

// ---------------------------------------------------------------------------
// ActiveMQ
// ---------------------------------------------------------------------------

export type {
  ActiveMqDestinationInfo,
  ActiveMqMessage,
  ActiveMqSubscribeOptions,
  ActiveMqPublishRequest,
  ActiveMqCreateDestinationRequest,
} from "./tauri";

export async function activemqListDestinations(
  connectionId: string,
  destinationType: string,
): Promise<import("./tauri").ActiveMqDestinationInfo[]> {
  return post("/api/activemq/list-destinations", { connectionId, destinationType });
}

export async function activemqBrowseMessages(
  connectionId: string,
  destinationType: string,
  destination: string,
  limit: number,
): Promise<import("./tauri").ActiveMqMessage[]> {
  return post("/api/activemq/browse-messages", { connectionId, destinationType, destination, limit });
}

export async function activemqSubscribePreview(
  connectionId: string,
  options: import("./tauri").ActiveMqSubscribeOptions,
): Promise<import("./tauri").ActiveMqMessage[]> {
  return post("/api/activemq/subscribe-preview", { connectionId, options });
}

export async function activemqPublishMessage(
  connectionId: string,
  request: import("./tauri").ActiveMqPublishRequest,
): Promise<void> {
  return post("/api/activemq/publish-message", { connectionId, request });
}

export async function activemqCreateDestination(
  connectionId: string,
  request: import("./tauri").ActiveMqCreateDestinationRequest,
): Promise<void> {
  return post("/api/activemq/create-destination", { connectionId, request });
}

export async function activemqDeleteDestination(
  connectionId: string,
  destinationType: string,
  destination: string,
): Promise<void> {
  return post("/api/activemq/delete-destination", { connectionId, destinationType, destination });
}

export async function activemqPurgeQueue(connectionId: string, queue: string): Promise<void> {
  return post("/api/activemq/purge-queue", { connectionId, queue });
}

export type {
  EtcdKeyEntry,
  EtcdListResult,
  EtcdKv,
  EtcdPutRequest,
  EtcdDeleteRequest,
  EtcdDeleteResult,
  EtcdWatchMode,
  EtcdWatchRequest,
  EtcdWatchInfo,
  EtcdWatchEvent,
} from "./tauri";

export async function etcdListKeys(connectionId: string, prefix: string): Promise<import("./tauri").EtcdListResult> {
  return post("/api/etcd/list-keys", { connectionId, prefix });
}
export async function etcdGetKey(connectionId: string, key: string): Promise<import("./tauri").EtcdKv> {
  return post("/api/etcd/get-key", { connectionId, key });
}
export async function etcdPutKey(connectionId: string, request: import("./tauri").EtcdPutRequest): Promise<void> {
  return post("/api/etcd/put-key", { connectionId, request });
}
export async function etcdDeleteKey(
  connectionId: string,
  request: import("./tauri").EtcdDeleteRequest,
): Promise<import("./tauri").EtcdDeleteResult> {
  return post("/api/etcd/delete-key", { connectionId, request });
}
export async function etcdStartWatch(
  _connectionId: string,
  _request: import("./tauri").EtcdWatchRequest,
): Promise<import("./tauri").EtcdWatchInfo> {
  throw new Error("etcd Watch is only available in the desktop app");
}
export async function etcdStopWatch(_watchId: string): Promise<boolean> {
  throw new Error("etcd Watch is only available in the desktop app");
}
export async function listenEtcdWatchEvents(
  _handler: (event: import("./tauri").EtcdWatchEvent) => void,
): Promise<UnlistenFn> {
  throw new Error("etcd Watch is only available in the desktop app");
}

// ---------------------------------------------------------------------------
// Prometheus
// ---------------------------------------------------------------------------

export type { PrometheusBuildInfo, PrometheusTarget, PrometheusQueryRequest, PrometheusQueryResult } from "./tauri";

export async function prometheusBuildInfo(connectionId: string): Promise<import("./tauri").PrometheusBuildInfo> {
  return post("/api/prometheus/build-info", { connectionId });
}

export async function prometheusListTargets(connectionId: string): Promise<import("./tauri").PrometheusTarget[]> {
  return post("/api/prometheus/list-targets", { connectionId });
}

export async function prometheusInstantQuery(
  connectionId: string,
  request: import("./tauri").PrometheusQueryRequest,
): Promise<import("./tauri").PrometheusQueryResult> {
  return post("/api/prometheus/instant-query", { connectionId, request });
}

// ---------------------------------------------------------------------------
// MQTT
// ---------------------------------------------------------------------------

export type {
  MqttMessage,
  MqttPublishRequest,
  MqttSubscribeOptions,
  MqttClearRetainedRequest,
  MqttClearRetainedResult,
  MqttWillInfo,
  MqttBrokerStatus,
} from "./tauri";

export async function mqttPublishMessage(
  connectionId: string,
  request: import("./tauri").MqttPublishRequest,
): Promise<void> {
  return post("/api/mqtt/publish-message", { connectionId, request });
}

export async function mqttSubscribePreview(
  connectionId: string,
  options: import("./tauri").MqttSubscribeOptions,
): Promise<import("./tauri").MqttMessage[]> {
  return post("/api/mqtt/subscribe-preview", { connectionId, options });
}

export async function mqttClearRetained(
  connectionId: string,
  request: import("./tauri").MqttClearRetainedRequest,
): Promise<import("./tauri").MqttClearRetainedResult> {
  return post("/api/mqtt/clear-retained", { connectionId, request });
}

export async function mqttBrokerStatus(connectionId: string): Promise<import("./tauri").MqttBrokerStatus> {
  return post("/api/mqtt/broker-status", { connectionId });
}

// ---------------------------------------------------------------------------
// NATS
// ---------------------------------------------------------------------------

export type {
  NatsHeader,
  NatsStreamInfo,
  NatsMessage,
  NatsPublishRequest,
  NatsSubscribeOptions,
  NatsCreateStreamRequest,
} from "./tauri";

export async function natsListStreams(connectionId: string): Promise<import("./tauri").NatsStreamInfo[]> {
  return post("/api/nats/list-streams", { connectionId });
}

export async function natsPublishMessage(
  connectionId: string,
  request: import("./tauri").NatsPublishRequest,
): Promise<void> {
  return post("/api/nats/publish-message", { connectionId, request });
}

export async function natsSubscribePreview(
  connectionId: string,
  options: import("./tauri").NatsSubscribeOptions,
): Promise<import("./tauri").NatsMessage[]> {
  return post("/api/nats/subscribe-preview", { connectionId, options });
}

export async function natsCreateStream(
  connectionId: string,
  request: import("./tauri").NatsCreateStreamRequest,
): Promise<void> {
  return post("/api/nats/create-stream", { connectionId, request });
}

export async function natsDeleteStream(connectionId: string, stream: string): Promise<void> {
  return post("/api/nats/delete-stream", { connectionId, stream });
}

export async function natsPurgeStream(connectionId: string, stream: string): Promise<void> {
  return post("/api/nats/purge-stream", { connectionId, stream });
}

// ---------------------------------------------------------------------------
// Pulsar
// ---------------------------------------------------------------------------

export type {
  PulsarNamespaceInfo,
  PulsarTopicInfo,
  PulsarMessage,
  PulsarPublishRequest,
  PulsarPublishResult,
  PulsarPreviewOptions,
  PulsarCreateTopicRequest,
} from "./tauri";

export async function pulsarListNamespaces(connectionId: string): Promise<import("./tauri").PulsarNamespaceInfo[]> {
  return post("/api/pulsar/list-namespaces", { connectionId });
}

export async function pulsarListTopics(
  connectionId: string,
  tenant: string,
  namespace: string,
): Promise<import("./tauri").PulsarTopicInfo[]> {
  return post("/api/pulsar/list-topics", { connectionId, tenant, namespace });
}

export async function pulsarPublishMessage(
  connectionId: string,
  request: import("./tauri").PulsarPublishRequest,
): Promise<import("./tauri").PulsarPublishResult> {
  return post("/api/pulsar/publish-message", { connectionId, request });
}

export async function pulsarPreviewMessages(
  connectionId: string,
  options: import("./tauri").PulsarPreviewOptions,
): Promise<import("./tauri").PulsarMessage[]> {
  return post("/api/pulsar/preview-messages", { connectionId, options });
}

export async function pulsarCreateTopic(
  connectionId: string,
  request: import("./tauri").PulsarCreateTopicRequest,
): Promise<void> {
  return post("/api/pulsar/create-topic", { connectionId, request });
}

export async function pulsarDeleteTopic(connectionId: string, topic: string): Promise<void> {
  return post("/api/pulsar/delete-topic", { connectionId, topic });
}

// ---------------------------------------------------------------------------
// RocketMQ
// ---------------------------------------------------------------------------

export type {
  RocketMqTopicInfo,
  RocketMqMessage,
  RocketMqPublishRequest,
  RocketMqCreateTopicRequest,
  RocketMqPreviewOptions,
} from "./tauri";

export async function rocketmqListTopics(connectionId: string): Promise<import("./tauri").RocketMqTopicInfo[]> {
  return post("/api/rocketmq/list-topics", { connectionId });
}

export async function rocketmqPreviewMessages(
  connectionId: string,
  options: import("./tauri").RocketMqPreviewOptions,
): Promise<import("./tauri").RocketMqMessage[]> {
  return post("/api/rocketmq/preview-messages", { connectionId, options });
}

export async function rocketmqPublishMessage(
  connectionId: string,
  request: import("./tauri").RocketMqPublishRequest,
): Promise<unknown> {
  return post("/api/rocketmq/publish-message", { connectionId, request });
}

export async function rocketmqCreateTopic(
  connectionId: string,
  request: import("./tauri").RocketMqCreateTopicRequest,
): Promise<void> {
  return post("/api/rocketmq/create-topic", { connectionId, request });
}

export async function rocketmqDeleteTopic(
  connectionId: string,
  topic: string,
  clusterName?: string | null,
): Promise<void> {
  return post("/api/rocketmq/delete-topic", { connectionId, topic, clusterName });
}

// ---------------------------------------------------------------------------
// Nacos
// ---------------------------------------------------------------------------

export type {
  NacosNamespaceInfo,
  NacosNamespaceMutation,
  NacosServiceInfo,
  NacosServiceMutation,
  NacosInstanceInfo,
  NacosInstanceMutation,
  NacosConfigInfo,
  NacosConfigQuery,
  NacosConfigMutation,
  NacosConfigHistoryInfo,
  NacosConfigHistoryQuery,
} from "./tauri";

export async function nacosReconnect(connectionId: string): Promise<void> {
  return post("/api/nacos/reconnect", { connectionId });
}

export async function nacosListNamespaces(connectionId: string): Promise<import("./tauri").NacosNamespaceInfo[]> {
  return post("/api/nacos/list-namespaces", { connectionId });
}

export async function nacosCreateNamespace(
  connectionId: string,
  request: import("./tauri").NacosNamespaceMutation,
): Promise<void> {
  return post("/api/nacos/create-namespace", { connectionId, request });
}

export async function nacosUpdateNamespace(
  connectionId: string,
  request: import("./tauri").NacosNamespaceMutation,
): Promise<void> {
  return post("/api/nacos/update-namespace", { connectionId, request });
}

export async function nacosDeleteNamespace(connectionId: string, namespaceId: string): Promise<void> {
  return post("/api/nacos/delete-namespace", { connectionId, namespaceId });
}

export async function nacosListServices(
  connectionId: string,
  namespaceId?: string | null,
  groupName?: string | null,
): Promise<import("./tauri").NacosServiceInfo[]> {
  return post("/api/nacos/list-services", { connectionId, namespaceId, groupName });
}

export async function nacosCreateService(
  connectionId: string,
  request: import("./tauri").NacosServiceMutation,
): Promise<void> {
  return post("/api/nacos/create-service", { connectionId, request });
}

export async function nacosGetService(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<import("./tauri").NacosServiceInfo> {
  return post("/api/nacos/get-service", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosUpdateService(
  connectionId: string,
  request: import("./tauri").NacosServiceMutation,
): Promise<void> {
  return post("/api/nacos/update-service", { connectionId, request });
}

export async function nacosDeleteService(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<void> {
  return post("/api/nacos/delete-service", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosListInstances(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<import("./tauri").NacosInstanceInfo[]> {
  return post("/api/nacos/list-instances", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosUpdateInstance(
  connectionId: string,
  request: import("./tauri").NacosInstanceMutation,
): Promise<void> {
  return post("/api/nacos/update-instance", { connectionId, request });
}

export async function nacosDeleteInstance(
  connectionId: string,
  request: import("./tauri").NacosInstanceMutation,
): Promise<void> {
  return post("/api/nacos/delete-instance", { connectionId, request });
}

export async function nacosListConfigs(
  connectionId: string,
  query: import("./tauri").NacosConfigQuery,
): Promise<import("./tauri").NacosConfigPage> {
  const { normalizeNacosConfigPage } = await import("@/lib/nacosConfigPage");
  return normalizeNacosConfigPage(await post("/api/nacos/list-configs", { connectionId, query }), query);
}

export async function nacosGetConfig(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
): Promise<string> {
  return post("/api/nacos/get-config", { connectionId, namespaceId, dataId, group });
}

export async function nacosPublishConfig(
  connectionId: string,
  request: import("./tauri").NacosConfigMutation,
): Promise<void> {
  return post("/api/nacos/publish-config", { connectionId, request });
}

export async function nacosDeleteConfig(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
): Promise<void> {
  return post("/api/nacos/delete-config", { connectionId, namespaceId, dataId, group });
}

export async function nacosListConfigHistory(
  connectionId: string,
  query: import("./tauri").NacosConfigHistoryQuery,
): Promise<import("./tauri").NacosConfigHistoryInfo[]> {
  return post("/api/nacos/list-config-history", { connectionId, query });
}

export async function nacosGetConfigHistory(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
  historyId: string,
): Promise<import("./tauri").NacosConfigHistoryInfo> {
  return post("/api/nacos/get-config-history", { connectionId, namespaceId, dataId, group, historyId });
}

export type { NacosConfigWatchRequest, NacosConfigWatchInfo, NacosConfigWatchEvent } from "./tauri";

export async function nacosStartConfigWatch(
  _connectionId: string,
  _request: import("./tauri").NacosConfigWatchRequest,
): Promise<import("./tauri").NacosConfigWatchInfo> {
  throw new Error("Nacos config long-polling listener is only available in the desktop app");
}

export async function nacosStopConfigWatch(_watchId: string): Promise<boolean> {
  throw new Error("Nacos config long-polling listener is only available in the desktop app");
}

export async function listenNacosConfigWatchEvents(
  _handler: (event: import("./tauri").NacosConfigWatchEvent) => void,
): Promise<UnlistenFn> {
  throw new Error("Nacos config long-polling listener is only available in the desktop app");
}

// ---------------------------------------------------------------------------
// ZooKeeper
// ---------------------------------------------------------------------------

export type {
  ZooKeeperNodeStat,
  ZooKeeperChildInfo,
  ZooKeeperNodeInfo,
  ZooKeeperNodeData,
  ZooKeeperDataEncoding,
  ZooKeeperCreateMode,
  ZooKeeperSetDataRequest,
  ZooKeeperCreateNodeRequest,
  ZooKeeperWatchMode,
  ZooKeeperWatchStatus,
  ZooKeeperWatchRequest,
  ZooKeeperWatchInfo,
  ZooKeeperWatchEvent,
} from "./tauri";

export async function zookeeperListChildren(
  connectionId: string,
  path: string,
): Promise<import("./tauri").ZooKeeperNodeInfo> {
  return post("/api/zookeeper/list-children", { connectionId, path });
}

export async function zookeeperGetData(
  connectionId: string,
  path: string,
): Promise<import("./tauri").ZooKeeperNodeData> {
  return post("/api/zookeeper/get-data", { connectionId, path });
}

export async function zookeeperSetData(
  connectionId: string,
  request: import("./tauri").ZooKeeperSetDataRequest,
): Promise<import("./tauri").ZooKeeperNodeStat> {
  return post("/api/zookeeper/set-data", { connectionId, request });
}

export async function zookeeperCreateNode(
  connectionId: string,
  request: import("./tauri").ZooKeeperCreateNodeRequest,
): Promise<import("./tauri").ZooKeeperNodeStat> {
  return post("/api/zookeeper/create-node", { connectionId, request });
}

export async function zookeeperDeleteNode(
  connectionId: string,
  path: string,
  expectedVersion?: number | null,
): Promise<void> {
  return post("/api/zookeeper/delete-node", { connectionId, path, expectedVersion });
}

export async function zookeeperStartWatch(
  _connectionId: string,
  _request: import("./tauri").ZooKeeperWatchRequest,
): Promise<import("./tauri").ZooKeeperWatchInfo> {
  throw new Error("ZooKeeper Watch is only available in the desktop app");
}

export async function zookeeperStopWatch(_watchId: string): Promise<boolean> {
  throw new Error("ZooKeeper Watch is only available in the desktop app");
}
export async function zookeeperExportSubtree(
  connectionId: string,
  path: string,
): Promise<import("./tauri").ZooKeeperExportPayload> {
  return post("/api/zookeeper/export-subtree", { connectionId, path });
}

export async function zookeeperImportNodes(
  connectionId: string,
  request: import("./tauri").ZooKeeperImportRequest,
): Promise<import("./tauri").ZooKeeperImportResult> {
  return post("/api/zookeeper/import-nodes", { connectionId, request });
}

export async function listenZooKeeperWatchEvents(
  _handler: (event: import("./tauri").ZooKeeperWatchEvent) => void,
): Promise<UnlistenFn> {
  throw new Error("ZooKeeper Watch is only available in the desktop app");
}

// ---------------------------------------------------------------------------
// MongoDB
// ---------------------------------------------------------------------------

export async function mongoListDatabases(connectionId: string): Promise<string[]> {
  return post("/api/mongo/list-databases", { connectionId });
}

export async function mongoListCollections(connectionId: string, database: string): Promise<string[]> {
  return post("/api/mongo/list-collections", { connectionId, database });
}

export async function elasticsearchListIndexHealth(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchIndexHealth[]> {
  return post("/api/mongo/list-index-health", { connectionId });
}

export async function elasticsearchClusterHealth(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchClusterHealth> {
  return post("/api/mongo/cluster-health", { connectionId });
}

export async function elasticsearchListShards(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchShardInfo[]> {
  return post("/api/mongo/list-shards", { connectionId });
}
export async function elasticsearchListAllocationOverview(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchAllocationOverview> {
  return post("/api/mongo/list-allocation-overview", { connectionId });
}

export async function elasticsearchListIlmPolicies(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchIlmPolicy[]> {
  return post("/api/mongo/list-ilm-policies", { connectionId });
}

export async function elasticsearchListIndexTemplates(
  connectionId: string,
): Promise<import("./tauri").ElasticsearchIndexTemplateInfo[]> {
  return post("/api/mongo/list-index-templates", { connectionId });
}

export async function elasticsearchGetIndexMapping(
  connectionId: string,
  index: string,
): Promise<import("./tauri").ElasticsearchIndexMapping> {
  return post("/api/mongo/get-index-mapping", { connectionId, index });
}

export async function mongoListCollectionStats(
  connectionId: string,
  database: string,
): Promise<import("./tauri").MongoCollectionStats[]> {
  return post("/api/mongo/list-collection-stats", { connectionId, database });
}

export async function mongoFindDocuments(
  connectionId: string,
  database: string,
  collection: string,
  skip: number,
  limit: number,
  filter?: string,
  sort?: string,
): Promise<MongoDocumentResult> {
  return post("/api/mongo/find-documents", { connectionId, database, collection, skip, limit, filter, sort });
}

export async function mongoAggregateDocuments(
  connectionId: string,
  database: string,
  collection: string,
  pipelineJson: string,
  maxRows?: number,
): Promise<MongoDocumentResult> {
  return post("/api/mongo/aggregate-documents", { connectionId, database, collection, pipelineJson, maxRows });
}

export async function mongoInsertDocument(
  connectionId: string,
  database: string,
  collection: string,
  docJson: string,
): Promise<string> {
  return post("/api/mongo/insert-document", { connectionId, database, collection, docJson });
}

export async function mongoInsertDocuments(
  connectionId: string,
  database: string,
  collection: string,
  docsJson: string,
): Promise<{ affected_rows: number }> {
  return post("/api/mongo/insert-documents", { connectionId, database, collection, docsJson });
}

export async function mongoUpdateDocument(
  connectionId: string,
  database: string,
  collection: string,
  id: string,
  docJson: string,
): Promise<number> {
  return post("/api/mongo/update-document", { connectionId, database, collection, id, docJson });
}

export async function mongoUpdateDocuments(
  connectionId: string,
  database: string,
  collection: string,
  filterJson: string,
  updateJson: string,
  many: boolean,
): Promise<{ affected_rows: number }> {
  return post("/api/mongo/update-documents", { connectionId, database, collection, filterJson, updateJson, many });
}

export async function mongoDeleteDocument(
  connectionId: string,
  database: string,
  collection: string,
  id: string,
): Promise<number> {
  return post("/api/mongo/delete-document", { connectionId, database, collection, id });
}

export async function mongoDeleteDocuments(
  connectionId: string,
  database: string,
  collection: string,
  filterJson: string,
  many: boolean,
): Promise<{ affected_rows: number }> {
  return post("/api/mongo/delete-documents", { connectionId, database, collection, filterJson, many });
}

// ---------------------------------------------------------------------------
// History
// ---------------------------------------------------------------------------

export async function saveHistory(entry: HistoryEntry): Promise<void> {
  return post("/api/history/save", { entry });
}

export async function loadHistory(limit: number, offset: number): Promise<HistoryEntry[]> {
  return get(`/api/history?${qs({ limit, offset })}`);
}

export async function clearHistory(): Promise<void> {
  return del("/api/history");
}

export async function deleteHistoryEntry(id: string): Promise<void> {
  return del(`/api/history/${id}`);
}

// ---------------------------------------------------------------------------
// Updates
// ---------------------------------------------------------------------------

export async function checkForUpdates(): Promise<UpdateInfo> {
  return get("/api/update/check");
}

export async function checkMcpServerStatus(): Promise<import("./tauri").McpServerStatus> {
  return {
    installed: false,
    npm_available: false,
    node_version: null,
    current_version: null,
    latest_version: null,
    update_available: false,
    bin_path: null,
    install_command: "npm install -g @dbx-app/mcp-server@latest --registry=https://registry.npmjs.org",
    update_command: "npm install -g @dbx-app/mcp-server@latest --registry=https://registry.npmjs.org",
    error: "MCP Server status is only available in the desktop app.",
  };
}

export async function getSystemProxyUrl(): Promise<string | null> {
  return null;
}

export async function networkDiagnose(_request: NetworkDiagnoseRequest): Promise<NetworkDiagnoseResult> {
  throw new Error("Network diagnostics is only available in the desktop app.");
}

export async function getAppVersion(): Promise<string> {
  const res: { version: string } = await get("/api/version");
  return res.version;
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

export async function saveSidebarLayout(layout: SidebarLayout): Promise<void> {
  return post("/api/layout/sidebar", { layout });
}

export async function loadSidebarLayout(): Promise<SidebarLayout | null> {
  return get("/api/layout/sidebar");
}

export async function refreshConnections(): Promise<void> {
  // Web mode doesn't maintain persistent connection pools — no-op
}
