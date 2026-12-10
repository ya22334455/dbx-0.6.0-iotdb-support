<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Activity, AlertTriangle, Clock, Loader2, RefreshCw, Square } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import { useConnectionStore } from "@/stores/connectionStore";
import { useOperationHistoryStore } from "@/stores/operationHistoryStore";
import * as api from "@/lib/api";
import {
  activityDatabaseType,
  databaseActivityListSql,
  databaseActivityTerminateSql,
  normalizeDatabaseActivityRows,
  type DatabaseActivityRow,
} from "@/lib/databaseActivityMonitor";
import type { DatabaseType } from "@/types/database";

const props = defineProps<{
  connectionId: string;
  database: string;
  databaseType?: DatabaseType;
}>();

const connectionStore = useConnectionStore();
const operationHistoryStore = useOperationHistoryStore();

const loading = ref(false);
const terminating = ref(false);
const error = ref("");
const lastSql = ref("");
const rows = ref<DatabaseActivityRow[]>([]);
const refreshIntervalSeconds = ref(0);
const lastRefreshedAt = ref<number | null>(null);
const pendingTerminate = ref<DatabaseActivityRow | null>(null);
const terminateDialogOpen = ref(false);
const terminateSql = ref("");
let refreshTimer: number | undefined;

const activityType = computed(() => activityDatabaseType(props.databaseType));
const supported = computed(() => activityType.value !== null);
const rowCountText = computed(() => `${rows.value.length} sessions`);
const lastRefreshText = computed(() => {
  if (!lastRefreshedAt.value) return "尚未刷新";
  return new Date(lastRefreshedAt.value).toLocaleTimeString();
});

async function refreshActivities() {
  const type = activityType.value;
  if (!type) {
    rows.value = [];
    error.value = "当前连接类型暂不支持活动监控。";
    lastSql.value = "";
    return;
  }

  loading.value = true;
  error.value = "";
  const sql = databaseActivityListSql(type);
  lastSql.value = sql;
  try {
    await connectionStore.ensureConnected(props.connectionId);
    const result = await api.executeQuery(props.connectionId, props.database, sql, undefined, undefined, {
      maxRows: 200,
      fetchSize: 200,
      timeoutSecs: 15,
    });
    rows.value = normalizeDatabaseActivityRows(result);
    lastRefreshedAt.value = Date.now();
  } catch (err) {
    rows.value = [];
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}

function requestTerminate(row: DatabaseActivityRow) {
  const type = activityType.value;
  if (!type) return;
  try {
    terminateSql.value = databaseActivityTerminateSql(type, row.id);
    pendingTerminate.value = row;
    terminateDialogOpen.value = true;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

async function confirmTerminate() {
  const row = pendingTerminate.value;
  if (!row || !terminateSql.value) return;
  const startedAt = performance.now();
  terminating.value = true;
  error.value = "";
  try {
    await api.executeQuery(props.connectionId, props.database, terminateSql.value, undefined, undefined, {
      maxRows: 1,
      fetchSize: 1,
      timeoutSecs: 15,
    });
    operationHistoryStore.add({
      source: "数据库",
      connectionId: props.connectionId,
      operation: "终止活动",
      target: row.id,
      durationMs: performance.now() - startedAt,
      status: "success",
    });
    pendingTerminate.value = null;
    terminateSql.value = "";
    await refreshActivities();
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    operationHistoryStore.add({
      source: "数据库",
      connectionId: props.connectionId,
      operation: "终止活动",
      target: row.id,
      durationMs: performance.now() - startedAt,
      status: "error",
      error: message,
    });
    error.value = message;
  } finally {
    terminating.value = false;
  }
}

function formatDuration(seconds: number | null) {
  if (seconds === null) return "-";
  const whole = Math.max(0, Math.floor(seconds));
  if (whole < 60) return `${whole}s`;
  const minutes = Math.floor(whole / 60);
  if (minutes < 60) return `${minutes}m ${whole % 60}s`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${minutes % 60}m`;
}

function mainState(row: DatabaseActivityRow) {
  return [row.state, row.command, row.wait].filter(Boolean).join(" / ") || "-";
}

function stopPolling() {
  if (refreshTimer) window.clearInterval(refreshTimer);
  refreshTimer = undefined;
}

function restartPolling() {
  stopPolling();
  if (refreshIntervalSeconds.value > 0) {
    refreshTimer = window.setInterval(() => void refreshActivities(), refreshIntervalSeconds.value * 1000);
  }
}

watch(refreshIntervalSeconds, restartPolling);
watch(terminateDialogOpen, (value) => {
  if (!value && !terminating.value) {
    pendingTerminate.value = null;
    terminateSql.value = "";
  }
});
watch(
  () => [props.connectionId, props.database, props.databaseType] as const,
  () => {
    stopPolling();
    void refreshActivities().finally(restartPolling);
  },
);

onMounted(() => {
  void refreshActivities().finally(restartPolling);
});

onBeforeUnmount(stopPolling);
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex h-10 shrink-0 items-center gap-2 border-b px-3">
      <div class="flex min-w-0 items-center gap-2">
        <span class="inline-flex h-6 w-6 items-center justify-center rounded border bg-muted/40">
          <Activity class="h-3.5 w-3.5" />
        </span>
        <div class="min-w-0">
          <div class="truncate text-sm font-medium">数据库活动监控</div>
          <div class="truncate text-[11px] text-muted-foreground">{{ rowCountText }} · {{ lastRefreshText }}</div>
        </div>
      </div>
      <div class="ml-auto flex items-center gap-2">
        <label class="flex items-center gap-1.5 text-xs text-muted-foreground">
          <Clock class="h-3.5 w-3.5" />
          <select
            v-model.number="refreshIntervalSeconds"
            class="h-7 rounded border bg-background px-2 text-xs text-foreground outline-none"
          >
            <option :value="0">手动</option>
            <option :value="3">3s</option>
            <option :value="5">5s</option>
            <option :value="10">10s</option>
            <option :value="30">30s</option>
          </select>
        </label>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5 px-2 text-xs"
          :disabled="loading"
          @click="refreshActivities"
        >
          <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
          <RefreshCw v-else class="h-3.5 w-3.5" />
          刷新
        </Button>
      </div>
    </div>

    <div v-if="!supported" class="flex flex-1 items-center justify-center p-8 text-sm text-muted-foreground">
      当前连接类型暂不支持活动监控。
    </div>

    <template v-else>
      <div v-if="error" class="shrink-0 border-b bg-destructive/5 px-3 py-2 text-xs text-destructive">
        <div class="flex items-start gap-2">
          <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <pre class="min-w-0 whitespace-pre-wrap break-words font-sans">{{ error }}</pre>
        </div>
      </div>

      <div class="min-h-0 flex-1 overflow-auto">
        <table class="w-full min-w-[980px] table-fixed text-left text-xs">
          <thead class="sticky top-0 z-10 border-b bg-muted/60 text-muted-foreground">
            <tr>
              <th class="w-28 px-3 py-2 font-medium">ID</th>
              <th class="w-32 px-3 py-2 font-medium">用户</th>
              <th class="w-36 px-3 py-2 font-medium">Host</th>
              <th class="w-32 px-3 py-2 font-medium">Database</th>
              <th class="w-44 px-3 py-2 font-medium">状态</th>
              <th class="w-24 px-3 py-2 font-medium">耗时</th>
              <th class="px-3 py-2 font-medium">SQL</th>
              <th class="w-20 px-3 py-2 text-right font-medium">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="`${row.id}:${row.sqlText}`" class="border-b hover:bg-muted/35">
              <td class="truncate px-3 py-2 font-mono" :title="row.id">{{ row.id || "-" }}</td>
              <td class="truncate px-3 py-2" :title="row.user">{{ row.user || "-" }}</td>
              <td class="truncate px-3 py-2" :title="row.host">{{ row.host || "-" }}</td>
              <td class="truncate px-3 py-2" :title="row.databaseName">{{ row.databaseName || "-" }}</td>
              <td class="truncate px-3 py-2" :title="mainState(row)">{{ mainState(row) }}</td>
              <td class="px-3 py-2 tabular-nums">{{ formatDuration(row.elapsedSeconds) }}</td>
              <td class="truncate px-3 py-2 font-mono" :title="row.sqlText">{{ row.sqlText || "-" }}</td>
              <td class="px-3 py-2 text-right">
                <Button
                  variant="ghost"
                  size="icon"
                  class="h-7 w-7 text-destructive"
                  title="终止"
                  :disabled="!row.id || terminating"
                  @click="requestTerminate(row)"
                >
                  <Square class="h-3.5 w-3.5" />
                </Button>
              </td>
            </tr>
            <tr v-if="!loading && rows.length === 0">
              <td colspan="8" class="px-3 py-12 text-center text-sm text-muted-foreground">没有活动记录</td>
            </tr>
            <tr v-if="loading && rows.length === 0">
              <td colspan="8" class="px-3 py-12 text-center text-sm text-muted-foreground">
                <Loader2 class="mr-2 inline h-4 w-4 animate-spin" />
                正在读取活动列表
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="shrink-0 border-t bg-muted/20 px-3 py-2">
        <details class="text-xs">
          <summary class="cursor-pointer select-none text-muted-foreground">实际执行的监控 SQL</summary>
          <pre class="mt-2 max-h-32 overflow-auto rounded border bg-background p-2 font-mono text-[11px]">{{
            lastSql
          }}</pre>
        </details>
      </div>
    </template>

    <DangerConfirmDialog
      v-model:open="terminateDialogOpen"
      title="确认终止活动"
      :message="`将终止活动 ${pendingTerminate?.id || ''}，数据库权限不足时会返回原始错误。`"
      :details="terminateSql"
      confirm-label="终止"
      @confirm="confirmTerminate"
    />
  </div>
</template>
