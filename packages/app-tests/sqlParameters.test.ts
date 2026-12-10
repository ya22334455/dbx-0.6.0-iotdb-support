import test from "node:test";
import assert from "node:assert/strict";
import { extractSqlParameters, formatSqlParamLiteral, substituteSqlParameters } from "@/lib/sqlParameters";

test("extractSqlParameters finds :param and {{param}} while ignoring strings, comments, casts, and timestamps", () => {
  const sql = `
    -- ignore :in_line_comment and {{also_ignored}}
    /* ignore :in_block_comment */
    SELECT id::text, 'keep :in_string and {{in_string}}', '2026-12-01 12:30:00', @x := 1
    FROM orders
    WHERE user_id = :user_id
      AND status = {{status}}
      AND tenant_id = :user_id
      AND created_at >= :start_time
  `;
  assert.deepEqual(extractSqlParameters(sql), ["user_id", "status", "start_time"]);
});

test("extractSqlParameters skips PostgreSQL dollar-quoted blocks and trigger :NEW/:OLD pseudo-records", () => {
  const pgFn = `
    CREATE OR REPLACE FUNCTION audit_fn() RETURNS trigger AS $body$
    BEGIN
      INSERT INTO logs(msg) VALUES ('ignore :inside_dollar and {{inside_dollar}}');
      IF :NEW.status <> :OLD.status THEN
        RETURN NEW;
      END IF;
    END;
    $body$ LANGUAGE plpgsql;
  `;
  assert.deepEqual(extractSqlParameters(pgFn), []);

  const oracleTrigger = "CREATE TRIGGER trg BEFORE INSERT ON t FOR EACH ROW BEGIN :NEW.updated_at := SYSDATE; END;";
  assert.deepEqual(extractSqlParameters(oracleTrigger), []);
});

test("substituteSqlParameters formats auto, string, and raw modes safely", () => {
  const sql = "SELECT * FROM orders WHERE id = :id AND note = :note AND id IN ({{ids}})";
  const rendered = substituteSqlParameters(sql, {
    id: { value: "42", mode: "auto" },
    note: { value: "O'Reilly", mode: "auto" },
    ids: { value: "1, 2, 3", mode: "raw" },
  });
  assert.equal(rendered, "SELECT * FROM orders WHERE id = 42 AND note = 'O''Reilly' AND id IN (1, 2, 3)");

  assert.equal(formatSqlParamLiteral({ value: "00123", mode: "auto" }), "'00123'");
  assert.equal(formatSqlParamLiteral({ value: "123", mode: "string" }), "'123'");
  assert.equal(formatSqlParamLiteral({ value: "NULL", mode: "auto" }), "NULL");
});
