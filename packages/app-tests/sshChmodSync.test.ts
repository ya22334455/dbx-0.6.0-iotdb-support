import { strict as assert } from "node:assert";
import test from "node:test";
import {
  chmodBitsFromMode,
  chmodModeFromBits,
  formatChmodCommand,
  formatChmodOctal,
  parseChmodOctal,
} from "../../apps/desktop/src/lib/sshChmod.ts";
import { buildSftpSyncPlan, joinLocalSyncPath, joinRemotePath } from "../../apps/desktop/src/lib/sftpSyncPlan.ts";

test("converts chmod bits and octal values", () => {
  assert.equal(formatChmodOctal(chmodModeFromBits(chmodBitsFromMode(0o755))), "755");
  assert.equal(parseChmodOctal("0644"), 0o644);
  assert.equal(formatChmodCommand(["/var/www/app.sh", "/tmp/run"], 0o755), "chmod 755 '/var/www/app.sh' '/tmp/run'");
  assert.equal(formatChmodCommand(["/opt/app"], 0o750, true), "chmod -R 750 '/opt/app'");
});

test("builds one-way and two-way SFTP sync actions", () => {
  const local = [
    { relativePath: "bin", kind: "directory" as const },
    { relativePath: "bin/app.sh", kind: "file" as const, size: 12, mtimeMs: 20000 },
    { relativePath: "only-local.txt", kind: "file" as const, size: 4, mtimeMs: 1000 },
  ];
  const remote = [
    { relativePath: "bin", kind: "directory" as const },
    { relativePath: "bin/app.sh", kind: "file" as const, size: 10, mtimeMs: 10000 },
    { relativePath: "only-remote.txt", kind: "file" as const, size: 8, mtimeMs: 30000 },
  ];

  assert.deepEqual(
    buildSftpSyncPlan(local, remote, "upload", "newer").map((item) => `${item.type}:${item.relativePath}`),
    ["upload:bin/app.sh", "upload:only-local.txt"],
  );
  assert.deepEqual(
    buildSftpSyncPlan(local, remote, "download", "missing").map((item) => `${item.type}:${item.relativePath}`),
    ["download:only-remote.txt"],
  );
  assert.deepEqual(
    buildSftpSyncPlan(local, remote, "both", "newer").map((item) => `${item.type}:${item.relativePath}`),
    ["upload:bin/app.sh", "upload:only-local.txt", "download:only-remote.txt"],
  );
  assert.equal(joinRemotePath("/var/www", "bin/app.sh"), "/var/www/bin/app.sh");
  assert.equal(joinLocalSyncPath("C:\\data", "bin/app.sh"), "C:\\data\\bin\\app.sh");
});
