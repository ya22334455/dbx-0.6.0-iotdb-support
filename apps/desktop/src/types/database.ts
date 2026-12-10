export type DatabaseType =
  | "mysql"
  | "postgres"
  | "sqlite"
  | "rqlite"
  | "redis"
  | "ftp"
  | "kafka"
  | "rabbitmq"
  | "activemq"
  | "rocketmq"
  | "mqtt"
  | "nats"
  | "pulsar"
  | "nacos"
  | "zookeeper"
  | "s3"
  | "prometheus"
  | "etcd"
  | "duckdb"
  | "clickhouse"
  | "sqlserver"
  | "mongodb"
  | "oracle"
  | "elasticsearch"
  | "s3"
  | "prometheus"
  | "etcd"
  | "doris"
  | "starrocks"
  | "databend"
  | "redshift"
  | "dameng"
  | "gaussdb"
  | "kingbase"
  | "highgo"
  | "vastbase"
  | "goldendb"
  | "kwdb"
  | "yashandb"
  | "databricks"
  | "saphana"
  | "teradata"
  | "vertica"
  | "firebird"
  | "exasol"
  | "opengauss"
  | "oceanbase-oracle"
  | "gbase"
  | "access"
  | "h2"
  | "snowflake"
  | "trino"
  | "hive"
  | "db2"
  | "informix"
  | "neo4j"
  | "cassandra"
  | "bigquery"
  | "kylin"
  | "sundb"
  | "tdengine"
  | "xugu"
  | "iotdb"
  | "ssh"
  | "iris"
  | "jdbc";

export interface SqlSnippet {
  id: string;
  label: string;
  prefix: string;
  body: string;
  dialect?: string;
}

export interface ConnectionConfig {
  id: string;
  name: string;
  db_type: DatabaseType;
  driver_profile?: string;
  driver_label?: string;
  url_params?: string;
  host: string;
  port: number;
  username: string;
  password: string;
  database?: string;
  visible_databases?: string[];
  attached_databases?: AttachedDatabaseConfig[];
  color?: string;
  /** production | non_production | unknown | auto (empty/auto = infer) */
  environment?: "auto" | "production" | "non_production" | "unknown";
  transport_layers?: TransportLayerConfig[];
  connect_timeout_secs?: number;
  query_timeout_secs?: number;
  ssl?: boolean;
  ca_cert_path?: string;
  sysdba?: boolean;
  oracle_connection_type?: "service_name" | "sid";
  connection_string?: string;
  jdbc_driver_class?: string;
  jdbc_driver_paths?: string[];
  redis_connection_mode?: "standalone" | "sentinel" | "cluster";
  redis_sentinel_master?: string;
  redis_sentinel_nodes?: string;
  redis_sentinel_username?: string;
  redis_sentinel_password?: string;
  redis_sentinel_tls?: boolean;
  redis_cluster_nodes?: string;
  one_time?: boolean;
}

export type TransportLayerConfig = ({ type: "ssh" } & SshTunnelConfig) | ({ type: "proxy" } & ProxyTunnelConfig);

export interface SshTunnelConfig {
  id: string;
  name?: string;
  enabled?: boolean;
  host: string;
  port: number;
  user: string;
  password?: string;
  key_path?: string;
  key_passphrase?: string;
  connect_timeout_secs?: number;
  expose_lan?: boolean;
}

export interface ProxyTunnelConfig {
  id: string;
  name?: string;
  enabled?: boolean;
  proxy_type?: "socks5" | "http";
  host: string;
  port: number;
  username?: string;
  password?: string;
}

export interface AttachedDatabaseConfig {
  name: string;
  path: string;
}

export interface PluginDriverManifest {
  id: string;
  label: string;
  kind: string;
  database_type?: string;
}

export interface PluginManifest {
  id: string;
  name: string;
  version?: string;
  protocol_version?: number;
  description?: string;
  executable?: string;
  drivers: PluginDriverManifest[];
}

export interface InstalledPlugin {
  manifest: PluginManifest;
  path: string;
}

export interface JdbcDriverInfo {
  name: string;
  path: string;
  size: number;
}

export interface JdbcPluginStatus {
  installed: boolean;
  version?: string | null;
  protocol_version?: number | null;
  compatible: boolean;
  latest_version?: string | null;
  latest_protocol_version?: number | null;
  update_available: boolean;
  path: string;
}

export interface DatabaseInfo {
  name: string;
}

export interface TableInfo {
  name: string;
  table_type: string;
  comment?: string | null;
  parent_schema?: string | null;
  parent_name?: string | null;
}

export type DatabaseObjectType =
  | "TABLE"
  | "VIEW"
  | "PROCEDURE"
  | "FUNCTION"
  | "PACKAGE"
  | "PACKAGE_BODY"
  | "TRIGGER"
  | "EVENT";

export interface ObjectInfo {
  name: string;
  object_type: DatabaseObjectType | string;
  schema?: string | null;
  comment?: string | null;
  created_at?: string | null;
  updated_at?: string | null;
  parent_schema?: string | null;
  parent_name?: string | null;
}

export type ObjectSourceKind = "VIEW" | "PROCEDURE" | "FUNCTION" | "PACKAGE" | "PACKAGE_BODY" | "TRIGGER" | "EVENT";

export interface ObjectSource {
  name: string;
  object_type: ObjectSourceKind;
  schema?: string | null;
  source: string;
}

export interface ColumnInfo {
  name: string;
  data_type: string;
  is_nullable: boolean;
  column_default: string | null;
  is_primary_key: boolean;
  extra: string | null;
  comment?: string | null;
  numeric_precision?: number | null;
  numeric_scale?: number | null;
  character_maximum_length?: number | null;
  character_set?: string | null;
  collation?: string | null;
}

export interface IndexInfo {
  name: string;
  columns: string[];
  is_unique: boolean;
  is_primary: boolean;
  filter?: string | null;
  index_type?: string | null;
  included_columns?: string[] | null;
  comment?: string | null;
}

export interface ForeignKeyInfo {
  name: string;
  column: string;
  ref_schema?: string | null;
  ref_table: string;
  ref_column: string;
}

export interface TriggerInfo {
  name: string;
  event: string;
  timing: string;
}

export interface QueryResult {
  columns: string[];
  rows: (string | number | boolean | null)[][];
  affected_rows: number;
  execution_time_ms: number;
  truncated?: boolean;
  session_id?: string | null;
  has_more?: boolean;
}

export interface SqlTextSpan {
  start_line: number;
  start_column: number;
  end_line: number;
  end_column: number;
}

export interface SqlTableReference {
  name: string;
  schema?: string | null;
  alias?: string | null;
  span: SqlTextSpan;
}

export interface SqlColumnReference {
  name: string;
  qualifier?: string | null;
  span: SqlTextSpan;
}

export interface SqlReferenceAnalysis {
  tables: SqlTableReference[];
  columns: SqlColumnReference[];
}

export type TreeNodeType =
  | "connection"
  | "connection-group"
  | "database"
  | "schema"
  | "table"
  | "view"
  | "procedure"
  | "function"
  | "package"
  | "package-body"
  | "group-columns"
  | "group-indexes"
  | "group-fkeys"
  | "group-triggers"
  | "group-tables"
  | "group-views"
  | "group-procedures"
  | "group-functions"
  | "group-packages"
  | "group-partitions"
  | "object-browser"
  | "saved-sql-root"
  | "saved-sql-folder"
  | "saved-sql-file"
  | "column"
  | "index"
  | "fkey"
  | "trigger"
  | "redis-db"
  | "mongo-db"
  | "mongo-collection"
  | "ftp-workspace"
  | "kafka-topic"
  | "rabbitmq-queue"
  | "rabbitmq-exchange"
  | "activemq-queue"
  | "activemq-topic"
  | "mqtt-workspace"
  | "nats-stream"
  | "nats-workspace"
  | "pulsar-namespace"
  | "pulsar-topic"
  | "rocketmq-topic"
  | "iotdb-workspace"
  | "nacos-workspace"
  | "zookeeper-workspace"
  | "s3-workspace"
  | "prometheus-workspace"
  | "etcd-workspace";

export interface ConnectionGroup {
  id: string;
  name: string;
  collapsed: boolean;
  color?: string;
}

export type SidebarOrderEntry =
  | { type: "group"; id: string; connectionIds: string[] }
  | { type: "connection"; id: string };

export interface SidebarLayout {
  groups: ConnectionGroup[];
  order: SidebarOrderEntry[];
}

export interface TreeNode {
  id: string;
  label: string;
  type: TreeNodeType;
  sidebarColor?: string;
  children?: TreeNode[];
  isLoading?: boolean;
  isExpanded?: boolean;
  pinned?: boolean;
  connectionId?: string;
  database?: string;
  schema?: string;
  tableName?: string;
  comment?: string | null;
  objectCount?: number;
  loadedKeyCount?: number;
  totalKeyCount?: number;
  hiddenChildren?: TreeNode[];
  savedSqlId?: string;
  savedSqlFolderId?: string;
  meta?: ColumnInfo | IndexInfo | ForeignKeyInfo | TriggerInfo;
}

export interface QueryTab {
  id: string;
  title: string;
  customTitle?: boolean;
  connectionId: string;
  database: string;
  schema?: string;
  sql: string;
  savedSqlId?: string;
  lastExecutedSql?: string;
  resultBaseSql?: string;
  resultSortedSql?: string;
  resultSortColumn?: string;
  resultSortColumnIndex?: number;
  resultSortDirection?: "asc" | "desc";
  orderByInput?: string;
  resultPageSql?: string;
  resultPageLimit?: number;
  resultPageOffset?: number;
  resultCountSql?: string;
  resultTotalRowCount?: number;
  resultTotalRowCountLoading?: boolean;
  resultSessionId?: string;
  resultAccessedAt?: number;
  resultCacheKey?: string;
  resultCacheState?: "memory" | "disk" | "missing";
  pinned?: boolean;
  result?: QueryResult;
  results?: QueryResult[];
  activeResultIndex?: number;
  explainPlan?: import("@/lib/explainPlan").ParsedExplainPlan;
  explainError?: string;
  explainSql?: string;
  lastExplainedSql?: string;
  isExecuting: boolean;
  isCancelling?: boolean;
  executionId?: string;
  executionStartedAt?: number;
  isExplaining?: boolean;
  explainExecutionId?: string;
  mode:
    | "data"
    | "query"
    | "redis"
    | "ftp"
    | "ssh-terminal"
    | "db-activity"
    | "es-index-health"
    | "mongo-collection-stats"
    | "mongo"
    | "kafka"
    | "rabbitmq"
    | "activemq"
    | "mqtt"
    | "nats"
    | "pulsar"
    | "rocketmq"
    | "nacos"
    | "zookeeper"
    | "s3"
    | "prometheus"
    | "etcd"
    | "format-tool"
    | "network-tool"
    | "iotdb"
    | "objects"
    | "structure";
  redisKeyTarget?: {
    requestId: string;
    keyDisplay: string;
    keyRaw: string;
    keyType: string;
    ttl: number;
    size: number;
  };
  mqttTopicTarget?: {
    requestId: string;
    topicFilter: string;
  };
  sftpPathTarget?: {
    requestId: string;
    path: string;
  };
  structureTableName?: string;
  objectBrowser?: {
    schema?: string;
    objectType?: "tables";
  };
  objectSource?: {
    schema?: string;
    name: string;
    objectType: ObjectSourceKind;
  };
  tableMeta?: {
    schema?: string;
    tableName: string;
    columns: ColumnInfo[];
    primaryKeys: string[];
  };
  queryAnalysis?: {
    schema?: string;
    schemaQuoted?: boolean;
    tableName: string;
    tableNameQuoted?: boolean;
    tableAlias?: string;
    selectStar: boolean;
    columns: {
      sourceName?: string;
      sourceNameQuoted?: boolean;
      resultName: string;
      expression: string;
    }[];
  };
  querySourceColumns?: Array<string | undefined>;
  queryEditabilityReason?:
    | "not-select"
    | "cte"
    | "set-operation"
    | "aggregation"
    | "external-source"
    | "complex-source"
    | "computed-columns"
    | "no-table"
    | "no-primary-key"
    | "primary-key-not-returned"
    | "aliased-columns"
    | "metadata-unavailable";
  resultEvicted?: boolean;
  whereInput?: string;
}

export interface SavedSqlFolder {
  id: string;
  connectionId: string;
  name: string;
  createdAt: string;
  updatedAt: string;
}

export interface SavedSqlFile {
  id: string;
  connectionId: string;
  folderId?: string;
  name: string;
  database: string;
  schema?: string;
  sql: string;
  createdAt: string;
  updatedAt: string;
}

export interface SavedSqlLibrary {
  folders: SavedSqlFolder[];
  files: SavedSqlFile[];
}
