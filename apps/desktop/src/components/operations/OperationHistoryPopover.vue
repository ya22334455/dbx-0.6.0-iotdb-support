<script setup lang="ts">
import { computed, ref } from "vue";
import { AlertTriangle, CheckCircle2, Clipboard, History, Trash2, XCircle } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { copyToClipboard } from "@/lib/clipboard";
import { useOperationHistoryStore, type OperationHistoryEntry } from "@/stores/operationHistoryStore";

const store = useOperationHistoryStore();

const open = ref(false);
const statusFilter = ref<"all" | "success" | "error" | "cancelled">("all");
const sourceFilter = ref("all");
const connectionFilter = ref("all");

const sourceOptions = computed(() => uniqueOptions(store.entries.map((entry) => entry.source).filter(Boolean)));
const connectionOptions = computed(() =>
  uniqueOptions(store.entries.map((entry) => entry.connectionName || entry.connectionId || "").filter(Boolean)),
);

const filteredEntries = computed(() =>
  store.entries.filter((entry) => {
    if (statusFilter.value !== "all" && entry.status !== statusFilter.value) return false;
    if (sourceFilter.value !== "all" && entry.source !== sourceFilter.value) return false;
    const connection = entry.connectionName || entry.connectionId || "";
    if (connectionFilter.value !== "all" && connection !== connectionFilter.value) return false;
    return true;
  }),
);

function uniqueOptions(values: string[]) {
  return Array.from(new Set(values)).sort((a, b) => a.localeCompare(b));
}

function formatDuration(ms: number) {
  if (ms < 1000) return `${Math.max(1, Math.round(ms))} ms`;
  return `${(ms / 1000).toFixed(ms < 10_000 ? 2 : 1)} s`;
}

function formatTime(ms: number) {
  return new Date(ms).toLocaleTimeString();
}

function statusLabel(status: OperationHistoryEntry["status"]) {
  if (status === "success") return "成功";
  if (status === "cancelled") return "已取消";
  return "失败";
}

function statusClass(status: OperationHistoryEntry["status"]) {
  if (status === "success") return "text-emerald-600";
  if (status === "cancelled") return "text-muted-foreground";
  return "text-destructive";
}

function copyError(entry: OperationHistoryEntry) {
  if (!entry.error) return;
  void copyToClipboard(entry.error);
}
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button
        variant="ghost"
        size="icon"
        class="relative h-5 w-5"
        :class="{ 'bg-accent text-foreground': store.entries.length > 0 }"
        title="操作历史"
        aria-label="操作历史"
      >
        <History class="h-3 w-3" />
        <span
          v-if="store.failureCount"
          class="absolute -right-1 -top-1 rounded-full bg-destructive px-1 text-[9px] leading-3 text-destructive-foreground"
        >
          {{ store.failureCount }}
        </span>
      </Button>
    </PopoverTrigger>
    <PopoverContent align="end" class="w-[30rem] max-w-[calc(100vw-2rem)] p-0" @click.stop>
      <div class="flex items-center justify-between gap-2 border-b bg-muted/40 px-3 py-2">
        <div class="min-w-0">
          <div class="text-xs font-semibold">操作历史</div>
          <div class="text-[11px] text-muted-foreground">{{ filteredEntries.length }} / {{ store.entries.length }}</div>
        </div>
        <Button variant="ghost" size="icon" class="h-7 w-7" :disabled="store.entries.length === 0" @click="store.clear">
          <Trash2 class="h-3.5 w-3.5" />
        </Button>
      </div>

      <div class="grid grid-cols-3 gap-2 border-b px-3 py-2">
        <select v-model="sourceFilter" class="h-7 min-w-0 rounded border bg-background px-2 text-xs outline-none">
          <option value="all">全部来源</option>
          <option v-for="source in sourceOptions" :key="source" :value="source">{{ source }}</option>
        </select>
        <select v-model="connectionFilter" class="h-7 min-w-0 rounded border bg-background px-2 text-xs outline-none">
          <option value="all">全部连接</option>
          <option v-for="connection in connectionOptions" :key="connection" :value="connection">
            {{ connection }}
          </option>
        </select>
        <select v-model="statusFilter" class="h-7 min-w-0 rounded border bg-background px-2 text-xs outline-none">
          <option value="all">全部状态</option>
          <option value="success">成功</option>
          <option value="error">失败</option>
          <option value="cancelled">已取消</option>
        </select>
      </div>

      <div v-if="filteredEntries.length" class="max-h-96 overflow-auto">
        <div v-for="entry in filteredEntries" :key="entry.id" class="border-b px-3 py-2 last:border-b-0">
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="flex min-w-0 items-center gap-1.5">
                <CheckCircle2 v-if="entry.status === 'success'" class="h-3.5 w-3.5 shrink-0 text-emerald-600" />
                <XCircle v-else-if="entry.status === 'cancelled'" class="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                <AlertTriangle v-else class="h-3.5 w-3.5 shrink-0 text-destructive" />
                <span class="truncate text-xs font-medium">{{ entry.operation }}</span>
              </div>
              <div class="mt-1 truncate font-mono text-[11px] text-muted-foreground" :title="entry.target">
                {{ entry.target || "-" }}
              </div>
            </div>
            <div class="shrink-0 text-right text-[11px]">
              <div :class="statusClass(entry.status)">{{ statusLabel(entry.status) }}</div>
              <div class="text-muted-foreground">{{ formatDuration(entry.durationMs) }}</div>
            </div>
          </div>
          <div class="mt-2 flex min-w-0 items-center gap-2 text-[11px] text-muted-foreground">
            <span class="rounded border bg-muted/30 px-1.5 py-0.5">{{ entry.source }}</span>
            <span class="truncate">{{ entry.connectionName || entry.connectionId || "-" }}</span>
            <span class="ml-auto shrink-0 tabular-nums">{{ formatTime(entry.atMs) }}</span>
          </div>
          <div v-if="entry.error" class="mt-2 rounded border border-destructive/20 bg-destructive/5 p-2">
            <div class="flex items-start gap-2">
              <pre class="min-w-0 flex-1 whitespace-pre-wrap break-words font-sans text-[11px] text-destructive">{{
                entry.error
              }}</pre>
              <Button variant="ghost" size="icon" class="h-6 w-6 shrink-0 text-destructive" @click="copyError(entry)">
                <Clipboard class="h-3.5 w-3.5" />
              </Button>
            </div>
          </div>
        </div>
      </div>
      <div v-else class="px-3 py-8 text-center text-xs text-muted-foreground">暂无操作历史</div>
    </PopoverContent>
  </Popover>
</template>
