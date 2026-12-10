import { strict as assert } from "node:assert";
import test from "node:test";
import { splitExecutableSqlStatements, sqlHasExecutableContent } from "../../apps/desktop/src/lib/schemaSyncSql.ts";

test("keeps create-table SQL that is prefixed with a comment header", () => {
  const sql = [
    "-- Create table: orders",
    "CREATE TABLE `orders` (",
    "  `id` int NOT NULL",
    ");",
    "",
    "-- Create table: users",
    "CREATE TABLE `users` (",
    "  `id` int NOT NULL",
    ");",
  ].join("\n");

  assert.deepEqual(splitExecutableSqlStatements(sql), [
    "-- Create table: orders\nCREATE TABLE `orders` (\n  `id` int NOT NULL\n)",
    "-- Create table: users\nCREATE TABLE `users` (\n  `id` int NOT NULL\n)",
  ]);
});

test("keeps multiline alter statements that start with a comment", () => {
  const sql = [
    "-- Alter table: users",
    "ALTER TABLE `users`",
    "  MODIFY COLUMN `name` varchar(64) NOT NULL COMMENT '用户姓名';",
    "",
    "ALTER TABLE `users` COMMENT = '用户表';",
  ].join("\n");

  assert.deepEqual(splitExecutableSqlStatements(sql), [
    "-- Alter table: users\nALTER TABLE `users`\n  MODIFY COLUMN `name` varchar(64) NOT NULL COMMENT '用户姓名'",
    "ALTER TABLE `users` COMMENT = '用户表'",
  ]);
});

test("does not treat comment-only chunks as executable statements", () => {
  const sql = "-- Drop skipped\n-- nothing else\n";
  assert.equal(sqlHasExecutableContent(sql), false);
  assert.deepEqual(splitExecutableSqlStatements(sql), []);
});

test("does not split on semicolons inside quoted strings or comments", () => {
  const sql = [
    "ALTER TABLE t ADD COLUMN note varchar(64) DEFAULT 'a;b';",
    "-- trailing; comment",
    "CREATE INDEX idx ON t (note);",
  ].join("\n");

  assert.deepEqual(splitExecutableSqlStatements(sql), [
    "ALTER TABLE t ADD COLUMN note varchar(64) DEFAULT 'a;b'",
    "-- trailing; comment\nCREATE INDEX idx ON t (note)",
  ]);
});
