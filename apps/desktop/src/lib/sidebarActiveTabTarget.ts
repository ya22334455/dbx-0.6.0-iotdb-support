import { SIDEBAR_TREE_ROW_HEIGHT, type FlatTreeNode } from "@/composables/useFlatTree";
import type { QueryTab, TreeNode } from "@/types/database";

export type ActiveTabSidebarTarget =
  | {
      type: "connection";
      connectionId: string;
    }
  | {
      type: "table";
      connectionId: string;
      database: string;
      schema?: string;
      tableName: string;
    }
  | {
      type: "mongo-collection";
      connectionId: string;
      database: string;
      collectionName: string;
    }
  | {
      type: "kafka-topic";
      connectionId: string;
      topic: string;
    }
  | {
      type: "ftp-workspace";
      connectionId: string;
    }
  | {
      type: "s3-workspace";
      connectionId: string;
    }
  | {
      type: "iotdb-workspace";
      connectionId: string;
    }
  | {
      type: "nacos-workspace";
      connectionId: string;
    }
  | {
      type: "zookeeper-workspace";
      connectionId: string;
    }
  | {
      type: "rabbitmq-resource";
      connectionId: string;
      resourceType: "queue" | "exchange";
      name: string;
    }
  | {
      type: "activemq-destination";
      connectionId: string;
      destinationType: "queue" | "topic";
      name: string;
    }
  | {
      type: "mqtt-workspace";
      connectionId: string;
    }
  | {
      type: "nats-resource";
      connectionId: string;
      resourceType: "stream" | "workspace";
      name: string;
    }
  | {
      type: "pulsar-topic";
      connectionId: string;
      topic: string;
    }
  | {
      type: "rocketmq-topic";
      connectionId: string;
      topic: string;
    }
  | {
      type: "saved-sql-file";
      savedSqlId: string;
    }
  | {
      type: "query-context";
      connectionId: string;
      database: string;
      schema?: string;
    };

export const LOCATE_ACTIVE_TAB_EVENT = "dbx:locate-active-tab";

export function requestLocateActiveTabInSidebar() {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(LOCATE_ACTIVE_TAB_EVENT));
}

export function sidebarTargetNeedsObjectTree(target: ActiveTabSidebarTarget | null): boolean {
  return (
    target?.type === "table" ||
    target?.type === "query-context" ||
    target?.type === "mongo-collection" ||
    target?.type === "saved-sql-file"
  );
}

export function activeTabSidebarTarget(tab: QueryTab | undefined | null): ActiveTabSidebarTarget | null {
  if (!tab) return null;

  if (tab.savedSqlId) {
    return { type: "saved-sql-file", savedSqlId: tab.savedSqlId };
  }

  if (tab.mode === "data") {
    const tableName = tab.tableMeta?.tableName || tab.title;
    if (!tableName) return null;
    return {
      type: "table",
      connectionId: tab.connectionId,
      database: tab.database,
      schema: tab.tableMeta?.schema ?? tab.schema,
      tableName,
    };
  }

  if (tab.mode === "mongo") {
    const collectionName = tab.sql || tab.title.split(".").pop() || tab.title;
    if (!collectionName) return null;
    return {
      type: "mongo-collection",
      connectionId: tab.connectionId,
      database: tab.database,
      collectionName,
    };
  }

  if (tab.mode === "kafka") {
    const topic = tab.sql || tab.database || tab.title;
    if (!topic) return null;
    return {
      type: "kafka-topic",
      connectionId: tab.connectionId,
      topic,
    };
  }

  if (tab.mode === "ftp") {
    return {
      type: "ftp-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "s3") {
    return {
      type: "s3-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "ssh-terminal") {
    return {
      type: "connection",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "iotdb") {
    return {
      type: "iotdb-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "nacos") {
    return {
      type: "nacos-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "zookeeper") {
    return {
      type: "zookeeper-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "rabbitmq") {
    const separator = tab.database.indexOf(":");
    const resourceType = separator >= 0 ? tab.database.slice(0, separator) : "";
    const name = separator >= 0 ? tab.database.slice(separator + 1) : tab.sql || tab.title;
    if (resourceType !== "queue" && resourceType !== "exchange") return null;
    return {
      type: "rabbitmq-resource",
      connectionId: tab.connectionId,
      resourceType,
      name,
    };
  }

  if (tab.mode === "activemq") {
    const separator = tab.database.indexOf(":");
    const destinationType = separator >= 0 ? tab.database.slice(0, separator) : "";
    const name = separator >= 0 ? tab.database.slice(separator + 1) : tab.sql || tab.title;
    if (destinationType !== "queue" && destinationType !== "topic") return null;
    return {
      type: "activemq-destination",
      connectionId: tab.connectionId,
      destinationType,
      name,
    };
  }

  if (tab.mode === "mqtt") {
    return {
      type: "mqtt-workspace",
      connectionId: tab.connectionId,
    };
  }

  if (tab.mode === "nats") {
    const stream = tab.database.startsWith("stream:") ? tab.database.slice("stream:".length) : "";
    return {
      type: "nats-resource",
      connectionId: tab.connectionId,
      resourceType: stream ? "stream" : "workspace",
      name: stream || "nats",
    };
  }

  if (tab.mode === "pulsar") {
    const topic = tab.sql || tab.database || tab.title;
    if (!topic) return null;
    return {
      type: "pulsar-topic",
      connectionId: tab.connectionId,
      topic,
    };
  }

  if (tab.mode === "rocketmq") {
    const topic = tab.sql || tab.database || tab.title;
    if (!topic) return null;
    return {
      type: "rocketmq-topic",
      connectionId: tab.connectionId,
      topic,
    };
  }

  if (tab.mode === "query") {
    if (!tab.connectionId || !tab.database) return null;
    return {
      type: "query-context",
      connectionId: tab.connectionId,
      database: tab.database,
      schema: tab.schema,
    };
  }

  return null;
}

function schemaMatches(node: TreeNode, schema: string | undefined): boolean {
  if (!schema) return true;
  return (node.schema || "") === schema;
}

export function matchesTarget(node: TreeNode, target: ActiveTabSidebarTarget): boolean {
  if (target.type === "connection") {
    return node.type === "connection" && node.connectionId === target.connectionId;
  }

  if (target.type === "saved-sql-file") {
    return node.type === "saved-sql-file" && node.savedSqlId === target.savedSqlId;
  }

  if (target.type === "mongo-collection") {
    return (
      node.type === "mongo-collection" &&
      node.connectionId === target.connectionId &&
      node.database === target.database &&
      node.label === target.collectionName
    );
  }

  if (target.type === "kafka-topic") {
    return node.type === "kafka-topic" && node.connectionId === target.connectionId && node.label === target.topic;
  }

  if (target.type === "ftp-workspace") {
    return node.type === "ftp-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "s3-workspace") {
    return node.type === "s3-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "iotdb-workspace") {
    return node.type === "iotdb-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "nacos-workspace") {
    return node.type === "nacos-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "zookeeper-workspace") {
    return node.type === "zookeeper-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "rabbitmq-resource") {
    const nodeType = target.resourceType === "queue" ? "rabbitmq-queue" : "rabbitmq-exchange";
    return (
      node.type === nodeType &&
      node.connectionId === target.connectionId &&
      node.database === `${target.resourceType}:${target.name}`
    );
  }

  if (target.type === "activemq-destination") {
    const nodeType = target.destinationType === "queue" ? "activemq-queue" : "activemq-topic";
    return (
      node.type === nodeType &&
      node.connectionId === target.connectionId &&
      node.database === `${target.destinationType}:${target.name}`
    );
  }

  if (target.type === "mqtt-workspace") {
    return node.type === "mqtt-workspace" && node.connectionId === target.connectionId;
  }

  if (target.type === "nats-resource") {
    const nodeType = target.resourceType === "stream" ? "nats-stream" : "nats-workspace";
    return node.type === nodeType && node.connectionId === target.connectionId && (node.database || "") === target.name;
  }

  if (target.type === "pulsar-topic") {
    return node.type === "pulsar-topic" && node.connectionId === target.connectionId && node.database === target.topic;
  }

  if (target.type === "rocketmq-topic") {
    return node.type === "rocketmq-topic" && node.connectionId === target.connectionId && node.label === target.topic;
  }

  if (target.type === "query-context") {
    if (target.schema) {
      return (
        node.type === "schema" &&
        node.connectionId === target.connectionId &&
        node.database === target.database &&
        node.label === target.schema
      );
    }
    return node.type === "database" && node.connectionId === target.connectionId && node.label === target.database;
  }

  return (
    (node.type === "table" || node.type === "view") &&
    node.connectionId === target.connectionId &&
    node.database === target.database &&
    schemaMatches(node, target.schema) &&
    node.label === target.tableName
  );
}

export function findSidebarNodeForActiveTab(
  tab: QueryTab | undefined | null,
  flatNodes: readonly FlatTreeNode[],
): FlatTreeNode | null {
  const target = activeTabSidebarTarget(tab);
  if (!target) return null;
  return flatNodes.find((item) => matchesTarget(item.node, target)) ?? null;
}

export function shouldScrollActiveSidebarSelection(options: {
  activeTabId: string | null | undefined;
  previousActiveTabId: string | null | undefined;
  autoSelectEnabled: boolean;
  previousAutoSelectEnabled: boolean | undefined;
}): boolean {
  if (!options.autoSelectEnabled) return false;
  return (
    options.activeTabId !== options.previousActiveTabId ||
    (options.autoSelectEnabled && options.previousAutoSelectEnabled === false)
  );
}

export function scrollTopForSidebarNode(options: {
  index: number;
  currentScrollTop: number;
  viewportHeight: number;
  rowHeight?: number;
}): number {
  const rowHeight = options.rowHeight ?? SIDEBAR_TREE_ROW_HEIGHT;
  if (options.index < 0 || options.viewportHeight <= 0) return options.currentScrollTop;

  const rowTop = options.index * rowHeight;
  const rowBottom = rowTop + rowHeight;
  const viewportTop = options.currentScrollTop;
  const viewportBottom = options.currentScrollTop + options.viewportHeight;

  if (rowTop < viewportTop) return rowTop;
  if (rowBottom > viewportBottom) return Math.max(0, rowBottom - options.viewportHeight);
  return options.currentScrollTop;
}

export function findNodePathForActiveTab(
  tab: QueryTab | undefined | null,
  treeNodes: readonly TreeNode[],
): TreeNode[] | null {
  const target = activeTabSidebarTarget(tab);
  if (!target) return null;
  return findPath(treeNodes, (node) => matchesTarget(node, target));
}

function findPath(
  nodes: readonly TreeNode[],
  predicate: (node: TreeNode) => boolean,
  path: TreeNode[] = [],
): TreeNode[] | null {
  for (const node of nodes) {
    const currentPath = [...path, node];
    if (predicate(node)) return currentPath;
    if (node.children) {
      const result = findPath(node.children, predicate, currentPath);
      if (result) return result;
    }
  }
  return null;
}
