import test from "node:test";
import assert from "node:assert/strict";
import {
  SSH_TERMINAL_THEMES,
  formatSessionDuration,
  isDangerousMultiLinePaste,
  normalizeSshCursorStyle,
  normalizeSshRightClickMode,
  normalizeSshTerminalThemeId,
  resolveSshTerminalTheme,
} from "@/lib/sshTerminalThemes";

test("all terminal themes define complete 16-color ANSI palettes", () => {
  const required = [
    "background",
    "foreground",
    "cursor",
    "selectionBackground",
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "brightBlack",
    "brightRed",
    "brightGreen",
    "brightYellow",
    "brightBlue",
    "brightMagenta",
    "brightCyan",
    "brightWhite",
  ] as const;
  for (const preset of Object.values(SSH_TERMINAL_THEMES)) {
    for (const key of required) {
      assert.ok(preset.theme[key], `${preset.id} missing ${key}`);
    }
  }
});

test("resolveSshTerminalTheme follows dark/light for auto and respects explicit themes", () => {
  assert.equal(resolveSshTerminalTheme("auto", true).id, "tokyo-night");
  assert.equal(resolveSshTerminalTheme("auto", false).id, "github-light");
  assert.equal(resolveSshTerminalTheme("dracula", false).id, "dracula");
  assert.equal(normalizeSshTerminalThemeId("unknown"), "auto");
  assert.equal(normalizeSshCursorStyle("bar"), "bar");
  assert.equal(normalizeSshCursorStyle("bad"), "block");
  assert.equal(normalizeSshRightClickMode("xshell"), "xshell");
  assert.equal(normalizeSshRightClickMode("other"), "menu");
});

test("isDangerousMultiLinePaste flags multi-line text but ignores single lines", () => {
  assert.equal(isDangerousMultiLinePaste("ls -la").dangerous, false);
  assert.equal(isDangerousMultiLinePaste("ls -la\n").dangerous, false);
  const multi = isDangerousMultiLinePaste("cd /tmp\nrm -rf foo\necho done");
  assert.equal(multi.dangerous, true);
  assert.equal(multi.lineCount, 3);
  assert.deepEqual(multi.previewLines, ["cd /tmp", "rm -rf foo", "echo done"]);
});

test("formatSessionDuration formats mm:ss and hh:mm:ss", () => {
  assert.equal(formatSessionDuration(null, 10_000), "--:--");
  assert.equal(formatSessionDuration(10_000, 10_000 + 65_000), "01:05");
  assert.equal(formatSessionDuration(10_000, 10_000 + 3_723_000), "01:02:03");
});
