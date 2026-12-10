import test from "node:test";
import assert from "node:assert/strict";
import type { ConnectionConfig } from "../../apps/desktop/src/types/database.ts";
import {
  connectionDriverLabel,
  connectionEndpointLabel,
  connectionIconType,
  connectionOpsLinkLabel,
  connectionOptionSubtitle,
  connectionPrimaryTcpTarget,
  connectionRedactedEndpointLabel,
  connectionRedactedNameLabel,
  connectionRedactedOptionSubtitle,
} from "../../apps/desktop/src/lib/connectionPresentation.ts";

const baseConnection: ConnectionConfig = {
  id: "conn-1",
  name: "localhost",
  db_type: "mysql",
  driver_profile: "tidb",
  driver_label: "TiDB",
  host: "127.0.0.1",
  port: 4000,
  username: "root",
  password: "",
  database: "test",
};

test("uses driver profile for connection option icon identity", () => {
  assert.equal(connectionIconType(baseConnection), "tidb");
});

test("builds a compact subtitle for duplicate connection names", () => {
  assert.equal(connectionDriverLabel(baseConnection), "TiDB");
  assert.equal(connectionEndpointLabel(baseConnection), "127.0.0.1:4000");
  assert.equal(connectionOptionSubtitle(baseConnection), "TiDB · 127.0.0.1:4000");
});

test("uses file path as endpoint for local database connections", () => {
  const sqliteConnection: ConnectionConfig = {
    ...baseConnection,
    db_type: "sqlite",
    driver_profile: "sqlite",
    driver_label: "SQLite",
    host: "/tmp/local.db",
    port: 0,
  };

  assert.equal(connectionOptionSubtitle(sqliteConnection), "SQLite · /tmp/local.db");

  const accessConnection: ConnectionConfig = {
    ...baseConnection,
    db_type: "access",
    driver_profile: "access",
    driver_label: "Microsoft Access",
    host: "/tmp/Northwind.accdb",
    port: 0,
  };

  assert.equal(connectionOptionSubtitle(accessConnection), "Microsoft Access · /tmp/Northwind.accdb");
});

test("redacts network endpoint labels for quick connection cards", () => {
  assert.equal(
    connectionRedactedEndpointLabel({
      ...baseConnection,
      host: "192.168.1.100",
      port: 3306,
    }),
    "192.***.***.100:****",
  );
  assert.equal(
    connectionRedactedOptionSubtitle({
      ...baseConnection,
      host: "db.prod.example.com",
      port: 5432,
    }),
    "TiDB · db.***.***.com:****",
  );
  assert.equal(
    connectionRedactedEndpointLabel({
      ...baseConnection,
      host: "2001:db8:85a3::8a2e:370:7334",
      port: 5432,
    }),
    "[2001:***:***:***:***:7334]:****",
  );
});

test("redacts host-like quick connection names", () => {
  assert.equal(
    connectionRedactedNameLabel({
      ...baseConnection,
      name: "db.prod.example.com",
      host: "db.prod.example.com",
      port: 5432,
    }),
    "db.***.***.com:****",
  );
  assert.equal(
    connectionRedactedNameLabel({
      ...baseConnection,
      name: "[2001:db8:85a3::8a2e:370:7334]:5432",
      host: "2001:db8:85a3::8a2e:370:7334",
      port: 5432,
    }),
    "[2001:***:***:***:***:7334]:****",
  );
});

test("keeps friendly quick connection names readable", () => {
  assert.equal(
    connectionRedactedNameLabel({
      ...baseConnection,
      name: "Production Analytics",
      host: "db.prod.example.com",
      port: 5432,
    }),
    "Production Analytics",
  );
});

test("keeps local file database endpoint labels readable when redacting", () => {
  const sqliteConnection: ConnectionConfig = {
    ...baseConnection,
    db_type: "sqlite",
    driver_profile: "sqlite",
    driver_label: "SQLite",
    host: "/tmp/local.db",
    port: 0,
  };

  assert.equal(connectionRedactedOptionSubtitle(sqliteConnection), "SQLite · /tmp/local.db");
});

test("formats IPv6 host:port with brackets for copy/diagnose labels", () => {
  assert.equal(
    connectionEndpointLabel({
      ...baseConnection,
      host: "2001:db8:85a3::8a2e:370:7334",
      port: 9200,
    }),
    "[2001:db8:85a3::8a2e:370:7334]:9200",
  );
});

test("prefers Kafka bootstrap.servers over host:port for endpoint labels", () => {
  assert.equal(
    connectionEndpointLabel({
      ...baseConnection,
      db_type: "kafka",
      driver_profile: "kafka",
      driver_label: "Kafka",
      host: "ignored",
      port: 9092,
      url_params: "bootstrap.servers=a:9092,b:9092&client_id=dbx",
    }),
    "a:9092,b:9092",
  );
});

test("prefers Redis cluster/sentinel nodes for endpoint labels", () => {
  assert.equal(
    connectionEndpointLabel({
      ...baseConnection,
      db_type: "redis",
      driver_profile: "redis",
      driver_label: "Redis",
      host: "127.0.0.1",
      port: 6379,
      redis_connection_mode: "cluster",
      redis_cluster_nodes: "10.0.0.1:7000,10.0.0.2:7000",
    }),
    "10.0.0.1:7000,10.0.0.2:7000",
  );
  assert.equal(
    connectionEndpointLabel({
      ...baseConnection,
      db_type: "redis",
      driver_profile: "redis",
      driver_label: "Redis",
      host: "127.0.0.1",
      port: 6379,
      redis_connection_mode: "sentinel",
      redis_sentinel_nodes: "10.0.0.3:26379,10.0.0.4:26379",
      redis_sentinel_master: "mymaster",
    }),
    "10.0.0.3:26379,10.0.0.4:26379 (master mymaster)",
  );
});

test("builds ops link labels with name, type and real endpoint", () => {
  assert.equal(connectionOpsLinkLabel(baseConnection), "localhost | TiDB | 127.0.0.1:4000");
  assert.equal(connectionOpsLinkLabel(undefined, "missing-id"), "missing-id");
});

test("resolves primary TCP target from multi-node connection fields", () => {
  assert.deepEqual(
    connectionPrimaryTcpTarget({
      ...baseConnection,
      db_type: "kafka",
      driver_profile: "kafka",
      driver_label: "Kafka",
      host: "ignored",
      port: 9092,
      url_params: "bootstrap.servers=broker-a:19092,broker-b:19092",
    }),
    { host: "broker-a", port: 19092 },
  );
});
