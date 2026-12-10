import assert from "node:assert/strict";
import test from "node:test";
import {
  activityDatabaseType,
  databaseActivityListSql,
  databaseActivityTerminateSql,
  normalizeDatabaseActivityRows,
  supportsDatabaseActivityMonitor,
} from "../../apps/desktop/src/lib/databaseActivityMonitor.ts";
import type { QueryResult } from "../../apps/desktop/src/types/database.ts";

test("supports only the implemented activity monitor database types", () => {
  assert.equal(supportsDatabaseActivityMonitor("mysql"), true);
  assert.equal(supportsDatabaseActivityMonitor("postgres"), true);
  assert.equal(supportsDatabaseActivityMonitor("sqlserver"), true);
  assert.equal(supportsDatabaseActivityMonitor("clickhouse"), true);
  assert.equal(supportsDatabaseActivityMonitor("redis"), false);
  assert.equal(activityDatabaseType("iotdb"), null);
});

test("builds real terminate sql for supported databases", () => {
  assert.equal(databaseActivityTerminateSql("mysql", "123"), "KILL QUERY 123");
  assert.equal(databaseActivityTerminateSql("postgres", "456"), "SELECT pg_terminate_backend(456)");
  assert.equal(databaseActivityTerminateSql("sqlserver", "57"), "KILL 57");
  assert.equal(databaseActivityTerminateSql("clickhouse", "query'1"), "KILL QUERY WHERE query_id = 'query''1' SYNC");
});

test("rejects non-numeric process ids for numeric kill dialects", () => {
  assert.throws(() => databaseActivityTerminateSql("mysql", "abc"), /must|必须/);
  assert.throws(() => databaseActivityTerminateSql("postgres", "1;select 1"), /must|必须/);
  assert.throws(() => databaseActivityTerminateSql("sqlserver", "1 OR 1=1"), /must|必须/);
});

test("normalizes activity query rows by aliases", () => {
  const result: QueryResult = {
    columns: ["id", "user", "host", "database_name", "state", "command", "wait_event", "elapsed_seconds", "sql_text"],
    rows: [["10", "root", "127.0.0.1", "app", "active", "Query", "Lock", 42, "select 1"]],
    affected_rows: 0,
    execution_time_ms: 3,
  };

  assert.deepEqual(normalizeDatabaseActivityRows(result), [
    {
      id: "10",
      user: "root",
      host: "127.0.0.1",
      databaseName: "app",
      state: "active",
      command: "Query",
      wait: "Lock",
      elapsedSeconds: 42,
      sqlText: "select 1",
    },
  ]);
});

test("uses database-native system views for activity lists", () => {
  assert.match(databaseActivityListSql("mysql"), /information_schema\.PROCESSLIST/);
  assert.match(databaseActivityListSql("postgres"), /pg_stat_activity/);
  assert.match(databaseActivityListSql("sqlserver"), /sys\.dm_exec_requests/);
  assert.match(databaseActivityListSql("clickhouse"), /system\.processes/);
});
