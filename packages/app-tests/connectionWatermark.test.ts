import test from "node:test";
import assert from "node:assert/strict";
import { buildWatermarkSvgDataUrl, resolveWorkspaceWatermark } from "@/lib/connectionWatermark";
import type { ConnectionConfig } from "@/types/database";

function makeConn(overrides: Partial<ConnectionConfig>): ConnectionConfig {
  return {
    id: "c1",
    name: "Orders DB",
    db_type: "mysql",
    host: "127.0.0.1",
    port: 3306,
    username: "root",
    password: "",
    connect_timeout_secs: 5,
    query_timeout_secs: 30,
    ssl: false,
    ca_cert_path: "",
    sysdba: false,
    ...overrides,
  };
}

test("resolveWorkspaceWatermark enables watermark for production connections only", () => {
  const prod = resolveWorkspaceWatermark(makeConn({ environment: "production", name: "Core Prod" }));
  assert.ok(prod);
  assert.equal(prod.text, "PRODUCTION | Core Prod");
  assert.equal(prod.color, "#ef4444");

  const customColor = resolveWorkspaceWatermark(makeConn({ environment: "prod", color: "#f97316" }));
  assert.equal(customColor?.color, "#f97316");

  assert.equal(resolveWorkspaceWatermark(makeConn({ environment: "development" })), null);
  assert.equal(resolveWorkspaceWatermark(makeConn({ host: "127.0.0.1" })), null);
  assert.equal(resolveWorkspaceWatermark(makeConn({ environment: "production" }), false), null);
});

test("buildWatermarkSvgDataUrl encodes SVG safely", () => {
  const url = buildWatermarkSvgDataUrl({ text: "PRODUCTION | A & B <1>", color: "#ef4444", fontSize: 14 }, false);
  assert.ok(url.startsWith('url("data:image/svg+xml,'));
  assert.ok(url.includes("PRODUCTION"));
  assert.ok(!url.includes("<1>"));
});
