import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  decodeSshFavoriteCommand,
  encodeSshFavoriteCommand,
  exportSshFavoriteCommands,
  groupSshFavoriteCommands,
  importSshFavoriteCommands,
  listSshFavoriteCommands,
} from "../../apps/desktop/src/lib/sshFavoriteCommand.ts";

describe("sshFavoriteCommand", () => {
  it("keeps plain favorites unchanged", () => {
    assert.equal(encodeSshFavoriteCommand({ command: "df -h" }), "df -h");
    assert.deepEqual(decodeSshFavoriteCommand("df -h"), {
      raw: "df -h",
      command: "df -h",
      label: "df -h",
      group: "",
    });
  });

  it("encodes label and group when needed", () => {
    const raw = encodeSshFavoriteCommand({
      command: "df -h",
      label: "磁盘",
      group: "系统",
    });
    assert.match(raw, /^@j:/);
    const decoded = decodeSshFavoriteCommand(raw);
    assert.equal(decoded.command, "df -h");
    assert.equal(decoded.label, "磁盘");
    assert.equal(decoded.group, "系统");
  });

  it("groups favorites with empty group first", () => {
    const items = listSshFavoriteCommands([
      encodeSshFavoriteCommand({ command: "b", group: "ops" }),
      "a",
      encodeSshFavoriteCommand({ command: "c", group: "ops" }),
    ]);
    const groups = groupSshFavoriteCommands(items);
    assert.equal(groups[0]?.group, "");
    assert.equal(groups[0]?.items[0]?.command, "a");
    assert.equal(groups[1]?.group, "ops");
    assert.equal(groups[1]?.items.length, 2);
  });

  it("exports and imports without duplicating commands", () => {
    const raw = [
      "df -h",
      encodeSshFavoriteCommand({ command: "free -h", label: "内存", group: "系统" }),
    ];
    const exported = exportSshFavoriteCommands(raw);
    const result = importSshFavoriteCommands(raw, exported);
    assert.equal(result.added, 0);
    assert.equal(result.skipped, 2);

    const merged = importSshFavoriteCommands(["df -h"], exported);
    assert.equal(merged.added, 1);
    assert.equal(merged.skipped, 1);
    const list = listSshFavoriteCommands(merged.next);
    assert.equal(list.length, 2);
    assert.ok(list.some((item) => item.command === "free -h" && item.group === "系统"));
  });
});
