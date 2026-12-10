import test from "node:test";
import assert from "node:assert/strict";
import { buildCompressCommand, buildExtractCommand, isExtractableArchive, sortSftpEntries } from "@/lib/sftpArchive";
import type { SftpEntry } from "@/lib/tauri";

const sampleEntries: SftpEntry[] = [
  { name: "b.log", path: "/var/log/b.log", kind: "file", size: 500, modified: "2026-12-01T10:00:00Z" },
  { name: "a.log", path: "/var/log/a.log", kind: "file", size: 2000, modified: "2026-12-01T12:00:00Z" },
  { name: "sub", path: "/var/log/sub", kind: "directory", size: 0, modified: "2026-12-01T08:00:00Z" },
];

test("sortSftpEntries keeps directories first and sorts files by size and modified time", () => {
  const bySizeDesc = sortSftpEntries(sampleEntries, "size", "desc");
  assert.deepEqual(
    bySizeDesc.map((e) => e.name),
    ["sub", "a.log", "b.log"],
  );

  const bySizeAsc = sortSftpEntries(sampleEntries, "size", "asc");
  assert.deepEqual(
    bySizeAsc.map((e) => e.name),
    ["sub", "b.log", "a.log"],
  );

  const byMtimeDesc = sortSftpEntries(sampleEntries, "modified", "desc");
  assert.deepEqual(
    byMtimeDesc.map((e) => e.name),
    ["sub", "a.log", "b.log"],
  );
});

test("buildCompressCommand and buildExtractCommand safely quote paths and detect archive formats", () => {
  assert.equal(isExtractableArchive("backup.tar.gz"), true);
  assert.equal(isExtractableArchive("logs.zip"), true);
  assert.equal(isExtractableArchive("notes.txt"), false);

  const compress = buildCompressCommand("/var/log", ["app.log", "my dir"], "bundle");
  assert.equal(compress, "cd '/var/log' && tar -czf 'bundle.tar.gz' -- 'app.log' 'my dir'");

  assert.equal(buildExtractCommand("/opt/app", "release.tar.gz"), "cd '/opt/app' && tar -xzf 'release.tar.gz'");
  assert.equal(buildExtractCommand("/opt/app", "data.zip"), "cd '/opt/app' && unzip -o 'data.zip'");
  assert.equal(buildExtractCommand("/opt/app", "plain.txt"), null);
});
