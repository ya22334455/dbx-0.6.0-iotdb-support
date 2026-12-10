import test from "node:test";
import assert from "node:assert/strict";
import { extractTerminalCwd, formatHostUptime } from "@/lib/sshTerminalCwd";

test("extracts absolute paths from user@host:/path prompts", () => {
  const buf = "\u001b[32mubuntu@prod-01\u001b[0m:\u001b[34m/var/log/nginx\u001b[0m$ ";
  assert.equal(extractTerminalCwd(buf), "/var/log/nginx");
});

test("extracts and expands tilde paths for root and normal users", () => {
  assert.equal(extractTerminalCwd("root@db-node:~/scripts# "), "/root/scripts");
  assert.equal(extractTerminalCwd("[deploy@web-1 ~/app/releases]$ "), "/home/deploy/app/releases");
});

test("extracts paths from CentOS/RHEL bracket prompts", () => {
  assert.equal(extractTerminalCwd("[root@centos7 /etc/systemd/system]# "), "/etc/systemd/system");
});

test("falls back to standalone pwd output lines", () => {
  const buf = "pwd\r\n/opt/nacos/conf\r\n$ ";
  assert.equal(extractTerminalCwd(buf), "/opt/nacos/conf");
});

test("formats host uptime cleanly", () => {
  assert.equal(formatHostUptime(93784), "1d 2h");
  assert.equal(formatHostUptime(3900), "1h 5m");
  assert.equal(formatHostUptime(420), "7m");
  assert.equal(formatHostUptime(null), "-");
});
