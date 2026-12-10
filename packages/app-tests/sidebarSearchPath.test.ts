import { strict as assert } from "node:assert";
import test from "node:test";
import { sidebarSearchHitPath } from "../../apps/desktop/src/lib/sidebarSearchPath.ts";
import type { TreeNode } from "../../apps/desktop/src/types/database.ts";

test("search hit path shows database for tables and schema when present", () => {
  const table: TreeNode = {
    id: "t1",
    label: "warn_area",
    type: "table",
    connectionId: "c",
    database: "bridata_dict",
  };
  assert.equal(sidebarSearchHitPath(table), "bridata_dict");
  assert.equal(sidebarSearchHitPath({ ...table, schema: "public" }), "bridata_dict / public");
  assert.equal(
    sidebarSearchHitPath({
      id: "col",
      label: "id",
      type: "column",
      connectionId: "c",
      database: "bridata_dict",
      tableName: "warn_area",
    }),
    "bridata_dict / warn_area",
  );
  assert.equal(sidebarSearchHitPath({ id: "db", label: "bridata_dict", type: "database", database: "bridata_dict" }), null);
});
