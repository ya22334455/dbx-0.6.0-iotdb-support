import test from "node:test";
import assert from "node:assert/strict";
import { classifyLogLineLevel, filterLogLines, highlightTerminalChunk } from "@/lib/sshLogHighlight";

test("classifyLogLineLevel distinguishes error, warn, info, and default", () => {
  assert.equal(classifyLogLineLevel("2026-12-01 ERROR failed to connect"), "error");
  assert.equal(classifyLogLineLevel("NullPointerException at line 12"), "default");
  assert.equal(classifyLogLineLevel("java.lang.RuntimeException: FATAL crash"), "error");
  assert.equal(classifyLogLineLevel("2026-12-01 WARN slow query 1200ms"), "warn");
  assert.equal(classifyLogLineLevel("2026-12-01 INFO server started"), "info");
  assert.equal(classifyLogLineLevel("plain output line"), "default");
});

test("filterLogLines applies level and keyword filters together", () => {
  const sample = [
    "INFO boot complete",
    "WARN disk almost full on /data",
    "ERROR db connection refused on /data",
    "ERROR redis timeout",
  ].join("\n");

  assert.equal(filterLogLines(sample, "all", "").length, 4);
  assert.equal(filterLogLines(sample, "warn", "").length, 3);
  assert.equal(filterLogLines(sample, "error", "").length, 2);
  const filtered = filterLogLines(sample, "warn", "/data");
  assert.equal(filtered.length, 2);
  assert.equal(filtered[0].level, "warn");
  assert.equal(filtered[1].level, "error");
});

test("highlightTerminalChunk colors keywords and IPv4 without breaking ANSI or TUI", () => {
  const plain = "ERROR connecting to 10.0.1.5:3306 WARN retrying INFO ok";
  const highlighted = highlightTerminalChunk(plain);
  assert.match(highlighted, /\x1b\[1;31mERROR\x1b\[0m/);
  assert.match(highlighted, /\x1b\[36m10\.0\.1\.5:3306\x1b\[0m/);
  assert.match(highlighted, /\x1b\[1;33mWARN\x1b\[0m/);
  assert.match(highlighted, /\x1b\[32mINFO\x1b\[0m/);

  // Existing colored text stays untouched
  const alreadyColored = "\x1b[34mERROR already blue\x1b[0m plain WARN";
  const preserved = highlightTerminalChunk(alreadyColored);
  assert.ok(preserved.startsWith("\x1b[34mERROR already blue\x1b[0m"));
  assert.match(preserved, /\x1b\[1;33mWARN\x1b\[0m/);

  // Fullscreen TUI sequences are left completely untouched
  const tui = "\x1b[?1049h\x1b[2JERROR in vim";
  assert.equal(highlightTerminalChunk(tui), tui);
});
