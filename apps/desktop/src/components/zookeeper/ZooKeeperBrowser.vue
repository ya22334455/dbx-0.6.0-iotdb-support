<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Bell, ChevronUp, FileCode, FolderOpen, Loader2, Plus, RefreshCw, Save, Square, Trash2 } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import * as api from "@/lib/api";
import type {
  ZooKeeperChildInfo,
  ZooKeeperCreateMode,
  ZooKeeperDataEncoding,
  ZooKeeperWatchEvent,
  ZooKeeperWatchInfo,
  ZooKeeperWatchMode,
  ZooKeeperNodeData,
  ZooKeeperNodeInfo,
} from "@/lib/api";
import { useToast } from "@/composables/useToast";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { matchesNameFilter } from "@/lib/listNameFilter";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
}>();

const { t } = useI18n();
const { toast } = useToast();
const { unlockOpen, unlockDetails, ensureOpsWriteAllowed, confirmProductionUnlock } = useProductionOpsWriteGate();
const { sizes: zkMainSizes, onResized: onZkMainResized } = useSplitPaneSizes("dbx-split:zk-main", [28, 72]);
const { sizes: zkBodySizes, onResized: onZkBodyResized } = useSplitPaneSizes("dbx-split:zk-body", [62, 38]);
const { sizes: zkMetaSizes, onResized: onZkMetaResized } = useSplitPaneSizes("dbx-split:zk-meta", [58, 42]);

const pathInput = ref("/");
const currentPath = ref("/");
const childFilter = ref("");
const nodeInfo = ref<ZooKeeperNodeInfo | null>(null);
const nodeData = ref<ZooKeeperNodeData | null>(null);
const dataEncoding = ref<ZooKeeperDataEncoding>("utf8");
const dataText = ref("");
const createPath = ref("/new-node");
const createData = ref("");
const createEncoding = ref<ZooKeeperDataEncoding>("utf8");
const createMode = ref<ZooKeeperCreateMode>("persistent");
const loading = ref(false);
const saving = ref(false);
const creating = ref(false);

const visibleChildren = computed(() =>
  (nodeInfo.value?.children ?? []).filter((child) => matchesNameFilter(child.name, childFilter.value)),
);

watch(currentPath, () => {
  childFilter.value = "";
});
const deleting = ref(false);
const error = ref("");
const watchMode = ref<ZooKeeperWatchMode>("persistent");
const activeWatch = ref<ZooKeeperWatchInfo | null>(null);
const watchEvents = ref<ZooKeeperWatchEvent[]>([]);
const watchStarting = ref(false);
const watchStopping = ref(false);
const watchError = ref("");
const exportingSubtree = ref(false);
const importingNodes = ref(false);
const originalDataText = ref("");
const dataDirty = computed(() => dataText.value !== originalDataText.value);
let unlistenWatchEvents: (() => void) | null = null;

const statRows = computed(() => {
  const stat = nodeData.value?.stat || nodeInfo.value?.stat;
  if (!stat) return [];
  return [
    ["version", stat.version],
    ["children", stat.num_children],
    ["data length", stat.data_length],
    ["ctime", stat.ctime],
    ["mtime", stat.mtime],
    ["czxid", stat.czxid],
    ["mzxid", stat.mzxid],
    ["pzxid", stat.pzxid],
    ["cversion", stat.cversion],
    ["aversion", stat.aversion],
    ["ephemeral owner", stat.ephemeral_owner],
  ];
});

function normalizePath(value: string) {
  const trimmed = value.trim() || "/";
  if (trimmed === "/") return "/";
  return trimmed.replace(/\/+$/, "");
}

function parentPath(path: string) {
  if (path === "/") return "/";
  const next = path.slice(0, path.lastIndexOf("/")) || "/";
  return next;
}

function defaultChildPath(parent: string) {
  return parent === "/" ? "/new-node" : `${parent}/new-node`;
}

function applyNodeData(data: ZooKeeperNodeData) {
  nodeData.value = data;
  if (data.data_utf8 != null) {
    dataEncoding.value = "utf8";
    dataText.value = data.data_utf8;
  } else {
    dataEncoding.value = "base64";
    dataText.value = data.data_base64;
  }
  originalDataText.value = dataText.value;
}

async function openPath(path = pathInput.value) {
  const nextPath = normalizePath(path);
  loading.value = true;
  error.value = "";
  try {
    currentPath.value = nextPath;
    pathInput.value = nextPath;
    nodeInfo.value = await api.zookeeperListChildren(props.connectionId, nextPath);
    applyNodeData(await api.zookeeperGetData(props.connectionId, nextPath));
    createPath.value = defaultChildPath(nextPath);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}

async function refresh() {
  await openPath(currentPath.value);
}

async function saveData() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "saveData",
      onUnlocked: () => {
        void saveData();
      },
    })
  ) {
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    const stat = await api.zookeeperSetData(props.connectionId, {
      path: currentPath.value,
      data: dataText.value,
      encoding: dataEncoding.value,
      expected_version: nodeData.value?.stat.version ?? null,
    });
    if (nodeData.value) nodeData.value.stat = stat;
    toast(`Saved ${currentPath.value}`);
    await refresh();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    saving.value = false;
  }
}

async function createNode() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "createNode",
      onUnlocked: () => {
        void createNode();
      },
    })
  ) {
    return;
  }
  creating.value = true;
  error.value = "";
  try {
    await api.zookeeperCreateNode(props.connectionId, {
      path: normalizePath(createPath.value),
      data: createData.value,
      encoding: createEncoding.value,
      mode: createMode.value,
    });
    toast(`Created ${normalizePath(createPath.value)}`);
    createData.value = "";
    await openPath(parentPath(normalizePath(createPath.value)));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creating.value = false;
  }
}

async function deleteCurrentNode() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "deleteCurrentNode",
      onUnlocked: () => {
        void deleteCurrentNode();
      },
    })
  ) {
    return;
  }
  if (currentPath.value === "/") return;
  if (!window.confirm(`Delete ${currentPath.value}?`)) return;
  deleting.value = true;
  error.value = "";
  try {
    const deletedPath = currentPath.value;
    await api.zookeeperDeleteNode(props.connectionId, deletedPath, nodeData.value?.stat.version ?? null);
    toast(`Deleted ${deletedPath}`);
    await openPath(parentPath(deletedPath));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deleting.value = false;
  }
}

async function exportSubtree() {
  exportingSubtree.value = true;
  error.value = "";
  try {
    const payload = await api.zookeeperExportSubtree(props.connectionId, currentPath.value);
    const [{ save }, { writeTextFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const defaultName =
      currentPath.value === "/" ? "zookeeper-root.json" : `zookeeper${currentPath.value.replaceAll("/", "-")}.json`;
    const path = await save({
      defaultPath: defaultName.replace(/-+/g, "-"),
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path) return;
    await writeTextFile(path, JSON.stringify(payload, null, 2));
    toast(`Exported ${payload.nodes.length} node(s) from ${payload.root}`);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    exportingSubtree.value = false;
  }
}

async function importNodesFromFile() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "importNodesFromFile",
      onUnlocked: () => {
        void importNodesFromFile();
      },
    })
  ) {
    return;
  }
  importingNodes.value = true;
  error.value = "";
  try {
    const [{ open }, { readTextFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await open({
      multiple: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path || Array.isArray(path)) return;
    let parsed: unknown;
    try {
      parsed = JSON.parse(await readTextFile(path));
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      throw new Error(`ZooKeeper import JSON parse failed: ${message}`);
    }
    const record = parsed && typeof parsed === "object" ? (parsed as Record<string, unknown>) : null;
    const rawNodes = Array.isArray(parsed) ? parsed : record && Array.isArray(record.nodes) ? record.nodes : null;
    if (!rawNodes?.length) throw new Error("ZooKeeper import requires nodes array");
    if (!window.confirm(`Import ${rawNodes.length} node(s)?`)) return;
    const overwrite = window.confirm("Overwrite existing nodes?");
    const nodes = rawNodes.map((item, index) => {
      if (!item || typeof item !== "object") throw new Error(`Import node #${index + 1} must be object`);
      const row = item as Record<string, unknown>;
      const nodePath = typeof row.path === "string" ? row.path.trim() : "";
      if (!nodePath) throw new Error(`Import node #${index + 1} missing path`);
      if (typeof row.data_utf8 === "string") {
        return { path: nodePath, data: row.data_utf8, encoding: "utf8" as const };
      }
      if (typeof row.data_base64 === "string") {
        return { path: nodePath, data: row.data_base64, encoding: "base64" as const };
      }
      if (typeof row.data === "string") {
        return {
          path: nodePath,
          data: row.data,
          encoding: (row.encoding === "base64" ? "base64" : "utf8") as "utf8" | "base64",
        };
      }
      throw new Error(`Import node #${index + 1} missing data`);
    });
    const result = await api.zookeeperImportNodes(props.connectionId, { nodes, overwrite });
    toast(
      `Import done: created ${result.created}, updated ${result.updated}, skipped ${result.skipped}, failed ${result.failed}`,
    );
    if (result.failed > 0) {
      const first = result.items.find((item) => item.status === "failed");
      error.value = first?.message || `Import failed for ${result.failed} node(s)`;
    }
    await refresh();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    importingNodes.value = false;
  }
}

function openChild(child: ZooKeeperChildInfo) {
  void openPath(child.path);
}

function newWatchId() {
  return `${props.connectionId}-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

function formatWatchTime(ms: number) {
  return new Date(ms).toLocaleTimeString();
}

function watchEventTitle(event: ZooKeeperWatchEvent) {
  if (event.status === "started") return "Watch started";
  if (event.status === "stopped") return "Watch stopped";
  if (event.status === "error") return "Watch error";
  if (event.event_type === "Session") return `Session ${event.session_state || ""}`.trim();
  return event.event_type || "Watch event";
}

function watchEventTarget(event: ZooKeeperWatchEvent) {
  return event.event_path || event.watched_path;
}

async function ensureWatchListener() {
  if (unlistenWatchEvents) return;
  unlistenWatchEvents = await api.listenZooKeeperWatchEvents((event) => {
    if (event.connection_id !== props.connectionId) return;
    if (activeWatch.value && event.watch_id !== activeWatch.value.watch_id) return;
    watchEvents.value = [event, ...watchEvents.value].slice(0, 80);
    if (event.status === "error") {
      watchError.value = event.error || "ZooKeeper Watch failed";
      if (activeWatch.value?.watch_id === event.watch_id) activeWatch.value = null;
    }
    if (event.status === "stopped" && activeWatch.value?.watch_id === event.watch_id) {
      activeWatch.value = null;
    }
  });
}

async function startWatch() {
  if (activeWatch.value) return;
  watchStarting.value = true;
  watchError.value = "";
  try {
    await ensureWatchListener();
    const info = await api.zookeeperStartWatch(props.connectionId, {
      watch_id: newWatchId(),
      path: currentPath.value,
      mode: watchMode.value,
    });
    activeWatch.value = info;
    toast(`Watching ${info.path}`);
  } catch (err) {
    watchError.value = err instanceof Error ? err.message : String(err);
  } finally {
    watchStarting.value = false;
  }
}

async function stopWatch(showToast = true) {
  const watch = activeWatch.value;
  if (!watch) return;
  watchStopping.value = true;
  watchError.value = "";
  try {
    const stopped = await api.zookeeperStopWatch(watch.watch_id);
    if (!stopped) activeWatch.value = null;
    if (showToast && stopped) toast(`Stopped Watch ${watch.path}`);
  } catch (err) {
    watchError.value = err instanceof Error ? err.message : String(err);
  } finally {
    watchStopping.value = false;
  }
}

onMounted(() => openPath("/"));

onBeforeUnmount(() => {
  const watchId = activeWatch.value?.watch_id;
  if (watchId) void api.zookeeperStopWatch(watchId);
  if (unlistenWatchEvents) unlistenWatchEvents();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">ZooKeeper</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px] font-mono">{{ currentPath }}</Badge>
      </div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loading" @click="refresh">
        <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        Refresh
      </Button>
      <select v-model="watchMode" class="h-7 rounded border bg-background px-2 text-xs" :disabled="!!activeWatch">
        <option value="persistent">node</option>
        <option value="persistent-recursive">recursive</option>
      </select>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="watchStarting || watchStopping"
        @click="activeWatch ? stopWatch() : startWatch()"
      >
        <Loader2 v-if="watchStarting || watchStopping" class="h-3.5 w-3.5 animate-spin" />
        <Square v-else-if="activeWatch" class="h-3.5 w-3.5" />
        <Bell v-else class="h-3.5 w-3.5" />
        {{ activeWatch ? "Stop" : "Watch" }}
      </Button>
      <Button variant="outline" size="sm" class="h-7" :disabled="exportingSubtree || loading" @click="exportSubtree">
        <Loader2 v-if="exportingSubtree" class="mr-1 h-3.5 w-3.5 animate-spin" />
        Export
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7"
        :disabled="importingNodes || loading"
        @click="importNodesFromFile"
      >
        <Loader2 v-if="importingNodes" class="mr-1 h-3.5 w-3.5 animate-spin" />
        Import
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="h-11 shrink-0 border-b px-3 flex items-center gap-2">
      <Button
        variant="outline"
        size="icon"
        class="h-8 w-8"
        :disabled="currentPath === '/'"
        @click="openPath(parentPath(currentPath))"
      >
        <ChevronUp class="h-4 w-4" />
      </Button>
      <Input v-model="pathInput" class="h-8 font-mono text-xs" placeholder="/path" @keyup.enter="openPath()" />
      <Button variant="outline" size="sm" class="h-8" @click="openPath()">Open</Button>
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onZkMainResized">
      <Pane :size="zkMainSizes[0]" :min-size="16" class="min-h-0">
        <aside class="h-full min-h-0 border-r flex flex-col">
          <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
            <FolderOpen class="h-3.5 w-3.5 text-muted-foreground" />
            <span class="text-xs font-medium">Children</span>
            <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ visibleChildren.length }}</Badge>
            <Input v-model="childFilter" class="h-6 w-28 text-xs" :placeholder="t('common.nameFilter')" />
          </div>
          <div class="min-h-0 flex-1 overflow-auto">
            <button
              v-for="child in visibleChildren"
              :key="child.path"
              type="button"
              class="w-full h-8 px-3 text-left text-xs flex items-center gap-2 hover:bg-muted"
              @click="openChild(child)"
            >
              <FolderOpen class="h-3.5 w-3.5 text-muted-foreground" />
              <span class="truncate font-mono">{{ child.name }}</span>
            </button>
            <div
              v-if="nodeInfo && !visibleChildren.length"
              class="px-3 py-6 text-center text-xs text-muted-foreground"
            >
              No children
            </div>
          </div>
        </aside>
      </Pane>
      <Pane :size="zkMainSizes[1]" :min-size="35" class="min-h-0">
        <main class="h-full min-h-0 flex flex-col">
          <Splitpanes horizontal class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onZkBodyResized">
            <Pane :size="zkBodySizes[0]" :min-size="28" class="min-h-0">
              <div class="h-full min-h-0 flex flex-col">
                <div class="h-10 shrink-0 px-3 border-b flex items-center gap-2">
                  <FileCode class="h-3.5 w-3.5 text-muted-foreground" />
                  <span class="text-xs font-medium">Data</span>
                  <select v-model="dataEncoding" class="h-7 rounded border bg-background px-2 text-xs">
                    <option value="utf8">utf8</option>
                    <option value="base64">base64</option>
                  </select>
                  <div class="flex-1" />
                  <Badge v-if="dataDirty" variant="outline" class="h-5 px-1.5 text-[11px]">modified</Badge>
                  <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="saving" @click="saveData">
                    <Loader2 v-if="saving" class="h-3.5 w-3.5 animate-spin" />
                    <Save v-else class="h-3.5 w-3.5" />
                    Save
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    class="h-7 gap-1.5 text-destructive"
                    :disabled="deleting || currentPath === '/'"
                    @click="deleteCurrentNode"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </Button>
                </div>
                <div class="min-h-0 flex-1 p-3">
                  <textarea
                    v-model="dataText"
                    class="h-full w-full resize-none rounded border bg-background p-3 font-mono text-xs outline-none focus:ring-1 focus:ring-ring"
                    spellcheck="false"
                    placeholder="Node data"
                  ></textarea>
                </div>
              </div>
            </Pane>
            <Pane :size="zkBodySizes[1]" :min-size="18" class="min-h-0">
              <Splitpanes class="dbx-workspace-splitpanes h-full min-h-0" @resized="onZkMetaResized">
                <Pane :size="zkMetaSizes[0]" :min-size="28" class="min-h-0">
                  <section class="h-full min-h-0 border-r flex flex-col">
                    <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
                      <Plus class="h-3.5 w-3.5 text-muted-foreground" />
                      <span class="text-xs font-medium">Create Node</span>
                    </div>
                    <div class="min-h-0 flex-1 p-3 grid grid-rows-[32px_32px_minmax(0,1fr)] gap-2">
                      <div class="grid grid-cols-[minmax(0,1fr)_150px_90px] gap-2">
                        <Input v-model="createPath" class="h-8 font-mono text-xs" placeholder="/path/new-node" />
                        <select v-model="createMode" class="h-8 rounded border bg-background px-2 text-xs">
                          <option value="persistent">persistent</option>
                          <option value="persistent-sequential">persistent sequential</option>
                          <option value="ephemeral">ephemeral</option>
                          <option value="ephemeral-sequential">ephemeral sequential</option>
                          <option value="container">container</option>
                        </select>
                        <select v-model="createEncoding" class="h-8 rounded border bg-background px-2 text-xs">
                          <option value="utf8">utf8</option>
                          <option value="base64">base64</option>
                        </select>
                      </div>
                      <Button
                        variant="outline"
                        size="sm"
                        class="h-8 w-fit gap-1.5"
                        :disabled="creating"
                        @click="createNode"
                      >
                        <Loader2 v-if="creating" class="h-3.5 w-3.5 animate-spin" />
                        <Plus v-else class="h-3.5 w-3.5" />
                        Create
                      </Button>
                      <textarea
                        v-model="createData"
                        class="min-h-0 w-full resize-none rounded border bg-background p-2 font-mono text-xs outline-none focus:ring-1 focus:ring-ring"
                        spellcheck="false"
                        placeholder="Initial data"
                      ></textarea>
                    </div>
                  </section>
                </Pane>
                <Pane :size="zkMetaSizes[1]" :min-size="22" class="min-h-0">
                  <section class="h-full min-h-0 grid grid-rows-[minmax(0,1fr)_minmax(0,1fr)]">
                    <div class="min-h-0 flex flex-col">
                      <div class="h-9 shrink-0 px-3 border-b flex items-center text-xs font-medium">Stat</div>
                      <div class="min-h-0 flex-1 overflow-auto">
                        <div
                          v-for="[label, value] in statRows"
                          :key="label"
                          class="h-7 border-b px-3 flex items-center gap-2 text-xs"
                        >
                          <span class="w-24 shrink-0 text-muted-foreground">{{ label }}</span>
                          <span class="min-w-0 truncate font-mono">{{ value }}</span>
                        </div>
                      </div>
                    </div>

                    <div class="min-h-0 border-t flex flex-col">
                      <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
                        <Bell class="h-3.5 w-3.5 text-muted-foreground" />
                        <span class="text-xs font-medium">Watch Events</span>
                        <Badge v-if="activeWatch" variant="outline" class="h-5 px-1.5 text-[11px] font-mono">
                          {{ activeWatch.path }}
                        </Badge>
                      </div>
                      <div
                        v-if="watchError"
                        class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive"
                      >
                        {{ watchError }}
                      </div>
                      <div class="min-h-0 flex-1 overflow-auto">
                        <div v-if="!watchEvents.length" class="px-3 py-5 text-center text-xs text-muted-foreground">
                          No watch events
                        </div>
                        <div
                          v-for="event in watchEvents"
                          :key="`${event.watch_id}:${event.at_ms}:${event.event_type || event.status}:${event.event_path || ''}`"
                          class="border-b px-3 py-2 text-xs"
                        >
                          <div class="flex items-center gap-2">
                            <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ event.status }}</Badge>
                            <span class="min-w-0 flex-1 truncate font-medium">{{ watchEventTitle(event) }}</span>
                            <span class="shrink-0 text-[11px] text-muted-foreground">{{
                              formatWatchTime(event.at_ms)
                            }}</span>
                          </div>
                          <div class="mt-1 truncate font-mono text-[11px] text-muted-foreground">
                            {{ watchEventTarget(event) }}
                            <span v-if="event.zxid != null"> · zxid {{ event.zxid }}</span>
                          </div>
                          <div v-if="event.error" class="mt-1 break-all text-[11px] text-destructive">
                            {{ event.error }}
                          </div>
                        </div>
                      </div>
                    </div>
                  </section>
                </Pane>
              </Splitpanes>
            </Pane>
          </Splitpanes>
        </main>
      </Pane>
    </Splitpanes>
  </div>
  <ProductionOpsUnlockDialog
    v-model:open="unlockOpen"
    :details="unlockDetails"
    @confirm="confirmProductionUnlock"
  />
</template>

<style scoped>
.dbx-workspace-splitpanes :deep(.splitpanes__splitter) {
  background: var(--border);
}
.dbx-workspace-splitpanes :deep(.splitpanes__splitter:hover),
.dbx-workspace-splitpanes :deep(.splitpanes__splitter:active) {
  background: var(--primary) !important;
}
.dbx-workspace-splitpanes :deep(.splitpanes--vertical > .splitpanes__splitter) {
  width: 5px !important;
  border-left: 0;
  cursor: col-resize;
}
.dbx-workspace-splitpanes :deep(.splitpanes--horizontal > .splitpanes__splitter) {
  height: 5px !important;
  border-top: 0;
  cursor: row-resize;
}
</style>
