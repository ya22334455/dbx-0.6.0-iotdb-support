import { strict as assert } from "node:assert";
import test from "node:test";
import { computeSideBySideDiff } from "../../apps/desktop/src/lib/textDiff.ts";

test("computeSideBySideDiff reports identical text without changes", () => {
  const diff = computeSideBySideDiff("SELECT 1;\r\nSELECT 2;", "SELECT 1;\nSELECT 2;");
  assert.equal(diff.identical, true);
  assert.equal(diff.same, 2);
  assert.equal(diff.added, 0);
  assert.equal(diff.removed, 0);
  assert.equal(diff.modified, 0);
});

test("computeSideBySideDiff classifies modified, added, and removed lines", () => {
  const before = ["SELECT id", "FROM users", "WHERE active = 1"].join("\n");
  const after = ["SELECT id, email", "FROM users", "WHERE active = 1", "ORDER BY id DESC"].join("\n");
  const diff = computeSideBySideDiff(before, after);
  assert.equal(diff.identical, false);
  assert.equal(diff.modified, 1);
  assert.equal(diff.added, 1);
  assert.equal(diff.removed, 0);
  assert.equal(diff.same, 2);
  assert.equal(diff.rows[0]?.kind, "modified");
  assert.equal(diff.rows[0]?.leftLine, 1);
  assert.equal(diff.rows[0]?.rightLine, 1);
  assert.equal(diff.rows[3]?.kind, "added");
  assert.equal(diff.rows[3]?.rightLine, 4);
});
