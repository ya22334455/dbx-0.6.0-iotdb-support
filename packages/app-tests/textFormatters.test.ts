import { strict as assert } from "node:assert";
import test from "node:test";
import { normalizeNacosConfigType } from "../../apps/desktop/src/lib/nacosConfigType.ts";
import {
  detectTextToolAction,
  md5Hex,
  runTextToolAction,
  textStats,
} from "../../apps/desktop/src/lib/textFormatters.ts";

test("infers Nacos yaml type from yml dataId", () => {
  assert.equal(normalizeNacosConfigType("", "application.yml"), "yaml");
  assert.equal(normalizeNacosConfigType("yml", "application.txt"), "yaml");
});

test("formats and compacts JSON text", async () => {
  assert.equal(await runTextToolAction("json-format", '{"b":2,"a":[1]}'), '{\n  "b": 2,\n  "a": [\n    1\n  ]\n}');
  assert.equal(await runTextToolAction("json-compact", '{\n  "b": 2\n}'), '{"b":2}');
});

test("tidies YAML, XML, and properties text", async () => {
  assert.equal(
    await runTextToolAction("yaml-format", "server:\n\tport:8080\nlist:\n  -one"),
    "server:\n  port: 8080\nlist:\n  - one",
  );
  assert.equal(
    await runTextToolAction("xml-format", "<root><name>dbx</name></root>"),
    "<root>\n  <name>\n    dbx\n  </name>\n</root>",
  );
  assert.equal(await runTextToolAction("properties-format", "a=1\nb : 2"), "a = 1\nb : 2");
});

test("base64 and utf8 hex tools preserve unicode text", async () => {
  const encoded = await runTextToolAction("base64-encode", "中文");
  assert.equal(await runTextToolAction("base64-decode", encoded), "中文");
  const hex = await runTextToolAction("utf8-to-hex", "中文");
  assert.equal(await runTextToolAction("hex-to-utf8", hex), "中文");
  const bytes = await runTextToolAction("utf8-to-bytes", "Hi");
  assert.equal(bytes, "72 105");
  assert.equal(await runTextToolAction("bytes-to-utf8", "72 105"), "Hi");
});

test("md5 sha256 jwt unicode and html", async () => {
  assert.equal(md5Hex("hello"), "5d41402abc4b2a76b9719d911017c592");
  assert.equal(await runTextToolAction("md5", "hello"), "5d41402abc4b2a76b9719d911017c592");
  assert.match(await runTextToolAction("sha256", "hello"), /^[a-f0-9]{64}$/);
  assert.equal(await runTextToolAction("unicode-escape", "A中"), "\\u0041\\u4e2d");
  assert.equal(await runTextToolAction("unicode-unescape", "\\u0041\\u4e2d"), "A中");
  assert.equal(await runTextToolAction("html-escape", `<a b="1">`), "&lt;a b=&quot;1&quot;&gt;");
  assert.equal(await runTextToolAction("html-unescape", "&lt;a b=&quot;1&quot;&gt;"), `<a b="1">`);

  // header {"alg":"none"} payload {"sub":"dbx","exp":9999999999}
  const jwt =
    "eyJhbGciOiJub25lIn0.eyJzdWIiOiJkYngiLCJleHAiOjk5OTk5OTk5OTl9.";
  const decoded = JSON.parse(await runTextToolAction("jwt-decode", jwt));
  assert.equal(decoded.payload.sub, "dbx");
  assert.equal(typeof decoded.claims.exp_iso, "string");
  assert.equal(decoded.claims.expired, false);
});

test("sql format uses the current connection dialect instead of generic", async () => {
  const sql = "SELECT data FROM items WHERE data ? 'name'";
  const formatted = await runTextToolAction("sql-format", sql, { databaseType: "gaussdb" });
  assert.match(formatted, /\?\s*'name'/);
  assert.equal(
    await runTextToolAction("sql-format", "SELECT n FROM t ARRAY JOIN arr AS n"),
    "SELECT n FROM t ARRAY JOIN arr AS n",
  );
});

test("detects common input kinds", () => {
  assert.equal(detectTextToolAction('{"a":1}'), "json-format");
  assert.equal(detectTextToolAction("1700000000000"), "timestamp-ms");
  assert.equal(detectTextToolAction("SELECT 1"), "sql-format");
  assert.equal(detectTextToolAction("e4b8ade69687"), "hex-to-utf8");
});

test("textStats counts chars lines words", () => {
  assert.deepEqual(textStats("hello world\nfoo"), { chars: 15, lines: 2, words: 3 });
});
