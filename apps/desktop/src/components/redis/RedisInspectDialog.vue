<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Activity, AlertTriangle, Copy, ExternalLink, Loader2, Search, StopCircle } from "@lucide/vue";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { useConnectionStore } from "@/stores/connectionStore";
import { useQueryStore } from "@/stores/queryStore";
import { useToast } from "@/composables/useToast";
import { useExportTracker } from "@/composables/useExportTracker";
import * as api from "@/lib/api";
import type { RedisClientEntry, RedisClusterOverview, RedisCopyKeyItemResult, RedisSlowlogEntry } from "@/lib/tauri";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { buildOpsDangerDetails, describeConnectionRisk } from "@/lib/opsDanger";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";

const open = defineModel<boolean>("open", { default: false });
const { t } = useI18n();
const connectionStore = useConnectionStore();
const queryStore = useQueryStore();
const { toast } = useToast();
const { attachTask, updateTask } = useExportTracker();
const {
  unlockOpen,
  unlockDetails,
  lastGateMessage,
  productionProtectionEnabled,
  writeStatus,
  ensureOpsWriteAllowed,
  confirmProductionUnlock,
} = useProductionOpsWriteGate();

type InspectRow = {
  keyDisplay: string;
  keyRaw: string;
  type: string;
  ttl: number;
  logicalSize: number | null;
  memoryBytes: number | null;
  error?: string;
};
type InspectScope = {
  connectionId: string;
  connectionName: string;
  database: number;
  pattern: string;
  scanLimit: number;
  nearExpireSeconds: number;
  longTtlSeconds: number;
};
type ResultView = "big" | "no-ttl" | "near-expire" | "long-ttl" | "failed";
type PanelMode = "keys" | "slowlog" | "copy" | "runtime" | "cluster";
type SlowlogRow = {
  id: string;
  timestamp: number;
  durationUs: number;
  command: string;
  client: string;
  clientName?: string;
};

const connectionId = ref("");
const db = ref(0);
const pattern = ref("*");
const scanLimit = ref(500);
const nearExpireSeconds = ref(3600);
const longTtlSeconds = ref(30 * 24 * 3600);
const rows = ref<InspectRow[]>([]);
const scanned = ref(0);
const running = ref(false);
const cancelled = ref(false);
const scanError = ref("");
const inspectJobId = ref("");
const inspectStartedAt = ref(0);
const inspectMinimized = ref(false);
const inspectScope = ref<InspectScope | null>(null);
const resultView = ref<ResultView>("big");
const panelMode = ref<PanelMode>("keys");
const slowlogCount = ref(32);
const slowlogRows = ref<SlowlogRow[]>([]);
const slowlogLoading = ref(false);
const slowlogError = ref("");
const slowlogLen = ref<number | null>(null);
const runtimeLoading = ref(false);
const runtimeError = ref("");
const runtimeInfoText = ref("");
const runtimeClientsText = ref("");
const clientRows = ref<RedisClientEntry[]>([]);
const clusterOverview = ref<RedisClusterOverview | null>(null);
const clusterLoading = ref(false);
const clusterError = ref("");

const copyTargetConnectionId = ref("");
const copyTargetDb = ref(0);
const copyPattern = ref("*");
const copyLimit = ref(50);
const copyKeyList = ref("");
const copyPreserveTtl = ref(true);
const copyOverwrite = ref(false);
const copyLoading = ref(false);
const copyError = ref("");
const copyItems = ref<RedisCopyKeyItemResult[]>([]);
const copyConfirmOpen = ref(false);
const copyPendingKeys = ref<string[]>([]);

const redisConnections = computed(() =>
  connectionStore.connections.filter((connection) => connection.db_type === "redis"),
);
const copySourceRisk = computed(() => describeConnectionRisk(selectedConnection.value));
const copyTargetConnection = computed(() =>
  redisConnections.value.find((connection) => connection.id === copyTargetConnectionId.value),
);
const copyTargetRisk = computed(() => describeConnectionRisk(copyTargetConnection.value));
const copySummary = computed(() => {
  const copied = copyItems.value.filter((item) => item.status === "copied").length;
  const skipped = copyItems.value.filter((item) => item.status === "skipped").length;
  const failed = copyItems.value.filter((item) => item.status === "failed").length;
  return { copied, skipped, failed, total: copyItems.value.length };
});
const sourceWriteStatus = computed(() => writeStatus(connectionId.value));
const targetWriteStatus = computed(() => writeStatus(copyTargetConnectionId.value));

const selectedConnection = computed(() =>
  redisConnections.value.find((connection) => connection.id === connectionId.value),
);
const noTtlRows = computed(() => rows.value.filter((row) => row.ttl === -1));
const nearExpireRows = computed(() =>
  rows.value.filter(
    (row) => row.ttl >= 0 && row.ttl <= (inspectScope.value?.nearExpireSeconds ?? nearExpireSeconds.value),
  ),
);
const longTtlRows = computed(() =>
  rows.value.filter((row) => row.ttl >= (inspectScope.value?.longTtlSeconds ?? longTtlSeconds.value)),
);
const failedRows = computed(() => rows.value.filter((row) => row.error));
const bigRows = computed(() =>
  rows.value
    .filter((row) => !row.error)
    .slice()
    .sort((left, right) => (right.memoryBytes ?? right.logicalSize ?? 0) - (left.memoryBytes ?? left.logicalSize ?? 0))
    .slice(0, 20),
);
const displayedRows = computed(() =>
  resultView.value === "no-ttl"
    ? noTtlRows.value
    : resultView.value === "near-expire"
      ? nearExpireRows.value
      : resultView.value === "long-ttl"
        ? longTtlRows.value
        : resultView.value === "failed"
          ? failedRows.value
          : bigRows.value,
);

function resetResults() {
  rows.value = [];
  scanned.value = 0;
  scanError.value = "";
  cancelled.value = false;
}

function inspectElapsedMs() {
  return inspectStartedAt.value ? Date.now() - inspectStartedAt.value : 0;
}

function syncInspectTask(status?: string, notifyOnComplete = inspectMinimized.value) {
  if (!inspectJobId.value) return;
  updateTask(inspectJobId.value, {
    rowsExported: scanned.value,
    totalRows: inspectScope.value?.scanLimit ?? scanLimit.value,
    elapsedMs: inspectElapsedMs(),
    status: status || (cancelled.value ? "Cancelled" : running.value ? "Running" : scanError.value ? "Error" : "Done"),
    errorMessage: scanError.value || null,
    notifyOnComplete,
  });
}

function attachInspectTask(notifyOnComplete: boolean) {
  const id = inspectJobId.value || crypto.randomUUID();
  inspectJobId.value = id;
  attachTask(
    {
      exportId: id,
      tableName: t("redis.inspectTitle"),
      format: "",
      filePath: "",
      rowsExported: scanned.value,
      totalRows: inspectScope.value?.scanLimit ?? scanLimit.value,
      elapsedMs: inspectElapsedMs(),
      status: cancelled.value ? "Cancelled" : running.value ? "Running" : "Done",
      errorMessage: scanError.value || null,
      kind: "job",
      notifyOnComplete,
    },
    {
      onCancel: () => {
        cancelled.value = true;
        updateTask(id, { status: "Cancelled", elapsedMs: inspectElapsedMs(), notifyOnComplete: true });
      },
    },
  );
}

function minimizeInspect() {
  if (!running.value) {
    open.value = false;
    return;
  }
  inspectMinimized.value = true;
  attachInspectTask(true);
  open.value = false;
}

function handleOpenChange(nextOpen: boolean) {
  if (!nextOpen && running.value) {
    minimizeInspect();
    return;
  }
  if (nextOpen) inspectMinimized.value = false;
  open.value = nextOpen;
}

function quoteKey(keyRaw: string) {
  return JSON.stringify(keyRaw);
}

function commandValue(value: unknown): number | null {
  if (typeof value === "number") return value;
  return typeof value === "string" && value.trim() !== "" && !Number.isNaN(Number(value)) ? Number(value) : null;
}

function sizeCommand(type: string, keyRaw: string): string | null {
  const key = quoteKey(keyRaw);
  if (type === "string") return "STRLEN " + key;
  if (type === "hash") return "HLEN " + key;
  if (type === "list") return "LLEN " + key;
  if (type === "set") return "SCARD " + key;
  if (type === "zset") return "ZCARD " + key;
  if (type === "stream") return "XLEN " + key;
  return null;
}

async function inspectKey(scope: InspectScope, keyDisplay: string, keyRaw: string): Promise<InspectRow> {
  const base: InspectRow = { keyDisplay, keyRaw, type: "unknown", ttl: -2, logicalSize: null, memoryBytes: null };
  try {
    const typeResult = await api.redisExecuteCommand(scope.connectionId, scope.database, "TYPE " + quoteKey(keyRaw));
    const type = typeof typeResult.value === "string" ? typeResult.value : String(typeResult.value || "unknown");
    const ttlResult = await api.redisExecuteCommand(scope.connectionId, scope.database, "TTL " + quoteKey(keyRaw));
    const ttl = commandValue(ttlResult.value) ?? -2;
    const command = sizeCommand(type, keyRaw);
    const logicalSize = command
      ? commandValue((await api.redisExecuteCommand(scope.connectionId, scope.database, command)).value)
      : null;
    let memoryBytes: number | null = null;
    try {
      memoryBytes = commandValue(
        (await api.redisExecuteCommand(scope.connectionId, scope.database, "MEMORY USAGE " + quoteKey(keyRaw))).value,
      );
    } catch {}
    return { ...base, type, ttl, logicalSize, memoryBytes };
  } catch (error: any) {
    return { ...base, error: error?.message || String(error) };
  }
}

async function runInspect() {
  const config = selectedConnection.value;
  if (!config || running.value) return;
  const scope: InspectScope = {
    connectionId: config.id,
    connectionName: config.name,
    database: db.value,
    pattern: pattern.value.trim() || "*",
    scanLimit: scanLimit.value,
    nearExpireSeconds: nearExpireSeconds.value,
    longTtlSeconds: longTtlSeconds.value,
  };
  resetResults();
  inspectScope.value = scope;
  resultView.value = "big";
  inspectJobId.value = crypto.randomUUID();
  inspectStartedAt.value = Date.now();
  inspectMinimized.value = false;
  running.value = true;
  try {
    if (!connectionStore.connectedIds.has(config.id)) await connectionStore.connect(config);
    let cursor = 0;
    do {
      if (cancelled.value || scanned.value >= scope.scanLimit) break;
      const result = await api.redisScanKeys(scope.connectionId, scope.database, cursor, scope.pattern, 100);
      cursor = result.cursor;
      for (const key of result.keys) {
        if (cancelled.value || scanned.value >= scope.scanLimit) break;
        const inspected = await inspectKey(scope, key.key_display, key.key_raw);
        if (cancelled.value) break;
        rows.value.push(inspected);
        scanned.value += 1;
        if (scanned.value % 5 === 0) syncInspectTask("Running");
      }
    } while (cursor !== 0);
  } catch (error: any) {
    scanError.value = error?.message || String(error);
    toast(scanError.value, 5000);
  } finally {
    running.value = false;
    syncInspectTask(cancelled.value ? "Cancelled" : scanError.value ? "Error" : "Done");
  }
}

function stopInspect() {
  cancelled.value = true;
}

function formatTtl(ttl: number) {
  if (ttl === -1) return "无 TTL";
  if (ttl === -2) return "不存在/未知";
  if (ttl < 60) return ttl + " 秒";
  if (ttl < 3600) return Math.round(ttl / 60) + " 分钟";
  if (ttl < 86400) return Math.round(ttl / 3600) + " 小时";
  return Math.round(ttl / 86400) + " 天";
}

function formatBytes(value: number | null) {
  if (value == null) return "-";
  if (value < 1024) return value + " B";
  if (value < 1024 * 1024) return (value / 1024).toFixed(1) + " KB";
  return (value / 1024 / 1024).toFixed(1) + " MB";
}

function openKey(row: InspectRow) {
  const scope = inspectScope.value;
  if (!scope) return;
  queryStore.openRedisKey(scope.connectionId, String(scope.database), scope.connectionName + ":db" + scope.database, {
    requestId: crypto.randomUUID(),
    keyDisplay: row.keyDisplay,
    keyRaw: row.keyRaw,
    keyType: row.type,
    ttl: row.ttl,
    size: row.logicalSize ?? 0,
  });
  open.value = false;
  toast("已打开并定位 Redis Key", 2000);
}

async function loadSlowlog() {
  if (!connectionId.value) return;
  slowlogLoading.value = true;
  slowlogError.value = "";
  try {
    await connectionStore.ensureConnected(connectionId.value);
    const count = Math.max(1, Math.min(200, Math.trunc(Number(slowlogCount.value) || 32)));
    slowlogCount.value = count;
    const [listResult, len] = await Promise.all([
      api.redisSlowlogGet(connectionId.value, count),
      api.redisSlowlogLen(connectionId.value),
    ]);
    slowlogRows.value = listResult.map((entry: RedisSlowlogEntry) => ({
      id: String(entry.id),
      timestamp: entry.timestamp,
      durationUs: entry.duration_us,
      command: entry.command,
      client: entry.client,
      clientName: entry.client_name,
    }));
    slowlogLen.value = len;
  } catch (err) {
    slowlogRows.value = [];
    slowlogLen.value = null;
    slowlogError.value = err instanceof Error ? err.message : String(err);
  } finally {
    slowlogLoading.value = false;
  }
}

function formatSlowlogTime(timestamp: number) {
  if (!timestamp) return "-";
  return new Date(timestamp * 1000).toLocaleString();
}

function formatDurationUs(value: number) {
  if (value >= 1000) return `${(value / 1000).toFixed(2)} ms`;
  return `${value} µs`;
}

watch(open, (value) => {
  if (value && !connectionId.value && redisConnections.value[0]) connectionId.value = redisConnections.value[0].id;
  if (!value) {
    slowlogRows.value = [];
    slowlogError.value = "";
    slowlogLen.value = null;
    clientRows.value = [];
    clusterOverview.value = null;
    clusterError.value = "";
  }
});

async function loadRuntimeInfo() {
  if (!connectionId.value) {
    runtimeError.value = "请先选择 Redis 连接";
    return;
  }
  runtimeLoading.value = true;
  runtimeError.value = "";
  try {
    await connectionStore.ensureConnected(connectionId.value);
    const [infoResult, clients] = await Promise.all([
      api.redisExecuteCommand(connectionId.value, Number(db.value) || 0, "INFO"),
      api.redisClientList(connectionId.value),
    ]);
    runtimeInfoText.value = stringifyRedisResult(infoResult);
    clientRows.value = clients;
    runtimeClientsText.value = clients
      .map(
        (c) =>
          `id=${c.id} addr=${c.addr} name=${c.name || "-"} age=${c.age} idle=${c.idle} flags=${c.flags} db=${c.db} cmd=${c.cmd} user=${c.user || "-"}`,
      )
      .join("\n");
  } catch (err) {
    runtimeInfoText.value = "";
    runtimeClientsText.value = "";
    clientRows.value = [];
    runtimeError.value = err instanceof Error ? err.message : String(err);
  } finally {
    runtimeLoading.value = false;
  }
}

async function loadClusterOverview() {
  if (!connectionId.value) {
    clusterError.value = "请先选择 Redis 连接";
    return;
  }
  clusterLoading.value = true;
  clusterError.value = "";
  try {
    await connectionStore.ensureConnected(connectionId.value);
    clusterOverview.value = await api.redisClusterOverview(connectionId.value);
  } catch (err) {
    clusterOverview.value = null;
    clusterError.value = err instanceof Error ? err.message : String(err);
  } finally {
    clusterLoading.value = false;
  }
}

function stringifyRedisResult(value: unknown): string {
  if (value == null) return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

async function collectCopyKeys(): Promise<string[]> {
  const manual = copyKeyList.value
    .split(/[\n,]/)
    .map((item) => item.trim())
    .filter(Boolean);
  if (manual.length > 0) {
    return manual.slice(0, Math.max(1, Math.min(200, Math.trunc(Number(copyLimit.value) || 50))));
  }
  if (!connectionId.value) {
    throw new Error("请选择源 Redis 连接");
  }
  await connectionStore.ensureConnected(connectionId.value);
  const limit = Math.max(1, Math.min(200, Math.trunc(Number(copyLimit.value) || 50)));
  const pattern = copyPattern.value.trim() || "*";
  const keys: string[] = [];
  let cursor = 0;
  do {
    const page = await api.redisScanKeys(
      connectionId.value,
      Number(db.value) || 0,
      cursor,
      pattern,
      Math.min(100, limit),
    );
    for (const item of page.keys) {
      keys.push(item.key_raw);
      if (keys.length >= limit) break;
    }
    cursor = page.cursor;
    if (keys.length >= limit) break;
  } while (cursor !== 0);
  return keys;
}

async function continuePrepareCopyKeys() {
  copyError.value = "";
  try {
    const keys = await collectCopyKeys();
    if (keys.length === 0) {
      copyError.value = "没有可复制的 Key";
      return;
    }
    copyPendingKeys.value = keys;
    copyConfirmOpen.value = true;
  } catch (err) {
    copyError.value = err instanceof Error ? err.message : String(err);
  }
}

async function prepareCopyKeys() {
  copyError.value = "";
  if (!connectionId.value) {
    copyError.value = "请选择源 Redis 连接";
    return;
  }
  if (!copyTargetConnectionId.value) {
    copyError.value = "请选择目标 Redis 连接";
    return;
  }
  if (
    !ensureOpsWriteAllowed([connectionId.value, copyTargetConnectionId.value], {
      actionLabel: "Redis Key 复制",
      onUnlocked: () => {
        void continuePrepareCopyKeys();
      },
      extraDetails: ["解锁后仍需要再次确认具体复制范围。"],
    })
  ) {
    copyError.value = lastGateMessage.value;
    return;
  }
  await continuePrepareCopyKeys();
}

async function confirmCopyKeys() {
  copyConfirmOpen.value = false;
  if (
    !ensureOpsWriteAllowed([connectionId.value, copyTargetConnectionId.value], {
      actionLabel: "Redis Key 复制",
      onUnlocked: () => {
        void confirmCopyKeys();
      },
    })
  ) {
    copyError.value = lastGateMessage.value;
    return;
  }
  copyLoading.value = true;
  copyError.value = "";
  copyItems.value = [];
  try {
    await connectionStore.ensureConnected(connectionId.value);
    await connectionStore.ensureConnected(copyTargetConnectionId.value);
    const result = await api.redisCopyKeys(
      connectionId.value,
      Number(db.value) || 0,
      copyTargetConnectionId.value,
      Number(copyTargetDb.value) || 0,
      copyPendingKeys.value,
      copyPreserveTtl.value,
      copyOverwrite.value,
    );
    copyItems.value = result.items;
    toast(
      `复制完成：成功 ${result.copied}，跳过 ${result.skipped}，失败 ${result.failed}`,
      result.failed > 0 ? 5000 : 3000,
    );
  } catch (err) {
    copyError.value = err instanceof Error ? err.message : String(err);
  } finally {
    copyLoading.value = false;
    copyPendingKeys.value = [];
  }
}

const copyDangerDetails = computed(() =>
  buildOpsDangerDetails([
    `源: ${selectedConnection.value?.name || connectionId.value} / db${Number(db.value) || 0} (${copySourceRisk.value.label})`,
    `目标: ${copyTargetConnection.value?.name || copyTargetConnectionId.value} / db${Number(copyTargetDb.value) || 0} (${copyTargetRisk.value.label})`,
    `Key 数量: ${copyPendingKeys.value.length}`,
    `保留 TTL: ${copyPreserveTtl.value ? "是" : "否"}`,
    `目标已存在: ${copyOverwrite.value ? "覆盖" : "跳过"}`,
    copySourceRisk.value.isProductionLike || copyTargetRisk.value.isProductionLike
      ? "注意：涉及生产或环境未知连接的写操作"
      : null,
    productionProtectionEnabled.value
      ? `写保护: 开启 · 源[${sourceWriteStatus.value}] · 目标[${targetWriteStatus.value}]`
      : "写保护: 关闭",
  ]),
);
</script>

<template>
  <Dialog :open="open" @update:open="handleOpenChange">
    <DialogContent class="sm:max-w-[860px]">
      <DialogHeader
        ><DialogTitle class="flex items-center gap-2"><Activity class="h-4 w-4" />Redis 巡检</DialogTitle></DialogHeader
      >
      <div class="space-y-3">
        <div class="flex items-center gap-2">
          <Button
            size="sm"
            class="h-7 text-xs"
            :variant="panelMode === 'keys' ? 'default' : 'outline'"
            @click="panelMode = 'keys'"
            >Key 巡检</Button
          >
          <Button
            size="sm"
            class="h-7 text-xs"
            :variant="panelMode === 'slowlog' ? 'default' : 'outline'"
            @click="
              panelMode = 'slowlog';
              if (!slowlogRows.length && !slowlogLoading) void loadSlowlog();
            "
            >Slowlog</Button
          >
          <Button
            size="sm"
            class="h-7"
            :variant="panelMode === 'runtime' ? 'default' : 'outline'"
            @click="
              panelMode = 'runtime';
              if (!runtimeInfoText && !runtimeLoading) void loadRuntimeInfo();
            "
            >INFO / CLIENT LIST</Button
          >
          <Button
            size="sm"
            class="h-7 text-xs"
            :variant="panelMode === 'cluster' ? 'default' : 'outline'"
            @click="
              panelMode = 'cluster';
              if (!clusterOverview && !clusterLoading) void loadClusterOverview();
            "
            >Cluster</Button
          >
          <Button
            size="sm"
            class="h-7 text-xs"
            :variant="panelMode === 'copy' ? 'default' : 'outline'"
            @click="panelMode = 'copy'"
            >Key 复制</Button
          >
        </div>

        <div v-if="panelMode === 'runtime'" class="space-y-2">
          <div class="flex flex-wrap items-center gap-2">
            <Button size="sm" class="h-7" :disabled="runtimeLoading || !connectionId" @click="loadRuntimeInfo">
              <Loader2 v-if="runtimeLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
              读取 INFO / CLIENT LIST
            </Button>
          </div>
          <div v-if="runtimeError" class="text-xs text-destructive">{{ runtimeError }}</div>
          <div class="grid min-h-0 grid-cols-1 gap-2 md:grid-cols-2">
            <div class="rounded border">
              <div class="border-b px-2 py-1 text-[11px] font-medium text-muted-foreground">INFO</div>
              <pre class="max-h-80 overflow-auto p-2 font-mono text-[11px] whitespace-pre-wrap">{{
                runtimeInfoText || (runtimeLoading ? "读取中..." : "点击读取")
              }}</pre>
            </div>
            <div class="rounded border">
              <div class="border-b px-2 py-1 text-[11px] font-medium text-muted-foreground">
                CLIENT LIST（{{ clientRows.length }}）
              </div>
              <div v-if="clientRows.length" class="max-h-80 overflow-auto">
                <div
                  class="grid grid-cols-[70px_1fr_70px_60px_80px_70px] gap-1 border-b bg-muted/30 px-2 py-1 text-[10px] text-muted-foreground"
                >
                  <div>id</div>
                  <div>addr / name</div>
                  <div>idle</div>
                  <div>db</div>
                  <div>cmd</div>
                  <div>flags</div>
                </div>
                <div
                  v-for="row in clientRows"
                  :key="row.id + row.addr"
                  class="grid grid-cols-[70px_1fr_70px_60px_80px_70px] gap-1 border-b px-2 py-1 font-mono text-[11px]"
                >
                  <div class="truncate">{{ row.id }}</div>
                  <div class="truncate" :title="row.addr + (row.name ? ' ' + row.name : '')">
                    {{ row.addr }}{{ row.name ? " · " + row.name : "" }}
                  </div>
                  <div>{{ row.idle }}s</div>
                  <div>{{ row.db }}</div>
                  <div class="truncate">{{ row.cmd || "-" }}</div>
                  <div class="truncate">{{ row.flags || "-" }}</div>
                </div>
              </div>
              <pre v-else class="max-h-80 overflow-auto p-2 font-mono text-[11px] whitespace-pre-wrap">{{
                runtimeClientsText || (runtimeLoading ? "读取中..." : "点击读取")
              }}</pre>
            </div>
          </div>
        </div>

        <div v-if="panelMode === 'cluster'" class="space-y-2">
          <div class="flex flex-wrap items-center gap-2">
            <Button size="sm" class="h-7" :disabled="clusterLoading || !connectionId" @click="loadClusterOverview">
              <Loader2 v-if="clusterLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
              读取 Cluster 节点/槽位
            </Button>
            <span class="text-[11px] text-muted-foreground">Standalone 会返回真实错误，不伪造集群数据</span>
          </div>
          <div v-if="clusterError" class="text-xs text-destructive whitespace-pre-wrap">{{ clusterError }}</div>
          <div v-if="clusterOverview" class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs">
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">state</div>
              <div class="font-semibold">{{ clusterOverview.cluster_state || "-" }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">nodes</div>
              <div class="font-semibold">{{ clusterOverview.cluster_known_nodes ?? clusterOverview.nodes.length }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">size</div>
              <div class="font-semibold">{{ clusterOverview.cluster_size ?? "-" }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">slots ok</div>
              <div class="font-semibold">
                {{ clusterOverview.cluster_slots_ok ?? "-" }} / {{ clusterOverview.cluster_slots_assigned ?? "-" }}
              </div>
            </div>
          </div>
          <div v-if="clusterOverview" class="grid grid-cols-1 md:grid-cols-2 gap-2">
            <div class="rounded border">
              <div class="border-b px-2 py-1 text-[11px] font-medium">Nodes（{{ clusterOverview.nodes.length }}）</div>
              <div class="max-h-72 overflow-auto text-[11px] font-mono">
                <div v-for="node in clusterOverview.nodes" :key="node.id" class="border-b px-2 py-1.5">
                  <div>
                    <span :class="node.role === 'master' ? 'text-amber-700' : ''">{{ node.role }}</span>
                    {{ node.host }}:{{ node.port }}
                    <span v-if="node.myself" class="text-muted-foreground">myself</span>
                    <span v-if="!node.connected" class="text-destructive">disconnected</span>
                  </div>
                  <div class="text-muted-foreground truncate" :title="node.id">
                    {{ node.id.slice(0, 12) }}… flags={{ node.flags.join(",") }}
                  </div>
                  <div v-if="node.slots.length" class="text-muted-foreground">slots {{ node.slots.join(" ") }}</div>
                </div>
              </div>
            </div>
            <div class="rounded border">
              <div class="border-b px-2 py-1 text-[11px] font-medium">
                Slots（{{ clusterOverview.slots.length }} ranges）
              </div>
              <div class="max-h-72 overflow-auto text-[11px] font-mono">
                <div
                  v-for="slot in clusterOverview.slots"
                  :key="slot.start + '-' + slot.end"
                  class="border-b px-2 py-1"
                >
                  {{ slot.start }}-{{ slot.end }} → {{ slot.master_host }}:{{ slot.master_port }}
                  <span class="text-muted-foreground">replicas {{ slot.replica_count }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div v-if="panelMode === 'keys'" class="space-y-3">
          <div class="grid grid-cols-[minmax(0,1fr)_90px_110px_110px] gap-2">
            <Select
              :model-value="connectionId"
              :disabled="running"
              @update:model-value="(value: any) => (connectionId = String(value))"
              ><SelectTrigger class="h-8 text-xs"><SelectValue placeholder="选择 Redis 连接" /></SelectTrigger
              ><SelectContent
                ><SelectItem v-for="connection in redisConnections" :key="connection.id" :value="connection.id"
                  ><div class="flex items-center gap-2">
                    <DatabaseIcon :db-type="connection.driver_profile || connection.db_type" class="h-3.5 w-3.5" />{{
                      connection.name
                    }}
                  </div></SelectItem
                ></SelectContent
              ></Select
            >
            <Input v-model.number="db" class="h-8 text-xs" type="number" min="0" placeholder="DB" :disabled="running" />
            <Input v-model="pattern" class="h-8 text-xs" placeholder="Pattern" :disabled="running" />
            <Input
              v-model.number="scanLimit"
              class="h-8 text-xs"
              type="number"
              min="1"
              max="10000"
              placeholder="扫描上限"
              :disabled="running"
            />
          </div>
          <div v-if="inspectScope" class="truncate text-xs text-muted-foreground">
            {{ inspectScope.connectionName }} / db{{ inspectScope.database }} / {{ inspectScope.pattern }}
          </div>
          <div class="grid grid-cols-5 gap-2 text-xs">
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">已扫描</div>
              <div class="mt-1 text-lg font-semibold">{{ scanned }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">大 Key 候选</div>
              <div class="mt-1 text-lg font-semibold">{{ bigRows.length }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">无 TTL</div>
              <div class="mt-1 text-lg font-semibold text-yellow-600">{{ noTtlRows.length }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">即将过期</div>
              <div class="mt-1 text-lg font-semibold">{{ nearExpireRows.length }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">TTL 过长</div>
              <div class="mt-1 text-lg font-semibold">{{ longTtlRows.length }}</div>
            </div>
          </div>
          <JobProgressPanel
            v-if="running || scanned > 0"
            class="rounded border bg-muted/20 p-2"
            compact
            :rows-done="scanned"
            :total-rows="inspectScope?.scanLimit ?? scanLimit"
            :elapsed-ms="inspectElapsedMs()"
            :status="running ? 'Running' : cancelled ? 'Cancelled' : scanError ? 'Error' : 'Done'"
            :error-message="scanError || null"
            :running-label="t('redis.inspectRunning')"
            :done-label="t('redis.inspectDone')"
            :cancelled-label="t('redis.inspectCancelled')"
          />
          <div
            v-if="redisConnections.length === 0"
            class="rounded border border-dashed p-8 text-center text-sm text-muted-foreground"
          >
            还没有 Redis 连接
          </div>
          <div v-else class="space-y-2">
            <Tabs v-model="resultView"
              ><TabsList class="h-8"
                ><TabsTrigger value="big" class="h-7 text-xs">大 Key {{ bigRows.length }}</TabsTrigger
                ><TabsTrigger value="no-ttl" class="h-7 text-xs">无 TTL {{ noTtlRows.length }}</TabsTrigger
                ><TabsTrigger value="near-expire" class="h-7 text-xs">即将过期 {{ nearExpireRows.length }}</TabsTrigger
                ><TabsTrigger value="long-ttl" class="h-7 text-xs">TTL 过长 {{ longTtlRows.length }}</TabsTrigger
                ><TabsTrigger value="failed" class="h-7 text-xs"
                  >检查失败 {{ failedRows.length }}</TabsTrigger
                ></TabsList
              ></Tabs
            >
            <div class="max-h-[390px] overflow-auto rounded border text-xs">
              <div
                class="grid grid-cols-[minmax(0,1fr)_90px_90px_90px_110px_76px] gap-3 border-b bg-muted/40 px-3 py-2 font-medium text-muted-foreground"
              >
                <div>Key</div>
                <div>类型</div>
                <div>TTL</div>
                <div>长度</div>
                <div>内存估算</div>
                <div>操作</div>
              </div>
              <div v-if="displayedRows.length === 0" class="p-8 text-center text-muted-foreground">
                {{
                  running && rows.length === 0 ? "正在扫描..." : rows.length === 0 ? "点击开始巡检" : "当前分类没有结果"
                }}
              </div>
              <div
                v-for="row in displayedRows"
                :key="row.keyRaw"
                class="grid grid-cols-[minmax(0,1fr)_90px_90px_90px_110px_76px] gap-3 border-b px-3 py-2 last:border-b-0"
              >
                <div class="min-w-0 truncate" :title="row.error || row.keyDisplay">
                  <AlertTriangle v-if="row.error" class="mr-1 inline h-3.5 w-3.5 text-destructive" />{{
                    row.keyDisplay
                  }}
                </div>
                <div class="truncate text-muted-foreground">{{ row.type }}</div>
                <div class="truncate" :class="row.ttl === -1 ? 'text-yellow-600' : 'text-muted-foreground'">
                  {{ formatTtl(row.ttl) }}
                </div>
                <div class="truncate text-muted-foreground">{{ row.logicalSize ?? "-" }}</div>
                <div class="truncate text-muted-foreground">{{ formatBytes(row.memoryBytes) }}</div>
                <Button size="sm" variant="ghost" class="h-6 justify-start px-2 text-xs" @click="openKey(row)"
                  ><ExternalLink class="mr-1 h-3 w-3" />打开</Button
                >
              </div>
            </div>
          </div>
          <div v-if="scanError" class="text-xs text-destructive">{{ scanError }}</div>
        </div>
        <div v-if="panelMode === 'slowlog'" class="space-y-2">
          <div class="grid grid-cols-[minmax(0,1fr)_90px_120px_auto] gap-2">
            <Select
              :model-value="connectionId"
              :disabled="slowlogLoading"
              @update:model-value="(value: any) => (connectionId = String(value))"
              ><SelectTrigger class="h-8 text-xs"><SelectValue placeholder="选择 Redis 连接" /></SelectTrigger
              ><SelectContent
                ><SelectItem v-for="connection in redisConnections" :key="connection.id" :value="connection.id"
                  ><div class="flex items-center gap-2">
                    <DatabaseIcon :db-type="connection.driver_profile || connection.db_type" class="h-3.5 w-3.5" />{{
                      connection.name
                    }}
                  </div></SelectItem
                ></SelectContent
              ></Select
            >
            <Input
              v-model.number="db"
              class="h-8 text-xs"
              type="number"
              min="0"
              placeholder="DB"
              :disabled="slowlogLoading"
            />
            <Input
              v-model.number="slowlogCount"
              class="h-8 text-xs"
              type="number"
              min="1"
              max="200"
              placeholder="条数"
              :disabled="slowlogLoading"
            />
            <Button
              size="sm"
              class="h-8 text-xs"
              :disabled="slowlogLoading || !connectionId || redisConnections.length === 0"
              @click="loadSlowlog"
            >
              <Loader2 v-if="slowlogLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
              <Search v-else class="mr-1.5 h-3.5 w-3.5" />
              读取 Slowlog
            </Button>
          </div>
          <div class="text-xs text-muted-foreground">
            当前返回 {{ slowlogRows.length }} 条
            <span v-if="slowlogLen != null"> · SLOWLOG LEN {{ slowlogLen }}</span>
          </div>
          <div class="max-h-[420px] overflow-auto rounded border text-xs">
            <div
              class="grid grid-cols-[70px_150px_90px_minmax(0,1fr)_140px] gap-3 border-b bg-muted/40 px-3 py-2 font-medium text-muted-foreground"
            >
              <div>ID</div>
              <div>时间</div>
              <div>耗时</div>
              <div>命令</div>
              <div>客户端</div>
            </div>
            <div v-if="slowlogRows.length === 0" class="p-8 text-center text-muted-foreground">
              {{ slowlogLoading ? "正在读取..." : "点击读取 Slowlog" }}
            </div>
            <div
              v-for="row in slowlogRows"
              :key="row.id"
              class="grid grid-cols-[70px_150px_90px_minmax(0,1fr)_140px] gap-3 border-b px-3 py-2 last:border-b-0"
            >
              <div class="font-mono">{{ row.id }}</div>
              <div class="truncate text-muted-foreground">{{ formatSlowlogTime(row.timestamp) }}</div>
              <div class="font-mono">{{ formatDurationUs(row.durationUs) }}</div>
              <div class="min-w-0 truncate font-mono" :title="row.command">{{ row.command }}</div>
              <div class="truncate text-muted-foreground" :title="row.client">{{ row.client || "-" }}</div>
            </div>
          </div>
          <div v-if="slowlogError" class="text-xs text-destructive">{{ slowlogError }}</div>
        </div>
      </div>

      <div v-if="panelMode === 'copy'" class="space-y-2">
        <div class="grid grid-cols-2 gap-2">
          <div class="space-y-1">
            <div class="text-[11px] text-muted-foreground">源连接 / DB</div>
            <Select
              :model-value="connectionId"
              :disabled="copyLoading"
              @update:model-value="(value: any) => (connectionId = String(value))"
            >
              <SelectTrigger class="h-8 text-xs"><SelectValue placeholder="源 Redis" /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="connection in redisConnections" :key="connection.id" :value="connection.id">{{
                  connection.name
                }}</SelectItem>
              </SelectContent>
            </Select>
            <Input v-model.number="db" class="h-8 text-xs" type="number" min="0" :disabled="copyLoading" />
            <div class="text-[11px] text-muted-foreground">{{ sourceWriteStatus }}</div>
          </div>
          <div class="space-y-1">
            <div class="text-[11px] text-muted-foreground">目标连接 / DB</div>
            <Select
              :model-value="copyTargetConnectionId"
              :disabled="copyLoading"
              @update:model-value="(value: any) => (copyTargetConnectionId = String(value))"
            >
              <SelectTrigger class="h-8 text-xs"><SelectValue placeholder="目标 Redis" /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="connection in redisConnections" :key="connection.id" :value="connection.id">{{
                  connection.name
                }}</SelectItem>
              </SelectContent>
            </Select>
            <Input v-model.number="copyTargetDb" class="h-8 text-xs" type="number" min="0" :disabled="copyLoading" />
            <div class="text-[11px] text-muted-foreground">{{ targetWriteStatus }}</div>
          </div>
        </div>
        <div class="grid grid-cols-[minmax(0,1fr)_100px] gap-2">
          <Input v-model="copyPattern" class="h-8 text-xs" placeholder="Pattern，如 cache:*" :disabled="copyLoading" />
          <Input
            v-model.number="copyLimit"
            class="h-8 text-xs"
            type="number"
            min="1"
            max="200"
            placeholder="上限"
            :disabled="copyLoading"
          />
        </div>
        <textarea
          v-model="copyKeyList"
          class="min-h-[72px] w-full rounded border bg-background px-2 py-1.5 text-xs"
          placeholder="可选：每行一个 Key（优先于 Pattern）"
          :disabled="copyLoading"
        />
        <div class="flex flex-wrap items-center gap-3 text-xs">
          <label class="inline-flex items-center gap-1.5"
            ><input v-model="copyPreserveTtl" type="checkbox" class="h-3.5 w-3.5" :disabled="copyLoading" />保留
            TTL</label
          >
          <label class="inline-flex items-center gap-1.5"
            ><input
              v-model="copyOverwrite"
              type="checkbox"
              class="h-3.5 w-3.5"
              :disabled="copyLoading"
            />目标已存在则覆盖</label
          >
          <Button
            size="sm"
            class="ml-auto h-7 text-xs"
            :disabled="copyLoading || !connectionId || !copyTargetConnectionId || redisConnections.length === 0"
            @click="prepareCopyKeys"
          >
            <Loader2 v-if="copyLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            <Copy v-else class="mr-1.5 h-3.5 w-3.5" />
            开始复制
          </Button>
        </div>
        <div class="text-[11px] text-muted-foreground">
          最近结果：成功 {{ copySummary.copied }} · 跳过 {{ copySummary.skipped }} · 失败 {{ copySummary.failed }} · 共
          {{ copySummary.total }}
        </div>
        <div class="max-h-[280px] overflow-auto rounded border text-xs">
          <div v-if="copyItems.length === 0" class="p-8 text-center text-muted-foreground">
            {{ copyLoading ? "复制中..." : "确认后开始复制，结果会显示在这里" }}
          </div>
          <div
            v-for="item in copyItems"
            :key="item.key_raw + item.status"
            class="grid grid-cols-[minmax(0,1fr)_70px_1.2fr] gap-2 border-b px-3 py-1.5"
          >
            <div class="truncate font-mono">{{ item.key_display || item.key_raw }}</div>
            <div>{{ item.status }}</div>
            <div class="truncate text-muted-foreground">
              {{ item.message || (item.ttl_ms != null ? `ttl ${item.ttl_ms}ms` : "") }}
            </div>
          </div>
        </div>
        <div v-if="copyError" class="text-xs text-destructive">{{ copyError }}</div>
      </div>

      <DialogFooter v-if="panelMode === 'keys'">
        <Button v-if="running" variant="outline" @click="minimizeInspect">{{
          t("exportProgress.runInBackground")
        }}</Button>
        <Button v-if="running" variant="outline" @click="stopInspect"
          ><StopCircle class="mr-1.5 h-3.5 w-3.5" />停止</Button
        >
        <Button :disabled="running || !connectionId || redisConnections.length === 0" @click="runInspect"
          ><Loader2 v-if="running" class="mr-1.5 h-3.5 w-3.5 animate-spin" /><Search
            v-else
            class="mr-1.5 h-3.5 w-3.5"
          />开始巡检</Button
        >
      </DialogFooter>
      <DialogFooter v-else>
        <Button variant="outline" @click="open = false">关闭</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
  <DangerConfirmDialog
    v-model:open="copyConfirmOpen"
    title="确认 Redis Key 复制"
    message="将把源连接的 Key 写入目标连接。请确认范围与覆盖策略。"
    :details="copyDangerDetails"
    confirm-label="确认复制"
    @confirm="confirmCopyKeys"
  />
  <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
</template>
