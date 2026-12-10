import { strict as assert } from "node:assert";
import test from "node:test";
import {
  editorSqlDialectForDatabase,
  formatSqlText,
  inferSqlFormatDialect,
  mapCursorThroughFormat,
  pickWorkspaceSqlFormatConnectionId,
  shouldSkipSqlFormat,
  sqlFormatDialectForDatabase,
} from "../../apps/desktop/src/lib/sqlFormatter.ts";

test("formats SQL with uppercase keywords and readable line breaks", async () => {
  const formatted = await formatSqlText("select id, name from users where active = 1 order by name", "postgres");

  assert.match(formatted, /^SELECT\b/);
  assert.match(formatted, /\nFROM\b/);
  assert.match(formatted, /\nWHERE\b/);
  assert.match(formatted, /\nORDER BY\b/);
});

test("leaves blank SQL unchanged", async () => {
  assert.equal(await formatSqlText("  \n\t", "mysql"), "  \n\t");
});

test("maps editor and formatter dialects for postgres-like and oracle-like engines", () => {
  assert.equal(editorSqlDialectForDatabase("gaussdb"), "postgres");
  assert.equal(editorSqlDialectForDatabase("kingbase"), "postgres");
  assert.equal(editorSqlDialectForDatabase("mysql"), "mysql");
  assert.equal(sqlFormatDialectForDatabase("oracle"), "plsql");
  assert.equal(sqlFormatDialectForDatabase("doris"), "mysql");
  assert.equal(sqlFormatDialectForDatabase("hive"), "hive");
  assert.equal(sqlFormatDialectForDatabase("iotdb"), "generic");
});

test("skips formatting for IoTDB path queries", async () => {
  const sql = "SELECT temperature FROM root.ln.wf01.wt01 ALIGN BY DEVICE";
  assert.equal(shouldSkipSqlFormat(sql, "iotdb"), true);
  assert.equal(await formatSqlText(sql, "generic", "iotdb"), sql);
});

test("maps the cursor through whitespace-only formatting changes", () => {
  const source = "select id from users";
  const formatted = "SELECT\n  id\nFROM\n  users";
  const cursor = source.indexOf("from");
  const mapped = mapCursorThroughFormat(source, formatted, cursor);
  assert.equal(formatted.slice(mapped, mapped + 4).toUpperCase(), "FROM");
});

test("postgres format keeps jsonb existence operator", async () => {
  const sql = "SELECT data FROM items WHERE data ? 'name'";
  const formatted = await formatSqlText(sql, "postgres");
  assert.match(formatted, /\?\s*'name'/);
});

test("infers formatter dialect from SQL features when no connection is present", () => {
  assert.equal(inferSqlFormatDialect("SELECT data FROM items WHERE data ? 'name'"), "postgres");
  assert.equal(inferSqlFormatDialect("SELECT * FROM dual CONNECT BY level < 3"), "plsql");
  assert.equal(inferSqlFormatDialect("SELECT * FROM t LATERAL VIEW explode(arr) x"), "hive");
  assert.equal(inferSqlFormatDialect("SELECT 1"), "generic");
});

test("skips ClickHouse ARRAY JOIN instead of rewriting it as MySQL", async () => {
  const sql = "SELECT n FROM t ARRAY JOIN arr AS n";
  assert.equal(shouldSkipSqlFormat(sql, "clickhouse"), true);
  assert.equal(shouldSkipSqlFormat(sql), true);
  assert.equal(await formatSqlText(sql, "mysql", "clickhouse"), sql);
});

test("picks a query tab connection over the format-tool tab", () => {
  assert.equal(
    pickWorkspaceSqlFormatConnectionId({
      tabs: [
        { id: "q1", mode: "query", connectionId: "conn-pg", resultAccessedAt: 2 },
        { id: "fmt", mode: "format-tool", connectionId: "" },
      ],
      activeTabId: "fmt",
      selectedConnectionId: "conn-sidebar",
    }),
    "conn-pg",
  );
  assert.equal(
    pickWorkspaceSqlFormatConnectionId({
      tabs: [{ id: "fmt", mode: "format-tool", connectionId: "" }],
      activeTabId: "fmt",
      selectedConnectionId: "conn-sidebar",
    }),
    "conn-sidebar",
  );
});
