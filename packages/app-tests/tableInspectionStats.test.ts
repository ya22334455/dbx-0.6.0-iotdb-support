import assert from "node:assert/strict";
import test from "node:test";
import {
  buildTableInspectionStatisticsSql,
  filterStructureInspectRows,
  parseTableInspectionStatistics,
  resolveTableIsEmpty,
  structureInspectSummaryCounts,
  tableInspectionStatisticKey,
  topLargeStructureInspectRows,
} from "../../apps/desktop/src/lib/tableInspectionStats.ts";

test("builds only supported database statistics queries and escapes schemas", () => {
  assert.match(buildTableInspectionStatisticsSql("mysql", "sales'archive") || "", /sales''archive/);
  assert.match(buildTableInspectionStatisticsSql("postgres", "public") || "", /pg_stat_user_tables/);
  assert.match(buildTableInspectionStatisticsSql("sqlserver", "dbo") || "", /sys\.partitions/);
  assert.match(buildTableInspectionStatisticsSql("oracle", "SYSTEM") || "", /all_tables/);
  assert.match(buildTableInspectionStatisticsSql("clickhouse", "default") || "", /system\.tables/);
  assert.equal(buildTableInspectionStatisticsSql("sqlite", "main"), null);
});

test("parses named statistics columns without depending on column order", () => {
  const statistics = parseTableInspectionStatistics({
    columns: ["ROW_ESTIMATE", "TABLE_NAME", "TABLE_SCHEMA"],
    rows: [
      [120, "orders", "public"],
      [null, "unknown", "public"],
    ],
    affected_rows: 0,
    execution_time_ms: 1,
  });

  assert.deepEqual(statistics, [{ schema: "public", tableName: "orders", rowEstimate: 120 }]);
  assert.equal(tableInspectionStatisticKey("Public", "Orders"), tableInspectionStatisticKey("public", "orders"));
});

test("resolveTableIsEmpty prefers catalog estimates when present", () => {
  assert.equal(resolveTableIsEmpty(1, 0), true);
  assert.equal(resolveTableIsEmpty(0, 10), false);
  assert.equal(resolveTableIsEmpty(0, undefined), true);
  assert.equal(resolveTableIsEmpty(1, undefined), false);
});

test("filters inspect rows into empty large no-pk buckets", () => {
  const rows = [
    { name: "a", columnCount: 2, primaryKeyCount: 0, indexCount: 1, rowEstimate: 0, isEmpty: true },
    { name: "b", columnCount: 3, primaryKeyCount: 1, indexCount: 0, rowEstimate: 9000, isEmpty: false },
    { name: "c", columnCount: 1, primaryKeyCount: 0, indexCount: 0, rowEstimate: 5, isEmpty: false },
    { name: "d", columnCount: 0, primaryKeyCount: 0, indexCount: 0, isEmpty: false, error: "boom" },
  ];
  assert.deepEqual(
    filterStructureInspectRows(rows, "empty").map((row) => row.name),
    ["a"],
  );
  assert.deepEqual(
    topLargeStructureInspectRows(rows, 1).map((row) => row.name),
    ["b"],
  );
  assert.deepEqual(
    filterStructureInspectRows(rows, "no-pk").map((row) => row.name),
    ["a", "c"],
  );
  assert.deepEqual(structureInspectSummaryCounts(rows), {
    checked: 4,
    empty: 1,
    noPrimaryKey: 2,
    noSecondaryIndex: 2,
    failed: 1,
  });
});
