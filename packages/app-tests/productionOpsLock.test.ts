import assert from "node:assert/strict";
import test from "node:test";
import type { ConnectionConfig } from "../../apps/desktop/src/types/database";
import {
  clearOpsWriteUnlocks,
  evaluateOpsWriteGate,
  unlockConnectionOpsWrite,
} from "../../apps/desktop/src/lib/productionOpsLock";

function conn(partial: Partial<ConnectionConfig> = {}): ConnectionConfig {
  return {
    id: partial.id || "c1",
    name: partial.name || "local-dev",
    db_type: (partial.db_type as any) || "redis",
    host: partial.host || "127.0.0.1",
    port: partial.port || 6379,
    database: partial.database || "0",
    username: partial.username || "",
    password: partial.password || "",
    connection_string: partial.connection_string || "",
    ...partial,
  } as ConnectionConfig;
}

test("non-production connections are allowed when protection is on", () => {
  clearOpsWriteUnlocks();
  const gate = evaluateOpsWriteGate([conn({ name: "local-redis", host: "127.0.0.1" })], true);
  assert.equal(gate.allowed, true);
  assert.equal(gate.blocked.length, 0);
});

test("production-like connections are blocked until unlocked", () => {
  clearOpsWriteUnlocks();
  const production = conn({ id: "prod1", name: "prod-redis", host: "10.1.2.3" });
  const blocked = evaluateOpsWriteGate([production], true);
  assert.equal(blocked.allowed, false);
  assert.equal(blocked.blocked[0]?.connectionId, "prod1");

  unlockConnectionOpsWrite("prod1");
  const unlocked = evaluateOpsWriteGate([production], true);
  assert.equal(unlocked.allowed, true);
});

test("protection can be disabled", () => {
  clearOpsWriteUnlocks();
  const production = conn({ id: "prod2", name: "prod-redis", host: "10.1.2.3" });
  const gate = evaluateOpsWriteGate([production], false);
  assert.equal(gate.allowed, true);
});
