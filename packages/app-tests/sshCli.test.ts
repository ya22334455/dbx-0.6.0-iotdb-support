import test from "node:test";
import assert from "node:assert/strict";
import { formatSshCliCommand } from "@/lib/sshCli";

test("formatSshCliCommand formats direct SSH with key_path and multi-hop ProxyJump", () => {
  const cmd = formatSshCliCommand({
    db_type: "ssh",
    host: "10.0.1.20",
    port: 2202,
    username: "deploy",
    url_params: "key_path=~/.ssh/prod.pem",
    transport_layers: [
      {
        type: "ssh",
        id: "j1",
        name: "Bastion",
        enabled: true,
        host: "bastion.example.com",
        port: 2222,
        user: "ops",
        password: "",
        key_path: "",
        key_passphrase: "",
        connect_timeout_secs: 5,
        expose_lan: false,
      },
    ],
  });
  assert.equal(cmd, "ssh -J ops@bastion.example.com:2222 -i ~/.ssh/prod.pem -p 2202 deploy@10.0.1.20");
});

test("formatSshCliCommand formats DB connection with two SSH hops", () => {
  const cmd = formatSshCliCommand({
    db_type: "mysql",
    host: "10.0.2.10",
    port: 3306,
    username: "root",
    url_params: "",
    transport_layers: [
      {
        type: "ssh",
        id: "j1",
        name: "Jump1",
        enabled: true,
        host: "jump1.example.com",
        port: 22,
        user: "alice",
        password: "",
        key_path: "",
        key_passphrase: "",
        connect_timeout_secs: 5,
        expose_lan: false,
      },
      {
        type: "ssh",
        id: "j2",
        name: "Jump2",
        enabled: true,
        host: "10.0.2.5",
        port: 2222,
        user: "bob",
        password: "",
        key_path: "~/.ssh/id_ed25519",
        key_passphrase: "",
        connect_timeout_secs: 5,
        expose_lan: false,
      },
    ],
  });
  assert.equal(cmd, "ssh -J alice@jump1.example.com -i ~/.ssh/id_ed25519 -p 2222 bob@10.0.2.5");
});
