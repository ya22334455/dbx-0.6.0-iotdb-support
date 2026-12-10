import test from "node:test";
import assert from "node:assert/strict";
import { buildTreeNodesFromLayout, setGroupColor } from "@/lib/sidebarLayout";
import type { ConnectionConfig, SidebarLayout } from "@/types/database";

function makeConn(id: string, name: string, color?: string): ConnectionConfig {
  return {
    id,
    name,
    db_type: "mysql",
    host: "127.0.0.1",
    port: 3306,
    username: "root",
    password: "",
    color,
    connect_timeout_secs: 5,
    query_timeout_secs: 30,
    ssl: false,
    ca_cert_path: "",
    sysdba: false,
  };
}

test("connections inside a colored group inherit group sidebarColor", () => {
  const layout: SidebarLayout = {
    groups: [{ id: "g1", name: "生产集群", collapsed: false, color: "#ef4444" }],
    order: [
      { type: "group", id: "g1", connectionIds: ["c1", "c2"] },
      { type: "connection", id: "c3" },
    ],
  };
  const nodes = buildTreeNodesFromLayout(
    layout,
    [makeConn("c1", "prod-db"), makeConn("c2", "prod-override", "#3b82f6"), makeConn("c3", "local-db")],
    new Set(),
  );
  const group = nodes[0]!;
  assert.equal(group.sidebarColor, "#ef4444");
  assert.equal(group.children?.[0]?.sidebarColor, "#ef4444");
  assert.equal(group.children?.[1]?.sidebarColor, "#ef4444");
  assert.equal(nodes[1]?.sidebarColor, undefined);

  const cleared = setGroupColor(layout, "g1", "");
  assert.equal(cleared.groups[0]?.color, undefined);
  const rebuilt = buildTreeNodesFromLayout(cleared, [makeConn("c1", "prod-db")], new Set());
  assert.equal(rebuilt[0]?.sidebarColor, undefined);
  assert.equal(rebuilt[0]?.children?.[0]?.sidebarColor, undefined);
});
