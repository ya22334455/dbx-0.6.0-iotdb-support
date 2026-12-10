import { strict as assert } from "node:assert";
import test from "node:test";
import {
  FROZEN_DATA_COLUMN_COUNT,
  frozenDataColumnWidth,
  scrollingColumnWindow,
} from "../../apps/desktop/src/lib/dataGridFrozenColumns.ts";

test("scrolling window keeps the first data column out of the virtualized range", () => {
  const offsets = [0, 80, 160, 280, 400];
  assert.equal(frozenDataColumnWidth(offsets, FROZEN_DATA_COLUMN_COUNT), 80);
  assert.deepEqual(
    scrollingColumnWindow({ start: 0, end: 4, beforeWidth: 0, afterWidth: 0 }, 1, offsets),
    { start: 1, end: 4, beforeWidth: 0, afterWidth: 0 },
  );
  assert.deepEqual(
    scrollingColumnWindow({ start: 2, end: 4, beforeWidth: 160, afterWidth: 0 }, 1, offsets),
    { start: 2, end: 4, beforeWidth: 80, afterWidth: 0 },
  );
});
