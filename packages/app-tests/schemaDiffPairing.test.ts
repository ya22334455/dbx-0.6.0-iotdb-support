import assert from "node:assert/strict";
import test from "node:test";
import { pairSchemaTables } from "../../apps/desktop/src/lib/schemaDiff.ts";

test("schema pairs ignore case and honor an explicit table mapping", () => {
  const pairs = pairSchemaTables(
    ["Users", "Orders"],
    ["users", "purchases"],
    true,
    [{ source: "Orders", target: "purchases" }],
  );
  assert.deepEqual(pairs, [
    { source: "Users", target: "users" },
    { source: "Orders", target: "purchases" },
  ]);
});
