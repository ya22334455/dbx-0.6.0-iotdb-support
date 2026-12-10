import assert from "node:assert/strict";
import test from "node:test";
import { formatHtml } from "../../apps/desktop/src/lib/exportFormats.ts";
import { replaceLiteral, visibleCellWhitespace } from "../../apps/desktop/src/lib/gridText.ts";
import { insertWithDatabase, sqlWithoutComments } from "../../apps/desktop/src/lib/sqlCopy.ts";
import { sqlErrorLine } from "../../apps/desktop/src/lib/sqlErrorLine.ts";

test("sql without comments keeps text inside strings", () => {
  const sql = "select '-- keep', 1 -- drop\n/* block */ from t";
  assert.equal(sqlWithoutComments(sql), "select '-- keep', 1\n from t");
});

test("insert with database prefixes an unqualified table once", () => {
  assert.equal(insertWithDatabase("INSERT INTO `users` (id) VALUES (1)", "app"), "INSERT INTO `app`.`users` (id) VALUES (1)");
  assert.equal(insertWithDatabase('INSERT INTO "users" (id) VALUES (1)', "app"), 'INSERT INTO "app"."users" (id) VALUES (1)');
  assert.equal(insertWithDatabase("INSERT INTO `app`.`users` (id) VALUES (1)", "app"), "INSERT INTO `app`.`users` (id) VALUES (1)");
});

test("sql error line reads postgres, mysql, and oracle locations", () => {
  assert.equal(sqlErrorLine('ERROR: syntax error\nLINE 3: FROM users'), 3);
  assert.equal(sqlErrorLine("You have an error in your SQL syntax at line 2"), 2);
  assert.equal(sqlErrorLine("ORA-00942: table or view does not exist\nError at Line: 5"), 5);
  assert.equal(sqlErrorLine("connection refused"), null);
});

test("html export escapes cell text", () => {
  const html = formatHtml(["name"], [["<b>a</b>"]]);
  assert.match(html, /<table>/);
  assert.match(html, /&lt;b&gt;a&lt;\/b&gt;/);
  assert.doesNotMatch(html, /<b>a<\/b>/);
});

test("cell replace is case insensitive and whitespace is only visual", () => {
  assert.equal(replaceLiteral("AbC abc", "abc", "x"), "x x");
  assert.equal(visibleCellWhitespace("a b\tc"), "a·b→c");
});
