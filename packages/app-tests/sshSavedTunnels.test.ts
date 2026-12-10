import test from "node:test";
import assert from "node:assert/strict";
import { removeSavedSshTunnel, upsertSavedSshTunnel } from "@/lib/sshSavedTunnels";

test("upsertSavedSshTunnel adds, deduplicates, and updates label", () => {
  const list1 = upsertSavedSshTunnel([], {
    label: "Prod MySQL",
    localHost: "127.0.0.1",
    localPort: "13306",
    remoteHost: "10.0.1.5",
    remotePort: "3306",
  });
  assert.equal(list1.length, 1);
  assert.equal(list1[0].label, "Prod MySQL");

  const list2 = upsertSavedSshTunnel(list1, {
    label: "Prod MySQL Primary",
    localHost: "127.0.0.1",
    localPort: "13306",
    remoteHost: "10.0.1.5",
    remotePort: "3306",
  });
  assert.equal(list2.length, 1);
  assert.equal(list2[0].label, "Prod MySQL Primary");

  const list3 = upsertSavedSshTunnel(list2, {
    label: "",
    localHost: "",
    localPort: "",
    remoteHost: "10.0.1.9",
    remotePort: "8848",
  });
  assert.equal(list3.length, 2);
  assert.equal(list3[0].label, "10.0.1.9:8848");
  assert.equal(list3[0].localHost, "127.0.0.1");

  const list4 = removeSavedSshTunnel(list3, list3[0].id);
  assert.equal(list4.length, 1);
  assert.equal(list4[0].remoteHost, "10.0.1.5");
});
