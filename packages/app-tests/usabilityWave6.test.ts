import assert from "node:assert/strict";
import test from "node:test";
import { diffSchemaRoutines } from "../../apps/desktop/src/lib/schemaDiff.ts";
import { formatDiagramDbml, formatDiagramMermaid } from "../../apps/desktop/src/lib/diagramTextExport.ts";
import { formatByteSize, readTableStorageStat, tableStorageQuery } from "../../apps/desktop/src/lib/tableStorageSql.ts";
import { buildSqlCompletionItems } from "../../apps/desktop/src/lib/sqlCompletion.ts";

test("routine diff keeps added and changed definitions and comments removals", () => {
  const result = diffSchemaRoutines(
    [
      { name: "sync_user", kind: "procedure", source: "CREATE PROCEDURE sync_user() BEGIN END" },
      { name: "old_fn", kind: "function", source: "CREATE FUNCTION old_fn() RETURNS INT RETURN 1" },
    ],
    [
      { name: "sync_user", kind: "procedure", source: "CREATE PROCEDURE sync_user() BEGIN SELECT 1; END" },
      { name: "new_fn", kind: "function", source: "CREATE FUNCTION new_fn() RETURNS INT RETURN 2" },
    ],
  );
  assert.deepEqual(
    result.diffs.map((diff) => `${diff.type}:${diff.objectType}:${diff.name}`),
    ["modified:procedure:sync_user", "removed:function:old_fn", "added:function:new_fn"],
  );
  assert.match(result.syncSql, /CREATE PROCEDURE sync_user\(\) BEGIN SELECT 1; END;/);
  assert.match(result.syncSql, /-- function old_fn exists only on the source/);
  assert.match(result.syncSql, /CREATE FUNCTION new_fn\(\) RETURNS INT RETURN 2;/);
});

test("diagram text export keeps table and column comments", () => {
  const tables = [
    {
      name: "users",
      comment: "账号",
      columns: [{ name: "id", data_type: "int", is_nullable: false, column_default: null, comment: "主键", is_primary_key: true, ordinal_position: 1 }],
      foreignKeys: [],
    },
  ];
  const dbml = formatDiagramDbml(tables);
  const mermaid = formatDiagramMermaid(tables);
  assert.match(dbml, /Note: '账号'/);
  assert.match(dbml, /note: '主键'/);
  assert.match(mermaid, /%% users: 账号/);
  assert.match(mermaid, /"主键"/);
});

test("sql templates are filtered by database type", () => {
  const items = buildSqlCompletionItems("sel", 3, {
    tables: [],
    columnsByTable: new Map(),
    databaseType: "mysql",
    snippets: [
      { id: "mysql", label: "mysql", prefix: "sel", body: "SELECT 1", dialect: "mysql" },
      { id: "pg", label: "pg", prefix: "sel", body: "SELECT 2", dialect: "postgres" },
      { id: "any", label: "any", prefix: "sel", body: "SELECT 3" },
    ],
  });
  const bodies = items.filter((item) => item.type === "snippet").map((item) => item.apply);
  assert.deepEqual(bodies.sort(), ["SELECT 1", "SELECT 3"]);
});

test("table storage sql matches the dialect and reads the first row", () => {
  const mysql = tableStorageQuery("mysql", "app", "", "users");
  assert.equal(mysql?.approximate, true);
  assert.match(mysql?.sql || "", /information_schema\.TABLES/);
  assert.equal(tableStorageQuery("iotdb", "root", "", "users"), null);
  assert.deepEqual(
    readTableStorageStat({
      columns: ["row_count", "data_bytes", "index_bytes"],
      rows: [[120, 4096, 1024]],
    }),
    { rowCount: "120", dataBytes: "4096", indexBytes: "1024" },
  );
  assert.equal(formatByteSize("4096"), "4.00 KB");
});
