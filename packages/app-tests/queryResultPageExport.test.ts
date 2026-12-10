import { strict as assert } from "node:assert";
import test from "node:test";
import { formatCsv, formatCsvRows } from "../../apps/desktop/src/lib/exportFormats.ts";
import { finishQueryExportContent, formatQueryExportPage } from "../../apps/desktop/src/lib/queryResultPageExport.ts";
import { isExportTaskActive, isExportTaskFinished, isRevealableExportPath } from "../../apps/desktop/src/composables/useExportTracker.ts";

test("csv page export writes header only on the first page", async () => {
  const first = await formatQueryExportPage({
    format: "csv",
    columns: ["id", "name"],
    rows: [[1, "a"]],
    firstPage: true,
  });
  const next = await formatQueryExportPage({
    format: "csv",
    columns: ["id", "name"],
    rows: [[2, "b"]],
    firstPage: false,
  });
  assert.equal(first, '"id","name"\n"1","a"');
  assert.equal(next, '"2","b"');
  assert.equal(formatCsv(["id"], [["1"]]), '"id"\n"1"');
  assert.equal(formatCsvRows([["x", "y"]]), '"x","y"');
});

test("json page export streams array pieces without buffering later pages", async () => {
  const first = await formatQueryExportPage({
    format: "json",
    columns: ["id"],
    rows: [[1]],
    firstPage: true,
  });
  const next = await formatQueryExportPage({
    format: "json",
    columns: ["id"],
    rows: [[2]],
    firstPage: false,
  });
  assert.equal(first, '[\n{"id":1}');
  assert.equal(next, ',\n{"id":2}');
  assert.equal(finishQueryExportContent("json", true), "\n]\n");
});

test("background task helpers treat sql-file statement updates as active", () => {
  assert.equal(isExportTaskActive("statementDone"), true);
  assert.equal(isExportTaskActive("Started"), true);
  assert.equal(isExportTaskFinished("done"), true);
  assert.equal(isRevealableExportPath({ filePath: "C:\\\\tmp\\\\a.csv", kind: "export" }), true);
  assert.equal(isRevealableExportPath({ filePath: "__web_export_1.sql", kind: "db-export" }), false);
  assert.equal(isRevealableExportPath({ filePath: "C:\\\\tmp\\\\a.csv", kind: "import" }), false);
});
