import { strict as assert } from "node:assert";
import test from "node:test";
import { collectDataGridPageSearchMatches } from "../../apps/desktop/src/lib/dataGridPageSearch.ts";

test("Ctrl+F matches column names before cell values on the current page", () => {
  const matches = collectDataGridPageSearchMatches({
    query: "name",
    columns: ["id", "user_name", "email"],
    columnComments: [null, "显示名", null],
    rows: [
      { data: [1, "alice", "a@example.com"] },
      { data: [2, "bob", "name@example.com"] },
    ],
    formatCell: (value) => String(value),
  });

  assert.deepEqual(
    matches.map((match) => ({ kind: match.kind, col: match.col, row: match.kind === "cell" ? match.displayRow : -1 })),
    [
      { kind: "column", col: 1, row: -1 },
      { kind: "cell", col: 2, row: 1 },
    ],
  );
});

test("Ctrl+F also matches column comments", () => {
  const matches = collectDataGridPageSearchMatches({
    query: "创建",
    columns: ["id", "created_at"],
    columnComments: [null, "创建时间"],
    rows: [{ data: [1, "2026-01-01"] }],
    formatCell: (value) => String(value),
  });

  assert.equal(matches.length, 1);
  assert.deepEqual(matches[0], { kind: "column", col: 1 });
});

test("search scope switches between page data, the current column, and column names", () => {
  const shared = {
    query: "name",
    columns: ["id", "user_name", "email"],
    rows: [
      { data: [1, "alice", "name@example.com"] },
      { data: [2, "bob", "a@example.com"] },
    ],
    formatCell: (value: unknown) => String(value),
  };

  assert.deepEqual(
    collectDataGridPageSearchMatches({ ...shared, scope: "data" }).map((match) => match.kind),
    ["cell"],
  );
  assert.deepEqual(
    collectDataGridPageSearchMatches({ ...shared, scope: "columns" }).map((match) => match.kind),
    ["column"],
  );
  assert.deepEqual(
    collectDataGridPageSearchMatches({ ...shared, scope: "currentColumn", currentColumn: 2 }),
    [{ kind: "cell", displayRow: 0, col: 2 }],
  );
  assert.deepEqual(collectDataGridPageSearchMatches({ ...shared, scope: "currentColumn", currentColumn: null }), []);
});
