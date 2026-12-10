import { strict as assert } from "node:assert";
import test from "node:test";
import { resolveExecutableSqlStatements } from "../../apps/desktop/src/lib/executeSqlScript.ts";

test("flattens comment-prefixed schema sync SQL into executable statements", () => {
  const sql = [
    "-- Create table: orders",
    "CREATE TABLE `orders` (`id` int);",
    "",
    "-- Alter table: users",
    "ALTER TABLE `users`",
    "  ADD COLUMN `name` varchar(64);",
  ].join("\n");

  assert.deepEqual(resolveExecutableSqlStatements(sql), [
    "-- Create table: orders\nCREATE TABLE `orders` (`id` int)",
    "-- Alter table: users\nALTER TABLE `users`\n  ADD COLUMN `name` varchar(64)",
  ]);
});

test("re-splits prebuilt statements that still contain comment headers", () => {
  assert.deepEqual(
    resolveExecutableSqlStatements(undefined, [
      "-- Drop table: old\nDROP TABLE IF EXISTS old;",
      "CREATE TABLE `users` (`id` int);",
    ]),
    ["-- Drop table: old\nDROP TABLE IF EXISTS old", "CREATE TABLE `users` (`id` int)"],
  );
});

test("ignores comment-only SQL instead of treating it as a runnable statement", () => {
  assert.deepEqual(resolveExecutableSqlStatements("-- review this table\n-- nothing to run\n"), []);
  assert.deepEqual(resolveExecutableSqlStatements(undefined, ["-- skip", "   "]), []);
});
