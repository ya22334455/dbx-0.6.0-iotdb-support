import { openTableTarget } from "@/composables/useNavigationTargets";
import { useToast } from "@/composables/useToast";
import { findTreeNodeById } from "@/lib/newQueryContext";
import { useConnectionStore } from "@/stores/connectionStore";
import type { FavoriteItem } from "@/stores/favoriteStore";
import { useQueryStore } from "@/stores/queryStore";

export async function openFavoriteItem(item: FavoriteItem): Promise<boolean> {
  const connectionStore = useConnectionStore();
  const queryStore = useQueryStore();
  const { toast } = useToast();
  const config = item.connectionId ? connectionStore.getConfig(item.connectionId) : undefined;
  if (item.connectionId && !config) {
    toast("收藏的连接已不存在", 3000);
    return false;
  }
  if (config && !connectionStore.connectedIds.has(config.id)) {
    try {
      await connectionStore.connect(config);
    } catch (error: any) {
      toast(error?.message || String(error), 5000);
      return false;
    }
  }

  if (
    item.kind === "redis-key" &&
    item.connectionId &&
    item.database &&
    item.keyDisplay !== undefined &&
    item.keyRaw !== undefined &&
    item.keyType !== undefined &&
    item.ttl !== undefined &&
    item.size !== undefined
  ) {
    queryStore.openRedisKey(item.connectionId, item.database, `${config?.name || "Redis"}:db${item.database}`, {
      requestId: crypto.randomUUID(),
      keyDisplay: item.keyDisplay,
      keyRaw: item.keyRaw,
      keyType: item.keyType,
      ttl: item.ttl,
      size: item.size,
    });
    return true;
  }
  if (item.kind === "mqtt-topic" && item.connectionId && item.topicFilter) {
    queryStore.openMqttTopic(item.connectionId, {
      requestId: crypto.randomUUID(),
      topicFilter: item.topicFilter,
    });
    return true;
  }
  if (item.kind === "sftp-path" && item.connectionId && item.path) {
    queryStore.openSftpPath(item.connectionId, {
      requestId: crypto.randomUUID(),
      path: item.path,
    });
    return true;
  }
  if (item.kind === "s3-path" && item.connectionId && item.path) {
    const tabId = queryStore.createTab(item.connectionId, "s3", "S3", "s3");
    queryStore.updateSql(tabId, item.path);
    return true;
  }

  const node = item.nodeId ? findTreeNodeById(connectionStore.treeNodes, item.nodeId) : null;
  if (node) {
    connectionStore.selectedTreeNodeId = node.id;
    connectionStore.selectedTreeNodeIds = [node.id];
  }
  if (!item.connectionId) return true;

  connectionStore.activeConnectionId = item.connectionId;
  if ((item.nodeType === "table" || item.nodeType === "view") && item.database && item.tableName) {
    await openTableTarget({
      connectionId: item.connectionId,
      database: item.database,
      schema: item.schema,
      tableName: item.tableName,
    });
  } else if ((item.nodeType === "database" || item.nodeType === "schema") && item.database) {
    queryStore.openObjectBrowser(item.connectionId, item.database, item.schema);
  } else if (item.nodeType === "redis-db" && item.database) {
    queryStore.createTab(item.connectionId, item.database, `${config?.name || "Redis"}:db${item.database}`, "redis");
  } else if (item.nodeType === "mongo-collection" && item.database && item.objectName) {
    const tabId = queryStore.createTab(
      item.connectionId,
      item.database,
      `${item.database}.${item.objectName}`,
      "mongo",
    );
    queryStore.updateSql(tabId, item.objectName);
  } else if (item.nodeType === "kafka-topic" && item.database) {
    const tabId = queryStore.createTab(item.connectionId, item.database, `Kafka:${item.database}`, "kafka");
    queryStore.updateSql(tabId, item.database);
  } else if (item.nodeType === "rabbitmq-queue") {
    const queueName = item.database?.startsWith("queue:")
      ? item.database.slice("queue:".length)
      : item.objectName || item.label;
    const tabId = queryStore.createTab(item.connectionId, `queue:${queueName}`, `RabbitMQ:${queueName}`, "rabbitmq");
    queryStore.updateSql(tabId, queueName);
  } else if (item.nodeType === "rabbitmq-exchange") {
    const exchangeName = item.database?.startsWith("exchange:")
      ? item.database.slice("exchange:".length)
      : item.objectName || (item.label === "(default)" ? "" : item.label);
    const tabId = queryStore.createTab(
      item.connectionId,
      `exchange:${exchangeName}`,
      `RabbitMQ:${exchangeName || "(default)"}`,
      "rabbitmq",
    );
    queryStore.updateSql(tabId, exchangeName);
  } else if (item.nodeType === "activemq-queue" || item.nodeType === "activemq-topic") {
    const destinationType = item.nodeType === "activemq-topic" ? "topic" : "queue";
    const prefix = `${destinationType}:`;
    const destinationName = item.database?.startsWith(prefix)
      ? item.database.slice(prefix.length)
      : item.objectName || item.label;
    const tabId = queryStore.createTab(
      item.connectionId,
      `${destinationType}:${destinationName}`,
      `ActiveMQ:${destinationName}`,
      "activemq",
    );
    queryStore.updateSql(tabId, destinationName);
  } else if (item.nodeType === "nats-stream") {
    const streamName = item.database || item.objectName || item.label;
    const tabId = queryStore.createTab(
      item.connectionId,
      streamName ? `stream:${streamName}` : "nats",
      streamName ? `NATS:${streamName}` : "NATS",
      "nats",
    );
    queryStore.updateSql(tabId, streamName);
  } else if (item.nodeType === "pulsar-topic" && item.database) {
    const tabId = queryStore.createTab(item.connectionId, item.database, `Pulsar:${item.label}`, "pulsar");
    queryStore.updateSql(tabId, item.database);
  } else if (item.nodeType === "rocketmq-topic" && item.database) {
    const tabId = queryStore.createTab(item.connectionId, item.database, `RocketMQ:${item.database}`, "rocketmq");
    queryStore.updateSql(tabId, item.database);
  } else if (item.nodeType === "mqtt-workspace") {
    queryStore.createTab(item.connectionId, "mqtt", "MQTT", "mqtt");
  } else if (item.nodeType === "iotdb-workspace") {
    queryStore.createTab(item.connectionId, "iotdb", "Apache IoTDB", "iotdb");
  } else if (item.nodeType === "nacos-workspace") {
    queryStore.createTab(item.connectionId, "nacos", "Nacos", "nacos");
  } else if (item.nodeType === "zookeeper-workspace") {
    queryStore.createTab(item.connectionId, "zookeeper", "ZooKeeper", "zookeeper");
  } else if (item.nodeType === "s3-workspace" || item.nodeType === "prometheus-workspace") {
    queryStore.createTab(item.connectionId, "s3", "S3", "s3");
  } else if (item.nodeType === "ftp-workspace") {
    queryStore.createTab(item.connectionId, "ftp", "FTP", "ftp");
  } else if (item.nodeType === "mongo-db" && item.database) {
    queryStore.createTab(item.connectionId, item.database, item.database, "mongo");
  } else if (!node) {
    toast("收藏对象当前未加载或已不存在", 3000);
    return false;
  }
  return true;
}
