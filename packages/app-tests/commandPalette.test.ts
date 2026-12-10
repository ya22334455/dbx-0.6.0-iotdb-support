import { strict as assert } from "node:assert";
import test from "node:test";
import {
  filterCommandPaletteEntries,
  formatCurrentLocation,
  scoreCommandPaletteEntry,
  type CommandPaletteEntry,
} from "../../apps/desktop/src/lib/commandPalette.ts";

const entries: CommandPaletteEntry[] = [
  { id: "1", group: "connection", title: "Prod Redis", subtitle: "10.0.0.8:6379", keywords: "redis" },
  { id: "2", group: "tab", title: "orders", subtitle: "shop / public", keywords: "data" },
  { id: "3", group: "action", title: "Copy current location", keywords: "copy path" },
];

test("ranks title prefix matches above keyword contains", () => {
  const prefix = scoreCommandPaletteEntry("prod", entries[0]);
  const contains = scoreCommandPaletteEntry("path", entries[2]);
  assert.ok(prefix > contains);
});

test("filters unmatched items out of the palette list", () => {
  const filtered = filterCommandPaletteEntries(entries, "sftp");
  assert.deepEqual(filtered, []);
  const redis = filterCommandPaletteEntries(entries, "redis");
  assert.equal(redis.length, 1);
  assert.equal(redis[0]?.id, "1");
});

test("formats sftp, redis, and table locations for copy", () => {
  assert.equal(
    formatCurrentLocation({
      mode: "ftp",
      title: "SFTP",
      database: "sftp",
      sql: "",
      sftpPathTarget: { requestId: "1", path: "/var/log/app" },
    }),
    "/var/log/app",
  );
  assert.equal(
    formatCurrentLocation({
      mode: "redis",
      title: "db0",
      database: "0",
      sql: "",
      redisKeyTarget: { requestId: "1", keyDisplay: "user:42", keyRaw: "user:42", keyType: "string", ttl: -1, size: 8 },
    }),
    "user:42",
  );
  assert.equal(
    formatCurrentLocation({
      mode: "data",
      title: "orders",
      database: "shop",
      schema: "public",
      sql: "select 1",
      tableMeta: { schema: "public", tableName: "orders", columns: [], primaryKeys: [] },
    }),
    "public.orders",
  );
});
