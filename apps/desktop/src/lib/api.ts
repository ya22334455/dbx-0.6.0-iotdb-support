import { isTauriRuntime } from "./tauriRuntime";
import type * as TauriModule from "./tauri";

// ---------------------------------------------------------------------------
// Lazy backend resolution (avoids top-level await)
// ---------------------------------------------------------------------------

type Backend = typeof TauriModule;

let _backend: Backend | null = null;

async function getBackend(): Promise<Backend> {
  if (_backend) return _backend;
  _backend = isTauriRuntime(globalThis) ? await import("./tauri") : await import("./http");
  return _backend;
}

// ---------------------------------------------------------------------------
// Helper: create a forwarding function that lazily resolves the backend
// ---------------------------------------------------------------------------

function forward<K extends keyof Backend>(name: K): Backend[K] {
  return (async (...args: unknown[]) => {
    const b = await getBackend();
    return (b[name] as (...a: unknown[]) => unknown)(...args);
  }) as unknown as Backend[K];
}

// ---------------------------------------------------------------------------
// Re-export all functions via lazy forwarding
// ---------------------------------------------------------------------------

// Connection
export const testConnection = forward("testConnection");
export const connectDb = forward("connectDb");
export const connectionFinalProxyPort = forward("connectionFinalProxyPort");
export const disconnectDb = forward("disconnectDb");
export const closeDatabaseConnection = forward("closeDatabaseConnection");
export const refreshConnections = forward("refreshConnections");
export const saveConnections = forward("saveConnections");
export const loadConnections = forward("loadConnections");
export const decryptConfig = forward("decryptConfig");
export const listPlugins = forward("listPlugins");
export const listJdbcDrivers = forward("listJdbcDrivers");
export const importJdbcDrivers = forward("importJdbcDrivers");
export const deleteJdbcDriver = forward("deleteJdbcDriver");
export const jdbcPluginStatus = forward("jdbcPluginStatus");
export const installJdbcPlugin = forward("installJdbcPlugin");
export const installJdbcPluginLocal = forward("installJdbcPluginLocal");
export const uninstallJdbcPlugin = forward("uninstallJdbcPlugin");
export const listInstalledAgentsLocal = forward("listInstalledAgentsLocal");
export const listInstalledAgents = forward("listInstalledAgents");
export const getDriverStoreUsage = forward("getDriverStoreUsage");
export const getDriverRuntimeSummary = forward("getDriverRuntimeSummary");
export const stopDriverRuntime = forward("stopDriverRuntime");
export const restartDriverRuntime = forward("restartDriverRuntime");
export const installAgent = forward("installAgent");
export const upgradeAllAgents = forward("upgradeAllAgents");
export const checkAgentUpdateBlockers = forward("checkAgentUpdateBlockers");
export const uninstallAgent = forward("uninstallAgent");
export const getAgentJavaRuntimeConfig = forward("getAgentJavaRuntimeConfig");
export const setAgentJavaRuntimeConfig = forward("setAgentJavaRuntimeConfig");
export const invalidateAgentRegistryCache = forward("invalidateAgentRegistryCache");
export const importAgentsFromZip = forward("importAgentsFromZip");
export const importAgentJar = forward("importAgentJar");
export const reinstallJre = forward("reinstallJre");
export const uninstallJre = forward("uninstallJre");
export const listenAgentInstallProgress = forward("listenAgentInstallProgress");
export const loadSavedSqlLibrary = forward("loadSavedSqlLibrary");
export const saveSavedSqlFolder = forward("saveSavedSqlFolder");
export const deleteSavedSqlFolder = forward("deleteSavedSqlFolder");
export const saveSavedSqlFile = forward("saveSavedSqlFile");
export const deleteSavedSqlFile = forward("deleteSavedSqlFile");

// Schema
export const listDatabases = forward("listDatabases");
export const saveSchemaCache = forward("saveSchemaCache");
export const loadSchemaCache = forward("loadSchemaCache");
export const deleteSchemaCachePrefix = forward("deleteSchemaCachePrefix");
export const listSchemas = forward("listSchemas");
export const listTables = forward("listTables");
export const listObjects = forward("listObjects");
export const listCompletionObjects = forward("listCompletionObjects");
export const getObjectSource = forward("getObjectSource");
export const getColumns = forward("getColumns");
export const listIndexes = forward("listIndexes");
export const listForeignKeys = forward("listForeignKeys");
export const listTriggers = forward("listTriggers");
export const getTableDdl = forward("getTableDdl");
export const prepareSchemaDiff = forward("prepareSchemaDiff");
export const generateSchemaSyncSql = forward("generateSchemaSyncSql");

// Query
export const executeQuery = forward("executeQuery");
export const executeMulti = forward("executeMulti");
export const executeBatch = forward("executeBatch");
export const executeScript = forward("executeScript");
export const executeInTransaction = forward("executeInTransaction");
export const cancelQuery = forward("cancelQuery");
export const closeQuerySession = forward("closeQuerySession");
export const closeClientConnectionSession = forward("closeClientConnectionSession");
export const analyzeSqlReferences = forward("analyzeSqlReferences");
export const findStatementAtCursor = forward("findStatementAtCursor");
export const prepareQueryPaginationExecutionPlan = forward("prepareQueryPaginationExecutionPlan");
export const buildSortedQuerySql = forward("buildSortedQuerySql");
export const buildExplainSql = forward("buildExplainSql");
export const buildDroppedFilePreviewSql = forward("buildDroppedFilePreviewSql");
export const buildTableSelectSql = forward("buildTableSelectSql");
export const buildDatabaseSearchSql = forward("buildDatabaseSearchSql");
export const buildSearchResultWhere = forward("buildSearchResultWhere");
export const buildRenameObjectSql = forward("buildRenameObjectSql");
export const buildCreateDatabaseSql = forward("buildCreateDatabaseSql");
export const buildDuckDbAttachDatabaseSql = forward("buildDuckDbAttachDatabaseSql");
export const buildDropObjectSql = forward("buildDropObjectSql");
export const buildDropTableSql = forward("buildDropTableSql");
export const buildDropTableChildObjectSql = forward("buildDropTableChildObjectSql");
export const buildEmptyTableSql = forward("buildEmptyTableSql");
export const buildTruncateTableSql = forward("buildTruncateTableSql");
export const buildDropDatabaseSql = forward("buildDropDatabaseSql");
export const buildCreateSchemaSql = forward("buildCreateSchemaSql");
export const buildDropSchemaSql = forward("buildDropSchemaSql");
export const buildDuplicateTableStructureSql = forward("buildDuplicateTableStructureSql");
export const buildExecutableObjectSourceStatements = forward("buildExecutableObjectSourceStatements");
export const buildExecutableObjectSourceSql = forward("buildExecutableObjectSourceSql");
export const buildRoutineRenameObjectSourceStatements = forward("buildRoutineRenameObjectSourceStatements");
export const buildViewDdlSql = forward("buildViewDdlSql");
export const buildTableStructureChangeSql = forward("buildTableStructureChangeSql");
export const buildCreateTableSql = forward("buildCreateTableSql");
export const buildSingleColumnAlterSql = forward("buildSingleColumnAlterSql");
export const analyzeEditableQueryEditability = forward("analyzeEditableQueryEditability");
export const prepareDataGridSave = forward("prepareDataGridSave");
export const buildDataGridCopyUpdateStatements = forward("buildDataGridCopyUpdateStatements");
export const buildDataGridCopyInsertStatement = forward("buildDataGridCopyInsertStatement");
export const buildDataGridContextFilterCondition = forward("buildDataGridContextFilterCondition");
export const buildDataGridColumnValueFilterCondition = forward("buildDataGridColumnValueFilterCondition");
export const buildDataGridCountSql = forward("buildDataGridCountSql");
export const buildHiveTablePropertiesSql = forward("buildHiveTablePropertiesSql");
export const buildExportInsertStatements = forward("buildExportInsertStatements");
export const buildExportSqlInsert = forward("buildExportSqlInsert");
export const buildDatabaseSqlExport = forward("buildDatabaseSqlExport");
export const prepareDataCompare = forward("prepareDataCompare");
export const prepareDataCompareFromTables = forward("prepareDataCompareFromTables");
export const prepareDataCompareMissingTarget = forward("prepareDataCompareMissingTarget");
export const buildDataCompareSyncPlan = forward("buildDataCompareSyncPlan");

// AI
export const aiComplete = forward("aiComplete");
export const aiStream = forward("aiStream");
export const aiCancelStream = forward("aiCancelStream");
export const aiTestConnection = forward("aiTestConnection");
export const aiListModels = forward("aiListModels");
export const saveAiConfig = forward("saveAiConfig");
export const loadAiConfig = forward("loadAiConfig");
export const sshTerminalOpen = forward("sshTerminalOpen");
export const sshTerminalWrite = forward("sshTerminalWrite");
export const sshTerminalResize = forward("sshTerminalResize");
export const sshTerminalClose = forward("sshTerminalClose");
export const sshHostStats = forward("sshHostStats");
export const sshHostInspection = forward("sshHostInspection");
export const sshDockerListContainers = forward("sshDockerListContainers");
export const sshDockerContainerLogs = forward("sshDockerContainerLogs");
export const sshDockerContainerAction = forward("sshDockerContainerAction");
export const listenSshTerminalEvents = forward("listenSshTerminalEvents");
export const sshTunnelStart = forward("sshTunnelStart");
export const sshTunnelList = forward("sshTunnelList");
export const sshTunnelStop = forward("sshTunnelStop");
export const sshTunnelProbe = forward("sshTunnelProbe");
export const loadDesktopSettings = forward("loadDesktopSettings");
export const saveDesktopSettings = forward("saveDesktopSettings");
export const loadPinnedTreeNodeIds = forward("loadPinnedTreeNodeIds");
export const savePinnedTreeNodeIds = forward("savePinnedTreeNodeIds");
export const webdavSyncTest = forward("webdavSyncTest");
export const webdavPasswordStatus = forward("webdavPasswordStatus");
export const saveWebdavSavedPassword = forward("saveWebdavSavedPassword");
export const forgetWebdavSavedPassword = forward("forgetWebdavSavedPassword");
export const webdavSyncUpload = forward("webdavSyncUpload");
export const webdavSyncDownload = forward("webdavSyncDownload");
export const saveAiConversation = forward("saveAiConversation");
export const loadAiConversations = forward("loadAiConversations");
export const deleteAiConversation = forward("deleteAiConversation");

// System
export const listSystemFonts = forward("listSystemFonts");

// SQL File Execution
export const previewSqlFile = forward("previewSqlFile");
export const executeSqlFile = forward("executeSqlFile");
export const cancelSqlFileExecution = forward("cancelSqlFileExecution");
export const listenSqlFileProgress = forward("listenSqlFileProgress");
export const pendingOpenSqlFiles = forward("pendingOpenSqlFiles");
export const pendingOpenDbFiles = forward("pendingOpenDbFiles");
export const pendingOpenConnectionLinks = forward("pendingOpenConnectionLinks");
export const readExternalSqlFile = forward("readExternalSqlFile");

// Data Transfer
export const startTransfer = forward("startTransfer");
export const cancelTransfer = forward("cancelTransfer");

// Table File Import
export const previewTableImportFile = forward("previewTableImportFile");
export const importTableFile = forward("importTableFile");
export const cancelTableImport = forward("cancelTableImport");

// Database Export
export const exportDatabaseSql = forward("exportDatabaseSql");
export const cancelDatabaseExport = forward("cancelDatabaseExport");
export const exportQueryResultCsv = forward("exportQueryResultCsv");
export const exportTableDataCsv = forward("exportTableDataCsv");
export const exportQueryResultXlsx = forward("exportQueryResultXlsx");
export const exportQueryResultJson = forward("exportQueryResultJson");
export const exportQueryResultMarkdown = forward("exportQueryResultMarkdown");
export const startTableExport = forward("startTableExport");
export const cancelTableExport = forward("cancelTableExport");

// Redis
export const redisListDatabases = forward("redisListDatabases");
export const redisScanKeys = forward("redisScanKeys");
export const redisScanValues = forward("redisScanValues");
export const redisGetValue = forward("redisGetValue");
export const redisSetString = forward("redisSetString");
export const redisDeleteKey = forward("redisDeleteKey");
export const redisRenameKey = forward("redisRenameKey");
export const redisHashSet = forward("redisHashSet");
export const redisHashDel = forward("redisHashDel");
export const redisListPush = forward("redisListPush");
export const redisListSet = forward("redisListSet");
export const redisListRemove = forward("redisListRemove");
export const redisSetAdd = forward("redisSetAdd");
export const redisSetRemove = forward("redisSetRemove");
export const redisZadd = forward("redisZadd");
export const redisZrem = forward("redisZrem");
export const redisSetTtl = forward("redisSetTtl");
export const redisDeleteKeys = forward("redisDeleteKeys");
export const redisFlushDb = forward("redisFlushDb");
export const redisExecuteCommand = forward("redisExecuteCommand");
export const redisMonitorSample = forward("redisMonitorSample");
export const redisMonitorStart = forward("redisMonitorStart");
export const redisMonitorStop = forward("redisMonitorStop");
export const listenRedisMonitorEvents = forward("listenRedisMonitorEvents");
export const redisPubsubStart = forward("redisPubsubStart");
export const redisPubsubStop = forward("redisPubsubStop");
export const listenRedisPubsubEvents = forward("listenRedisPubsubEvents");
export const redisPublish = forward("redisPublish");
export const inspectSqlImport = forward("inspectSqlImport");
export const materializeSqlImport = forward("materializeSqlImport");
export const redisCopyKeys = forward("redisCopyKeys");
export const redisSlowlogGet = forward("redisSlowlogGet");
export const redisSlowlogLen = forward("redisSlowlogLen");
export const redisClientList = forward("redisClientList");
export const redisClusterOverview = forward("redisClusterOverview");
export const redisLoadMore = forward("redisLoadMore");

// FTP
export const s3ListBuckets = forward("s3ListBuckets");
export const s3ListObjects = forward("s3ListObjects");
export const s3GetObject = forward("s3GetObject");
export const s3PresignGet = forward("s3PresignGet");
export const s3PutObject = forward("s3PutObject");
export const s3DeleteObject = forward("s3DeleteObject");
export const s3DownloadObject = forward("s3DownloadObject");
export const s3CreatePrefix = forward("s3CreatePrefix");
export const listenS3TransferProgress = forward("listenS3TransferProgress");
export const ftpList = forward("ftpList");
export const ftpReadFile = forward("ftpReadFile");
export const ftpWriteFile = forward("ftpWriteFile");
export const ftpDownloadFile = forward("ftpDownloadFile");
export const ftpDelete = forward("ftpDelete");
export const ftpMkdir = forward("ftpMkdir");
export const ftpRename = forward("ftpRename");
export const listenFtpTransferProgress = forward("listenFtpTransferProgress");
export const sftpList = forward("sftpList");
export const sftpReadFile = forward("sftpReadFile");
export const sftpReadLog = forward("sftpReadLog");
export const sftpSearch = forward("sftpSearch");
export const sftpCancelSearch = forward("sftpCancelSearch");
export const sftpWriteFile = forward("sftpWriteFile");
export const sftpDelete = forward("sftpDelete");
export const sftpMkdir = forward("sftpMkdir");
export const sftpRename = forward("sftpRename");
export const sftpDownloadFile = forward("sftpDownloadFile");
export const sftpUploadFile = forward("sftpUploadFile");
export const sftpCancelTransfer = forward("sftpCancelTransfer");
export const listenSftpTransferProgress = forward("listenSftpTransferProgress");

// Kafka
export const kafkaListTopics = forward("kafkaListTopics");
export const kafkaTopicMetadata = forward("kafkaTopicMetadata");
export const kafkaTopicConfigs = forward("kafkaTopicConfigs");
export const kafkaConsumePreview = forward("kafkaConsumePreview");
export const kafkaProduceMessage = forward("kafkaProduceMessage");
export const kafkaCreateTopic = forward("kafkaCreateTopic");
export const kafkaDeleteTopic = forward("kafkaDeleteTopic");
export const kafkaListConsumerGroups = forward("kafkaListConsumerGroups");
export const kafkaConsumerGroupLags = forward("kafkaConsumerGroupLags");
export const kafkaReplayMessages = forward("kafkaReplayMessages");
export const kafkaResetConsumerOffsets = forward("kafkaResetConsumerOffsets");
export const kafkaListBrokers = forward("kafkaListBrokers");
export const kafkaBrokerConfigs = forward("kafkaBrokerConfigs");
export const kafkaClusterHealth = forward("kafkaClusterHealth");
export const kafkaDescribeAcls = forward("kafkaDescribeAcls");

// Apache IoTDB
export const iotdbListDatabases = forward("iotdbListDatabases");
export const iotdbListDevices = forward("iotdbListDevices");
export const iotdbListTimeseries = forward("iotdbListTimeseries");
export const iotdbPreviewData = forward("iotdbPreviewData");
export const iotdbCreateTimeseries = forward("iotdbCreateTimeseries");
export const iotdbCreateAlignedTimeseries = forward("iotdbCreateAlignedTimeseries");
export const iotdbDeleteTimeseries = forward("iotdbDeleteTimeseries");
export const iotdbInsertRecord = forward("iotdbInsertRecord");
export const iotdbDeleteData = forward("iotdbDeleteData");
export const iotdbSetTtl = forward("iotdbSetTtl");
export const iotdbImportCsv = forward("iotdbImportCsv");

// RabbitMQ
export const rabbitmqListQueues = forward("rabbitmqListQueues");
export const rabbitmqListExchanges = forward("rabbitmqListExchanges");
export const rabbitmqPeekMessages = forward("rabbitmqPeekMessages");
export const rabbitmqPublishMessage = forward("rabbitmqPublishMessage");
export const rabbitmqCreateQueue = forward("rabbitmqCreateQueue");
export const rabbitmqDeleteQueue = forward("rabbitmqDeleteQueue");
export const rabbitmqPurgeQueue = forward("rabbitmqPurgeQueue");
export const rabbitmqCreateExchange = forward("rabbitmqCreateExchange");
export const rabbitmqDeleteExchange = forward("rabbitmqDeleteExchange");
export const rabbitmqBindQueue = forward("rabbitmqBindQueue");

// ActiveMQ
export const activemqListDestinations = forward("activemqListDestinations");
export const activemqBrowseMessages = forward("activemqBrowseMessages");
export const activemqSubscribePreview = forward("activemqSubscribePreview");
export const activemqPublishMessage = forward("activemqPublishMessage");
export const activemqCreateDestination = forward("activemqCreateDestination");
export const activemqDeleteDestination = forward("activemqDeleteDestination");
export const activemqPurgeQueue = forward("activemqPurgeQueue");

// MQTT
export const mqttPublishMessage = forward("mqttPublishMessage");
export const mqttSubscribePreview = forward("mqttSubscribePreview");
export const mqttClearRetained = forward("mqttClearRetained");
export const mqttBrokerStatus = forward("mqttBrokerStatus");
export const prometheusBuildInfo = forward("prometheusBuildInfo");
export const prometheusListTargets = forward("prometheusListTargets");
export const prometheusInstantQuery = forward("prometheusInstantQuery");
export const etcdListKeys = forward("etcdListKeys");
export const etcdGetKey = forward("etcdGetKey");
export const etcdPutKey = forward("etcdPutKey");
export const etcdDeleteKey = forward("etcdDeleteKey");
export const etcdStartWatch = forward("etcdStartWatch");
export const etcdStopWatch = forward("etcdStopWatch");
export const listenEtcdWatchEvents = forward("listenEtcdWatchEvents");

// NATS
export const natsListStreams = forward("natsListStreams");
export const natsPublishMessage = forward("natsPublishMessage");
export const natsSubscribePreview = forward("natsSubscribePreview");
export const natsCreateStream = forward("natsCreateStream");
export const natsDeleteStream = forward("natsDeleteStream");
export const natsPurgeStream = forward("natsPurgeStream");

// Pulsar
export const pulsarListNamespaces = forward("pulsarListNamespaces");
export const pulsarListTopics = forward("pulsarListTopics");
export const pulsarPublishMessage = forward("pulsarPublishMessage");
export const pulsarPreviewMessages = forward("pulsarPreviewMessages");
export const pulsarCreateTopic = forward("pulsarCreateTopic");
export const pulsarDeleteTopic = forward("pulsarDeleteTopic");

// RocketMQ
export const rocketmqListTopics = forward("rocketmqListTopics");
export const rocketmqPreviewMessages = forward("rocketmqPreviewMessages");
export const rocketmqPublishMessage = forward("rocketmqPublishMessage");
export const rocketmqCreateTopic = forward("rocketmqCreateTopic");
export const rocketmqDeleteTopic = forward("rocketmqDeleteTopic");
export const nacosReconnect = forward("nacosReconnect");
export const nacosListNamespaces = forward("nacosListNamespaces");
export const nacosCreateNamespace = forward("nacosCreateNamespace");
export const nacosUpdateNamespace = forward("nacosUpdateNamespace");
export const nacosDeleteNamespace = forward("nacosDeleteNamespace");
export const nacosListServices = forward("nacosListServices");
export const nacosCreateService = forward("nacosCreateService");
export const nacosGetService = forward("nacosGetService");
export const nacosUpdateService = forward("nacosUpdateService");
export const nacosDeleteService = forward("nacosDeleteService");
export const nacosListInstances = forward("nacosListInstances");
export const nacosUpdateInstance = forward("nacosUpdateInstance");
export const nacosDeleteInstance = forward("nacosDeleteInstance");
export const nacosListConfigs = forward("nacosListConfigs");
export const nacosGetConfig = forward("nacosGetConfig");
export const nacosPublishConfig = forward("nacosPublishConfig");
export const nacosDeleteConfig = forward("nacosDeleteConfig");
export const nacosListConfigHistory = forward("nacosListConfigHistory");
export const nacosGetConfigHistory = forward("nacosGetConfigHistory");
export const nacosStartConfigWatch = forward("nacosStartConfigWatch");
export const nacosStopConfigWatch = forward("nacosStopConfigWatch");
export const listenNacosConfigWatchEvents = forward("listenNacosConfigWatchEvents");
export const zookeeperListChildren = forward("zookeeperListChildren");
export const zookeeperGetData = forward("zookeeperGetData");
export const zookeeperSetData = forward("zookeeperSetData");
export const zookeeperCreateNode = forward("zookeeperCreateNode");
export const zookeeperDeleteNode = forward("zookeeperDeleteNode");
export const zookeeperStartWatch = forward("zookeeperStartWatch");
export const zookeeperStopWatch = forward("zookeeperStopWatch");
export const zookeeperExportSubtree = forward("zookeeperExportSubtree");
export const zookeeperImportNodes = forward("zookeeperImportNodes");
export const listenZooKeeperWatchEvents = forward("listenZooKeeperWatchEvents");

// MongoDB
export const mongoListDatabases = forward("mongoListDatabases");
export const mongoListCollections = forward("mongoListCollections");
export const elasticsearchListIndexHealth = forward("elasticsearchListIndexHealth");
export const elasticsearchClusterHealth = forward("elasticsearchClusterHealth");
export const elasticsearchListShards = forward("elasticsearchListShards");
export const elasticsearchListAllocationOverview = forward("elasticsearchListAllocationOverview");
export const elasticsearchListIlmPolicies = forward("elasticsearchListIlmPolicies");
export const elasticsearchListIndexTemplates = forward("elasticsearchListIndexTemplates");
export const elasticsearchGetIndexMapping = forward("elasticsearchGetIndexMapping");
export const mongoListCollectionStats = forward("mongoListCollectionStats");
export const mongoFindDocuments = forward("mongoFindDocuments");
export const mongoAggregateDocuments = forward("mongoAggregateDocuments");
export const mongoInsertDocument = forward("mongoInsertDocument");
export const mongoInsertDocuments = forward("mongoInsertDocuments");
export const mongoUpdateDocument = forward("mongoUpdateDocument");
export const mongoUpdateDocuments = forward("mongoUpdateDocuments");
export const mongoDeleteDocument = forward("mongoDeleteDocument");
export const mongoDeleteDocuments = forward("mongoDeleteDocuments");

// History
export const saveHistory = forward("saveHistory");
export const loadHistory = forward("loadHistory");
export const clearHistory = forward("clearHistory");
export const deleteHistoryEntry = forward("deleteHistoryEntry");

// Updates
export const checkMcpServerStatus = forward("checkMcpServerStatus");
export const checkForUpdates = forward("checkForUpdates");
export const getSystemProxyUrl = forward("getSystemProxyUrl");
export const networkDiagnose = forward("networkDiagnose");
export const getAppVersion = forward("getAppVersion");

// Layout
export const saveSidebarLayout = forward("saveSidebarLayout");
export const loadSidebarLayout = forward("loadSidebarLayout");

// ---------------------------------------------------------------------------
// Re-export all types from tauri.ts (shared between both backends)
// ---------------------------------------------------------------------------

export type {
  AiMessage,
  AiCompletionRequest,
  AiStreamChunk,
  AiModelInfo,
  AiChatMessage,
  AiConversation,
  SshLocalForwardInfo,
  SshLocalForwardRequest,
  SshTunnelProbeRequest,
  SshTunnelProbeResult,
  NetworkDiagnoseRequest,
  NetworkDiagnoseStep,
  NetworkDiagnoseResult,
  AgentDriverInfo,
  DriverStoreUsage,
  DriverStoreUsageItem,
  DriverRuntimeHealth,
  DriverRuntimeStatus,
  DriverRuntimeInfo,
  DriverRuntimeSummary,
  JavaRuntimeMode,
  JavaRuntimeConfig,
  DriverInstallProgress,
  WebDavConfig,
  WebDavPasswordStatus,
  WebDavSyncSummary,
  WebDavDownloadResult,
  McpServerStatus,
  UpdateInfo,
  RedisDatabaseInfo,
  RedisKeyInfo,
  RedisValue,
  RedisScanResult,
  RedisCommandSafety,
  RedisCommandResult,
  RedisCopyKeysResult,
  RedisCopyKeyItemResult,
  FtpEntryKind,
  FtpEntry,
  S3BucketInfo,
  S3ObjectEntry,
  S3ListObjectsResult,
  S3ObjectContent,
  S3PresignGetResult,
  FtpListOptions,
  FtpReadFileOptions,
  FtpWriteFileRequest,
  FtpDeleteRequest,
  FtpPathRequest,
  FtpRenameRequest,
  FtpFileContent,
  SftpEntryKind,
  SftpEntry,
  SftpListOptions,
  SftpReadFileOptions,
  SftpLogReadMode,
  SftpReadLogOptions,
  SftpSearchKind,
  SftpSearchOptions,
  SftpSearchResult,
  SftpWriteFileRequest,
  SftpDeleteRequest,
  SftpPathRequest,
  SftpRenameRequest,
  SftpFileContent,
  SftpLogContent,
  SftpTransferDirection,
  SftpTransferStatus,
  SftpTransferRequest,
  SftpTransferProgress,
  SftpTransferSummary,
  SshHostStats,
  DockerContainerInfo,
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
  KafkaTopicInfo,
  KafkaPartitionInfo,
  KafkaTopicMetadata,
  KafkaTopicConfigEntry,
  KafkaHeader,
  KafkaMessage,
  KafkaConsumeOptions,
  KafkaProduceRequest,
  KafkaProduceResult,
  KafkaCreateTopicRequest,
  RabbitMqQueueInfo,
  RabbitMqExchangeInfo,
  RabbitMqMessage,
  RabbitMqHeader,
  RabbitMqPublishRequest,
  RabbitMqCreateQueueRequest,
  RabbitMqCreateExchangeRequest,
  ActiveMqDestinationInfo,
  ActiveMqMessage,
  ActiveMqSubscribeOptions,
  ActiveMqPublishRequest,
  ActiveMqCreateDestinationRequest,
  MqttMessage,
  MqttPublishRequest,
  MqttSubscribeOptions,
  MqttClearRetainedRequest,
  MqttClearRetainedResult,
  MqttWillInfo,
  MqttBrokerStatus,
  PrometheusBuildInfo,
  PrometheusTarget,
  PrometheusQueryRequest,
  PrometheusQueryResult,
  NatsHeader,
  NatsStreamInfo,
  NatsMessage,
  NatsPublishRequest,
  NatsSubscribeOptions,
  NatsCreateStreamRequest,
  PulsarNamespaceInfo,
  PulsarTopicInfo,
  PulsarMessage,
  PulsarPublishRequest,
  PulsarPublishResult,
  PulsarPreviewOptions,
  PulsarCreateTopicRequest,
  RocketMqTopicInfo,
  RocketMqMessage,
  RocketMqPublishRequest,
  RocketMqCreateTopicRequest,
  RocketMqPreviewOptions,
  NacosNamespaceInfo,
  NacosNamespaceMutation,
  NacosServiceInfo,
  NacosServiceMutation,
  NacosInstanceInfo,
  NacosInstanceMutation,
  NacosConfigInfo,
  NacosConfigPage,
  NacosConfigQuery,
  NacosConfigMutation,
  NacosConfigHistoryInfo,
  NacosConfigHistoryQuery,
  NacosConfigWatchRequest,
  NacosConfigWatchInfo,
  NacosConfigWatchEvent,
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
  MongoDocumentResult,
  HistoryEntry,
  SqlFileStatus,
  SqlFileRequest,
  SqlFilePreview,
  SqlFileProgress,
  SqlFileStatementFailure,
  TransferRequest,
  TransferProgress,
  TransferMode,
  TableImportMode,
  TableImportStatus,
  TableImportColumnMapping,
  TableImportPreview,
  TableImportRequest,
  TableImportSummary,
  TableImportProgress,
  DatabaseExportRequest,
  ExportProgress,
  TableExportProgress,
  TableExportStatus,
  TableExportRequest,
} from "./tauri";
