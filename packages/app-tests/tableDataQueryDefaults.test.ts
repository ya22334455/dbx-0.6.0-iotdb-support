import test from "node:test";
import assert from "node:assert/strict";
import {
  loadTableDataQueryDefaults,
  removeTableDataQueryDefaults,
  saveTableDataQueryDefaults,
  shouldRetryWithoutTableDataQueryDefaults,
  type TableDataQueryDefaultsScope,
} from "@/lib/tableDataQueryDefaults";
import type { QueryResult } from "@/types/database";

function installMemoryStorage() {
  const store = new Map<string, string>();
  (globalThis as any).localStorage = {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => store.set(key, value),
    removeItem: (key: string) => store.delete(key),
    clear: () => store.clear(),
  };
}

const scope: TableDataQueryDefaultsScope = {
  connectionId: "conn-1",
  database: "app",
  schema: "public",
  tableName: "orders",
};

test("tableDataQueryDefaults saves, reloads, isolates scopes, and clears", () => {
  installMemoryStorage();
  assert.equal(saveTableDataQueryDefaults(scope, { whereInput: "status = 1", orderBy: "id DESC" }), true);
  assert.deepEqual(loadTableDataQueryDefaults(scope), { whereInput: "status = 1", orderBy: "id DESC" });
  assert.equal(loadTableDataQueryDefaults({ ...scope, tableName: "users" }), undefined);
  assert.equal(loadTableDataQueryDefaults({ ...scope, database: "other" }), undefined);
  removeTableDataQueryDefaults(scope);
  assert.equal(loadTableDataQueryDefaults(scope), undefined);
});

test("shouldRetryWithoutTableDataQueryDefaults triggers only when defaults were applied and query errored", () => {
  const errResult = { columns: ["Error"], rows: [["Unknown column"]], affected_rows: 0, execution_time_ms: 1 } as QueryResult;
  const okResult = { columns: ["id"], rows: [[1]], affected_rows: 0, execution_time_ms: 1 } as QueryResult;
  assert.equal(shouldRetryWithoutTableDataQueryDefaults({ whereInput: "gone = 1" }, errResult), true);
  assert.equal(shouldRetryWithoutTableDataQueryDefaults({ orderBy: "gone DESC" }, errResult), true);
  assert.equal(shouldRetryWithoutTableDataQueryDefaults({}, errResult), false);
  assert.equal(shouldRetryWithoutTableDataQueryDefaults(undefined, errResult), false);
  assert.equal(shouldRetryWithoutTableDataQueryDefaults({ whereInput: "id = 1" }, okResult), false);
  assert.equal(shouldRetryWithoutTableDataQueryDefaults({ whereInput: "id = 1" }, null), false);
});
