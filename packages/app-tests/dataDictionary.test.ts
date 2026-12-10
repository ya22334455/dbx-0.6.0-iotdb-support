import { strict as assert } from "node:assert";
import test from "node:test";
import {
  buildDataDictionaryXlsx,
  renderDataDictionaryMarkdown,
  suggestDataDictionaryFilename,
  type DataDictionaryDocument,
} from "../../apps/desktop/src/lib/dataDictionary.ts";

const sampleDoc: DataDictionaryDocument = {
  connectionName: "prod-mysql",
  database: "shop",
  generatedAt: "2026-12-01 12:00:00",
  includeIndexes: true,
  includeForeignKeys: true,
  tables: [
    {
      name: "orders",
      comment: "订单表 | 核心",
      columns: [
        {
          name: "id",
          data_type: "bigint",
          is_nullable: false,
          column_default: null,
          is_primary_key: true,
          extra: "auto_increment",
          comment: "主键",
        },
        {
          name: "user_id",
          data_type: "bigint",
          is_nullable: false,
          column_default: null,
          is_primary_key: false,
          extra: null,
          comment: "用户ID",
        },
      ],
      indexes: [
        {
          name: "idx_user",
          columns: ["user_id"],
          is_unique: false,
          is_primary: false,
          index_type: "BTREE",
        },
      ],
      foreignKeys: [
        {
          name: "fk_orders_user",
          column: "user_id",
          ref_table: "users",
          ref_column: "id",
        },
      ],
    },
  ],
};

test("renderDataDictionaryMarkdown includes overview, escaped comments, indexes, and foreign keys", () => {
  const md = renderDataDictionaryMarkdown(sampleDoc);
  assert.match(md, /# 数据字典：shop/);
  assert.match(md, /订单表 \\\| 核心/);
  assert.match(md, /\| id \| bigint \| PK \| NO \| - \| auto_increment \| 主键 \|/);
  assert.match(md, /### 索引/);
  assert.match(md, /idx_user/);
  assert.match(md, /### 外键/);
  assert.match(md, /fk_orders_user/);
});

test("buildDataDictionaryXlsx generates a valid multi-sheet zip workbook", () => {
  const bytes = buildDataDictionaryXlsx(sampleDoc);
  assert.equal(bytes[0], 0x50); // 'P'
  assert.equal(bytes[1], 0x4b); // 'K'
  const text = new TextDecoder().decode(bytes);
  assert.ok(text.includes("xl/worksheets/sheet1.xml"));
  assert.ok(text.includes("xl/worksheets/sheet2.xml"));
  assert.ok(text.includes("xl/worksheets/sheet3.xml"));
  assert.ok(text.includes("xl/worksheets/sheet4.xml"));
  assert.ok(text.includes("表概览"));
  assert.ok(text.includes("字段明细"));
  assert.ok(text.includes("索引明细"));
  assert.ok(text.includes("外键明细"));
});

test("suggestDataDictionaryFilename formats database, schema, and extension safely", () => {
  assert.equal(suggestDataDictionaryFilename("shop", undefined, "markdown"), "shop_dictionary.md");
  assert.equal(suggestDataDictionaryFilename("app", "public", "xlsx"), "app_public_dictionary.xlsx");
});
