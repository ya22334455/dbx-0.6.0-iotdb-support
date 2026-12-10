import { strict as assert } from "node:assert";
import test from "node:test";
import {
  autoMapImportColumns,
  normalizeImportColumnName,
  requiredUnmappedColumns,
} from "../../apps/desktop/src/lib/tableImport.ts";

test("normalizes import column names for matching", () => {
  assert.equal(normalizeImportColumnName(" User ID "), "user id");
  assert.equal(normalizeImportColumnName("user_id"), "user id");
  assert.equal(normalizeImportColumnName("USER-ID"), "user id");
});

test("auto maps source columns to matching target columns and skips unknown columns", () => {
  const mapping = autoMapImportColumns(
    ["id", "Name", "created-at", "ignored"],
    ["user_id", "name", "created_at"],
  );

  assert.deepEqual(mapping, {
    id: "",
    Name: "name",
    "created-at": "created_at",
    ignored: "",
  });
});

test("blocks unmapped primary keys and non-null columns without defaults", () => {
  const required = requiredUnmappedColumns(
    [
      {
        name: "id",
        data_type: "int",
        is_nullable: false,
        column_default: null,
        is_primary_key: true,
        extra: "auto_increment",
      },
      {
        name: "email",
        data_type: "varchar",
        is_nullable: false,
        column_default: null,
        is_primary_key: false,
        extra: null,
      },
      {
        name: "name",
        data_type: "varchar",
        is_nullable: true,
        column_default: null,
        is_primary_key: false,
        extra: null,
      },
    ],
    { Name: "name" },
  );

  assert.deepEqual(
    required.map((column) => column.name),
    ["email"],
  );
});
