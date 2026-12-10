import { strict as assert } from "node:assert";
import test from "node:test";
import {
  computeJobProgress,
  computeWindowedRate,
  formatJobDuration,
  formatJobRate,
} from "../../apps/desktop/src/lib/jobProgress.ts";

test("formats durations for millisecond, second, and minute ranges", () => {
  assert.equal(formatJobDuration(420), "420 ms");
  assert.equal(formatJobDuration(1500), "1.5 s");
  assert.equal(formatJobDuration(12_000), "12 s");
  assert.equal(formatJobDuration(65_000), "1m 05s");
});

test("computes determinate percent and remaining time from rows", () => {
  const stats = computeJobProgress({ rowsDone: 250, totalRows: 1000, elapsedMs: 2000 });
  assert.equal(stats.percent, 25);
  assert.equal(stats.indeterminate, false);
  assert.equal(stats.rowsPerSecond, 125);
  assert.equal(stats.remainingMs, 6000);
});

test("uses byte progress when row total is unknown", () => {
  const stats = computeJobProgress({
    rowsDone: 80,
    totalRows: 0,
    bytesRead: 40,
    bytesTotal: 160,
    elapsedMs: 2000,
  });
  assert.equal(stats.percent, 25);
  assert.equal(stats.indeterminate, false);
  assert.equal(stats.remainingMs, 6000);
});

test("computes byte rate when only bytes are known", () => {
  const stats = computeJobProgress({
    rowsDone: 0,
    bytesRead: 2048,
    bytesTotal: 8192,
    elapsedMs: 2000,
  });
  assert.equal(stats.percent, 25);
  assert.equal(stats.bytesPerSecond, 1024);
});

test("stays indeterminate until a total is known", () => {
  const stats = computeJobProgress({ rowsDone: 40, elapsedMs: 2000 });
  assert.equal(stats.percent, null);
  assert.equal(stats.indeterminate, true);
  assert.equal(stats.remainingMs, null);
  assert.equal(formatJobRate(stats.rowsPerSecond), "20.0");
});

test("prefers recent windowed rate over the overall average", () => {
  const stats = computeJobProgress({
    rowsDone: 500,
    totalRows: 1000,
    elapsedMs: 10_000,
    windowRowsPerSecond: 100,
  });
  assert.equal(stats.rowsPerSecond, 100);
  assert.equal(stats.remainingMs, 5000);
});

test("computes windowed rate from recent samples", () => {
  const rate = computeWindowedRate([
    { atMs: 0, rowsDone: 0, bytesRead: 0 },
    { atMs: 8000, rowsDone: 100, bytesRead: 0 },
    { atMs: 10_000, rowsDone: 300, bytesRead: 0 },
  ]);
  assert.equal(rate.rowsPerSecond, 100);
});
