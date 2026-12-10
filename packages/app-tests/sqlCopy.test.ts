import test from "node:test";
import assert from "node:assert/strict";
import {
  insertToReplaceInto,
  isMysqlFamilyDatabase,
  mysqlDdlWithoutAutoIncrementValue,
} from "@/lib/sqlCopy";

test("mysqlDdlWithoutAutoIncrementValue strips only table counter option", () => {
  const ddl = [
    "CREATE TABLE `orders` (",
    "  `id` bigint NOT NULL AUTO_INCREMENT,",
    "  `note` varchar(64) COMMENT 'AUTO_INCREMENT=999',",
    "  PRIMARY KEY (`id`)",
    ") ENGINE=InnoDB AUTO_INCREMENT=12345 DEFAULT CHARSET=utf8mb4;",
  ].join("\n");

  const stripped = mysqlDdlWithoutAutoIncrementValue(ddl);
  assert.ok(stripped);
  assert.ok(stripped.includes("`id` bigint NOT NULL AUTO_INCREMENT,"));
  assert.ok(stripped.includes("COMMENT 'AUTO_INCREMENT=999'"));
  assert.ok(!stripped.includes("AUTO_INCREMENT=12345"));
  assert.ok(stripped.includes(") ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;"));
});

test("mysqlDdlWithoutAutoIncrementValue returns undefined when table has no counter", () => {
  const ddl = "CREATE TABLE `t` (`id` int NOT NULL AUTO_INCREMENT, PRIMARY KEY (`id`)) ENGINE=InnoDB;";
  assert.equal(mysqlDdlWithoutAutoIncrementValue(ddl), undefined);
});

test("insertToReplaceInto converts statement-leading INSERT INTO to REPLACE INTO", () => {
  const sql = "INSERT INTO `orders` (`id`, `msg`) VALUES (1, 'INSERT INTO text');\nINSERT INTO `orders` (`id`, `msg`) VALUES (2, 'ok');";
  const replaced = insertToReplaceInto(sql);
  assert.equal(
    replaced,
    "REPLACE INTO `orders` (`id`, `msg`) VALUES (1, 'INSERT INTO text');\nREPLACE INTO `orders` (`id`, `msg`) VALUES (2, 'ok');",
  );
});

test("isMysqlFamilyDatabase matches MySQL-compatible dialects only", () => {
  assert.equal(isMysqlFamilyDatabase("mysql"), true);
  assert.equal(isMysqlFamilyDatabase("mariadb"), true);
  assert.equal(isMysqlFamilyDatabase("tidb"), true);
  assert.equal(isMysqlFamilyDatabase("postgres"), false);
  assert.equal(isMysqlFamilyDatabase("sqlite"), false);
});
