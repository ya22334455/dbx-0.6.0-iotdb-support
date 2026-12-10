import { strict as assert } from "node:assert";
import test from "node:test";
import { createPinia, setActivePinia } from "pinia";
import {
  areTabsInterleavedByDatabase,
  arrangeTabsByDatabaseOrder,
  buildTabBarClusters,
  buildTabStripItems,
  insertIndexForTabGroup,
  shouldShowTabOverflowControls,
  tabDisplayTitle,
} from "../../apps/desktop/src/lib/tabPresentation.ts";
import { useConnectionStore } from "../../apps/desktop/src/stores/connectionStore.ts";
import type { ConnectionConfig, QueryTab } from "../../apps/desktop/src/types/database.ts";

function installMemoryStorage() {
  const values = new Map<string, string>();
  const original = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
      clear: () => values.clear(),
    },
  });
  return () => {
    if (original) Object.defineProperty(globalThis, "localStorage", original);
    else Reflect.deleteProperty(globalThis, "localStorage");
  };
}

function conn(id: string): ConnectionConfig {
  return {
    id,
    name: "Prod",
    db_type: "postgres",
    host: "localhost",
    port: 5432,
    username: "postgres",
    password: "",
  };
}

function queryTab(overrides: Partial<QueryTab> = {}): QueryTab {
  return {
    id: "tab-1",
    title: "Query 1",
    connectionId: "conn-1",
    database: "app",
    sql: "",
    isExecuting: false,
    mode: "query",
    ...overrides,
  };
}

test("tab overflow controls only show when there are hidden tabs to reach", () => {
  assert.equal(shouldShowTabOverflowControls(0, true, true, true), false);
  assert.equal(shouldShowTabOverflowControls(3, false, false, false), false);
  assert.equal(shouldShowTabOverflowControls(3, true, false, false), true);
  assert.equal(shouldShowTabOverflowControls(3, false, true, false), true);
  assert.equal(shouldShowTabOverflowControls(3, false, false, true), true);
});

test("query tab display title uses custom title when present", () => {
  const restoreStorage = installMemoryStorage();
  setActivePinia(createPinia());
  useConnectionStore().addEphemeralConnection(conn("conn-1"));
  const t = (key: string) => key;

  try {
    assert.equal(tabDisplayTitle(queryTab(), t), "Query 1");
    assert.equal(tabDisplayTitle(queryTab({ title: "Revenue checks", customTitle: true }), t), "Revenue checks");
    assert.equal(
      tabDisplayTitle(
        queryTab({
          mode: "data",
          database: "bridata_dict",
          tableMeta: { tableName: "warn_area", columns: [], primaryKeys: [] },
        }),
        t,
      ),
      "warn_area",
    );
  } finally {
    restoreStorage();
  }
});

test("inserts a new tab after the last tab of the same database", () => {
  const tabs = [
    { connectionId: "c", database: "bridata_dict" },
    { connectionId: "c", database: "bridata_dmp" },
    { connectionId: "c", database: "bridata_dmp" },
  ];
  assert.equal(insertIndexForTabGroup(tabs, "c", "bridata_dict"), 1);
  assert.equal(insertIndexForTabGroup(tabs, "c", "bridata_dmp"), 3);
  assert.equal(insertIndexForTabGroup(tabs, "c", "other"), 3);
});

test("detects interleaved tabs from two databases", () => {
  assert.equal(
    areTabsInterleavedByDatabase([
      { connectionId: "c", database: "bridata_dict" },
      { connectionId: "c", database: "bridata_dmp" },
      { connectionId: "c", database: "bridata_dict" },
    ]),
    true,
  );
  assert.equal(
    areTabsInterleavedByDatabase([
      { connectionId: "c", database: "bridata_dict" },
      { connectionId: "c", database: "bridata_dict" },
      { connectionId: "c", database: "bridata_dmp" },
    ]),
    false,
  );
  assert.equal(
    areTabsInterleavedByDatabase([
      { connectionId: "c", database: "bridata_dict", pinned: true },
      { connectionId: "c", database: "bridata_dmp" },
      { connectionId: "c", database: "bridata_dict" },
    ]),
    false,
  );
});

test("arranges tabs into database groups and keeps pinned tabs first inside their group", () => {
  const arranged = arrangeTabsByDatabaseOrder([
    { id: "p", connectionId: "c", database: "bridata_dmp", pinned: true },
    { id: "a1", connectionId: "c", database: "bridata_dict" },
    { id: "b1", connectionId: "c", database: "bridata_dmp" },
    { id: "a2", connectionId: "c", database: "bridata_dict" },
  ]);
  assert.deepEqual(
    arranged.map((tab) => tab.id),
    ["p", "b1", "a1", "a2"],
  );
});

test("tab bar clusters stack queries under connection and database headers", () => {
  const restoreStorage = installMemoryStorage();
  setActivePinia(createPinia());
  useConnectionStore().addEphemeralConnection(conn("c"));
  useConnectionStore().addEphemeralConnection({ ...conn("c2"), id: "c2", name: "192.168.200.98" });
  const t = (key: string) => (key === "editor.noDatabase" ? "" : key);
  const tabs = [
    queryTab({ id: "a1", connectionId: "c", database: "terminal_manage", title: "新建查询" }),
    queryTab({ id: "a2", connectionId: "c", database: "terminal_manage", title: "新建查询" }),
    queryTab({
      id: "b1",
      connectionId: "c2",
      database: "runway_info_dev",
      title: "manage_vehicle_partitions",
      pinned: true,
    }),
  ];

  try {
    const clusters = buildTabBarClusters(tabs, t);
    assert.deepEqual(
      clusters.map((cluster) => ({
        connectionName: cluster.connectionName,
        databaseName: cluster.databaseName,
        tabIds: cluster.tabs.map((tab) => tab.id),
      })),
      [
        { connectionName: "Prod", databaseName: "terminal_manage", tabIds: ["a1", "a2"] },
        { connectionName: "192.168.200.98", databaseName: "runway_info_dev", tabIds: ["b1"] },
      ],
    );
    assert.equal(buildTabBarClusters(tabs.slice(0, 2), t).length, 1);
  } finally {
    restoreStorage();
  }
});

test("tab strip inserts a group label when more than one database is open", () => {
  const restoreStorage = installMemoryStorage();
  setActivePinia(createPinia());
  useConnectionStore().addEphemeralConnection(conn("c"));
  const t = (key: string) => key;
  const tabs = [
    queryTab({ id: "a1", connectionId: "c", database: "bridata_dict", title: "warn_area", mode: "data" }),
    queryTab({ id: "a2", connectionId: "c", database: "bridata_dict", title: "vehicle_parking", mode: "data" }),
    queryTab({ id: "b1", connectionId: "c", database: "bridata_dmp", title: "vehicle_xy", mode: "data" }),
  ];

  try {
    const items = buildTabStripItems(tabs, t);
    assert.deepEqual(
      items.map((item) => (item.type === "group" ? `group:${item.label}` : item.tab.id)),
      ["group:bridata_dict", "a1", "a2", "group:bridata_dmp", "b1"],
    );
    assert.deepEqual(
      buildTabStripItems(tabs.slice(0, 2), t).map((item) => (item.type === "group" ? item.label : item.tab.id)),
      ["a1", "a2"],
    );
  } finally {
    restoreStorage();
  }
});
