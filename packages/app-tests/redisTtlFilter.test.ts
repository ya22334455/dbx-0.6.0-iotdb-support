import test from "node:test";
import assert from "node:assert/strict";
import { filterRedisKeysByTtl, matchesRedisTtlFilter, parseBatchTtlInput } from "@/lib/redisTtlFilter";
import type { RedisKeyInfo } from "@/lib/tauri";

test("matchesRedisTtlFilter separates persistent (-1) and expiring (>0) keys", () => {
  assert.equal(matchesRedisTtlFilter(-1, "all"), true);
  assert.equal(matchesRedisTtlFilter(-1, "persistent"), true);
  assert.equal(matchesRedisTtlFilter(-1, "expiring"), false);
  assert.equal(matchesRedisTtlFilter(120, "persistent"), false);
  assert.equal(matchesRedisTtlFilter(120, "expiring"), true);
  assert.equal(matchesRedisTtlFilter(-2, "expiring"), false);
  assert.equal(matchesRedisTtlFilter(null, "persistent"), false);

  const sample: RedisKeyInfo[] = [
    { key_display: "k1", key_raw: "k1", key_type: "string", ttl: -1, size: 10 },
    { key_display: "k2", key_raw: "k2", key_type: "string", ttl: 300, size: 10 },
    { key_display: "k3", key_raw: "k3", key_type: "hash", ttl: -1, size: 20 },
  ];
  assert.equal(filterRedisKeysByTtl(sample, "persistent").length, 2);
  assert.equal(filterRedisKeysByTtl(sample, "expiring").length, 1);
});

test("parseBatchTtlInput accepts positive integers and -1, rejects 0 and invalid strings", () => {
  assert.deepEqual(parseBatchTtlInput("-1"), { ok: true, ttlSeconds: -1 });
  assert.deepEqual(parseBatchTtlInput("3600"), { ok: true, ttlSeconds: 3600 });
  assert.equal(parseBatchTtlInput("0").ok, false);
  assert.equal(parseBatchTtlInput("-5").ok, false);
  assert.equal(parseBatchTtlInput("12.5").ok, false);
  assert.equal(parseBatchTtlInput("").ok, false);
});
