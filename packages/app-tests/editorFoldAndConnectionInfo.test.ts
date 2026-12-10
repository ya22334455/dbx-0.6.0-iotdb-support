import { strict as assert } from "node:assert";
import test from "node:test";
import { formatConnectionInfo } from "../../apps/desktop/src/lib/connectionUrl.ts";
import { matchesNameFilter } from "../../apps/desktop/src/lib/listNameFilter.ts";
import { sqlListFoldRange } from "../../apps/desktop/src/lib/sqlListFold.ts";
import { sqlStatementAt } from "../../apps/desktop/src/lib/sqlCompletion.ts";

test("name filter matches a substring and ignores blank queries", () => {
  assert.equal(matchesNameFilter("Orders.csv", ""), true);
  assert.equal(matchesNameFilter("Orders.csv", "order"), true);
  assert.equal(matchesNameFilter("Orders.csv", "tmp"), false);
});

test("gutter execution targets the statement under the line", () => {
  const sql = "select 1;\nselect 2 from t where id = 1;";
  assert.equal(sqlStatementAt(sql, sql.indexOf("select 2")), "select 2 from t where id = 1");
});

test("multiline IN and VALUES lists can fold, single-line lists cannot", () => {
  const doc = "select * from t where id in (\n  1,\n  2\n)";
  const range = sqlListFoldRange(doc, 0);
  assert.ok(range);
  assert.equal(doc.slice(range.from, range.to).includes("1,"), true);
  assert.equal(sqlListFoldRange("select id in (1, 2) from t", 0), null);

  const values = "insert into t values (\n  1,\n  2\n)";
  assert.ok(sqlListFoldRange(values, 0));
});

test("connection info includes jdbc and cli without the password", () => {
  const info = formatConnectionInfo({
    name: "local",
    db_type: "mysql",
    host: "127.0.0.1",
    port: 3306,
    username: "root",
    password: "p@ss",
    database: "app",
  });
  assert.equal(info.includes("p@ss"), false);
  assert.equal(info.includes("jdbc:mysql://127.0.0.1:3306/app"), true);
  assert.equal(info.includes("mysql -h 127.0.0.1 -P 3306 -u root app"), true);
  assert.equal(info.includes("mysql://root@127.0.0.1:3306/app"), true);
});
