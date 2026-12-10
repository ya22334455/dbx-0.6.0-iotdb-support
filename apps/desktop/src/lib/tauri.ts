import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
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
  SavedSqlFile,
  SavedSqlFolder,
  SavedSqlLibrary,
} from "@/types/database";
import type { AiConfig } from "@/stores/settingsStore";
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
  DataCompareFromTablesOptions,
  DataCompareFromTablesPreparation,
  DataCompareSyncPlan,
  DataCompareSyncPlanOptions,
  DataComparePreparation,
  DataComparePreparationOptions,
} from "@/lib/dataCompare";
import type { SchemaDiffPreparation, SchemaDiffPreparationOptions, TableDiff } from "@/lib/schemaDiff";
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

export interface AgentDriverInfo {
  db_type: string;
  label: string;
  version: string;
  size: number;
  installed: boolean;
  installed_version: string | null;
  update_available: boolean;
  jre: string;
  jre_installed: boolean;
}

export interface AgentDriverUpdateIssue {
  db_type: string;
  error: string;
}

export interface UpgradeAllAgentDriversResult {
  upgraded: number;
  failed: AgentDriverUpdateIssue[];
}

export interface AgentUpdateBlocker {
  db_type: string;
  label: string;
}

export type JavaRuntimeMode = "managed" | "system" | "custom";

export interface JavaRuntimeConfig {
  mode: JavaRuntimeMode;
  custom_java_path: string | null;
}

export interface DriverStoreUsageItem {
  id: string;
  bytes: number;
}

export interface DriverStoreUsage {
  total_bytes: number;
  jre_bytes: number;
  agent_driver_bytes: number;
  download_cache_bytes?: number;
  jdbc_plugin_bytes: number;
  jdbc_driver_bytes: number;
  jres: DriverStoreUsageItem[];
  agent_drivers: DriverStoreUsageItem[];
}

export type DriverRuntimeHealth = "healthy" | "warning" | "error";
export type DriverRuntimeStatus = "running" | "stopped" | "error" | "unknown";

export interface DriverRuntimeInfo {
  id: string;
  driver_key: string;
  label: string;
  kind: string;
  source: string;
  status: DriverRuntimeStatus;
  pid: number | null;
  memory_bytes: number | null;
  cpu_percent: number | null;
  uptime_seconds: number | null;
  version: string | null;
  last_error: string | null;
  can_stop: boolean;
  can_restart: boolean;
  control_unavailable_reason: string | null;
}

export interface DriverRuntimeSummary {
  running_count: number;
  total_memory_bytes: number;
  last_error: string | null;
  health: DriverRuntimeHealth;
  runtimes: DriverRuntimeInfo[];
}

export interface DesktopSettings {
  show_tray_icon: boolean;
  icon_theme: "default" | "black";
  ssh_command_favorites: Record<string, string[]>;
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

export interface QueryPagination {
  limit: number;
  offset: number;
  sessionId?: string;
}

export interface QueryPaginationExecutionPlanOptions {
  sql: string;
  queryBaseSql: string;
  databaseType?: DatabaseType;
  pagination: QueryPagination;
  useAgentCursor: boolean;
}

export interface QueryPaginationExecutionPlan {
  sqlToExecute: string;
  pageSql?: string;
  pageLimit?: number;
  pageOffset?: number;
  countSql?: string;
  useAgentResultSession: boolean;
}

export type QuerySortDirection = "asc" | "desc";

export interface SortedQuerySqlOptions {
  originalSql: string;
  databaseType?: DatabaseType;
  resultColumns: string[];
  columnIndex: number;
  column: string;
  direction: QuerySortDirection;
}

export interface QuerySqlBuildResult {
  ok: boolean;
  sql?: string;
  reason?: "empty" | "multi" | "not_select" | "unsupported" | "with";
}

export interface BuildExplainSqlOptions {
  databaseType?: DatabaseType;
  sql: string;
}

export interface ExplainSqlBuildResult {
  ok: boolean;
  sql?: string;
  reason?: "unsupported" | "empty" | "unsafe";
}

export interface DroppedFilePreviewSqlOptions {
  path: string;
  limit?: number;
}

export type XlsxCellValue = string | number | boolean | null;

export interface DriverInstallProgress {
  step: string;
  downloaded?: number;
  total?: number;
  db_type?: string;
  current?: number;
  total_drivers?: number;
}

export interface AiMessage {
  role: "user" | "assistant" | "system";
  content: string;
}

export interface AiCompletionRequest {
  config: AiConfig;
  systemPrompt: string;
  messages: AiMessage[];
  maxTokens?: number;
  temperature?: number;
}

export interface AiModelInfo {
  id: string;
  displayName?: string;
}

export interface SshTerminalOpenResult {
  session_id: string;
  host: string;
  port: number;
  user: string;
  layer_id: string;
  layer_name: string;
}

export interface SshTerminalEvent {
  session_id: string;
  data: string;
  stream: "stdout" | "stderr" | "system";
  done: boolean;
  error?: string;
  exit_status?: number;
}

export interface SshLocalForwardRequest {
  tunnel_id?: string;
  local_host: string;
  local_port: number;
  remote_host: string;
  remote_port: number;
}

export interface SshLocalForwardInfo {
  tunnel_id: string;
  connection_id: string;
  ssh_host: string;
  ssh_port: number;
  ssh_user: string;
  local_host: string;
  local_port: number;
  remote_host: string;
  remote_port: number;
  started_at_ms: number;
}

export interface SshTunnelProbeRequest {
  remote_host: string;
  remote_port: number;
}

export interface SshTunnelProbeResult {
  ssh_connected: boolean;
  target_reachable: boolean;
  elapsed_ms: number;
  message: string;
}

export async function aiComplete(request: AiCompletionRequest): Promise<string> {
  return invoke("ai_complete", { request });
}

export interface AiStreamChunk {
  session_id: string;
  delta: string;
  reasoning_delta?: string;
  done: boolean;
}

export async function aiStream(
  sessionId: string,
  request: AiCompletionRequest,
  onChunk: (chunk: AiStreamChunk) => void,
): Promise<void> {
  const unlisten: UnlistenFn = await listen<AiStreamChunk>("ai-stream-chunk", (event) => {
    if (event.payload.session_id === sessionId) {
      onChunk(event.payload);
      if (event.payload.done) unlisten();
    }
  });
  try {
    await invoke("ai_stream", { sessionId, request });
  } catch (e) {
    unlisten();
    throw e;
  }
}

export async function saveAiConfig(config: AiConfig): Promise<void> {
  return invoke("save_ai_config", { config });
}

export async function aiTestConnection(config: AiConfig): Promise<string> {
  return invoke("ai_test_connection", { config });
}

export async function aiListModels(config: AiConfig): Promise<AiModelInfo[]> {
  return invoke("ai_list_models", { config });
}

export async function aiCancelStream(sessionId: string): Promise<boolean> {
  return invoke("ai_cancel_stream", { sessionId });
}

export async function sshTerminalOpen(
  config: ConnectionConfig,
  cols: number,
  rows: number,
  term = "xterm-256color",
): Promise<SshTerminalOpenResult> {
  return invoke("ssh_terminal_open", { config, cols, rows, term });
}

export async function sshTerminalWrite(sessionId: string, data: string): Promise<void> {
  return invoke("ssh_terminal_write", { sessionId, data });
}

export async function sshTerminalResize(sessionId: string, cols: number, rows: number): Promise<void> {
  return invoke("ssh_terminal_resize", { sessionId, cols, rows });
}

export async function sshTerminalClose(sessionId: string): Promise<boolean> {
  return invoke("ssh_terminal_close", { sessionId });
}

// --- SSH Docker ---
export interface DockerContainerInfo {
  id: string;
  name: string;
  image: string;
  status: string;
  state: string;
  ports: string;
  created_at: string;
  command: string;
}

export interface DockerListOptions {
  all?: boolean;
}

export interface DockerLogsOptions {
  container: string;
  tail?: number | null;
  timestamps?: boolean;
}

export interface DockerLogsResult {
  container: string;
  content: string;
}

export type DockerContainerAction = "start" | "stop" | "restart";

export interface DockerContainerActionRequest {
  container: string;
  action: DockerContainerAction;
}

export interface DockerContainerActionResult {
  container: string;
  action: string;
  message: string;
}

export interface SshHostStats {
  hostname: string;
  cpu_percent: number | null;
  mem_used_mb: number | null;
  mem_total_mb: number | null;
  mem_percent: number | null;
  disk_used_gb: number | null;
  disk_total_gb: number | null;
  disk_percent: number | null;
  disk_mount: string;
  load_avg: string | null;
  uptime_secs: number | null;
}

export interface SshHostProcessInfo {
  pid: number;
  user: string;
  cpu_percent: number;
  mem_percent: number;
  rss_mb: number;
  command: string;
}

export interface SshListeningPortInfo {
  proto: string;
  local_addr: string;
  process: string;
}

export interface SshHostInspection {
  processes: SshHostProcessInfo[];
  ports: SshListeningPortInfo[];
}

export async function sshHostStats(connectionId: string): Promise<SshHostStats> {
  return invoke("ssh_host_stats", { connectionId });
}

export async function sshHostInspection(connectionId: string): Promise<SshHostInspection> {
  return invoke("ssh_host_inspection", { connectionId });
}

export async function sshDockerListContainers(
  connectionId: string,
  options: DockerListOptions = { all: true },
): Promise<DockerContainerInfo[]> {
  return invoke("ssh_docker_list_containers", { connectionId, options });
}

export async function sshDockerContainerLogs(
  connectionId: string,
  options: DockerLogsOptions,
): Promise<DockerLogsResult> {
  return invoke("ssh_docker_container_logs", { connectionId, options });
}

export async function sshDockerContainerAction(
  connectionId: string,
  request: DockerContainerActionRequest,
): Promise<DockerContainerActionResult> {
  return invoke("ssh_docker_container_action", { connectionId, request });
}

export async function listenSshTerminalEvents(handler: (event: SshTerminalEvent) => void): Promise<UnlistenFn> {
  return listen<SshTerminalEvent>("ssh-terminal-event", (event) => handler(event.payload));
}

export async function sshTunnelStart(
  connectionId: string,
  request: SshLocalForwardRequest,
): Promise<SshLocalForwardInfo> {
  return invoke("ssh_tunnel_start", { connectionId, request });
}

export async function sshTunnelList(connectionId: string): Promise<SshLocalForwardInfo[]> {
  return invoke("ssh_tunnel_list", { connectionId });
}

export async function sshTunnelStop(tunnelId: string): Promise<boolean> {
  return invoke("ssh_tunnel_stop", { tunnelId });
}

export async function sshTunnelProbe(
  connectionId: string,
  request: SshTunnelProbeRequest,
): Promise<SshTunnelProbeResult> {
  return invoke("ssh_tunnel_probe", { connectionId, request });
}

export async function loadAiConfig(): Promise<AiConfig | null> {
  return invoke("load_ai_config");
}

export async function loadDesktopSettings(): Promise<DesktopSettings> {
  return invoke("load_desktop_settings");
}

export async function saveDesktopSettings(settings: DesktopSettings): Promise<void> {
  return invoke("save_desktop_settings", { settings });
}

export async function webdavSyncTest(config: WebDavConfig): Promise<void> {
  return invoke("webdav_sync_test", { config });
}

export async function webdavPasswordStatus(config: WebDavConfig): Promise<WebDavPasswordStatus> {
  return invoke("webdav_password_status", { config });
}

export async function saveWebdavSavedPassword(config: WebDavConfig, password: string): Promise<void> {
  return invoke("save_webdav_saved_password", { config, password });
}

export async function forgetWebdavSavedPassword(config: WebDavConfig): Promise<void> {
  return invoke("forget_webdav_saved_password", { config });
}

export async function webdavSyncUpload(
  config: WebDavConfig,
  editorSettings?: unknown,
  secretsPassphrase?: string,
): Promise<WebDavSyncSummary> {
  return invoke("webdav_sync_upload", { config, editorSettings, secretsPassphrase });
}

export async function webdavSyncDownload(
  config: WebDavConfig,
  secretsPassphrase?: string,
): Promise<WebDavDownloadResult> {
  return invoke("webdav_sync_download", { config, secretsPassphrase });
}

export async function loadPinnedTreeNodeIds(): Promise<string[]> {
  return invoke("load_pinned_tree_node_ids");
}

export async function savePinnedTreeNodeIds(ids: string[]): Promise<void> {
  return invoke("save_pinned_tree_node_ids", { ids });
}

export async function listSystemFonts(): Promise<string[]> {
  return invoke("list_system_fonts");
}

export async function pendingOpenSqlFiles(): Promise<string[]> {
  return invoke("pending_open_sql_files");
}

export async function pendingOpenDbFiles(): Promise<string[]> {
  return invoke("pending_open_db_files");
}

export async function pendingOpenConnectionLinks(): Promise<string[]> {
  return invoke("pending_open_connection_links");
}

export async function readExternalSqlFile(path: string): Promise<string> {
  return invoke("read_external_sql_file", { path });
}

// --- AI Conversations ---

export interface AiChatMessage {
  role: string;
  content: string;
  reasoning?: string;
}

export interface AiConversation {
  id: string;
  title: string;
  connectionName: string;
  database: string;
  messages: AiChatMessage[];
  createdAt: string;
  updatedAt: string;
}

export async function saveAiConversation(conversation: AiConversation): Promise<void> {
  return invoke("save_ai_conversation", { conversation });
}

export async function loadAiConversations(): Promise<AiConversation[]> {
  return invoke("load_ai_conversations");
}

export async function deleteAiConversation(id: string): Promise<void> {
  return invoke("delete_ai_conversation", { id });
}

export async function testConnection(config: ConnectionConfig): Promise<string> {
  return invoke("test_connection", { config });
}

export async function connectDb(config: ConnectionConfig): Promise<string> {
  return invoke("connect_db", { config });
}

export async function connectionFinalProxyPort(config: ConnectionConfig): Promise<number> {
  return invoke("connection_final_proxy_port", { config });
}

export async function disconnectDb(connectionId: string): Promise<void> {
  return invoke("disconnect_db", { connectionId });
}

export async function closeDatabaseConnection(connectionId: string, database: string): Promise<boolean> {
  return invoke("close_database_connection", { connectionId, database });
}

export async function listDatabases(connectionId: string): Promise<DatabaseInfo[]> {
  return invoke("list_databases", { connectionId });
}

export async function saveSchemaCache(cacheKey: string, payload: unknown): Promise<void> {
  return invoke("save_schema_cache", { cacheKey, payload });
}

export async function loadSchemaCache<T = unknown>(cacheKey: string): Promise<T | null> {
  return invoke("load_schema_cache", { cacheKey });
}

export async function deleteSchemaCachePrefix(prefix: string): Promise<void> {
  return invoke("delete_schema_cache_prefix", { prefix });
}

export async function listTables(
  connectionId: string,
  database: string,
  schema: string,
  filter?: string,
  limit?: number,
): Promise<TableInfo[]> {
  return invoke("list_tables", { connectionId, database, schema, filter, limit });
}

export async function listObjects(connectionId: string, database: string, schema: string): Promise<ObjectInfo[]> {
  return invoke("list_objects", { connectionId, database, schema });
}

export async function listCompletionObjects(
  connectionId: string,
  database: string,
  schema: string,
): Promise<ObjectInfo[]> {
  return invoke("list_completion_objects", { connectionId, database, schema });
}

export async function getObjectSource(
  connectionId: string,
  database: string,
  schema: string,
  name: string,
  objectType: ObjectSourceKind,
): Promise<ObjectSource> {
  return invoke("get_object_source", { connectionId, database, schema, name, objectType });
}

export async function listSchemas(connectionId: string, database: string): Promise<string[]> {
  return invoke("list_schemas", { connectionId, database });
}

export async function getColumns(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<ColumnInfo[]> {
  return invoke("get_columns", { connectionId, database, schema, table });
}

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
  return invoke("execute_query", { connectionId, database, sql, schema, executionId, ...options });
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
  return invoke("execute_multi", { connectionId, database, sql, schema, executionId, ...options });
}

export async function refreshConnections(): Promise<void> {
  return invoke("refresh_connections");
}

export async function cancelQuery(executionId: string): Promise<boolean> {
  return invoke("cancel_query", { executionId });
}

export async function closeQuerySession(
  connectionId: string,
  database: string,
  sessionId: string,
  clientSessionId?: string,
): Promise<boolean> {
  return invoke("close_query_session", { connectionId, database, sessionId, clientSessionId });
}

export async function closeClientConnectionSession(
  connectionId: string,
  database: string,
  clientSessionId: string,
): Promise<boolean> {
  return invoke("close_client_connection_session", { connectionId, database, clientSessionId });
}

export async function executeBatch(
  connectionId: string,
  database: string,
  statements: string[],
  schema?: string,
  timeoutSecs?: number,
): Promise<QueryResult> {
  return invoke("execute_batch", { connectionId, database, statements, schema, timeoutSecs });
}

export async function executeScript(
  connectionId: string,
  database: string,
  sql: string,
  schema?: string,
): Promise<QueryResult> {
  return invoke("execute_script", { connectionId, database, sql, schema });
}

export async function executeInTransaction(
  connectionId: string,
  database: string,
  statements: string[],
  schema?: string,
): Promise<QueryResult> {
  return invoke("execute_in_transaction", { connectionId, database, statements, schema });
}

export async function analyzeSqlReferences(sql: string, dialect?: string): Promise<SqlReferenceAnalysis> {
  return invoke("analyze_sql_references", { sql, dialect });
}

export async function findStatementAtCursor(
  sql: string,
  cursorPos: number,
  databaseType?: DatabaseType,
): Promise<string> {
  return invoke("find_statement_at_cursor", { sql, cursorPos, databaseType });
}

export async function prepareQueryPaginationExecutionPlan(
  options: QueryPaginationExecutionPlanOptions,
): Promise<QueryPaginationExecutionPlan> {
  return invoke("prepare_query_pagination_execution_plan", { options });
}

export async function buildSortedQuerySql(options: SortedQuerySqlOptions): Promise<QuerySqlBuildResult> {
  return invoke("build_sorted_query_sql", { options });
}

export async function buildExplainSql(options: BuildExplainSqlOptions): Promise<ExplainSqlBuildResult> {
  return invoke("build_explain_sql", { options });
}

export async function buildDroppedFilePreviewSql(options: DroppedFilePreviewSqlOptions): Promise<string | undefined> {
  const result = await invoke<string | null>("build_dropped_file_preview_sql", { options });
  return result ?? undefined;
}

export async function buildTableSelectSql(options: BuildTableSelectSqlOptions): Promise<string> {
  return invoke("build_table_select_sql", { options });
}

export async function buildDatabaseSearchSql(options: DatabaseSearchSqlOptions): Promise<DatabaseSearchSql | null> {
  return invoke("build_database_search_sql", { options });
}

export async function buildSearchResultWhere(options: SearchResultWhereOptions): Promise<string> {
  return invoke("build_search_result_where", { options });
}

export async function buildRenameObjectSql(options: BuildRenameObjectSqlOptions): Promise<string> {
  return invoke("build_rename_object_sql", { options });
}

export async function buildCreateDatabaseSql(options: CreateDatabaseSqlOptions): Promise<string> {
  return invoke("build_create_database_sql", { options });
}

export async function buildDuckDbAttachDatabaseSql(path: string, name: string): Promise<string> {
  return invoke("build_duckdb_attach_database_sql", { options: { path, name } });
}

export async function buildDropObjectSql(options: DropObjectSqlOptions): Promise<string> {
  return invoke("build_drop_object_sql", { options });
}

export async function buildDropTableSql(options: TableAdminSqlOptions): Promise<string> {
  return invoke("build_drop_table_sql", { options });
}

export async function buildDropTableChildObjectSql(options: DropTableChildObjectSqlOptions): Promise<string> {
  return invoke("build_drop_table_child_object_sql", { options });
}

export async function buildEmptyTableSql(options: TableAdminSqlOptions): Promise<string> {
  return invoke("build_empty_table_sql", { options });
}

export async function buildTruncateTableSql(options: TableAdminSqlOptions): Promise<string> {
  return invoke("build_truncate_table_sql", { options });
}

export async function buildDropDatabaseSql(options: DatabaseNameSqlOptions): Promise<string> {
  return invoke("build_drop_database_sql", { options });
}

export async function buildCreateSchemaSql(options: SchemaNameSqlOptions): Promise<string> {
  return invoke("build_create_schema_sql", { options });
}

export async function buildDropSchemaSql(options: SchemaNameSqlOptions): Promise<string> {
  return invoke("build_drop_schema_sql", { options });
}

export async function buildDuplicateTableStructureSql(options: DuplicateTableStructureSqlOptions): Promise<string> {
  return invoke("build_duplicate_table_structure_sql", { options });
}

export async function buildExecutableObjectSourceStatements(
  input: BuildEditableObjectSourceSqlInput,
): Promise<string[]> {
  return invoke("build_executable_object_source_statements", { input });
}

export async function buildExecutableObjectSourceSql(input: BuildEditableObjectSourceSqlInput): Promise<string> {
  return invoke("build_executable_object_source_sql", { input });
}

export async function buildRoutineRenameObjectSourceStatements(
  input: BuildRoutineRenameObjectSourceInput,
): Promise<string[]> {
  return invoke("build_routine_rename_object_source_statements", { input });
}

export async function buildViewDdlSql(input: BuildViewDdlInput): Promise<string> {
  return invoke("build_view_ddl_sql", { input });
}

export async function buildTableStructureChangeSql(
  options: BuildTableStructureChangeSqlOptions,
): Promise<TableStructureChangeSql> {
  return invoke("build_table_structure_change_sql", { options });
}

export async function buildCreateTableSql(
  options: BuildTableStructureChangeSqlOptions,
): Promise<TableStructureChangeSql> {
  return invoke("build_create_table_sql", { options });
}

export async function buildSingleColumnAlterSql(
  options: BuildSingleColumnAlterSqlOptions,
): Promise<TableStructureChangeSql> {
  return invoke("build_single_column_alter_sql", { options });
}

export async function analyzeEditableQueryEditability(sql: string): Promise<QueryEditability> {
  return invoke("analyze_editable_query_editability", { sql });
}

export interface DataGridSavePreparation {
  validationError?: string;
  statements: string[];
  rollbackStatements: string[];
  executionSchema?: string;
}

export async function prepareDataGridSave(options: DataGridSaveStatementOptions): Promise<DataGridSavePreparation> {
  return invoke("prepare_data_grid_save", { options });
}

export async function buildDataGridCopyUpdateStatements(
  options: DataGridCopyUpdateStatementOptions,
): Promise<string[]> {
  return invoke("build_data_grid_copy_update_statements", { options });
}

export async function buildDataGridCopyInsertStatement(
  options: DataGridCopyInsertStatementOptions,
): Promise<string | undefined> {
  const result = await invoke<string | null>("build_data_grid_copy_insert_statement", { options });
  return result ?? undefined;
}

export async function buildDataGridContextFilterCondition(
  options: DataGridContextFilterConditionOptions,
): Promise<string | undefined> {
  const result = await invoke<string | null>("build_data_grid_context_filter_condition", { options });
  return result ?? undefined;
}

export async function buildDataGridColumnValueFilterCondition(
  options: DataGridColumnValueFilterConditionOptions,
): Promise<string | undefined> {
  const result = await invoke<string | null>("build_data_grid_column_value_filter_condition", { options });
  return result ?? undefined;
}

export async function buildDataGridCountSql(options: DataGridCountSqlOptions): Promise<string> {
  return invoke("build_data_grid_count_sql", { options });
}

export async function buildHiveTablePropertiesSql(options: HiveTablePropertiesSqlOptions): Promise<string> {
  return invoke("build_hive_table_properties_sql", { options });
}

export async function buildExportInsertStatements(options: BuildExportInsertStatementsOptions): Promise<string[]> {
  return invoke("build_export_insert_statements", { options });
}

export async function buildExportSqlInsert(options: BuildExportInsertStatementsOptions): Promise<string> {
  return invoke("build_export_sql_insert", { options });
}

export async function buildDatabaseSqlExport(options: BuildDatabaseSqlExportOptions): Promise<string> {
  return invoke("build_database_sql_export", { options });
}

export async function prepareDataCompare(options: DataComparePreparationOptions): Promise<DataComparePreparation> {
  return invoke("prepare_data_compare", { options });
}

export async function prepareDataCompareFromTables(
  options: DataCompareFromTablesOptions,
): Promise<DataCompareFromTablesPreparation> {
  return invoke("prepare_data_compare_from_tables", { options });
}

export async function prepareDataCompareMissingTarget(
  options: import("@/lib/dataCompare").DataCompareMissingTargetOptions,
): Promise<DataCompareFromTablesPreparation> {
  return invoke("prepare_data_compare_missing_target", { options });
}

export async function buildDataCompareSyncPlan(options: DataCompareSyncPlanOptions): Promise<DataCompareSyncPlan> {
  return invoke("build_data_compare_sync_plan", { options });
}

export async function listIndexes(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<IndexInfo[]> {
  return invoke("list_indexes", { connectionId, database, schema, table });
}

export async function listForeignKeys(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<ForeignKeyInfo[]> {
  return invoke("list_foreign_keys", { connectionId, database, schema, table });
}

export async function listTriggers(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<TriggerInfo[]> {
  return invoke("list_triggers", { connectionId, database, schema, table });
}

export async function getTableDdl(
  connectionId: string,
  database: string,
  schema: string,
  table: string,
): Promise<string> {
  return invoke("get_table_ddl", { connectionId, database, schema, table });
}

export async function prepareSchemaDiff(options: SchemaDiffPreparationOptions): Promise<SchemaDiffPreparation> {
  return invoke("prepare_schema_diff", { options });
}

export async function generateSchemaSyncSql(
  diffs: TableDiff[],
  databaseType: DatabaseType,
  targetSchema?: string,
): Promise<string> {
  return invoke("generate_schema_sync_sql", { diffs, databaseType, targetSchema });
}

export async function saveConnections(configs: ConnectionConfig[]): Promise<void> {
  return invoke("save_connections", { configs });
}

export async function loadConnections(): Promise<ConnectionConfig[]> {
  return invoke("load_connections");
}

export async function decryptConfig(payload: unknown, passphrase: string): Promise<string> {
  const { decryptConfig: decryptConfigPayload } = await import("@/lib/configCrypto");
  return decryptConfigPayload(payload as any, passphrase);
}

export async function listPlugins(): Promise<InstalledPlugin[]> {
  return invoke("list_plugins");
}

export async function listJdbcDrivers(): Promise<JdbcDriverInfo[]> {
  return invoke("list_jdbc_drivers");
}

export async function importJdbcDrivers(paths: (string | File)[]): Promise<JdbcDriverInfo[]> {
  if (paths.some((path) => typeof path !== "string")) {
    throw new Error("Desktop JDBC driver import requires local file paths");
  }
  return invoke("import_jdbc_drivers", { paths });
}

export async function deleteJdbcDriver(path: string): Promise<JdbcDriverInfo[]> {
  return invoke("delete_jdbc_driver", { path });
}

export async function jdbcPluginStatus(): Promise<JdbcPluginStatus> {
  return invoke("jdbc_plugin_status");
}

export async function installJdbcPlugin(): Promise<JdbcPluginStatus> {
  return invoke("install_jdbc_plugin");
}

export async function installJdbcPluginLocal(path: string | File): Promise<JdbcPluginStatus> {
  if (typeof path !== "string") {
    throw new Error("Desktop JDBC plugin install requires a local file path");
  }
  return invoke("install_jdbc_plugin_local", { path });
}

export async function uninstallJdbcPlugin(): Promise<JdbcPluginStatus> {
  return invoke("uninstall_jdbc_plugin");
}

export async function listInstalledAgentsLocal(): Promise<AgentDriverInfo[]> {
  return invoke("list_installed_agents_local");
}

export async function listInstalledAgents(): Promise<AgentDriverInfo[]> {
  return invoke("list_installed_agents");
}

export async function getDriverStoreUsage(): Promise<DriverStoreUsage> {
  return invoke("get_driver_store_usage");
}

export async function getDriverRuntimeSummary(): Promise<DriverRuntimeSummary> {
  return invoke("get_driver_runtime_summary");
}

export async function stopDriverRuntime(runtimeId: string): Promise<void> {
  return invoke("stop_driver_runtime", { runtimeId });
}

export async function restartDriverRuntime(runtimeId: string): Promise<void> {
  return invoke("restart_driver_runtime", { runtimeId });
}

export async function installAgent(dbType: string): Promise<void> {
  return invoke("install_agent", { dbType });
}

export async function upgradeAllAgents(): Promise<UpgradeAllAgentDriversResult> {
  return invoke("upgrade_all_agents");
}

export async function checkAgentUpdateBlockers(dbTypes: string[]): Promise<AgentUpdateBlocker[]> {
  return invoke("check_agent_update_blockers", { dbTypes });
}

export async function uninstallAgent(dbType: string): Promise<void> {
  return invoke("uninstall_agent", { dbType });
}

export async function getAgentJavaRuntimeConfig(): Promise<JavaRuntimeConfig> {
  return invoke("get_agent_java_runtime_config");
}

export async function setAgentJavaRuntimeConfig(config: JavaRuntimeConfig): Promise<JavaRuntimeConfig> {
  return invoke("set_agent_java_runtime_config", { config });
}

export async function invalidateAgentRegistryCache(): Promise<void> {
  return invoke("invalidate_agent_registry_cache");
}

export async function importAgentsFromZip(path: string | File): Promise<number> {
  if (typeof path !== "string") {
    throw new Error("Desktop offline ZIP import requires a local file path");
  }
  return invoke("import_agents_from_zip", { path });
}

export async function importAgentJar(dbType: string, path: string | File): Promise<void> {
  if (typeof path !== "string") {
    throw new Error("Desktop driver JAR import requires a local file path");
  }
  return invoke("import_agent_jar_cmd", { dbType, path });
}

export async function reinstallJre(jreKey?: string): Promise<void> {
  return invoke("reinstall_jre", { jreKey });
}

export async function uninstallJre(jreKey: string): Promise<void> {
  return invoke("uninstall_jre", { jreKey });
}

export async function listenAgentInstallProgress(
  handler: (progress: DriverInstallProgress) => void,
): Promise<UnlistenFn> {
  return listen<DriverInstallProgress>("agent-install-progress", (event) => handler(event.payload));
}

export async function loadSavedSqlLibrary(): Promise<SavedSqlLibrary> {
  return invoke("load_saved_sql_library");
}

export async function saveSavedSqlFolder(folder: SavedSqlFolder): Promise<SavedSqlFolder> {
  return invoke("save_saved_sql_folder", { folder });
}

export async function deleteSavedSqlFolder(id: string): Promise<void> {
  return invoke("delete_saved_sql_folder", { id });
}

export async function saveSavedSqlFile(file: SavedSqlFile): Promise<SavedSqlFile> {
  return invoke("save_saved_sql_file", { file });
}

export async function deleteSavedSqlFile(id: string): Promise<void> {
  return invoke("delete_saved_sql_file", { id });
}

export async function saveSidebarLayout(layout: import("@/types/database").SidebarLayout): Promise<void> {
  return invoke("save_sidebar_layout", { layout });
}

export async function loadSidebarLayout(): Promise<import("@/types/database").SidebarLayout | null> {
  return invoke("load_sidebar_layout");
}

// --- Updates ---
export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  portable_mode: boolean;
  release_name: string;
  release_url: string;
  release_notes: string;
}

export interface McpServerStatus {
  installed: boolean;
  npm_available: boolean;
  node_version: string | null;
  current_version: string | null;
  latest_version: string | null;
  update_available: boolean;
  bin_path: string | null;
  install_command: string;
  update_command: string;
  error: string | null;
}

export interface NetworkDiagnoseRequest {
  host: string;
  port?: number;
  url?: string;
  timeoutSecs?: number;
}

export interface NetworkDiagnoseStep {
  name: string;
  target: string;
  status: "ok" | "error" | "skipped";
  elapsedMs: number;
  detail: string;
}

export interface NetworkDiagnoseResult {
  target: string;
  steps: NetworkDiagnoseStep[];
}

export async function checkMcpServerStatus(): Promise<McpServerStatus> {
  return invoke("check_mcp_server_status");
}

export async function checkForUpdates(): Promise<UpdateInfo> {
  return invoke("check_for_updates");
}

export async function getSystemProxyUrl(): Promise<string | null> {
  return invoke("get_system_proxy_url");
}

export async function networkDiagnose(request: NetworkDiagnoseRequest): Promise<NetworkDiagnoseResult> {
  return invoke("network_diagnose", { request });
}

export async function getAppVersion(): Promise<string> {
  const { getVersion } = await import("@tauri-apps/api/app");
  return getVersion();
}

// --- Redis ---
export interface RedisKeyInfo {
  key_display: string;
  key_raw: string;
  key_type: string;
  ttl: number;
  size: number;
  value_preview: string;
}

export interface RedisDatabaseInfo {
  db: number;
  keys: number;
}

export interface RedisValue {
  key_display: string;
  key_raw: string;
  key_type: string;
  ttl: number;
  value_is_binary: boolean;
  value: any;
  total?: number;
  scan_cursor?: number;
}

export interface RedisScanResult {
  cursor: number;
  keys: RedisKeyInfo[];
  total_keys: number;
}

export type RedisCommandSafety = "allowed" | "confirm" | "blocked";

export interface RedisCommandResult {
  command: string;
  safety: RedisCommandSafety;
  value: any;
}

export interface RedisCopyKeyItemResult {
  key_display: string;
  key_raw: string;
  status: string;
  message: string | null;
  ttl_ms: number | null;
}

export interface RedisCopyKeysResult {
  total: number;
  copied: number;
  skipped: number;
  failed: number;
  items: RedisCopyKeyItemResult[];
}

export async function redisListDatabases(connectionId: string): Promise<RedisDatabaseInfo[]> {
  return invoke("redis_list_databases", { connectionId });
}

export async function redisScanKeys(
  connectionId: string,
  db: number,
  cursor: number,
  pattern: string,
  count: number,
): Promise<RedisScanResult> {
  return invoke("redis_scan_keys", { connectionId, db, cursor, pattern, count });
}

export async function redisScanValues(
  connectionId: string,
  db: number,
  cursor: number,
  pattern: string,
  query: string,
  count: number,
): Promise<RedisScanResult> {
  return invoke("redis_scan_values", { connectionId, db, cursor, pattern, query, count });
}

export async function redisGetValue(connectionId: string, db: number, keyRaw: string): Promise<RedisValue> {
  return invoke("redis_get_value", { connectionId, db, keyRaw });
}

export async function redisSetString(
  connectionId: string,
  db: number,
  keyRaw: string,
  value: string,
  ttl?: number,
): Promise<void> {
  return invoke("redis_set_string", { connectionId, db, keyRaw, value, ttl });
}

export async function redisDeleteKey(connectionId: string, db: number, keyRaw: string): Promise<void> {
  return invoke("redis_delete_key", { connectionId, db, keyRaw });
}

export async function redisRenameKey(
  connectionId: string,
  db: number,
  keyRaw: string,
  newKeyRaw: string,
): Promise<void> {
  return invoke("redis_rename_key", { connectionId, db, keyRaw, newKeyRaw });
}

export async function redisHashSet(
  connectionId: string,
  db: number,
  keyRaw: string,
  field: string,
  value: string,
): Promise<void> {
  return invoke("redis_hash_set", { connectionId, db, keyRaw, field, value });
}

export async function redisHashDel(connectionId: string, db: number, keyRaw: string, field: string): Promise<void> {
  return invoke("redis_hash_del", { connectionId, db, keyRaw, field });
}

export async function redisListPush(connectionId: string, db: number, keyRaw: string, value: string): Promise<void> {
  return invoke("redis_list_push", { connectionId, db, keyRaw, value });
}

export async function redisListSet(
  connectionId: string,
  db: number,
  keyRaw: string,
  index: number,
  value: string,
): Promise<void> {
  return invoke("redis_list_set", { connectionId, db, keyRaw, index, value });
}

export async function redisListRemove(connectionId: string, db: number, keyRaw: string, index: number): Promise<void> {
  return invoke("redis_list_remove", { connectionId, db, keyRaw, index });
}

export async function redisSetAdd(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return invoke("redis_set_add", { connectionId, db, keyRaw, member });
}

export async function redisSetRemove(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return invoke("redis_set_remove", { connectionId, db, keyRaw, member });
}

export async function redisZadd(
  connectionId: string,
  db: number,
  keyRaw: string,
  member: string,
  score: number,
): Promise<void> {
  return invoke("redis_zadd", { connectionId, db, keyRaw, member, score });
}

export async function redisZrem(connectionId: string, db: number, keyRaw: string, member: string): Promise<void> {
  return invoke("redis_zrem", { connectionId, db, keyRaw, member });
}

export async function redisSetTtl(connectionId: string, db: number, keyRaw: string, ttl: number): Promise<void> {
  return invoke("redis_set_ttl", { connectionId, db, keyRaw, ttl });
}

export async function redisDeleteKeys(connectionId: string, db: number, keyRaws: string[]): Promise<number> {
  return invoke("redis_delete_keys", { connectionId, db, keyRaws });
}

export async function redisFlushDb(connectionId: string, db: number): Promise<void> {
  return invoke("redis_flush_db", { connectionId, db });
}

export async function redisExecuteCommand(
  connectionId: string,
  db: number,
  command: string,
): Promise<RedisCommandResult> {
  return invoke("redis_execute_command", { connectionId, db, command });
}

export async function redisMonitorSample(connectionId: string, seconds: number): Promise<string[]> {
  return invoke("redis_monitor_sample", { connectionId, seconds });
}

export interface RedisLiveSessionInfo {
  session_id: string;
  endpoint: string;
  entry_only: boolean;
}

export interface RedisMonitorEvent {
  session_id: string;
  connection_id: string;
  status: string;
  line?: string | null;
  error?: string | null;
}

export interface RedisPubsubEvent {
  session_id: string;
  connection_id: string;
  status: string;
  channel?: string | null;
  pattern?: string | null;
  payload?: string | null;
  error?: string | null;
}

export async function redisMonitorStart(connectionId: string, sessionId: string): Promise<RedisLiveSessionInfo> {
  return invoke("redis_monitor_start", { connectionId, sessionId });
}

export async function redisMonitorStop(sessionId: string): Promise<boolean> {
  return invoke("redis_monitor_stop", { sessionId });
}

export async function listenRedisMonitorEvents(
  sessionId: string,
  handler: (event: RedisMonitorEvent) => void,
): Promise<UnlistenFn> {
  return listen<RedisMonitorEvent>("redis-monitor-event", (event) => {
    if (event.payload.session_id === sessionId) handler(event.payload);
  });
}

export async function redisPubsubStart(
  connectionId: string,
  sessionId: string,
  channels: string,
  patterns: string,
): Promise<RedisLiveSessionInfo> {
  return invoke("redis_pubsub_start", { connectionId, sessionId, channels, patterns });
}

export async function redisPubsubStop(sessionId: string): Promise<boolean> {
  return invoke("redis_pubsub_stop", { sessionId });
}

export async function listenRedisPubsubEvents(
  sessionId: string,
  handler: (event: RedisPubsubEvent) => void,
): Promise<UnlistenFn> {
  return listen<RedisPubsubEvent>("redis-pubsub-event", (event) => {
    if (event.payload.session_id === sessionId) handler(event.payload);
  });
}

export async function redisPublish(connectionId: string, channel: string, message: string): Promise<number> {
  return invoke("redis_publish", { connectionId, channel, message });
}

export async function redisCopyKeys(
  sourceConnectionId: string,
  sourceDb: number,
  targetConnectionId: string,
  targetDb: number,
  keyRaws: string[],
  preserveTtl: boolean,
  overwrite: boolean,
): Promise<RedisCopyKeysResult> {
  return invoke("redis_copy_keys", {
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
  return invoke("redis_load_more", { connectionId, db, keyRaw, keyType, cursor, count });
}

// --- FTP ---

export interface RedisSlowlogEntry {
  id: number;
  timestamp: number;
  duration_us: number;
  command: string;
  client: string;
  client_name: string;
}

export interface RedisClientEntry {
  id: string;
  addr: string;
  name: string;
  age: number;
  idle: number;
  flags: string;
  db: number;
  sub: number;
  psub: number;
  cmd: string;
  user: string;
  omem: number;
  qbuf: number;
}

export interface RedisClusterNode {
  id: string;
  endpoint: string;
  host: string;
  port: number;
  flags: string[];
  role: string;
  master_id?: string | null;
  link_state: string;
  slots: string[];
  connected: boolean;
  myself: boolean;
}

export interface RedisClusterSlotRange {
  start: number;
  end: number;
  master_host: string;
  master_port: number;
  master_id?: string | null;
  replica_count: number;
}

export interface RedisClusterOverview {
  mode: string;
  cluster_state?: string | null;
  cluster_slots_assigned?: number | null;
  cluster_slots_ok?: number | null;
  cluster_known_nodes?: number | null;
  cluster_size?: number | null;
  nodes: RedisClusterNode[];
  slots: RedisClusterSlotRange[];
}

export async function redisSlowlogGet(connectionId: string, count: number): Promise<RedisSlowlogEntry[]> {
  return invoke("redis_slowlog_get", { connectionId, count });
}

export async function redisSlowlogLen(connectionId: string): Promise<number> {
  return invoke("redis_slowlog_len", { connectionId });
}

export async function redisClientList(connectionId: string): Promise<RedisClientEntry[]> {
  return invoke("redis_client_list", { connectionId });
}

export async function redisClusterOverview(connectionId: string): Promise<RedisClusterOverview> {
  return invoke("redis_cluster_overview", { connectionId });
}

export type FtpEntryKind = "file" | "directory" | "symlink" | "unknown";

export interface FtpEntry {
  name: string;
  path: string;
  kind: FtpEntryKind;
  size?: number | null;
  modified?: string | null;
}

export interface FtpListOptions {
  path: string;
}

export interface FtpReadFileOptions {
  path: string;
  max_bytes?: number | null;
}

export interface FtpWriteFileRequest {
  path: string;
  content_base64: string;
}

export interface FtpDeleteRequest {
  path: string;
  directory: boolean;
}

export interface FtpPathRequest {
  path: string;
}

export interface FtpRenameRequest {
  from_path: string;
  to_path: string;
}

export interface FtpFileContent {
  path: string;
  content_base64: string;
  bytes: number;
}

export interface FtpDownloadRequest {
  remote_path: string;
  local_path: string;
  transfer_id?: string | null;
}

export interface FtpDownloadSummary {
  remote_path: string;
  local_path: string;
  bytes_transferred: number;
}

// --- S3 / MinIO / RustFS ---
export interface S3BucketInfo {
  name: string;
  creation_date: string | null;
}

export interface S3ObjectEntry {
  key: string;
  name: string;
  is_prefix: boolean;
  size: number | null;
  last_modified: string | null;
  etag: string | null;
  storage_class: string | null;
}

export interface S3ListObjectsResult {
  bucket: string;
  prefix: string;
  delimiter: string;
  entries: S3ObjectEntry[];
  is_truncated: boolean;
  next_continuation_token: string | null;
}

export interface S3ListObjectsOptions {
  bucket: string;
  prefix?: string | null;
  delimiter?: string | null;
  max_keys?: number | null;
  continuation_token?: string | null;
}

export interface S3ObjectContent {
  bucket: string;
  key: string;
  content_base64: string;
  bytes: number;
  truncated: boolean;
  content_type: string | null;
  etag: string | null;
  last_modified: string | null;
}

export interface S3GetObjectOptions {
  bucket: string;
  key: string;
  max_bytes?: number | null;
}

export interface S3PresignGetRequest {
  bucket: string;
  key: string;
  expires_secs: number;
}

export interface S3PresignGetResult {
  url: string;
  expires_secs: number;
}

export interface S3PutObjectRequest {
  bucket: string;
  key: string;
  content_base64: string;
  content_type?: string | null;
}

export interface S3DeleteObjectRequest {
  bucket: string;
  key: string;
}

export async function s3ListBuckets(connectionId: string): Promise<S3BucketInfo[]> {
  return invoke("s3_list_buckets", { connectionId });
}

export async function s3ListObjects(connectionId: string, options: S3ListObjectsOptions): Promise<S3ListObjectsResult> {
  return invoke("s3_list_objects", { connectionId, options });
}

export async function s3GetObject(connectionId: string, options: S3GetObjectOptions): Promise<S3ObjectContent> {
  return invoke("s3_get_object", { connectionId, options });
}

export async function s3PresignGet(connectionId: string, request: S3PresignGetRequest): Promise<S3PresignGetResult> {
  return invoke("s3_presign_get", { connectionId, request });
}

export async function s3PutObject(connectionId: string, request: S3PutObjectRequest): Promise<void> {
  return invoke("s3_put_object", { connectionId, request });
}

export async function s3DeleteObject(connectionId: string, request: S3DeleteObjectRequest): Promise<void> {
  return invoke("s3_delete_object", { connectionId, request });
}

export interface S3DownloadObjectRequest {
  bucket: string;
  key: string;
  path: string;
  transfer_id?: string | null;
}

export interface S3DownloadObjectResult {
  bucket: string;
  key: string;
  path: string;
  bytes: number;
  content_type?: string | null;
  etag?: string | null;
  last_modified?: string | null;
}

export interface S3CreatePrefixRequest {
  bucket: string;
  prefix: string;
}

export async function s3DownloadObject(
  connectionId: string,
  request: S3DownloadObjectRequest,
): Promise<S3DownloadObjectResult> {
  return invoke("s3_download_object", { connectionId, request });
}

export async function s3CreatePrefix(connectionId: string, request: S3CreatePrefixRequest): Promise<void> {
  return invoke("s3_create_prefix", { connectionId, request });
}

export interface ObjectTransferProgress {
  transfer_id: string;
  connection_id: string;
  direction: string;
  remote_path: string;
  local_path: string;
  bytes_transferred: number;
  total_bytes?: number | null;
  status: string;
  error?: string | null;
}

export async function listenS3TransferProgress(
  handler: (progress: ObjectTransferProgress) => void,
): Promise<UnlistenFn> {
  return listen<ObjectTransferProgress>("s3-transfer-progress", (event) => handler(event.payload));
}

export async function ftpList(connectionId: string, options: FtpListOptions): Promise<FtpEntry[]> {
  return invoke("ftp_list", { connectionId, options });
}

export async function ftpReadFile(connectionId: string, options: FtpReadFileOptions): Promise<FtpFileContent> {
  return invoke("ftp_read_file", { connectionId, options });
}

export async function ftpDownloadFile(connectionId: string, request: FtpDownloadRequest): Promise<FtpDownloadSummary> {
  return invoke("ftp_download_file", { connectionId, request });
}

export async function ftpWriteFile(connectionId: string, request: FtpWriteFileRequest): Promise<void> {
  return invoke("ftp_write_file", { connectionId, request });
}

export async function ftpDelete(connectionId: string, request: FtpDeleteRequest): Promise<void> {
  return invoke("ftp_delete", { connectionId, request });
}

export async function ftpMkdir(connectionId: string, request: FtpPathRequest): Promise<void> {
  return invoke("ftp_mkdir", { connectionId, request });
}

export async function ftpRename(connectionId: string, request: FtpRenameRequest): Promise<void> {
  return invoke("ftp_rename", { connectionId, request });
}

export async function listenFtpTransferProgress(
  handler: (progress: ObjectTransferProgress) => void,
): Promise<UnlistenFn> {
  return listen<ObjectTransferProgress>("ftp-transfer-progress", (event) => handler(event.payload));
}

// --- SFTP ---
export type SftpEntryKind = "file" | "directory" | "symlink" | "unknown";

export interface SftpEntry {
  name: string;
  path: string;
  kind: SftpEntryKind;
  size?: number | null;
  modified?: string | null;
}

export interface SftpListOptions {
  path: string;
}

export interface SftpReadFileOptions {
  path: string;
  max_bytes?: number | null;
}

export type SftpLogReadMode = { mode: "tail"; lines: number } | { mode: "follow"; offset: number };

export interface SftpReadLogOptions {
  path: string;
  mode: SftpLogReadMode;
  max_bytes: number;
}

export type SftpSearchKind = "all" | "file" | "directory";

export interface SftpSearchOptions {
  path: string;
  query: string;
  max_depth: number;
  max_results: number;
  kind: SftpSearchKind;
  extension?: string | null;
}

export interface SftpSearchResult {
  entries: SftpEntry[];
  scanned_directories: number;
  limit_reached: boolean;
  cancelled: boolean;
}

export interface SftpWriteFileRequest {
  path: string;
  content_base64: string;
}

export interface SftpDeleteRequest {
  path: string;
  directory: boolean;
}

export interface SftpPathRequest {
  path: string;
}

export interface SftpRenameRequest {
  from_path: string;
  to_path: string;
}

export interface SftpFileContent {
  path: string;
  content_base64: string;
  bytes: number;
}

export interface SftpLogContent {
  path: string;
  content_base64: string;
  bytes: number;
  start_offset: number;
  next_offset: number;
  file_size: number;
  has_more: boolean;
  reset: boolean;
  truncated_start: boolean;
}

export type SftpTransferDirection = "upload" | "download";
export type SftpTransferStatus = "started" | "running" | "done" | "error" | "cancelled";

export interface SftpTransferRequest {
  transfer_id: string;
  remote_path: string;
  local_path: string;
}

export interface SftpTransferProgress {
  transfer_id: string;
  connection_id: string;
  direction: SftpTransferDirection;
  remote_path: string;
  local_path: string;
  bytes_transferred: number;
  total_bytes?: number | null;
  status: SftpTransferStatus;
  error?: string | null;
}

export interface SftpTransferSummary {
  transfer_id: string;
  remote_path: string;
  local_path: string;
  bytes_transferred: number;
  total_bytes?: number | null;
}

export async function sftpList(connectionId: string, options: SftpListOptions): Promise<SftpEntry[]> {
  return invoke("sftp_list", { connectionId, options });
}

export async function sftpReadFile(connectionId: string, options: SftpReadFileOptions): Promise<SftpFileContent> {
  return invoke("sftp_read_file", { connectionId, options });
}

export async function sftpReadLog(connectionId: string, options: SftpReadLogOptions): Promise<SftpLogContent> {
  return invoke("sftp_read_log", { connectionId, options });
}

export async function sftpSearch(
  connectionId: string,
  searchId: string,
  options: SftpSearchOptions,
): Promise<SftpSearchResult> {
  return invoke("sftp_search", { connectionId, searchId, options });
}

export async function sftpCancelSearch(searchId: string): Promise<boolean> {
  return invoke("sftp_cancel_search", { searchId });
}

export async function sftpWriteFile(connectionId: string, request: SftpWriteFileRequest): Promise<void> {
  return invoke("sftp_write_file", { connectionId, request });
}

export async function sftpDelete(connectionId: string, request: SftpDeleteRequest): Promise<void> {
  return invoke("sftp_delete", { connectionId, request });
}

export async function sftpMkdir(connectionId: string, request: SftpPathRequest): Promise<void> {
  return invoke("sftp_mkdir", { connectionId, request });
}

export async function sftpRename(connectionId: string, request: SftpRenameRequest): Promise<void> {
  return invoke("sftp_rename", { connectionId, request });
}

export async function sftpDownloadFile(
  connectionId: string,
  request: SftpTransferRequest,
): Promise<SftpTransferSummary> {
  return invoke("sftp_download_file", { connectionId, request });
}

export async function sftpUploadFile(connectionId: string, request: SftpTransferRequest): Promise<SftpTransferSummary> {
  return invoke("sftp_upload_file", { connectionId, request });
}

export async function sftpCancelTransfer(transferId: string): Promise<boolean> {
  return invoke("sftp_cancel_transfer", { transferId });
}

export async function listenSftpTransferProgress(
  handler: (progress: SftpTransferProgress) => void,
): Promise<UnlistenFn> {
  return listen<SftpTransferProgress>("sftp-transfer-progress", (event) => handler(event.payload));
}

// --- Kafka ---
export interface KafkaTopicInfo {
  name: string;
  partitions: number;
  internal: boolean;
}

export interface KafkaPartitionInfo {
  partition: number;
  leader: number;
  replicas: number[];
  isr: number[];
  low_watermark: number;
  high_watermark: number;
}

export interface KafkaTopicMetadata {
  name: string;
  partitions: KafkaPartitionInfo[];
}

export interface KafkaHeader {
  key: string;
  value?: string | null;
  value_encoding?: string | null;
}

export interface KafkaMessage {
  topic: string;
  partition: number;
  offset: number;
  timestamp?: number | null;
  key?: string | null;
  key_encoding?: string | null;
  payload?: string | null;
  payload_encoding?: string | null;
  headers: KafkaHeader[];
}

export interface KafkaConsumeOptions {
  topic: string;
  partition?: number | null;
  offset?: number | null;
  start_mode?: "earliest" | "latest" | "custom" | null;
  limit?: number | null;
  timeout_ms?: number | null;
}

export interface KafkaProduceRequest {
  topic: string;
  key?: string | null;
  payload: string;
  partition?: number | null;
  headers: KafkaHeader[];
}

export interface KafkaProduceResult {
  topic: string;
  partition: number;
  offset: number;
}

export interface KafkaCreateTopicRequest {
  topic: string;
  partitions: number;
  replication_factor: number;
}

export async function kafkaListTopics(connectionId: string): Promise<KafkaTopicInfo[]> {
  return invoke("kafka_list_topics", { connectionId });
}

export async function kafkaTopicMetadata(connectionId: string, topic: string): Promise<KafkaTopicMetadata> {
  return invoke("kafka_topic_metadata", { connectionId, topic });
}

export interface KafkaTopicConfigEntry {
  name: string;
  value: string | null;
  source: string;
  is_read_only: boolean;
  is_default: boolean;
  is_sensitive: boolean;
}

export async function kafkaTopicConfigs(connectionId: string, topic: string): Promise<KafkaTopicConfigEntry[]> {
  return invoke("kafka_topic_configs", { connectionId, topic });
}

export async function kafkaConsumePreview(connectionId: string, options: KafkaConsumeOptions): Promise<KafkaMessage[]> {
  return invoke("kafka_consume_preview", { connectionId, options });
}

export async function kafkaProduceMessage(
  connectionId: string,
  request: KafkaProduceRequest,
): Promise<KafkaProduceResult> {
  return invoke("kafka_produce_message", { connectionId, request });
}

export async function kafkaCreateTopic(connectionId: string, request: KafkaCreateTopicRequest): Promise<void> {
  return invoke("kafka_create_topic", { connectionId, request });
}

export async function kafkaDeleteTopic(connectionId: string, topic: string): Promise<void> {
  return invoke("kafka_delete_topic", { connectionId, topic });
}

export interface KafkaConsumerGroupInfo {
  group_id: string;
  state: string;
  protocol: string;
  protocol_type: string;
  member_count: number;
}

export interface KafkaConsumerGroupLagQuery {
  topic: string;
  group_id?: string | null;
}

export interface KafkaPartitionLag {
  topic: string;
  partition: number;
  committed_offset: number | null;
  low_watermark: number;
  high_watermark: number;
  lag: number | null;
}

export interface KafkaConsumerGroupLag {
  group_id: string;
  state: string;
  protocol: string;
  protocol_type: string;
  member_count: number;
  total_lag: number;
  known_partition_count: number;
  unknown_partition_count: number;
  partitions: KafkaPartitionLag[];
}

export async function kafkaListConsumerGroups(connectionId: string): Promise<KafkaConsumerGroupInfo[]> {
  return invoke("kafka_list_consumer_groups", { connectionId });
}

export async function kafkaConsumerGroupLags(
  connectionId: string,
  query: KafkaConsumerGroupLagQuery,
): Promise<KafkaConsumerGroupLag[]> {
  return invoke("kafka_consumer_group_lags", { connectionId, query });
}

export interface KafkaReplayRequest {
  source_topic: string;
  target_topic: string;
  partition?: number | null;
  offset?: number | null;
  start_mode?: "earliest" | "latest" | "custom" | null;
  limit?: number | null;
  timeout_ms?: number | null;
  preserve_partition: boolean;
  target_partition?: number | null;
}

export interface KafkaReplayResult {
  source_topic: string;
  target_topic: string;
  requested: number;
  sent: number;
  results: KafkaProduceResult[];
}

export async function kafkaReplayMessages(
  connectionId: string,
  request: KafkaReplayRequest,
): Promise<KafkaReplayResult> {
  return invoke("kafka_replay_messages", { connectionId, request });
}

export type KafkaOffsetResetMode = "earliest" | "latest" | "offset";

export interface KafkaOffsetResetRequest {
  group_id: string;
  topic: string;
  partitions?: number[] | null;
  mode: KafkaOffsetResetMode;
  offset?: number | null;
}

export interface KafkaOffsetResetPartitionResult {
  partition: number;
  previous_offset: number | null;
  new_offset: number;
}

export interface KafkaOffsetResetResult {
  group_id: string;
  topic: string;
  mode: string;
  partitions: KafkaOffsetResetPartitionResult[];
}

export async function kafkaResetConsumerOffsets(
  connectionId: string,
  request: KafkaOffsetResetRequest,
): Promise<KafkaOffsetResetResult> {
  return invoke("kafka_reset_consumer_offsets", { connectionId, request });
}

// --- Apache IoTDB ---

export interface KafkaBrokerInfo {
  id: number;
  host: string;
  port: number;
}

export interface KafkaUnderReplicatedPartition {
  topic: string;
  partition: number;
  leader: number;
  replicas: number[];
  isr: number[];
  replica_count: number;
  isr_count: number;
  offline: boolean;
}

export interface KafkaClusterHealth {
  brokers: KafkaBrokerInfo[];
  topic_count: number;
  internal_topic_count: number;
  partition_count: number;
  under_replicated_count: number;
  offline_partition_count: number;
  under_replicated: KafkaUnderReplicatedPartition[];
  truncated: boolean;
}

export interface KafkaClusterHealthOptions {
  max_entries?: number | null;
  include_internal?: boolean | null;
}

export interface KafkaAclBinding {
  resource_type: string;
  resource_name: string;
  pattern_type: string;
  principal: string;
  host: string;
  operation: string;
  permission_type: string;
}

export interface KafkaDescribeAclsRequest {
  resource_type?: string | null;
  resource_name?: string | null;
  principal?: string | null;
  host?: string | null;
}

export async function kafkaListBrokers(connectionId: string): Promise<KafkaBrokerInfo[]> {
  return invoke("kafka_list_brokers", { connectionId });
}

export async function kafkaBrokerConfigs(connectionId: string, brokerId: number): Promise<KafkaTopicConfigEntry[]> {
  return invoke("kafka_broker_configs", { connectionId, brokerId });
}

export async function kafkaClusterHealth(
  connectionId: string,
  options: KafkaClusterHealthOptions = {},
): Promise<KafkaClusterHealth> {
  return invoke("kafka_cluster_health", { connectionId, options });
}

export async function kafkaDescribeAcls(
  connectionId: string,
  request: KafkaDescribeAclsRequest = {},
): Promise<KafkaAclBinding[]> {
  return invoke("kafka_describe_acls", { connectionId, request });
}

export interface IotdbDatabaseInfo {
  name: string;
  ttl?: string | null;
  schemaRegionGroupNum?: string | null;
  dataRegionGroupNum?: string | null;
}

export interface IotdbDeviceInfo {
  path: string;
  isAligned?: string | null;
  template?: string | null;
  ttl?: string | null;
}

export interface IotdbTimeseriesInfo {
  path: string;
  alias?: string | null;
  database?: string | null;
  dataType?: string | null;
  encoding?: string | null;
  compression?: string | null;
  tags?: string | null;
  attributes?: string | null;
}

export interface IotdbPreviewRequest {
  path: string;
  limit?: number | null;
  offset?: number | null;
  whereClause?: string | null;
  timeseriesPaths?: string[] | null;
}

export interface IotdbPreviewResponse {
  sql: string;
  result: QueryResult;
}

export interface IotdbCreateTimeseriesRequest {
  path: string;
  dataType: string;
  encoding: string;
  compression: string;
  alias?: string | null;
  tags: [string, string][];
  attributes: [string, string][];
}

export interface IotdbMeasurementValue {
  measurement: string;
  value: string;
}

export interface IotdbAlignedMeasurementRequest {
  measurement: string;
  dataType: string;
  encoding: string;
  compression: string;
}

export interface IotdbCreateAlignedTimeseriesRequest {
  device: string;
  measurements: IotdbAlignedMeasurementRequest[];
}

export interface IotdbInsertRecordRequest {
  device: string;
  timestamp: string;
  measurements: IotdbMeasurementValue[];
}

export interface IotdbDeleteDataRequest {
  path: string;
  whereClause: string;
}

export interface IotdbSetTtlRequest {
  path: string;
  ttlMs: number;
}

export interface IotdbCsvImportRequest {
  device: string;
  filePath: string;
  timestampColumn: string;
  batchSize?: number | null;
}

export interface IotdbCsvImportSummary {
  rowsInserted: number;
}

export async function iotdbListDatabases(connectionId: string): Promise<IotdbDatabaseInfo[]> {
  return invoke("iotdb_list_databases", { connectionId });
}

export async function iotdbListDevices(
  connectionId: string,
  prefix?: string,
  limit?: number,
  offset?: number,
): Promise<IotdbDeviceInfo[]> {
  return invoke("iotdb_list_devices", { connectionId, prefix, limit, offset });
}

export async function iotdbListTimeseries(
  connectionId: string,
  prefix?: string,
  limit?: number,
  offset?: number,
): Promise<IotdbTimeseriesInfo[]> {
  return invoke("iotdb_list_timeseries", { connectionId, prefix, limit, offset });
}

export async function iotdbPreviewData(
  connectionId: string,
  request: IotdbPreviewRequest,
): Promise<IotdbPreviewResponse> {
  return invoke("iotdb_preview_data", { connectionId, request });
}

export async function iotdbCreateTimeseries(
  connectionId: string,
  request: IotdbCreateTimeseriesRequest,
): Promise<QueryResult> {
  return invoke("iotdb_create_timeseries", { connectionId, request });
}

export async function iotdbDeleteTimeseries(connectionId: string, path: string): Promise<QueryResult> {
  return invoke("iotdb_delete_timeseries", { connectionId, path });
}

export async function iotdbCreateAlignedTimeseries(
  connectionId: string,
  request: IotdbCreateAlignedTimeseriesRequest,
): Promise<QueryResult> {
  return invoke("iotdb_create_aligned_timeseries", { connectionId, request });
}

export async function iotdbInsertRecord(connectionId: string, request: IotdbInsertRecordRequest): Promise<QueryResult> {
  return invoke("iotdb_insert_record", { connectionId, request });
}

export async function iotdbDeleteData(connectionId: string, request: IotdbDeleteDataRequest): Promise<QueryResult> {
  return invoke("iotdb_delete_data", { connectionId, request });
}

export async function iotdbSetTtl(connectionId: string, request: IotdbSetTtlRequest): Promise<QueryResult> {
  return invoke("iotdb_set_ttl", { connectionId, request });
}

export async function iotdbImportCsv(
  connectionId: string,
  request: IotdbCsvImportRequest,
): Promise<IotdbCsvImportSummary> {
  return invoke("iotdb_import_csv", { connectionId, request });
}

// --- RabbitMQ ---
export interface RabbitMqQueueInfo {
  name: string;
  vhost: string;
  messages: number;
  consumers: number;
  durable: boolean;
}

export interface RabbitMqExchangeInfo {
  name: string;
  vhost: string;
  exchange_type: string;
  durable: boolean;
  auto_delete: boolean;
  internal: boolean;
}

export interface RabbitMqMessage {
  routing_key: string;
  exchange: string;
  redelivered: boolean;
  payload: string;
  payload_encoding: string;
  properties: unknown;
}

export interface RabbitMqHeader {
  key: string;
  value: string;
}

export interface RabbitMqPublishRequest {
  exchange: string;
  routing_key: string;
  payload: string;
  content_type?: string | null;
  headers: RabbitMqHeader[];
}

export interface RabbitMqCreateQueueRequest {
  queue: string;
  durable: boolean;
  auto_delete: boolean;
}

export interface RabbitMqCreateExchangeRequest {
  exchange: string;
  exchange_type: string;
  durable: boolean;
  auto_delete: boolean;
}

export async function rabbitmqListQueues(connectionId: string): Promise<RabbitMqQueueInfo[]> {
  return invoke("rabbitmq_list_queues", { connectionId });
}

export async function rabbitmqListExchanges(connectionId: string): Promise<RabbitMqExchangeInfo[]> {
  return invoke("rabbitmq_list_exchanges", { connectionId });
}

export async function rabbitmqPeekMessages(
  connectionId: string,
  queue: string,
  count: number,
  requeue: boolean,
): Promise<RabbitMqMessage[]> {
  return invoke("rabbitmq_peek_messages", { connectionId, queue, count, requeue });
}

export async function rabbitmqPublishMessage(connectionId: string, request: RabbitMqPublishRequest): Promise<void> {
  return invoke("rabbitmq_publish_message", { connectionId, request });
}

export async function rabbitmqCreateQueue(connectionId: string, request: RabbitMqCreateQueueRequest): Promise<void> {
  return invoke("rabbitmq_create_queue", { connectionId, request });
}

export async function rabbitmqDeleteQueue(connectionId: string, queue: string): Promise<void> {
  return invoke("rabbitmq_delete_queue", { connectionId, queue });
}

export async function rabbitmqPurgeQueue(connectionId: string, queue: string): Promise<number> {
  return invoke("rabbitmq_purge_queue", { connectionId, queue });
}

export async function rabbitmqCreateExchange(
  connectionId: string,
  request: RabbitMqCreateExchangeRequest,
): Promise<void> {
  return invoke("rabbitmq_create_exchange", { connectionId, request });
}

export async function rabbitmqDeleteExchange(connectionId: string, exchange: string): Promise<void> {
  return invoke("rabbitmq_delete_exchange", { connectionId, exchange });
}

export async function rabbitmqBindQueue(
  connectionId: string,
  queue: string,
  exchange: string,
  routingKey: string,
): Promise<void> {
  return invoke("rabbitmq_bind_queue", { connectionId, queue, exchange, routingKey });
}

// --- ActiveMQ ---
export interface ActiveMqDestinationInfo {
  name: string;
  destination_type: string;
  queue_size: number;
  consumer_count: number;
  enqueue_count: number;
  dequeue_count: number;
}

export interface ActiveMqMessage {
  message_id: string;
  destination: string;
  payload: string;
  properties: unknown;
}

export interface ActiveMqSubscribeOptions {
  destination_type: string;
  destination: string;
  limit?: number | null;
  timeout_ms?: number | null;
}

export interface ActiveMqPublishRequest {
  destination_type: string;
  destination: string;
  payload: string;
}

export interface ActiveMqCreateDestinationRequest {
  destination_type: string;
  destination: string;
}

export async function activemqListDestinations(
  connectionId: string,
  destinationType: string,
): Promise<ActiveMqDestinationInfo[]> {
  return invoke("activemq_list_destinations", { connectionId, destinationType });
}

export async function activemqBrowseMessages(
  connectionId: string,
  destinationType: string,
  destination: string,
  limit: number,
): Promise<ActiveMqMessage[]> {
  return invoke("activemq_browse_messages", { connectionId, destinationType, destination, limit });
}

export async function activemqSubscribePreview(
  connectionId: string,
  options: ActiveMqSubscribeOptions,
): Promise<ActiveMqMessage[]> {
  return invoke("activemq_subscribe_preview", { connectionId, options });
}

export async function activemqPublishMessage(connectionId: string, request: ActiveMqPublishRequest): Promise<void> {
  return invoke("activemq_publish_message", { connectionId, request });
}

export async function activemqCreateDestination(
  connectionId: string,
  request: ActiveMqCreateDestinationRequest,
): Promise<void> {
  return invoke("activemq_create_destination", { connectionId, request });
}

export async function activemqDeleteDestination(
  connectionId: string,
  destinationType: string,
  destination: string,
): Promise<void> {
  return invoke("activemq_delete_destination", { connectionId, destinationType, destination });
}

export async function activemqPurgeQueue(connectionId: string, queue: string): Promise<void> {
  return invoke("activemq_purge_queue", { connectionId, queue });
}

// --- etcd ---
export interface EtcdKeyEntry {
  key: string;
  is_prefix: boolean;
  child_count: number | null;
}

export interface EtcdListResult {
  prefix: string;
  entries: EtcdKeyEntry[];
}

export interface EtcdKv {
  key: string;
  value: string;
  value_encoding: string;
  create_revision: number;
  mod_revision: number;
  version: number;
  lease: number;
}

export interface EtcdPutRequest {
  key: string;
  value: string;
  value_encoding?: string;
}

export interface EtcdDeleteRequest {
  key: string;
  prefix?: boolean;
}

export interface EtcdDeleteResult {
  deleted: number;
}

export type EtcdWatchMode = "key" | "prefix";

export interface EtcdWatchRequest {
  watch_id: string;
  key: string;
  mode: EtcdWatchMode;
}

export interface EtcdWatchInfo {
  watch_id: string;
  connection_id: string;
  key: string;
  mode: EtcdWatchMode;
  started_at_ms: number;
}

export interface EtcdWatchEvent {
  watch_id: string;
  connection_id: string;
  watched_key: string;
  mode: EtcdWatchMode;
  status: "started" | "event" | "stopped" | "error";
  event_type: "PUT" | "DELETE" | null;
  event_key: string | null;
  value: string | null;
  value_encoding: string | null;
  prev_value: string | null;
  prev_value_encoding: string | null;
  mod_revision: number | null;
  version: number | null;
  header_revision: number | null;
  error: string | null;
  at_ms: number;
}

export async function etcdListKeys(connectionId: string, prefix: string): Promise<EtcdListResult> {
  return invoke("etcd_list_keys", { connectionId, prefix });
}

export async function etcdGetKey(connectionId: string, key: string): Promise<EtcdKv> {
  return invoke("etcd_get_key", { connectionId, key });
}

export async function etcdPutKey(connectionId: string, request: EtcdPutRequest): Promise<void> {
  return invoke("etcd_put_key", { connectionId, request });
}

export async function etcdDeleteKey(connectionId: string, request: EtcdDeleteRequest): Promise<EtcdDeleteResult> {
  return invoke("etcd_delete_key", { connectionId, request });
}

export async function etcdStartWatch(connectionId: string, request: EtcdWatchRequest): Promise<EtcdWatchInfo> {
  return invoke("etcd_start_watch", { connectionId, request });
}

export async function etcdStopWatch(watchId: string): Promise<boolean> {
  return invoke("etcd_stop_watch", { watchId });
}

export async function listenEtcdWatchEvents(handler: (event: EtcdWatchEvent) => void): Promise<UnlistenFn> {
  return listen<EtcdWatchEvent>("etcd-watch-event", (event) => handler(event.payload));
}

// --- Prometheus ---
export interface PrometheusBuildInfo {
  version: string;
  revision: string;
  branch: string;
  build_user: string;
  build_date: string;
  go_version: string;
  raw: unknown;
}

export interface PrometheusTarget {
  job: string;
  instance: string;
  health: string;
  scrape_url: string;
  last_error: string;
  last_scrape: string;
  last_scrape_duration: number | null;
  labels: unknown;
  raw: unknown;
}

export interface PrometheusQueryRequest {
  query: string;
  time?: string | null;
  timeout_secs?: number | null;
}

export interface PrometheusQueryResult {
  result_type: string;
  result: unknown;
  raw: unknown;
}

export async function prometheusBuildInfo(connectionId: string): Promise<PrometheusBuildInfo> {
  return invoke("prometheus_build_info", { connectionId });
}

export async function prometheusListTargets(connectionId: string): Promise<PrometheusTarget[]> {
  return invoke("prometheus_list_targets", { connectionId });
}

export async function prometheusInstantQuery(
  connectionId: string,
  request: PrometheusQueryRequest,
): Promise<PrometheusQueryResult> {
  return invoke("prometheus_instant_query", { connectionId, request });
}

// --- MQTT ---
export interface MqttMessage {
  topic: string;
  payload: string;
  payload_encoding: string;
  qos: number;
  retain: boolean;
}

export interface MqttPublishRequest {
  topic: string;
  payload: string;
  qos?: number | null;
  retain: boolean;
}

export interface MqttSubscribeOptions {
  topic_filter: string;
  qos?: number | null;
  limit?: number | null;
  timeout_ms?: number | null;
}

export async function mqttPublishMessage(connectionId: string, request: MqttPublishRequest): Promise<void> {
  return invoke("mqtt_publish_message", { connectionId, request });
}

export async function mqttSubscribePreview(
  connectionId: string,
  options: MqttSubscribeOptions,
): Promise<MqttMessage[]> {
  return invoke("mqtt_subscribe_preview", { connectionId, options });
}

export interface MqttClearRetainedRequest {
  topics: string[];
  qos?: number | null;
}

export interface MqttClearRetainedResult {
  cleared_topics: string[];
  cleared_count: number;
}

export interface MqttWillInfo {
  topic: string;
  payload: string;
  payload_encoding: string;
  qos: number;
  retain: boolean;
}

export interface MqttBrokerStatus {
  host: string;
  port: number;
  ssl: boolean;
  client_id: string;
  keep_alive_secs: number;
  username: string | null;
  session_present: boolean;
  connect_return_code: string;
  will: MqttWillInfo | null;
  connected: boolean;
}

export async function mqttClearRetained(
  connectionId: string,
  request: MqttClearRetainedRequest,
): Promise<MqttClearRetainedResult> {
  return invoke("mqtt_clear_retained", { connectionId, request });
}

export async function mqttBrokerStatus(connectionId: string): Promise<MqttBrokerStatus> {
  return invoke("mqtt_broker_status", { connectionId });
}

// --- NATS ---
export interface NatsHeader {
  key: string;
  value: string;
}

export interface NatsStreamInfo {
  name: string;
  subjects: string[];
  messages: number;
  bytes: number;
  consumers: number;
  first_sequence: number;
  last_sequence: number;
}

export interface NatsMessage {
  sequence?: number | null;
  subject: string;
  reply?: string | null;
  timestamp?: string | null;
  payload: string;
  payload_encoding: string;
  headers: NatsHeader[];
}

export interface NatsPublishRequest {
  subject: string;
  payload: string;
  headers: NatsHeader[];
  jetstream_ack: boolean;
}

export interface NatsSubscribeOptions {
  subject: string;
  stream?: string | null;
  limit?: number | null;
  timeout_ms?: number | null;
}

export interface NatsCreateStreamRequest {
  name: string;
  subjects: string[];
  storage?: string | null;
  retention?: string | null;
  max_messages?: number | null;
  max_bytes?: number | null;
  replicas?: number | null;
}

export async function natsListStreams(connectionId: string): Promise<NatsStreamInfo[]> {
  return invoke("nats_list_streams", { connectionId });
}

export async function natsPublishMessage(connectionId: string, request: NatsPublishRequest): Promise<void> {
  return invoke("nats_publish_message", { connectionId, request });
}

export async function natsSubscribePreview(
  connectionId: string,
  options: NatsSubscribeOptions,
): Promise<NatsMessage[]> {
  return invoke("nats_subscribe_preview", { connectionId, options });
}

export async function natsCreateStream(connectionId: string, request: NatsCreateStreamRequest): Promise<void> {
  return invoke("nats_create_stream", { connectionId, request });
}

export async function natsDeleteStream(connectionId: string, stream: string): Promise<void> {
  return invoke("nats_delete_stream", { connectionId, stream });
}

export async function natsPurgeStream(connectionId: string, stream: string): Promise<void> {
  return invoke("nats_purge_stream", { connectionId, stream });
}

// --- Pulsar ---
export interface PulsarNamespaceInfo {
  tenant: string;
  namespace: string;
}

export interface PulsarTopicInfo {
  topic: string;
  short_name: string;
}

export interface PulsarMessage {
  message_id: string;
  topic: string;
  publish_time?: string | null;
  key?: string | null;
  redelivery_count?: number | null;
  payload: string;
  payload_encoding: string;
  properties: unknown;
}

export interface PulsarPublishRequest {
  topic: string;
  payload: string;
  key?: string | null;
  properties: Record<string, string>;
}

export interface PulsarPublishResult {
  message_id: string;
}

export interface PulsarPreviewOptions {
  topic: string;
  start_message_id?: string | null;
  limit?: number | null;
  timeout_ms?: number | null;
}

export interface PulsarCreateTopicRequest {
  topic: string;
  partitions?: number | null;
}

export async function pulsarListNamespaces(connectionId: string): Promise<PulsarNamespaceInfo[]> {
  return invoke("pulsar_list_namespaces", { connectionId });
}

export async function pulsarListTopics(
  connectionId: string,
  tenant: string,
  namespace: string,
): Promise<PulsarTopicInfo[]> {
  return invoke("pulsar_list_topics", { connectionId, tenant, namespace });
}

export async function pulsarPublishMessage(
  connectionId: string,
  request: PulsarPublishRequest,
): Promise<PulsarPublishResult> {
  return invoke("pulsar_publish_message", { connectionId, request });
}

export async function pulsarPreviewMessages(
  connectionId: string,
  options: PulsarPreviewOptions,
): Promise<PulsarMessage[]> {
  return invoke("pulsar_preview_messages", { connectionId, options });
}

export async function pulsarCreateTopic(connectionId: string, request: PulsarCreateTopicRequest): Promise<void> {
  return invoke("pulsar_create_topic", { connectionId, request });
}

export async function pulsarDeleteTopic(connectionId: string, topic: string): Promise<void> {
  return invoke("pulsar_delete_topic", { connectionId, topic });
}

// --- RocketMQ ---
export interface RocketMqTopicInfo {
  name: string;
  raw: unknown;
}

export interface RocketMqMessage {
  msg_id: string;
  topic: string;
  keys: string;
  tags: string;
  store_time?: number | null;
  body: string;
  raw: unknown;
}

export interface RocketMqPublishRequest {
  topic: string;
  key?: string | null;
  tag?: string | null;
  message_body: string;
  trace_enabled: boolean;
}

export interface RocketMqCreateTopicRequest {
  topic: string;
  cluster_names: string[];
  broker_names: string[];
  queue_nums?: number | null;
  perm?: number | null;
}

export interface RocketMqPreviewOptions {
  topic: string;
  begin?: number | null;
  end?: number | null;
  page_size?: number | null;
}

export async function rocketmqListTopics(connectionId: string): Promise<RocketMqTopicInfo[]> {
  return invoke("rocketmq_list_topics", { connectionId });
}

export async function rocketmqPreviewMessages(
  connectionId: string,
  options: RocketMqPreviewOptions,
): Promise<RocketMqMessage[]> {
  return invoke("rocketmq_preview_messages", { connectionId, options });
}

export async function rocketmqPublishMessage(connectionId: string, request: RocketMqPublishRequest): Promise<unknown> {
  return invoke("rocketmq_publish_message", { connectionId, request });
}

export async function rocketmqCreateTopic(connectionId: string, request: RocketMqCreateTopicRequest): Promise<void> {
  return invoke("rocketmq_create_topic", { connectionId, request });
}

export async function rocketmqDeleteTopic(
  connectionId: string,
  topic: string,
  clusterName?: string | null,
): Promise<void> {
  return invoke("rocketmq_delete_topic", { connectionId, topic, clusterName });
}

// --- Nacos ---
export interface NacosNamespaceInfo {
  namespace_id: string;
  name: string;
  description: string;
  config_count?: number | null;
  namespace_type?: number | null;
  raw: unknown;
}

export interface NacosServiceInfo {
  name: string;
  group_name: string;
  protect_threshold?: number | null;
  metadata: unknown;
  raw: unknown;
}

export interface NacosNamespaceMutation {
  namespace_id?: string | null;
  name: string;
  description?: string | null;
}

export interface NacosServiceMutation {
  namespace_id?: string | null;
  service_name: string;
  group_name?: string | null;
  protect_threshold?: number | null;
  metadata?: unknown | null;
}

export interface NacosInstanceMutation {
  namespace_id?: string | null;
  service_name: string;
  group_name?: string | null;
  ip: string;
  port: number;
  cluster_name?: string | null;
  weight?: number | null;
  enabled?: boolean | null;
  ephemeral?: boolean | null;
  metadata?: unknown | null;
}

export interface NacosInstanceInfo {
  ip: string;
  port: number;
  healthy: boolean;
  enabled: boolean;
  ephemeral?: boolean | null;
  weight?: number | null;
  cluster_name: string;
  service_name: string;
  metadata: unknown;
  raw: unknown;
}

export interface NacosConfigInfo {
  data_id: string;
  group: string;
  namespace_id: string;
  app_name: string;
  config_type: string;
  content?: string | null;
  raw: unknown;
}

export interface NacosConfigPage {
  configs: NacosConfigInfo[];
  total_count: number;
  page_no: number;
  page_size: number;
  fetched_count: number;
}

export interface NacosConfigQuery {
  namespace_id?: string | null;
  data_id?: string | null;
  group?: string | null;
  content?: string | null;
  page_no?: number | null;
  page_size?: number | null;
}

export interface NacosConfigMutation {
  namespace_id?: string | null;
  data_id: string;
  group: string;
  content: string;
  config_type?: string | null;
}

export interface NacosConfigHistoryQuery {
  namespace_id?: string | null;
  data_id: string;
  group: string;
  page_no?: number | null;
  page_size?: number | null;
}

export interface NacosConfigHistoryInfo {
  id: string;
  last_id?: number | null;
  data_id: string;
  group: string;
  namespace_id: string;
  app_name: string;
  md5: string;
  content?: string | null;
  src_ip: string;
  src_user: string;
  op_type: string;
  created_time: string;
  last_modified_time: string;
  encrypted_data_key: string;
  raw: unknown;
}

export async function nacosReconnect(connectionId: string): Promise<void> {
  return invoke("nacos_reconnect", { connectionId });
}

export async function nacosListNamespaces(connectionId: string): Promise<NacosNamespaceInfo[]> {
  return invoke("nacos_list_namespaces", { connectionId });
}

export async function nacosCreateNamespace(connectionId: string, request: NacosNamespaceMutation): Promise<void> {
  return invoke("nacos_create_namespace", { connectionId, request });
}

export async function nacosUpdateNamespace(connectionId: string, request: NacosNamespaceMutation): Promise<void> {
  return invoke("nacos_update_namespace", { connectionId, request });
}

export async function nacosDeleteNamespace(connectionId: string, namespaceId: string): Promise<void> {
  return invoke("nacos_delete_namespace", { connectionId, namespaceId });
}

export async function nacosListServices(
  connectionId: string,
  namespaceId?: string | null,
  groupName?: string | null,
): Promise<NacosServiceInfo[]> {
  return invoke("nacos_list_services", { connectionId, namespaceId, groupName });
}

export async function nacosCreateService(connectionId: string, request: NacosServiceMutation): Promise<void> {
  return invoke("nacos_create_service", { connectionId, request });
}

export async function nacosGetService(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<NacosServiceInfo> {
  return invoke("nacos_get_service", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosUpdateService(connectionId: string, request: NacosServiceMutation): Promise<void> {
  return invoke("nacos_update_service", { connectionId, request });
}

export async function nacosDeleteService(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<void> {
  return invoke("nacos_delete_service", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosListInstances(
  connectionId: string,
  namespaceId: string | null,
  groupName: string | null,
  serviceName: string,
): Promise<NacosInstanceInfo[]> {
  return invoke("nacos_list_instances", { connectionId, namespaceId, groupName, serviceName });
}

export async function nacosUpdateInstance(connectionId: string, request: NacosInstanceMutation): Promise<void> {
  return invoke("nacos_update_instance", { connectionId, request });
}

export async function nacosDeleteInstance(connectionId: string, request: NacosInstanceMutation): Promise<void> {
  return invoke("nacos_delete_instance", { connectionId, request });
}

export async function nacosListConfigs(connectionId: string, query: NacosConfigQuery): Promise<NacosConfigPage> {
  const { normalizeNacosConfigPage } = await import("@/lib/nacosConfigPage");
  return normalizeNacosConfigPage(await invoke("nacos_list_configs", { connectionId, query }), query);
}

export async function nacosGetConfig(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
): Promise<string> {
  return invoke("nacos_get_config", { connectionId, namespaceId, dataId, group });
}

export async function nacosPublishConfig(connectionId: string, request: NacosConfigMutation): Promise<void> {
  return invoke("nacos_publish_config", { connectionId, request });
}

export async function nacosDeleteConfig(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
): Promise<void> {
  return invoke("nacos_delete_config", { connectionId, namespaceId, dataId, group });
}

export async function nacosListConfigHistory(
  connectionId: string,
  query: NacosConfigHistoryQuery,
): Promise<NacosConfigHistoryInfo[]> {
  return invoke("nacos_list_config_history", { connectionId, query });
}

export interface NacosConfigWatchRequest {
  watch_id: string;
  namespace_id: string | null;
  data_id: string;
  group: string;
  initial_content?: string | null;
  long_poll_timeout_ms?: number | null;
}

export interface NacosConfigWatchInfo {
  watch_id: string;
  connection_id: string;
  namespace_id: string;
  data_id: string;
  group: string;
  initial_md5: string;
  started_at_ms: number;
}

export interface NacosConfigWatchEvent {
  watch_id: string;
  connection_id: string;
  namespace_id: string;
  data_id: string;
  group: string;
  status: "started" | "changed" | "deleted" | "stopped" | "error";
  content: string | null;
  md5: string | null;
  error: string | null;
  at_ms: number;
}

export async function nacosGetConfigHistory(
  connectionId: string,
  namespaceId: string | null,
  dataId: string,
  group: string,
  historyId: string,
): Promise<NacosConfigHistoryInfo> {
  return invoke("nacos_get_config_history", { connectionId, namespaceId, dataId, group, historyId });
}

export async function nacosStartConfigWatch(
  connectionId: string,
  request: NacosConfigWatchRequest,
): Promise<NacosConfigWatchInfo> {
  return invoke("nacos_start_config_watch", { connectionId, request });
}

export async function nacosStopConfigWatch(watchId: string): Promise<boolean> {
  return invoke("nacos_stop_config_watch", { watchId });
}

export async function listenNacosConfigWatchEvents(
  handler: (event: NacosConfigWatchEvent) => void,
): Promise<UnlistenFn> {
  return listen<NacosConfigWatchEvent>("nacos-config-watch-event", (event) => handler(event.payload));
}

// --- ZooKeeper ---
export interface ZooKeeperNodeStat {
  czxid: number;
  mzxid: number;
  pzxid: number;
  ctime: number;
  mtime: number;
  version: number;
  cversion: number;
  aversion: number;
  ephemeral_owner: number;
  data_length: number;
  num_children: number;
}

export interface ZooKeeperChildInfo {
  name: string;
  path: string;
}

export interface ZooKeeperNodeInfo {
  path: string;
  children: ZooKeeperChildInfo[];
  stat: ZooKeeperNodeStat;
}

export interface ZooKeeperNodeData {
  path: string;
  data_base64: string;
  data_utf8?: string | null;
  stat: ZooKeeperNodeStat;
}

export type ZooKeeperDataEncoding = "utf8" | "base64";
export type ZooKeeperCreateMode =
  | "persistent"
  | "persistent-sequential"
  | "ephemeral"
  | "ephemeral-sequential"
  | "container";

export interface ZooKeeperSetDataRequest {
  path: string;
  data: string;
  encoding?: ZooKeeperDataEncoding;
  expected_version?: number | null;
}

export interface ZooKeeperCreateNodeRequest {
  path: string;
  data: string;
  encoding?: ZooKeeperDataEncoding;
  mode?: ZooKeeperCreateMode;
}

export type ZooKeeperWatchMode = "persistent" | "persistent-recursive";
export type ZooKeeperWatchStatus = "started" | "event" | "stopped" | "error";

export interface ZooKeeperWatchRequest {
  watch_id: string;
  path: string;
  mode?: ZooKeeperWatchMode;
}

export interface ZooKeeperWatchInfo {
  watch_id: string;
  connection_id: string;
  path: string;
  mode: ZooKeeperWatchMode;
  started_at_ms: number;
}

export interface ZooKeeperWatchEvent {
  watch_id: string;
  connection_id: string;
  watched_path: string;
  mode: ZooKeeperWatchMode;
  status: ZooKeeperWatchStatus;
  event_type?: string | null;
  event_path?: string | null;
  session_state?: string | null;
  zxid?: number | null;
  error?: string | null;
  at_ms: number;
}

export async function zookeeperListChildren(connectionId: string, path: string): Promise<ZooKeeperNodeInfo> {
  return invoke("zookeeper_list_children", { connectionId, path });
}

export async function zookeeperGetData(connectionId: string, path: string): Promise<ZooKeeperNodeData> {
  return invoke("zookeeper_get_data", { connectionId, path });
}

export async function zookeeperSetData(
  connectionId: string,
  request: ZooKeeperSetDataRequest,
): Promise<ZooKeeperNodeStat> {
  return invoke("zookeeper_set_data", { connectionId, request });
}

export async function zookeeperCreateNode(
  connectionId: string,
  request: ZooKeeperCreateNodeRequest,
): Promise<ZooKeeperNodeStat> {
  return invoke("zookeeper_create_node", { connectionId, request });
}

export async function zookeeperDeleteNode(
  connectionId: string,
  path: string,
  expectedVersion?: number | null,
): Promise<void> {
  return invoke("zookeeper_delete_node", { connectionId, path, expectedVersion });
}

export async function zookeeperStartWatch(
  connectionId: string,
  request: ZooKeeperWatchRequest,
): Promise<ZooKeeperWatchInfo> {
  return invoke("zookeeper_start_watch", { connectionId, request });
}

export async function zookeeperStopWatch(watchId: string): Promise<boolean> {
  return invoke("zookeeper_stop_watch", { watchId });
}
export interface ZooKeeperExportNode {
  path: string;
  data_base64: string;
  data_utf8: string | null;
}

export interface ZooKeeperExportPayload {
  version: number;
  root: string;
  nodes: ZooKeeperExportNode[];
}

export interface ZooKeeperImportNode {
  path: string;
  data: string;
  encoding?: "utf8" | "base64";
}

export interface ZooKeeperImportRequest {
  nodes: ZooKeeperImportNode[];
  overwrite?: boolean;
}

export interface ZooKeeperImportNodeResult {
  path: string;
  status: string;
  message: string | null;
}

export interface ZooKeeperImportResult {
  total: number;
  created: number;
  updated: number;
  skipped: number;
  failed: number;
  items: ZooKeeperImportNodeResult[];
}

export async function zookeeperExportSubtree(connectionId: string, path: string): Promise<ZooKeeperExportPayload> {
  return invoke("zookeeper_export_subtree", { connectionId, path });
}

export async function zookeeperImportNodes(
  connectionId: string,
  request: ZooKeeperImportRequest,
): Promise<ZooKeeperImportResult> {
  return invoke("zookeeper_import_nodes", { connectionId, request });
}

export async function listenZooKeeperWatchEvents(handler: (event: ZooKeeperWatchEvent) => void): Promise<UnlistenFn> {
  return listen<ZooKeeperWatchEvent>("zookeeper-watch-event", (event) => handler(event.payload));
}

// --- MongoDB ---
export interface MongoDocumentResult {
  documents: any[];
  total: number;
}

export async function mongoListDatabases(connectionId: string): Promise<string[]> {
  return invoke("mongo_list_databases", { connectionId });
}

export async function mongoListCollections(connectionId: string, database: string): Promise<string[]> {
  return invoke("mongo_list_collections", { connectionId, database });
}

export interface ElasticsearchIndexHealth {
  index: string;
  health: string;
  status: string;
  docs_count: number | null;
  store_size: string | null;
  pri: number | null;
  rep: number | null;
  unassigned_shards: number | null;
}

export async function elasticsearchListIndexHealth(connectionId: string): Promise<ElasticsearchIndexHealth[]> {
  return invoke("elasticsearch_list_index_health", { connectionId });
}

export interface ElasticsearchClusterHealth {
  cluster_name: string;
  status: string;
  number_of_nodes: number;
  number_of_data_nodes: number;
  active_primary_shards: number;
  active_shards: number;
  relocating_shards: number;
  initializing_shards: number;
  unassigned_shards: number;
  delayed_unassigned_shards: number;
  active_shards_percent_as_number: number | null;
}

export interface ElasticsearchShardInfo {
  index: string;
  shard: string;
  prirep: string;
  state: string;
  docs: number | null;
  store: string | null;
  ip: string | null;
  node: string | null;
  unassigned_reason: string | null;
}

export async function elasticsearchClusterHealth(connectionId: string): Promise<ElasticsearchClusterHealth> {
  return invoke("elasticsearch_cluster_health", { connectionId });
}

export async function elasticsearchListShards(connectionId: string): Promise<ElasticsearchShardInfo[]> {
  return invoke("elasticsearch_list_shards", { connectionId });
}
export interface ElasticsearchNodeAllocation {
  shards: number | null;
  disk_indices: string | null;
  disk_used: string | null;
  disk_avail: string | null;
  disk_total: string | null;
  disk_percent: string | null;
  host: string | null;
  ip: string | null;
  node: string;
}

export interface ElasticsearchAllocationSetting {
  key: string;
  value: string;
  source: string;
}

export interface ElasticsearchAllocationOverview {
  nodes: ElasticsearchNodeAllocation[];
  settings: ElasticsearchAllocationSetting[];
}

export interface ElasticsearchIlmPolicy {
  name: string;
  version: number | null;
  modified_date: string | null;
  phases: string[];
  policy_json: string;
}

export interface ElasticsearchIndexTemplateInfo {
  name: string;
  index_patterns: string[];
  priority: number | null;
  composed_of: string[];
  data_stream: boolean;
  legacy: boolean;
  template_json: string;
}

export interface ElasticsearchIndexMapping {
  index: string;
  mapping_json: string;
}

export async function elasticsearchListAllocationOverview(
  connectionId: string,
): Promise<ElasticsearchAllocationOverview> {
  return invoke("elasticsearch_list_allocation_overview", { connectionId });
}

export async function elasticsearchListIlmPolicies(connectionId: string): Promise<ElasticsearchIlmPolicy[]> {
  return invoke("elasticsearch_list_ilm_policies", { connectionId });
}

export async function elasticsearchListIndexTemplates(connectionId: string): Promise<ElasticsearchIndexTemplateInfo[]> {
  return invoke("elasticsearch_list_index_templates", { connectionId });
}

export async function elasticsearchGetIndexMapping(
  connectionId: string,
  index: string,
): Promise<ElasticsearchIndexMapping> {
  return invoke("elasticsearch_get_index_mapping", { connectionId, index });
}

export interface MongoIndexInfo {
  name: string;
  keys: any;
  unique: boolean | null;
}

export interface MongoCollectionStats {
  name: string;
  count: number | null;
  size: number | null;
  storage_size: number | null;
  total_index_size: number | null;
  nindexes: number | null;
  avg_obj_size: number | null;
  indexes: MongoIndexInfo[];
  error: string | null;
}

export async function mongoListCollectionStats(
  connectionId: string,
  database: string,
): Promise<MongoCollectionStats[]> {
  return invoke("mongo_list_collection_stats", { connectionId, database });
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
  return invoke("mongo_find_documents", { connectionId, database, collection, skip, limit, filter, sort });
}

export async function mongoAggregateDocuments(
  connectionId: string,
  database: string,
  collection: string,
  pipelineJson: string,
  maxRows?: number,
): Promise<MongoDocumentResult> {
  return invoke("mongo_aggregate_documents", { connectionId, database, collection, pipelineJson, maxRows });
}

export async function mongoInsertDocument(
  connectionId: string,
  database: string,
  collection: string,
  docJson: string,
): Promise<string> {
  return invoke("mongo_insert_document", { connectionId, database, collection, docJson });
}

export async function mongoInsertDocuments(
  connectionId: string,
  database: string,
  collection: string,
  docsJson: string,
): Promise<{ affected_rows: number }> {
  const affectedRows = await invoke<number>("mongo_insert_documents", { connectionId, database, collection, docsJson });
  return { affected_rows: affectedRows };
}

export async function mongoUpdateDocument(
  connectionId: string,
  database: string,
  collection: string,
  id: string,
  docJson: string,
): Promise<number> {
  return invoke("mongo_update_document", { connectionId, database, collection, id, docJson });
}

export async function mongoUpdateDocuments(
  connectionId: string,
  database: string,
  collection: string,
  filterJson: string,
  updateJson: string,
  many: boolean,
): Promise<{ affected_rows: number }> {
  const affectedRows = await invoke<number>("mongo_update_documents", {
    connectionId,
    database,
    collection,
    filterJson,
    updateJson,
    many,
  });
  return { affected_rows: affectedRows };
}

export async function mongoDeleteDocument(
  connectionId: string,
  database: string,
  collection: string,
  id: string,
): Promise<number> {
  return invoke("mongo_delete_document", { connectionId, database, collection, id });
}

export async function mongoDeleteDocuments(
  connectionId: string,
  database: string,
  collection: string,
  filterJson: string,
  many: boolean,
): Promise<{ affected_rows: number }> {
  const affectedRows = await invoke<number>("mongo_delete_documents", {
    connectionId,
    database,
    collection,
    filterJson,
    many,
  });
  return { affected_rows: affectedRows };
}

// --- History ---
export interface HistoryEntry {
  id: string;
  connection_id?: string;
  connection_name: string;
  database: string;
  sql: string;
  executed_at: string;
  execution_time_ms: number;
  success: boolean;
  error?: string;
  activity_kind?: "query" | "data_change" | "schema_change" | "import" | "transfer";
  operation?: string;
  target?: string;
  affected_rows?: number | null;
  rollback_sql?: string | null;
  details_json?: string | null;
}

export async function saveHistory(entry: HistoryEntry): Promise<void> {
  return invoke("save_history", { entry });
}

export async function loadHistory(limit: number, offset: number): Promise<HistoryEntry[]> {
  return invoke("load_history", { limit, offset });
}

export async function clearHistory(): Promise<void> {
  return invoke("clear_history");
}

export async function deleteHistoryEntry(id: string): Promise<void> {
  return invoke("delete_history_entry", { id });
}

// --- SQL File Execution ---
export type SqlFileStatus =
  | "started"
  | "running"
  | "statementDone"
  | "statementFailed"
  | "done"
  | "error"
  | "cancelled";

export interface SqlFileRequest {
  executionId: string;
  connectionId: string;
  database: string;
  filePath: string;
  continueOnError: boolean;
}

export interface SqlFilePreview {
  fileName: string;
  filePath: string;
  sizeBytes: number;
  preview: string;
}

export interface SqlFileStatementFailure {
  statementIndex: number;
  sql: string;
  error: string;
}

export interface SqlFileProgress {
  executionId: string;
  status: SqlFileStatus;
  statementIndex: number;
  successCount: number;
  failureCount: number;
  affectedRows: number;
  elapsedMs: number;
  statementSummary: string;
  error?: string | null;
  statementTotal?: number | null;
  failures?: SqlFileStatementFailure[];
}

export async function previewSqlFile(filePath: string): Promise<SqlFilePreview> {
  return invoke("preview_sql_file", { filePath });
}

export async function executeSqlFile(request: SqlFileRequest): Promise<void> {
  return invoke("execute_sql_file", { request });
}

export interface SqlImportInspection {
  tables: string[];
  partNames: string[];
}

export async function inspectSqlImport(filePath: string): Promise<SqlImportInspection> {
  return invoke("inspect_sql_import", { filePath });
}

export async function materializeSqlImport(filePath: string, selectedTables: string[]): Promise<string> {
  return invoke("materialize_sql_import", { filePath, selectedTables });
}

export async function cancelSqlFileExecution(executionId: string): Promise<boolean> {
  return invoke("cancel_sql_file_execution", { executionId });
}

export async function listenSqlFileProgress(handler: (progress: SqlFileProgress) => void): Promise<UnlistenFn> {
  return listen<SqlFileProgress>("sql-file-progress", (event) => handler(event.payload));
}

// --- Data Transfer ---
export type TransferMode = "append" | "overwrite" | "upsert";

export interface TransferRequest {
  transferId: string;
  sourceConnectionId: string;
  sourceDatabase: string;
  sourceSchema: string;
  targetConnectionId: string;
  targetDatabase: string;
  targetSchema: string;
  tables: string[];
  createTable: boolean;
  mode: TransferMode;
  batchSize: number;
}

export interface TransferProgress {
  transferId: string;
  table: string;
  tableIndex: number;
  totalTables: number;
  rowsTransferred: number;
  totalRows: number | null;
  status: "running" | "tableDone" | "done" | "error" | "cancelled";
  error: string | null;
}

export async function startTransfer(
  request: TransferRequest,
  onProgress: (progress: TransferProgress) => void,
): Promise<void> {
  return new Promise((resolve, reject) => {
    let unlisten: UnlistenFn | null = null;
    void (async () => {
      try {
        unlisten = await listen<TransferProgress>("transfer-progress", (event) => {
          if (event.payload.transferId !== request.transferId) return;
          onProgress(event.payload);
          if (event.payload.status === "done" || event.payload.status === "cancelled") {
            unlisten?.();
            resolve();
          }
        });

        await invoke("start_transfer", { request });
      } catch (e) {
        unlisten?.();
        reject(e);
      }
    })();
  });
}

export async function cancelTransfer(transferId: string): Promise<void> {
  return invoke("cancel_transfer", { transferId });
}

// --- Table File Import ---
export type TableImportMode = "append" | "truncate";
export type TableImportStatus = "running" | "done" | "error" | "cancelled";

export interface TableImportColumnMapping {
  sourceColumn: string;
  targetColumn: string;
}

export interface TableImportPreview {
  fileName: string;
  filePath: string;
  fileType: string;
  sizeBytes: number;
  columns: string[];
  rows: unknown[][];
  totalRows: number;
}

export interface TableImportRequest {
  importId: string;
  connectionId: string;
  database: string;
  schema: string;
  table: string;
  filePath: string;
  mappings: TableImportColumnMapping[];
  mode: TableImportMode;
  batchSize: number;
  totalRows?: number | null;
  encoding?: string | null;
}

export interface TableImportSummary {
  importId: string;
  rowsImported: number;
  totalRows: number;
}

export interface TableImportProgress {
  importId: string;
  status: TableImportStatus;
  rowsImported: number;
  totalRows: number;
  elapsedMs?: number;
  bytesRead?: number | null;
  bytesTotal?: number | null;
  error?: string | null;
}

export async function previewTableImportFile(filePath: string, encoding?: string | null): Promise<TableImportPreview> {
  return invoke("preview_table_import_file", { filePath, encoding: encoding || null });
}

export async function importTableFile(
  request: TableImportRequest,
  onProgress: (progress: TableImportProgress) => void,
): Promise<TableImportSummary> {
  const unlisten: UnlistenFn = await listen<TableImportProgress>("table-import-progress", (event) => {
    if (event.payload.importId === request.importId) {
      onProgress(event.payload);
      if (event.payload.status === "done" || event.payload.status === "error" || event.payload.status === "cancelled") {
        unlisten();
      }
    }
  });
  try {
    return await invoke("import_table_file", { request });
  } catch (e) {
    unlisten();
    throw e;
  }
}

export async function cancelTableImport(importId: string): Promise<boolean> {
  return invoke("cancel_table_import", { importId });
}

// --- Database Export ---
export interface DatabaseExportRequest {
  exportId: string;
  connectionId: string;
  database: string;
  schema: string;
  filePath: string;
  selectedTables?: string[];
  includeStructure: boolean;
  includeData: boolean;
  includeObjects: boolean;
  dropTableIfExists?: boolean;
  batchSize: number;
  skipCount?: boolean;
  rowLimitPerTable?: number;
  maxPartBytes?: number;
}

export interface ExportProgress {
  exportId: string;
  currentObject: string;
  objectIndex: number;
  totalObjects: number;
  rowsExported: number;
  totalRows: number | null;
  elapsedMs: number;
  status: "Running" | "Done" | "Error" | "Cancelled";
  error: string | null;
  truncated?: boolean;
}

// --- Table Export ---
export type TableExportStatus = "Running" | "Writing" | "Done" | "Error" | "Cancelled";

export interface TableExportRequest {
  exportId: string;
  connectionId: string;
  database: string;
  schema?: string;
  tableName: string;
  filePath: string;
  format: "csv" | "xlsx" | "json" | "markdown" | "sql";
  columns?: string[];
  columnTypes?: Array<string | null | undefined>;
  primaryKeys?: string[];
  whereInput?: string;
  orderBy?: string;
  skipCount?: boolean;
  batchSize?: number;
}

export interface TableCsvExportOptions {
  filePath: string;
  connectionId: string;
  database: string;
  schema?: string;
  tableName: string;
  columns?: string[];
  pageSize?: number;
  timeoutSecs?: number;
}

export interface TableExportProgress {
  exportId: string;
  tableName: string;
  rowsExported: number;
  totalRows: number | null;
  elapsedMs?: number;
  status: TableExportStatus;
  errorMessage?: string;
}

export async function startTableExport(
  request: TableExportRequest,
  onProgress: (progress: TableExportProgress) => void,
): Promise<TableExportProgress> {
  let unlisten: UnlistenFn | undefined;
  let settled = false;
  let resolveTerminal: (progress: TableExportProgress) => void = () => {};
  let rejectTerminal: (error: unknown) => void = () => {};

  const terminalProgress = new Promise<TableExportProgress>((resolve, reject) => {
    resolveTerminal = resolve;
    rejectTerminal = reject;
  });

  const finish = (callback: () => void) => {
    if (settled) return;
    settled = true;
    unlisten?.();
    callback();
  };

  try {
    unlisten = await listen<TableExportProgress>("table-export-progress", (event) => {
      if (event.payload.exportId !== request.exportId) return;
      onProgress(event.payload);
      if (event.payload.status === "Done" || event.payload.status === "Error" || event.payload.status === "Cancelled") {
        if (event.payload.status === "Error") {
          finish(() => rejectTerminal(new Error(event.payload.errorMessage || "Export failed")));
        } else {
          finish(() => resolveTerminal(event.payload));
        }
      }
    });
    await invoke("start_table_export", { request });
    return await terminalProgress;
  } catch (error) {
    if (!settled) {
      settled = true;
      unlisten?.();
    }
    throw error;
  }
}

export async function cancelTableExport(exportId: string): Promise<void> {
  return invoke("cancel_table_export", { exportId });
}

export async function exportDatabaseSql(
  request: DatabaseExportRequest,
  onProgress: (progress: ExportProgress) => void,
): Promise<void> {
  const unlisten: UnlistenFn = await listen<ExportProgress>("database-export-progress", (event) => {
    if (event.payload.exportId === request.exportId) {
      onProgress(event.payload);
      if (event.payload.status === "Done" || event.payload.status === "Error" || event.payload.status === "Cancelled") {
        unlisten();
      }
    }
  });
  try {
    await invoke("export_database_sql", { request });
  } catch (e) {
    unlisten();
    throw e;
  }
}

export async function cancelDatabaseExport(exportId: string): Promise<void> {
  await invoke("cancel_database_export", { exportId });
}

export async function exportQueryResultCsv(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  return invoke("export_query_result_csv", {
    request: {
      filePath,
      columns,
      rows,
    },
  });
}

export async function exportTableDataCsv(options: TableCsvExportOptions): Promise<number> {
  return invoke("export_table_data_csv", { request: options });
}

export async function exportQueryResultXlsx(
  filePath: string,
  sheetName: string | undefined,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  return invoke("export_query_result_xlsx", {
    request: {
      filePath,
      sheetName,
      columns,
      rows,
    },
  });
}

export async function exportQueryResultJson(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  return invoke("export_query_result_json", {
    request: {
      filePath,
      columns,
      rows,
    },
  });
}

export async function exportQueryResultMarkdown(
  filePath: string,
  columns: string[],
  rows: readonly (readonly XlsxCellValue[])[],
): Promise<void> {
  return invoke("export_query_result_markdown", {
    request: {
      filePath,
      columns,
      rows,
    },
  });
}
