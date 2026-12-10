import { strict as assert } from "node:assert";
import test from "node:test";
import { inferCellConversions } from "../../apps/desktop/src/lib/cellConversions.ts";
import { clampQueryHistoryLimit } from "../../apps/desktop/src/lib/queryHistoryLimit.ts";
import {
  loadRedisSearchHistory,
  rememberRedisSearchPattern,
  saveRedisSearchHistory,
} from "../../apps/desktop/src/lib/redisSearchHistory.ts";

test("query history limit stays inside 50 to 1000", () => {
  assert.equal(clampQueryHistoryLimit(undefined), 1000);
  assert.equal(clampQueryHistoryLimit(10), 50);
  assert.equal(clampQueryHistoryLimit(5000), 1000);
  assert.equal(clampQueryHistoryLimit(250.4), 250);
});

test("redis search history keeps the newest unique patterns", () => {
  const memory = new Map<string, string>();
  const storage = {
    getItem: (key: string) => memory.get(key) ?? null,
    setItem: (key: string, value: string) => {
      memory.set(key, value);
    },
  };

  const first = rememberRedisSearchPattern("user:*", []);
  const second = rememberRedisSearchPattern("user:*", first);
  const third = rememberRedisSearchPattern("*", second);
  const fourth = rememberRedisSearchPattern("a", third);
  assert.deepEqual(second, ["user:*"]);
  assert.deepEqual(third, ["user:*"]);
  assert.deepEqual(fourth, ["user:*"]);

  saveRedisSearchHistory(["session:*", "user:*"], storage);
  assert.deepEqual(loadRedisSearchHistory(storage), ["session:*", "user:*"]);
});

test("cell conversions preview time, json, base64 and url without changing the source", () => {
  const time = inferCellConversions("952105267600");
  assert.equal(time.some((item) => item.id === "datetime" && item.value.includes("2000-")), true);

  const json = inferCellConversions('{"a":1}');
  assert.equal(json.some((item) => item.id === "json" && item.value.includes("\n")), true);

  const encoded = btoa("hello-world-test");
  const decoded = inferCellConversions(encoded);
  assert.equal(decoded.some((item) => item.id === "base64" && item.value === "hello-world-test"), true);

  const url = inferCellConversions("https://example.com/search?q=dbx&lang=zh");
  assert.equal(url.some((item) => item.id === "url" && item.value.includes("q=dbx")), true);

  assert.equal(inferCellConversions("255").some((item) => item.id === "hex" && item.value === "0xff"), true);
  assert.deepEqual(inferCellConversions(null), []);
});
