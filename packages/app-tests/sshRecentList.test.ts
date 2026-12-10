import { strict as assert } from "node:assert";
import test from "node:test";
import { rememberRecentItem, stepHistoryIndex } from "../../apps/desktop/src/lib/sshRecentList.ts";
import { findMatchesInLines, nextMatchIndex, stripAnsi } from "../../apps/desktop/src/lib/sshTerminalSearch.ts";

test("keeps newest unique recent items first", () => {
  assert.deepEqual(rememberRecentItem(["/var/log", "/etc"], "/home", 3), ["/home", "/var/log", "/etc"]);
  assert.deepEqual(rememberRecentItem(["/var/log", "/etc"], "/etc", 3), ["/etc", "/var/log"]);
  assert.deepEqual(rememberRecentItem(["/a", "/b", "/c"], "/d", 3), ["/d", "/a", "/b"]);
});

test("steps command history like a shell", () => {
  assert.equal(stepHistoryIndex(-1, "up", 3), 0);
  assert.equal(stepHistoryIndex(0, "up", 3), 1);
  assert.equal(stepHistoryIndex(2, "up", 3), 2);
  assert.equal(stepHistoryIndex(0, "down", 3), -1);
  assert.equal(stepHistoryIndex(-1, "down", 3), -1);
});

test("finds terminal matches without wrapping past the line", () => {
  const matches = findMatchesInLines(
    [
      { y: 0, text: "error: failed" },
      { y: 1, text: "Error: timeout" },
      { y: 2, text: "ok" },
    ],
    "error",
  );
  assert.equal(matches.length, 2);
  assert.equal(matches[0]?.y, 0);
  assert.equal(matches[1]?.y, 1);
  assert.equal(nextMatchIndex(-1, 2, 1), 0);
  assert.equal(nextMatchIndex(0, 2, 1), 1);
  assert.equal(nextMatchIndex(1, 2, 1), 0);
});

test("strips ANSI sequences from copied terminal output", () => {
  assert.equal(stripAnsi("\u001B[32mok\u001B[0m"), "ok");
});
