import { useConnectionStore } from "@/stores/connectionStore";
import { useSettingsStore } from "@/stores/settingsStore";
import type { QueryTab } from "@/types/database";

type Translate = (key: string, params?: Record<string, unknown>) => string;

export function connectionDisplayName(connectionId: string): string {
  const connectionStore = useConnectionStore();
  return connectionStore.getConfig(connectionId)?.name || connectionId;
}

export function connectionColor(connectionId: string): string {
  const connectionStore = useConnectionStore();
  return connectionStore.getConfig(connectionId)?.color || "";
}

export function databaseDisplayNameForTab(connectionId: string, database: string, t: Translate): string {
  const connectionStore = useConnectionStore();
  const connection = connectionStore.getConfig(connectionId);
  if (connection?.db_type === "redis" && database !== "") return `db${database}`;
  return database || t("editor.noDatabase");
}

export function isPreviewTab(tab: QueryTab): boolean {
  const connectionStore = useConnectionStore();
  const config = connectionStore.getConfig(tab.connectionId);
  return !!config?.name.startsWith("[Preview]");
}

function queryTitle(tab: QueryTab): string | undefined {
  if (tab.customTitle || tab.savedSqlId || tab.objectSource) return tab.title.trim() || undefined;
  return undefined;
}

export function tabDisplayTitle(tab: QueryTab, t: Translate, options?: { compact?: boolean }): string {
  const database = databaseDisplayNameForTab(tab.connectionId, tab.database, t);
  const settingsStore = useSettingsStore();
  const compact = options?.compact ?? settingsStore.editorSettings.compactTabTitle;
  if (isPreviewTab(tab)) return tab.title;
  if (tab.mode === "data") {
    return tab.tableMeta?.tableName || tab.title;
  }
  if (tab.mode === "query") {
    const title = queryTitle(tab);
    if (title) return title;
    return tab.title.trim() || connectionDisplayName(tab.connectionId);
  }
  if (tab.mode === "mongo" && tab.sql) {
    if (compact) return tab.sql;
    return `${tab.sql}@${database}`;
  }
  if (tab.mode === "kafka") {
    const topic = tab.sql || tab.database || tab.title;
    if (compact) return topic;
    return `${topic}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "ftp") {
    if (compact) return "FTP";
    return `FTP@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "ssh-terminal") {
    if (compact) return "SSH";
    return `SSH@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "db-activity") {
    if (compact) return "活动监控";
    return `活动监控@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "es-index-health") {
    if (compact) return "ES索引健康";
    return `ES索引健康@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "iotdb") {
    if (compact) return "IoTDB";
    return `IoTDB@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "nacos") {
    if (compact) return "Nacos";
    return `Nacos@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "zookeeper") {
    if (compact) return "ZooKeeper";
    return `ZooKeeper@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "format-tool") return "Format Tool";
  if (tab.mode === "network-tool") return "Network Diagnose";
  if (tab.mode === "rabbitmq") {
    const resource = tab.sql || tab.database.split(":").slice(1).join(":") || tab.title;
    if (compact) return resource;
    return `${resource}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "activemq") {
    const destination = tab.sql || tab.database.split(":").slice(1).join(":") || tab.title;
    if (compact) return destination;
    return `${destination}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "mqtt") {
    if (compact) return "MQTT";
    return `MQTT@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "nats") {
    const stream = tab.database.startsWith("stream:") ? tab.database.slice("stream:".length) : "";
    const title = stream || "NATS";
    if (compact) return title;
    return `${title}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "pulsar") {
    const topic = tab.sql || tab.database || tab.title;
    if (compact) return topic;
    return `${topic}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "rocketmq") {
    const topic = tab.sql || tab.database || tab.title;
    if (compact) return topic;
    return `${topic}@${connectionDisplayName(tab.connectionId)}`;
  }
  if (tab.mode === "redis") {
    if (compact) return connectionDisplayName(tab.connectionId);
    return `${connectionDisplayName(tab.connectionId)}@${database}`;
  }
  if (tab.mode === "objects") {
    const schema = tab.objectBrowser?.schema;
    if (compact) return schema || tab.title;
    return schema ? `${schema}@${database}` : `${tab.title}@${database}`;
  }
  return tab.title;
}

export function tabTooltipLines(tab: QueryTab, t: Translate): { label: string; value: string }[] {
  if (tab.mode === "format-tool") return [{ label: "Tool", value: "Text formatter" }];
  if (tab.mode === "network-tool") return [{ label: "Tool", value: "Network diagnostics" }];
  const connName = connectionDisplayName(tab.connectionId);
  const database = databaseDisplayNameForTab(tab.connectionId, tab.database, t);
  const lines: { label: string; value: string }[] = [
    { label: t("tabs.tooltipConnection"), value: connName },
    { label: t("tabs.tooltipDatabase"), value: database },
  ];
  if (tab.mode === "query" && queryTitle(tab)) {
    lines.unshift({ label: t("tabs.tooltipTitle"), value: tab.title });
  }
  if (tab.mode === "data" && tab.tableMeta?.tableName) {
    lines.push({ label: t("tabs.tooltipTable"), value: tab.tableMeta.tableName });
  }
  if (tab.mode === "mongo" && tab.sql) {
    lines.push({ label: t("tabs.tooltipCollection"), value: tab.sql });
  }
  if (tab.mode === "kafka") {
    lines.push({ label: "Topic", value: tab.sql || tab.database || tab.title });
  }
  if (tab.mode === "ftp") {
    lines.push({ label: "FTP", value: "Files" });
  }
  if (tab.mode === "ssh-terminal") {
    lines.push({ label: "SSH", value: "Terminal" });
  }
  if (tab.mode === "db-activity") {
    lines.push({ label: "Activity", value: "Database sessions" });
  }
  if (tab.mode === "iotdb") {
    lines.push({ label: "Apache IoTDB", value: t("tabs.iotdbWorkspaceSummary") });
  }
  if (tab.mode === "nacos") {
    lines.push({ label: "Nacos", value: "Services / Configs" });
  }
  if (tab.mode === "zookeeper") {
    lines.push({ label: "ZooKeeper", value: "Znode Browser" });
  }
  if (tab.mode === "rabbitmq") {
    const [resourceType, name] = tab.database.split(":", 2);
    lines.push({ label: resourceType === "exchange" ? "Exchange" : "Queue", value: tab.sql || name || tab.title });
  }
  if (tab.mode === "activemq") {
    const [destinationType, name] = tab.database.split(":", 2);
    lines.push({ label: destinationType === "topic" ? "Topic" : "Queue", value: tab.sql || name || tab.title });
  }
  if (tab.mode === "mqtt") {
    lines.push({ label: "Workspace", value: "Publish / Subscribe" });
  }
  if (tab.mode === "nats") {
    lines.push({
      label: "NATS",
      value: tab.database.startsWith("stream:") ? tab.database.slice("stream:".length) : "Publish / Subscribe",
    });
  }
  if (tab.mode === "pulsar") {
    lines.push({ label: "Topic", value: tab.sql || tab.database || tab.title });
  }
  if (tab.mode === "rocketmq") {
    lines.push({ label: "Topic", value: tab.sql || tab.database || tab.title });
  }
  if (tab.mode === "objects" && tab.objectBrowser?.schema) {
    lines.push({ label: t("tabs.tooltipSchema"), value: tab.objectBrowser.schema });
  }
  return lines;
}

export function shouldShowTabOverflowControls(
  tabCount: number,
  hasTabOverflow: boolean,
  canScrollLeft: boolean,
  canScrollRight: boolean,
): boolean {
  return tabCount > 0 && (hasTabOverflow || canScrollLeft || canScrollRight);
}

export function tabGroupKey(tab: { connectionId: string; database: string; mode?: QueryTab["mode"] }): string {
  if (!tab.connectionId) return `tool:${tab.mode || "query"}`;
  return `${tab.connectionId}\0${tab.database || ""}`;
}

export function tabGroupLabel(tab: QueryTab, t: Translate, tabs: QueryTab[] = []): string {
  if (!tab.connectionId) return tabModeLabel(tab, t);
  const database = databaseDisplayNameForTab(tab.connectionId, tab.database, t);
  const connectionIds = new Set((tabs.length ? tabs : [tab]).map((item) => item.connectionId).filter(Boolean));
  if (connectionIds.size > 1) return `${connectionDisplayName(tab.connectionId)} / ${database}`;
  return database;
}

export type TabStripItem =
  | { type: "group"; key: string; label: string; tabIds: string[] }
  | { type: "tab"; tab: QueryTab };

export type TabBarCluster = {
  key: string;
  connectionId: string;
  database: string;
  connectionName: string;
  databaseName: string;
  dbType: string;
  label: string;
  tabs: QueryTab[];
};

export function buildTabBarClusters(tabs: QueryTab[], t: Translate): TabBarCluster[] {
  const clusters: TabBarCluster[] = [];
  const indexByKey = new Map<string, number>();
  const connectionStore = useConnectionStore();
  for (const tab of tabs) {
    const key = tabGroupKey(tab);
    const existing = indexByKey.get(key);
    if (existing !== undefined) {
      clusters[existing].tabs.push(tab);
      continue;
    }
    const config = tab.connectionId ? connectionStore.getConfig(tab.connectionId) : undefined;
    const connectionName = tab.connectionId ? connectionDisplayName(tab.connectionId) : tabModeLabel(tab, t);
    const databaseName = tab.connectionId && tab.database ? databaseDisplayNameForTab(tab.connectionId, tab.database, t) : "";
    clusters.push({
      key,
      connectionId: tab.connectionId,
      database: tab.database,
      connectionName,
      databaseName: databaseName && databaseName !== connectionName ? databaseName : "",
      dbType: config?.db_type || "",
      label: tabGroupLabel(tab, t, tabs),
      tabs: [tab],
    });
    indexByKey.set(key, clusters.length - 1);
  }
  return clusters;
}

export function insertIndexForTabGroup(
  tabs: Array<{ connectionId: string; database: string; pinned?: boolean }>,
  connectionId: string,
  database: string,
): number {
  const key = tabGroupKey({ connectionId, database });
  let last = -1;
  for (let index = 0; index < tabs.length; index++) {
    if (tabGroupKey(tabs[index]) === key) last = index;
  }
  return last < 0 ? tabs.length : last + 1;
}

export function arrangeTabsByDatabaseOrder<T extends { connectionId: string; database: string; pinned?: boolean }>(
  tabs: T[],
): T[] {
  const groups = new Map<string, { pinned: T[]; rest: T[] }>();
  const order: string[] = [];
  for (const tab of tabs) {
    const key = tabGroupKey(tab);
    let group = groups.get(key);
    if (!group) {
      group = { pinned: [], rest: [] };
      groups.set(key, group);
      order.push(key);
    }
    if (tab.pinned) group.pinned.push(tab);
    else group.rest.push(tab);
  }
  return order.flatMap((key) => {
    const group = groups.get(key);
    return group ? [...group.pinned, ...group.rest] : [];
  });
}

export function areTabsInterleavedByDatabase(
  tabs: Array<{ connectionId: string; database: string; pinned?: boolean }>,
): boolean {
  const seen = new Set<string>();
  let previous = "";
  for (const tab of tabs) {
    if (tab.pinned) continue;
    const key = tabGroupKey(tab);
    if (key !== previous && seen.has(key)) return true;
    seen.add(key);
    previous = key;
  }
  return false;
}

export function buildTabStripItems(tabs: QueryTab[], t: Translate): TabStripItem[] {
  const unpinnedKeys = new Set(tabs.filter((tab) => !tab.pinned).map((tab) => tabGroupKey(tab)));
  const items: TabStripItem[] = [];
  let current: Extract<TabStripItem, { type: "group" }> | null = null;
  for (const tab of tabs) {
    const key = tabGroupKey(tab);
    if (tab.pinned) {
      current = null;
      items.push({ type: "tab", tab });
      continue;
    }
    if (unpinnedKeys.size > 1 && (!current || current.key !== key)) {
      current = { type: "group", key, label: tabGroupLabel(tab, t, tabs), tabIds: [] };
      items.push(current);
    }
    if (current && current.key === key) current.tabIds.push(tab.id);
    items.push({ type: "tab", tab });
  }
  return items;
}

export function tabModeLabel(tab: QueryTab, t: Translate): string {
  if (tab.mode === "data") return t("tabs.table");
  if (tab.mode === "query") return t("tabs.sql");
  if (tab.mode === "mongo") return t("tabs.mongo");
  if (tab.mode === "redis") return t("tabs.redis");
  if (tab.mode === "ftp") return "FTP";
  if (tab.mode === "ssh-terminal") return "SSH";
  if (tab.mode === "db-activity") return "Activity";
  if (tab.mode === "es-index-health") return "ES Health";
  if (tab.mode === "mongo-collection-stats") return "Mongo Stats";
  if (tab.mode === "kafka") return "Kafka";
  if (tab.mode === "iotdb") return "IoTDB";
  if (tab.mode === "nacos") return "Nacos";
  if (tab.mode === "zookeeper") return "ZooKeeper";
  if (tab.mode === "format-tool") return "Tool";
  if (tab.mode === "network-tool") return "Tool";
  if (tab.mode === "rabbitmq") return "RabbitMQ";
  if (tab.mode === "activemq") return "ActiveMQ";
  if (tab.mode === "mqtt") return "MQTT";
  if (tab.mode === "nats") return "NATS";
  if (tab.mode === "pulsar") return "Pulsar";
  if (tab.mode === "rocketmq") return "RocketMQ";
  if (tab.mode === "objects") return t("tabs.objects");
  return tab.mode;
}
