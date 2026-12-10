<script setup lang="ts">
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import {
  ChevronDown,
  ChevronUp,
  Copy,
  FileText,
  Loader2,
  Pause,
  Play,
  Radio,
  RefreshCw,
  RotateCcw,
  Search,
  Square,
  Terminal,
  Trash2,
  X,
} from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import * as api from "@/lib/api";
import type { DockerContainerInfo } from "@/lib/api";
import { copyToClipboard } from "@/lib/clipboard";
import { stripAnsi } from "@/lib/sshTerminalSearch";
import { filterLogLines, type LogLevelFilter } from "@/lib/sshLogHighlight";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useToast } from "@/composables/useToast";

const props = defineProps<{ connectionId: string }>();
const emit = defineEmits<{
  terminalCommand: [command: string];
  close: [];
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();

const containers = ref<DockerContainerInfo[]>([]);
const loading = ref(false);
const actionLoading = ref("");
const logsLoading = ref(false);
const error = ref("");
const filter = ref("");
const showAll = ref(true);
const selectedName = ref("");
const logs = ref("");
const logTail = ref("200");
const logFilter = ref("");
const logLevelFilter = ref<LogLevelFilter>("all");
const logAutoFollow = ref(false);
const tableCollapsed = ref(false);
const logBodyRef = ref<HTMLElement | null>(null);
let logFollowTimer: number | null = null;
let disposed = false;

const filtered = computed(() => {
  const q = filter.value.trim().toLowerCase();
  if (!q) return containers.value;
  return containers.value.filter((c) =>
    [c.name, c.image, c.status, c.state, c.id, c.ports].join(" ").toLowerCase().includes(q),
  );
});

const cleanLogs = computed(() => stripAnsi(logs.value));
const visibleLogLines = computed(() => filterLogLines(cleanLogs.value, logLevelFilter.value, logFilter.value));

function safeContainerArg(value: string): string {
  const trimmed = value.trim();
  if (/^[A-Za-z0-9_.:-]+$/.test(trimmed)) return trimmed;
  return `'${trimmed.replace(/'/g, `'\\''`)}'`;
}

function execIntoContainer(container: string) {
  const target = safeContainerArg(container);
  emit("terminalCommand", `docker exec -it ${target} sh -c 'command -v bash >/dev/null 2>&1 && exec bash || exec sh'`);
}

function followContainerLogsInTerminal(container: string) {
  const target = safeContainerArg(container);
  const tail = Math.min(5000, Math.max(10, Number.parseInt(logTail.value, 10) || 200));
  emit("terminalCommand", `docker logs -f --tail ${tail} ${target}`);
}

function stopLogAutoFollow() {
  logAutoFollow.value = false;
  if (logFollowTimer != null) {
    window.clearTimeout(logFollowTimer);
    logFollowTimer = null;
  }
}

function scheduleLogAutoFollow() {
  if (logFollowTimer != null) {
    window.clearTimeout(logFollowTimer);
    logFollowTimer = null;
  }
  if (!logAutoFollow.value || disposed || !selectedName.value) return;
  logFollowTimer = window.setTimeout(() => {
    logFollowTimer = null;
    if (logAutoFollow.value && selectedName.value && !logsLoading.value) {
      void loadLogs(selectedName.value, true);
    }
  }, 3000);
}

function toggleLogAutoFollow() {
  if (!selectedName.value) return;
  if (logAutoFollow.value) {
    stopLogAutoFollow();
    return;
  }
  logAutoFollow.value = true;
  void loadLogs(selectedName.value, true);
}

function clearLogs() {
  logs.value = "";
}

function closeLogs() {
  stopLogAutoFollow();
  selectedName.value = "";
  logs.value = "";
  tableCollapsed.value = false;
}

async function copyVisibleLogs() {
  const text = visibleLogLines.value.map((line) => line.text).join("\n");
  if (!text) return;
  await copyToClipboard(text);
  toast(`已复制 ${visibleLogLines.value.length} 行日志`, 1600);
}

async function refresh() {
  loading.value = true;
  error.value = "";
  try {
    containers.value = await api.sshDockerListContainers(props.connectionId, { all: showAll.value });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    containers.value = [];
  } finally {
    loading.value = false;
  }
}

async function loadLogs(container: string, silent = false) {
  selectedName.value = container;
  logsLoading.value = true;
  if (!silent) error.value = "";
  try {
    const result = await api.sshDockerContainerLogs(props.connectionId, {
      container,
      tail: Math.min(5000, Math.max(10, Number.parseInt(logTail.value, 10) || 200)),
      timestamps: true,
    });
    if (disposed || selectedName.value !== container) return;
    logs.value = result.content;
    void nextTick(() => {
      const el = logBodyRef.value;
      if (el) el.scrollTop = el.scrollHeight;
    });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    if (!silent) logs.value = "";
    stopLogAutoFollow();
  } finally {
    logsLoading.value = false;
    if (logAutoFollow.value && selectedName.value === container) {
      scheduleLogAutoFollow();
    }
  }
}

async function runAction(container: string, action: "start" | "stop" | "restart") {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `Docker ${action} ${container}`,
      onUnlocked: () => {
        void runAction(container, action);
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  actionLoading.value = `${action}:${container}`;
  error.value = "";
  try {
    const result = await api.sshDockerContainerAction(props.connectionId, { container, action });
    toast(`${action} ${container}: ${result.message || "ok"}`);
    await refresh();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    actionLoading.value = "";
  }
}

onMounted(() => {
  void refresh();
});

onDeactivated(() => {
  if (logFollowTimer != null) {
    window.clearTimeout(logFollowTimer);
    logFollowTimer = null;
  }
});

onActivated(() => {
  if (logAutoFollow.value && selectedName.value && !logsLoading.value) {
    scheduleLogAutoFollow();
  }
});

onBeforeUnmount(() => {
  disposed = true;
  stopLogAutoFollow();
});
</script>

<template>
  <div class="flex max-h-[48vh] min-h-[160px] shrink-0 flex-col overflow-hidden border-b bg-muted/10">
    <div class="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <span class="text-xs font-medium">Docker 容器</span>
      <label class="inline-flex items-center gap-1 text-[11px] text-muted-foreground">
        <input v-model="showAll" type="checkbox" class="h-3.5 w-3.5 accent-primary" @change="refresh" />
        含已停止
      </label>
      <Input v-model="filter" class="h-7 w-40 text-xs" placeholder="过滤 name/image/state" />
      <Input v-model="logTail" class="h-7 w-16 text-xs" title="日志末尾行数 (tail)" />
      <div class="flex-1" />
      <Button
        v-if="selectedName"
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-xs text-muted-foreground"
        :title="tableCollapsed ? '展开容器列表' : '折叠容器列表以放大日志区'"
        @click="tableCollapsed = !tableCollapsed"
      >
        <ChevronDown v-if="tableCollapsed" class="h-3.5 w-3.5" />
        <ChevronUp v-else class="h-3.5 w-3.5" />
        {{ tableCollapsed ? "展开列表" : "折叠列表" }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loading" @click="refresh">
        <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        刷新
      </Button>
      <Button variant="ghost" size="icon" class="size-7" title="收起 Docker 面板" @click="emit('close')">
        <X class="size-3.5" />
      </Button>
    </div>

    <div
      v-if="error"
      class="flex max-h-20 shrink-0 items-start gap-2 overflow-auto border-b border-destructive/30 bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive"
    >
      <span class="min-w-0 flex-1 break-all font-mono">{{ error }}</span>
      <Button variant="ghost" size="icon" class="size-5 shrink-0 text-destructive" title="关闭报错提示" @click="error = ''">
        <X class="size-3" />
      </Button>
    </div>

    <div v-if="!tableCollapsed" class="min-h-0 flex-1 overflow-auto">
      <table class="w-full text-left text-[11px]">
        <thead class="sticky top-0 bg-muted/70">
          <tr>
            <th class="px-2 py-1 font-medium">State</th>
            <th class="px-2 py-1 font-medium">Name</th>
            <th class="px-2 py-1 font-medium">Image</th>
            <th class="px-2 py-1 font-medium">Status</th>
            <th class="px-2 py-1 font-medium">Ports</th>
            <th class="px-2 py-1 font-medium">操作</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="row in filtered"
            :key="row.id || row.name"
            class="border-t hover:bg-accent/30"
            :class="{ 'bg-accent/20': selectedName === (row.name || row.id) }"
          >
            <td class="px-2 py-1">
              <Badge :variant="row.state === 'running' ? 'default' : 'outline'" class="h-5 px-1.5 text-[10px]">
                {{ row.state || "-" }}
              </Badge>
            </td>
            <td class="px-2 py-1 font-mono">{{ row.name || row.id.slice(0, 12) }}</td>
            <td class="max-w-[180px] truncate px-2 py-1 font-mono" :title="row.image">{{ row.image }}</td>
            <td class="max-w-[180px] truncate px-2 py-1" :title="row.status">{{ row.status }}</td>
            <td class="max-w-[160px] truncate px-2 py-1 font-mono" :title="row.ports">{{ row.ports || "-" }}</td>
            <td class="px-2 py-1">
              <div class="flex flex-wrap gap-0.5">
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5 text-emerald-600 dark:text-emerald-400"
                  title="在终端中进入容器 Shell (docker exec -it)"
                  :disabled="row.state !== 'running'"
                  @click="execIntoContainer(row.name || row.id)"
                >
                  <Terminal class="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5 text-sky-600 dark:text-sky-400"
                  title="在终端实时追踪容器日志 (docker logs -f)"
                  @click="followContainerLogsInTerminal(row.name || row.id)"
                >
                  <Radio class="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  title="查看最近日志快照"
                  :disabled="logsLoading && selectedName === (row.name || row.id)"
                  @click="loadLogs(row.name || row.id)"
                >
                  <FileText class="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  title="启动容器"
                  :disabled="!!actionLoading"
                  @click="runAction(row.name || row.id, 'start')"
                >
                  <Play class="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  title="停止容器"
                  :disabled="!!actionLoading"
                  @click="runAction(row.name || row.id, 'stop')"
                >
                  <Square class="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  title="重启容器"
                  :disabled="!!actionLoading"
                  @click="runAction(row.name || row.id, 'restart')"
                >
                  <RotateCcw class="h-3 w-3" />
                </Button>
              </div>
            </td>
          </tr>
          <tr v-if="!filtered.length && !loading">
            <td colspan="6" class="px-2 py-4 text-center text-muted-foreground">无容器</td>
          </tr>
        </tbody>
      </table>
    </div>

    <div
      v-if="selectedName"
      class="flex min-h-0 flex-col overflow-hidden border-t bg-background"
      :class="tableCollapsed ? 'flex-1' : 'h-44 shrink-0'"
    >
      <div class="flex shrink-0 flex-wrap items-center gap-1.5 border-b bg-muted/20 px-3 py-1 text-[11px]">
        <span class="text-muted-foreground">日志:</span>
        <span class="max-w-[140px] truncate font-mono font-medium text-foreground" :title="selectedName">
          {{ selectedName }}
        </span>
        <Loader2 v-if="logsLoading" class="h-3 w-3 animate-spin text-muted-foreground" />
        <div class="relative ml-1">
          <Search class="pointer-events-none absolute left-1.5 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
          <Input v-model="logFilter" class="h-6 w-32 pl-6 text-[11px]" placeholder="过滤日志关键字" />
        </div>
        <div class="inline-flex rounded border bg-background p-0.5 text-[10px]">
          <button
            type="button"
            class="rounded px-1.5 py-0.5"
            :class="logLevelFilter === 'all' ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:text-foreground'"
            @click="logLevelFilter = 'all'"
          >
            全部
          </button>
          <button
            type="button"
            class="rounded px-1.5 py-0.5"
            :class="logLevelFilter === 'warn' ? 'bg-amber-500 text-white' : 'text-muted-foreground hover:text-foreground'"
            @click="logLevelFilter = 'warn'"
          >
            WARN+
          </button>
          <button
            type="button"
            class="rounded px-1.5 py-0.5"
            :class="logLevelFilter === 'error' ? 'bg-destructive text-destructive-foreground' : 'text-muted-foreground hover:text-foreground'"
            @click="logLevelFilter = 'error'"
          >
            ERROR
          </button>
        </div>
        <div class="ml-auto flex items-center gap-1">
          <Button
            variant="outline"
            size="sm"
            class="h-6 gap-1 px-1.5 text-[10px]"
            :class="logAutoFollow ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400' : ''"
            :title="logAutoFollow ? '暂停定时刷新' : '开启每 3 秒自动刷新'"
            @click="toggleLogAutoFollow"
          >
            <Pause v-if="logAutoFollow" class="size-3" />
            <Play v-else class="size-3" />
            {{ logAutoFollow ? "暂停" : "自动刷新" }}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            class="size-6"
            title="立即刷新日志"
            :disabled="logsLoading"
            @click="loadLogs(selectedName)"
          >
            <RefreshCw class="size-3" :class="{ 'animate-spin': logsLoading }" />
          </Button>
          <Button variant="ghost" size="icon" class="size-6" title="清空当前日志显示" @click="clearLogs">
            <Trash2 class="size-3" />
          </Button>
          <Button variant="ghost" size="icon" class="size-6" title="复制可见日志" @click="copyVisibleLogs">
            <Copy class="size-3" />
          </Button>
          <Button variant="ghost" size="icon" class="size-6" title="收起日志预览" @click="closeLogs">
            <X class="size-3" />
          </Button>
        </div>
      </div>
      <div ref="logBodyRef" class="min-h-0 flex-1 overflow-auto px-3 py-1.5 font-mono text-[10px] leading-snug">
        <div
          v-for="(line, idx) in visibleLogLines"
          :key="idx"
          class="whitespace-pre-wrap break-all"
          :class="{
            'text-red-500 dark:text-red-400': line.level === 'error',
            'text-amber-600 dark:text-amber-400': line.level === 'warn',
            'text-emerald-600 dark:text-emerald-400': line.level === 'info',
            'text-foreground': line.level === 'default',
          }"
        >
          {{ line.text || " " }}
        </div>
        <div v-if="!logsLoading && visibleLogLines.length === 0" class="py-3 text-center text-muted-foreground">
          (空或无匹配日志)
        </div>
      </div>
    </div>

    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
  </div>
</template>
