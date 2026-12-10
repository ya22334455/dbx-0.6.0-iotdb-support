import assert from "node:assert/strict";
import test from "node:test";
import {
  connectionTestVersionLabel,
  parseConnectionTestMessage,
  staleConnectionMessage,
  shouldMarkDisconnected,
} from "../../apps/desktop/src/lib/connectionHealth.ts";

test("metadata connection errors should turn off connected state", () => {
  assert.equal(shouldMarkDisconnected(new Error("connection closed by server")), true);
  assert.equal(shouldMarkDisconnected("broken pipe"), true);
  assert.equal(shouldMarkDisconnected("operation timed out"), true);
});

test("non-connection metadata errors should not turn off connected state", () => {
  assert.equal(shouldMarkDisconnected(new Error("permission denied for table users")), false);
  assert.equal(shouldMarkDisconnected("syntax error near SELECT"), false);
});

test("stale connection errors keep the original backend message", () => {
  assert.equal(staleConnectionMessage(new Error("connection reset by peer")), "connection reset by peer");
  assert.equal(staleConnectionMessage("closed"), "closed");
});

test("parses backend version and broker details without inventing fields", () => {
  assert.equal(parseConnectionTestMessage("Connection successful · version 8.0.36").version, "8.0.36");
  assert.equal(
    parseConnectionTestMessage("Connection successful · version unavailable (timeout)").version,
    "unavailable (timeout)",
  );
  assert.equal(parseConnectionTestMessage("Connection successful · brokers 3").version, "brokers 3");
  assert.equal(parseConnectionTestMessage("Connection successful").version, undefined);
  assert.equal(
    connectionTestVersionLabel(parseConnectionTestMessage("Connection successful (via legacy driver)")),
    "legacy driver",
  );
});
