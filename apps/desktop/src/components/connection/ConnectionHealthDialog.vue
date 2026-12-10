<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Activity, CheckCircle2, Copy, Loader2, RefreshCw, StopCircle, XCircle } from "@lucide/vue";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { useConnectionStore } from "@/stores/connectionStore";
import { useToast } from "@/composables/useToast";
import { copyToClipboard } from "@/lib/clipboard";
import { findTreeNodeById } from "@/lib/newQueryContext";
import { connectionTestVersionLabel, parseConnectionTestMessage } from "@/lib/connectionHealth";
import { connectionEndpointLabel } from "@/lib/connectionPresentation";
import * as api from "@/lib/api";
import type { ConnectionConfig } from "@/types/database";

const open = defineModel<boolean>("open", { default: false });
const { t } = useI18n();
const { toast } = useToast();
const store = useConnectionStore();

type HealthStatus = "idle" | "checking" | "ok" | "error";
type HealthResult = {
  connectionId: string;
  status: HealthStatus;
  durationMs?: number;
  message?: string;
  /** Parsed from real backend testConnection output when available. */
  version?: string;
  checkedAt?: string;
};

const results = ref<Record<string, HealthResult>>({});
const checkingAll = ref(false);
const selectedConnectionIds = ref<Set<string>>(new Set());
const checkStartedAt = ref(0);
let batchRunId = 0;

const connections = computed(() => store.connections);
const selectedConnections = computed(() =>
  connections.value.filter((connection) => selectedConnectionIds.value.has(connection.id)),
);
const selectedConnection = computed(() => {
  const node = findTreeNodeById(store.treeNodes, store.selectedTreeNodeId);
  const connectionId = node?.connectionId || (node?.type === "connection" ? node.id : "");
  return connectionId ? store.getConfig(connectionId) : undefined;
});
const checkedCount = computed(
  () =>
    selectedConnections.value.filter((connection) => {
      const status = rowResult(connection.id).status;
      return status === "ok" || status === "error";
    }).length,
);
const okCount = computed(
  () => selectedConnections.value.filter((connection) => rowResult(connection.id).status === "ok").length,
);
const errorCount = computed(
  () => selectedConnections.value.filter((connection) => rowResult(connection.id).status === "error").length,
);
const failedConnections = computed(() =>
  selectedConnections.value
    .map((connection) => ({ connection, result: rowResult(connection.id) }))
    .filter((item) => item.result.status === "error"),
);
const isBusy = computed(() => Object.values(results.value).some((item) => item.status === "checking"));

function displayType(connection: ConnectionConfig) {
  return connection.driver_profile || connection.db_type;
}

function targetLabel(connection: ConnectionConfig) {
  return connectionEndpointLabel(connection) || "-";
}

function rowResult(connectionId: string): HealthResult {
  return results.value[connectionId] ?? { connectionId, status: "idle" };
}

async function checkConnection(connection: ConnectionConfig, runId?: number) {
  const started = performance.now();
  results.value = { ...results.value, [connection.id]: { connectionId: connection.id, status: "checking" } };
  try {
    const message = await api.testConnection(connection);
    if (runId !== undefined && runId !== batchRunId) return;
    const parsed = parseConnectionTestMessage(message);
    results.value = {
      ...results.value,
      [connection.id]: {
        connectionId: connection.id,
        status: "ok",
        durationMs: Math.round(performance.now() - started),
        message: parsed.message || message,
        version: connectionTestVersionLabel(parsed) || undefined,
        checkedAt: new Date().toLocaleString(),
      },
    };
  } catch (error: any) {
    if (runId !== undefined && runId !== batchRunId) return;
    results.value = {
      ...results.value,
      [connection.id]: {
        connectionId: connection.id,
        status: "error",
        durationMs: Math.round(performance.now() - started),
        message: error?.message || String(error),
        checkedAt: new Date().toLocaleString(),
      },
    };
  }
}

async function checkAll() {
  const targets = [...selectedConnections.value];
  if (checkingAll.value || targets.length === 0) return;
  const runId = ++batchRunId;
  checkingAll.value = true;
  checkStartedAt.value = Date.now();
  let nextIndex = 0;
  const checkNext = async () => {
    while (runId === batchRunId) {
      const connection = targets[nextIndex++];
      if (!connection) return;
      await checkConnection(connection, runId);
    }
  };
  try {
    await Promise.all(Array.from({ length: Math.min(4, targets.length) }, () => checkNext()));
  } finally {
    if (runId === batchRunId) checkingAll.value = false;
  }
}

function stopCheckAll(showToast = true) {
  if (!checkingAll.value) return;
  batchRunId++;
  checkingAll.value = false;
  const nextResults = { ...results.value };
  for (const [connectionId, result] of Object.entries(nextResults)) {
    if (result.status === "checking") nextResults[connectionId] = { connectionId, status: "idle" };
  }
  results.value = nextResults;
  if (showToast) toast(t("connectionHealth.stopped"), 2000);
}

function toggleConnection(connectionId: string) {
  const next = new Set(selectedConnectionIds.value);
  if (next.has(connectionId)) next.delete(connectionId);
  else next.add(connectionId);
  selectedConnectionIds.value = next;
}

function selectAllConnections() {
  selectedConnectionIds.value = new Set(connections.value.map((connection) => connection.id));
}

function clearSelectedConnections() {
  selectedConnectionIds.value = new Set();
}

function statusText(status: HealthStatus) {
  if (status === "checking") return "检测中";
  if (status === "ok") return "正常";
  if (status === "error") return "失败";
  return "未检测";
}

function markdownCell(value: string | number | undefined) {
  return String(value ?? "-")
    .replace(/\|/g, "\\|")
    .replace(/\r?\n/g, " ");
}

function diagnosticLines(targetConnections: ConnectionConfig[]) {
  const checked = targetConnections.filter((connection) => ["ok", "error"].includes(rowResult(connection.id).status));
  return [
    "# DBX 连接诊断摘要",
    "",
    "检查数量：" + checked.length + "/" + targetConnections.length,
    "正常：" + checked.filter((connection) => rowResult(connection.id).status === "ok").length,
    "失败：" + checked.filter((connection) => rowResult(connection.id).status === "error").length,
    "",
    ...targetConnections.map((connection) => {
      const result = rowResult(connection.id);
      return (
        "- " +
        connection.name +
        " (" +
        displayType(connection) +
        ", " +
        targetLabel(connection) +
        "): " +
        statusText(result.status) +
        ", " +
        (result.durationMs == null ? "-" : result.durationMs + "ms") +
        (result.version ? ", version " + result.version : "") +
        (result.message ? ", " + result.message : "")
      );
    }),
  ];
}

function inspectionReportLines(targetConnections: ConnectionConfig[]) {
  const checked = targetConnections.filter((connection) => ["ok", "error"].includes(rowResult(connection.id).status));
  const ok = checked.filter((connection) => rowResult(connection.id).status === "ok").length;
  return [
    "# DBX 组件巡检报告",
    "",
    "生成时间：" + new Date().toLocaleString(),
    "检查范围：" + targetConnections.length + " 个连接",
    "已检查：" + checked.length,
    "正常：" + ok,
    "失败：" + (checked.length - ok),
    "未检测：" + (targetConnections.length - checked.length),
    "",
    "| 连接 | 类型 | 目标 | 状态 | 耗时 | 版本 | 检查时间 | 结果 |",
    "| --- | --- | --- | --- | ---: | --- | --- | --- |",
    ...targetConnections.map((connection) => {
      const result = rowResult(connection.id);
      return [
        "|",
        markdownCell(connection.name),
        "|",
        markdownCell(displayType(connection)),
        "|",
        markdownCell(targetLabel(connection)),
        "|",
        markdownCell(statusText(result.status)),
        "|",
        markdownCell(result.durationMs == null ? "-" : result.durationMs + "ms"),
        "|",
        markdownCell(result.version || "-"),
        "|",
        markdownCell(result.checkedAt),
        "|",
        markdownCell(result.message),
        "|",
      ].join(" ");
    }),
  ];
}

async function copySummary() {
  await copyToClipboard(diagnosticLines(selectedConnections.value).join("\n"));
  toast("诊断摘要已复制", 2000);
}

async function copySelectedSummary() {
  if (!selectedConnection.value) return;
  await copyToClipboard(diagnosticLines([selectedConnection.value]).join("\n"));
  toast("当前连接诊断摘要已复制", 2000);
}

async function copyInspectionReport() {
  await copyToClipboard(inspectionReportLines(selectedConnections.value).join("\n"));
  toast("巡检报告已复制", 2000);
}

watch(open, (value) => {
  if (value && selectedConnections.value.length === 0) selectAllConnections();
  if (!value) stopCheckAll(false);
});
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-[920px]">
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2"><Activity class="h-4 w-4" />连接健康中心</DialogTitle>
      </DialogHeader>
      <div class="space-y-3">
        <div class="grid grid-cols-3 gap-2 text-xs">
          <div class="rounded border bg-muted/30 p-2">
            <div class="text-muted-foreground">已检测</div>
            <div class="mt-1 text-lg font-semibold">{{ checkedCount }}/{{ selectedConnections.length }}</div>
          </div>
          <div class="rounded border bg-muted/30 p-2">
            <div class="text-muted-foreground">正常</div>
            <div class="mt-1 text-lg font-semibold text-green-600">{{ okCount }}</div>
          </div>
          <div class="rounded border bg-muted/30 p-2">
            <div class="text-muted-foreground">失败</div>
            <div class="mt-1 text-lg font-semibold text-destructive">{{ errorCount }}</div>
          </div>
        </div>
        <JobProgressPanel
          v-if="checkingAll || checkedCount > 0"
          compact
          :rows-done="checkedCount"
          :total-rows="selectedConnections.length"
          :status="checkingAll ? 'Running' : 'Done'"
          :running-label="t('connectionHealth.checking')"
        />
        <div v-if="failedConnections.length > 0" class="rounded border border-destructive/30 bg-destructive/5 p-2">
          <div class="mb-1 text-xs font-medium text-destructive">
            {{ t("connectionHealth.failedTitle") }} ({{ failedConnections.length }})
          </div>
          <div class="max-h-24 space-y-1 overflow-auto text-xs">
            <div v-for="item in failedConnections" :key="item.connection.id" class="truncate">
              <span class="font-medium">{{ item.connection.name }}</span>
              <span class="text-muted-foreground"> — {{ item.result.message }}</span>
            </div>
          </div>
        </div>
        <div v-if="connections.length > 0" class="flex items-center gap-2 text-xs">
          <span class="text-muted-foreground">已选择 {{ selectedConnections.length }} / {{ connections.length }}</span>
          <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="selectAllConnections">全选</Button>
          <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="clearSelectedConnections">清空</Button>
        </div>
        <div
          v-if="connections.length === 0"
          class="rounded border border-dashed p-6 text-center text-sm text-muted-foreground"
        >
          {{ t("emptyState.noConnections") }}
        </div>
        <div v-else class="max-h-[420px] overflow-auto rounded border">
          <div
            class="sticky top-0 z-10 grid grid-cols-[24px_minmax(0,1.2fr)_100px_88px_72px_minmax(0,1fr)_64px] items-center gap-2 border-b bg-muted/40 px-3 py-1.5 text-[11px] font-medium text-muted-foreground"
          >
            <span />
            <span>连接</span>
            <span>类型</span>
            <span>状态</span>
            <span>耗时</span>
            <span>版本</span>
            <span />
          </div>
          <div
            v-for="connection in connections"
            :key="connection.id"
            class="grid grid-cols-[24px_minmax(0,1.2fr)_100px_88px_72px_minmax(0,1fr)_64px] items-center gap-2 border-b px-3 py-2 text-xs last:border-b-0"
          >
            <input
              type="checkbox"
              class="h-4 w-4 accent-primary"
              :checked="selectedConnectionIds.has(connection.id)"
              :aria-label="`选择连接 ${connection.name}`"
              @change="toggleConnection(connection.id)"
            />
            <div class="flex min-w-0 items-center gap-2">
              <DatabaseIcon :db-type="connection.driver_profile || connection.db_type" class="h-4 w-4 shrink-0" />
              <div class="min-w-0">
                <div class="truncate font-medium">{{ connection.name }}</div>
                <div class="truncate text-muted-foreground">{{ targetLabel(connection) }}</div>
              </div>
            </div>
            <div class="truncate text-muted-foreground">{{ displayType(connection) }}</div>
            <div class="flex items-center gap-1.5">
              <Loader2
                v-if="rowResult(connection.id).status === 'checking'"
                class="h-3.5 w-3.5 animate-spin text-muted-foreground"
              /><CheckCircle2
                v-else-if="rowResult(connection.id).status === 'ok'"
                class="h-3.5 w-3.5 text-green-600"
              /><XCircle
                v-else-if="rowResult(connection.id).status === 'error'"
                class="h-3.5 w-3.5 text-destructive"
              /><span
                :class="{
                  'text-green-600': rowResult(connection.id).status === 'ok',
                  'text-destructive': rowResult(connection.id).status === 'error',
                  'text-muted-foreground':
                    rowResult(connection.id).status === 'idle' || rowResult(connection.id).status === 'checking',
                }"
                >{{ statusText(rowResult(connection.id).status) }}</span
              >
            </div>
            <div class="truncate text-muted-foreground">
              {{ rowResult(connection.id).durationMs == null ? "-" : rowResult(connection.id).durationMs + "ms" }}
            </div>
            <div
              class="truncate font-mono text-muted-foreground"
              :title="rowResult(connection.id).version || rowResult(connection.id).message || ''"
            >
              {{
                rowResult(connection.id).status === "ok"
                  ? rowResult(connection.id).version || "—"
                  : rowResult(connection.id).status === "error"
                    ? "—"
                    : "—"
              }}
            </div>
            <Button
              variant="ghost"
              size="sm"
              class="h-7 px-2"
              :disabled="checkingAll || rowResult(connection.id).status === 'checking'"
              @click="checkConnection(connection)"
              ><RefreshCw class="h-3.5 w-3.5"
            /></Button>
            <div
              v-if="rowResult(connection.id).message"
              class="col-span-7 truncate text-[11px] text-muted-foreground"
              :title="rowResult(connection.id).message"
            >
              {{ rowResult(connection.id).message }}
            </div>
          </div>
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" :disabled="!selectedConnection" @click="copySelectedSummary"
          ><Copy class="mr-1.5 h-3.5 w-3.5" />复制当前连接</Button
        >
        <Button variant="outline" :disabled="selectedConnections.length === 0" @click="copySummary"
          ><Copy class="mr-1.5 h-3.5 w-3.5" />复制摘要</Button
        >
        <Button variant="outline" :disabled="selectedConnections.length === 0" @click="copyInspectionReport"
          ><Copy class="mr-1.5 h-3.5 w-3.5" />复制报告</Button
        >
        <Button v-if="checkingAll" variant="outline" @click="stopCheckAll()"
          ><StopCircle class="mr-1.5 h-3.5 w-3.5" />停止</Button
        >
        <Button :disabled="checkingAll || isBusy || selectedConnections.length === 0" @click="checkAll"
          ><Loader2 v-if="checkingAll || isBusy" class="mr-1.5 h-3.5 w-3.5 animate-spin" /><RefreshCw
            v-else
            class="mr-1.5 h-3.5 w-3.5"
          />检测所选</Button
        >
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
