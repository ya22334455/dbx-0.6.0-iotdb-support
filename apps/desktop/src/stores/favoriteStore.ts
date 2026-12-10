import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";
import type { TreeNode, TreeNodeType } from "@/types/database";

const STORAGE_KEY = "dbx-favorites";

export type FavoriteTargetKind = "tree-node" | "redis-key" | "mqtt-topic" | "sftp-path" | "s3-path";

export interface FavoriteItem {
  id: string;
  kind: FavoriteTargetKind;
  nodeId?: string;
  nodeType: TreeNodeType | "redis-key" | "mqtt-topic" | "sftp-path" | "s3-path";
  label: string;
  connectionId?: string;
  database?: string;
  schema?: string;
  tableName?: string;
  objectName?: string;
  keyDisplay?: string;
  keyRaw?: string;
  keyType?: string;
  ttl?: number;
  size?: number;
  topicFilter?: string;
  path?: string;
  createdAt: number;
}

function isFavoriteItem(value: unknown): value is FavoriteItem {
  if (!value || typeof value !== "object") return false;
  const item = value as Partial<FavoriteItem>;
  if (typeof item.label !== "string") return false;
  if (item.kind === "tree-node") return typeof item.nodeId === "string";
  if (item.kind === "mqtt-topic") {
    return typeof item.connectionId === "string" && typeof item.topicFilter === "string";
  }
  if (item.kind === "sftp-path" || item.kind === "s3-path") {
    return typeof item.connectionId === "string" && typeof item.path === "string";
  }
  return (
    item.kind === "redis-key" &&
    typeof item.connectionId === "string" &&
    typeof item.database === "string" &&
    typeof item.keyDisplay === "string" &&
    typeof item.keyRaw === "string" &&
    typeof item.keyType === "string" &&
    typeof item.ttl === "number" &&
    typeof item.size === "number"
  );
}

function readFavorites(): FavoriteItem[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter(isFavoriteItem) : [];
  } catch {
    return [];
  }
}

function favoriteLabel(node: TreeNode) {
  if (node.type === "table" && node.schema) return node.schema + "." + node.label;
  if (node.type === "mongo-collection" && node.database) return node.database + "." + node.label;
  return node.label;
}

function redisKeyFavoriteId(connectionId: string, database: string, keyRaw: string) {
  return "redis-key:" + JSON.stringify([connectionId, database, keyRaw]);
}

function resourceFavoriteId(kind: "mqtt-topic" | "sftp-path" | "s3-path", connectionId: string, value: string) {
  return kind + ":" + JSON.stringify([connectionId, value]);
}

export const useFavoriteStore = defineStore("favorites", () => {
  const favorites = ref<FavoriteItem[]>(readFavorites());
  const favoriteCount = computed(() => favorites.value.length);

  watch(favorites, (value) => localStorage.setItem(STORAGE_KEY, JSON.stringify(value)), { deep: true });

  function isFavorite(nodeId: string) {
    return favorites.value.some((item) => item.nodeId === nodeId);
  }

  function toggleTreeNode(node: TreeNode) {
    const existing = favorites.value.find((item) => item.nodeId === node.id);
    if (existing) {
      favorites.value = favorites.value.filter((item) => item.id !== existing.id);
      return false;
    }
    favorites.value = [
      {
        id: "tree-node:" + node.id,
        kind: "tree-node",
        nodeId: node.id,
        nodeType: node.type,
        label: favoriteLabel(node),
        connectionId: node.connectionId,
        database: node.database,
        schema: node.schema,
        tableName: node.tableName || (node.type === "table" || node.type === "view" ? node.label : undefined),
        objectName:
          node.type === "mongo-collection" ||
          node.type === "rabbitmq-queue" ||
          node.type === "rabbitmq-exchange" ||
          node.type === "activemq-queue" ||
          node.type === "activemq-topic" ||
          node.type === "nats-stream" ||
          node.type === "pulsar-topic" ||
          node.type === "rocketmq-topic"
            ? node.label
            : undefined,
        createdAt: Date.now(),
      },
      ...favorites.value,
    ];
    return true;
  }

  function isRedisKeyFavorite(connectionId: string, database: string, keyRaw: string) {
    const id = redisKeyFavoriteId(connectionId, database, keyRaw);
    return favorites.value.some((item) => item.id === id);
  }

  function toggleRedisKey(target: {
    connectionId: string;
    database: string;
    keyDisplay: string;
    keyRaw: string;
    keyType: string;
    ttl: number;
    size: number;
  }) {
    const id = redisKeyFavoriteId(target.connectionId, target.database, target.keyRaw);
    if (favorites.value.some((item) => item.id === id)) {
      favorites.value = favorites.value.filter((item) => item.id !== id);
      return false;
    }
    favorites.value = [
      {
        id,
        kind: "redis-key",
        nodeType: "redis-key",
        label: target.keyDisplay,
        connectionId: target.connectionId,
        database: target.database,
        keyDisplay: target.keyDisplay,
        keyRaw: target.keyRaw,
        keyType: target.keyType,
        ttl: target.ttl,
        size: target.size,
        createdAt: Date.now(),
      },
      ...favorites.value,
    ];
    return true;
  }

  function isResourceFavorite(kind: "mqtt-topic" | "sftp-path" | "s3-path", connectionId: string, value: string) {
    return favorites.value.some((item) => item.id === resourceFavoriteId(kind, connectionId, value));
  }

  function toggleResource(target: {
    kind: "mqtt-topic" | "sftp-path" | "s3-path";
    connectionId: string;
    value: string;
  }) {
    const id = resourceFavoriteId(target.kind, target.connectionId, target.value);
    if (favorites.value.some((item) => item.id === id)) {
      favorites.value = favorites.value.filter((item) => item.id !== id);
      return false;
    }
    favorites.value = [
      {
        id,
        kind: target.kind,
        nodeType: target.kind,
        label: target.value,
        connectionId: target.connectionId,
        ...(target.kind === "mqtt-topic" ? { topicFilter: target.value } : { path: target.value }),
        createdAt: Date.now(),
      },
      ...favorites.value,
    ];
    return true;
  }

  function remove(id: string) {
    favorites.value = favorites.value.filter((item) => item.id !== id);
  }

  function exportFavoritesJson(): string {
    return `${JSON.stringify({ version: 1, favorites: favorites.value }, null, 2)}\n`;
  }

  function importFavoritesJson(payloadText: string): { added: number; skipped: number } {
    let parsed: unknown;
    try {
      parsed = JSON.parse(payloadText);
    } catch {
      throw new Error("Invalid favorites JSON");
    }
    const list: unknown[] = Array.isArray(parsed)
      ? parsed
      : Array.isArray((parsed as { favorites?: unknown })?.favorites)
        ? (parsed as { favorites: unknown[] }).favorites
        : [];

    const existingIds = new Set(favorites.value.map((item) => item.id));
    let added = 0;
    let skipped = 0;
    const incoming: FavoriteItem[] = [];
    for (const entry of list) {
      if (!isFavoriteItem(entry)) {
        skipped += 1;
        continue;
      }
      if (existingIds.has(entry.id)) {
        skipped += 1;
        continue;
      }
      incoming.push(entry);
      existingIds.add(entry.id);
      added += 1;
    }
    if (incoming.length) {
      favorites.value = [...incoming, ...favorites.value];
    }
    return { added, skipped };
  }

  function clearAll() {
    favorites.value = [];
  }

  return {
    favorites,
    favoriteCount,
    isFavorite,
    toggleTreeNode,
    isRedisKeyFavorite,
    toggleRedisKey,
    isResourceFavorite,
    toggleResource,
    remove,
    exportFavoritesJson,
    importFavoritesJson,
    clearAll,
  };
});
