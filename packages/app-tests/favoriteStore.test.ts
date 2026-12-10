import { strict as assert } from "node:assert";
import test from "node:test";
import { createPinia, setActivePinia } from "pinia";
import { useFavoriteStore } from "../../apps/desktop/src/stores/favoriteStore.ts";

function installMemoryStorage() {
  const values = new Map<string, string>();
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
      clear: () => values.clear(),
    },
  });
}

test("toggles Redis key favorites using the raw key identity", () => {
  installMemoryStorage();
  setActivePinia(createPinia());
  const store = useFavoriteStore();
  const target = {
    connectionId: "redis-1",
    database: "2",
    keyDisplay: "订单:42",
    keyRaw: "5Lit5Y2V8J206K6i",
    keyType: "hash",
    ttl: 120,
    size: 8,
  };

  assert.equal(store.toggleRedisKey(target), true);
  assert.equal(store.isRedisKeyFavorite(target.connectionId, target.database, target.keyRaw), true);
  assert.equal(store.favorites[0]?.label, target.keyDisplay);

  assert.equal(store.toggleRedisKey(target), false);
  assert.equal(store.favorites.length, 0);
});

test("toggles MQTT topics and SFTP paths using connection-scoped identities", () => {
  installMemoryStorage();
  setActivePinia(createPinia());
  const store = useFavoriteStore();

  assert.equal(store.toggleResource({ kind: "mqtt-topic", connectionId: "mqtt-1", value: "device/+/state" }), true);
  assert.equal(store.isResourceFavorite("mqtt-topic", "mqtt-1", "device/+/state"), true);
  assert.equal(store.favorites[0]?.topicFilter, "device/+/state");

  assert.equal(store.toggleResource({ kind: "sftp-path", connectionId: "ssh-1", value: "/var/log" }), true);
  assert.equal(store.isResourceFavorite("sftp-path", "ssh-1", "/var/log"), true);
  assert.equal(store.favorites[0]?.path, "/var/log");

  assert.equal(store.toggleResource({ kind: "mqtt-topic", connectionId: "mqtt-1", value: "device/+/state" }), false);
  assert.equal(store.favorites.length, 1);
});

test("toggles middleware tree nodes including exchange stream and topics", () => {
  installMemoryStorage();
  setActivePinia(createPinia());
  const store = useFavoriteStore();

  assert.equal(
    store.toggleTreeNode({
      id: "rabbit-exchange-1",
      type: "rabbitmq-exchange",
      label: "amq.topic",
      connectionId: "rabbit-1",
      database: "exchange:amq.topic",
    } as any),
    true,
  );
  assert.equal(store.isFavorite("rabbit-exchange-1"), true);
  assert.equal(store.favorites[0]?.objectName, "amq.topic");

  assert.equal(
    store.toggleTreeNode({
      id: "nats-stream-1",
      type: "nats-stream",
      label: "ORDERS",
      connectionId: "nats-1",
      database: "ORDERS",
    } as any),
    true,
  );
  assert.equal(store.favorites[0]?.nodeType, "nats-stream");

  assert.equal(
    store.toggleTreeNode({
      id: "es-index-1",
      type: "database",
      label: "logs-2026",
      connectionId: "es-1",
      database: "logs-2026",
    } as any),
    true,
  );
  assert.equal(store.favorites[0]?.nodeType, "database");
  assert.equal(store.favorites[0]?.database, "logs-2026");
});

test("exports and imports favorites without duplicating ids", () => {
  installMemoryStorage();
  setActivePinia(createPinia());
  const store = useFavoriteStore();
  store.toggleResource({ kind: "sftp-path", connectionId: "ssh-1", value: "/var/log" });
  const exported = store.exportFavoritesJson();
  const again = store.importFavoritesJson(exported);
  assert.equal(again.added, 0);
  assert.equal(again.skipped, 1);

  store.clearAll();
  const merged = store.importFavoritesJson(exported);
  assert.equal(merged.added, 1);
  assert.equal(store.favorites.length, 1);
  assert.equal(store.favorites[0]?.path, "/var/log");
});
