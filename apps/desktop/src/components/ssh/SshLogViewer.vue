<script setup lang="ts">
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import { Copy, Loader2, Pause, Play, RefreshCw, Trash2, X } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import * as api from "@/lib/api";
import type { SftpLogReadMode } from "@/lib/api";
import { copyToClipboard } from "@/lib/clipboard";
import { filterLogLines, type LogLevelFilter } from "@/lib/sshLogHighlight";
import { useToast } from "@/composables/useToast";

const props = defineProps<{
  connectionId: string;
  path: string;
}>();

const emit = defineEmits<{
  close: [];
}>();

const { toast } = useToast();

const FOLLOW_INTERVAL_MS = 1000;
const READ_BYTES = 256 * 1024;
const MAX_BUFFER_CHARS = 5 * 1024 * 1024;
const MAX_BUFFER_LINES = 20_000;

const tailLines = ref(200);
const filterText = ref("");
const levelFilter = ref<LogLevelFilter>("all");
const logText = ref("");
const error = ref("");
const notice = ref("");
const following = ref(true);
const loading = ref(false);
const fileSize = ref(0);
const nextOffset = ref<number | null>(null);
const bufferTrimmed = ref(false);
const stickToBottom = ref(true);
const outputRef = ref<HTMLElement | null>(null);

let followTimer: ReturnType<typeof setTimeout> | null = null;
let decoder = new TextDecoder("utf-8");
let disposed = false;

const visibleLines = computed(() => filterLogLines(logText.value, levelFilter.value, filterText.value));

const statusText = computed(() => {
  if (loading.value) return "读取中";
  if (error.value) return "已停止";
  return following.value ? "追踪中" : "已暂停";
});

function formatSize(size: number) {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

function base64ToBytes(base64: string) {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return bytes;
}

function clearFollowTimer() {
  if (followTimer !== null) {
    clearTimeout(followTimer);
    followTimer = null;
  }
}

function scheduleFollow(delay: number) {
  clearFollowTimer();
  if (!following.value || disposed || loading.value || nextOffset.value === null) return;
  followTimer = setTimeout(() => {
    followTimer = null;
    const offset = nextOffset.value;
    if (offset !== null) void readLog({ mode: "follow", offset });
  }, delay);
}

function trimBuffer() {
  if (logText.value.length > MAX_BUFFER_CHARS) {
    const minimumStart = logText.value.length - MAX_BUFFER_CHARS;
    const nextLine = logText.value.indexOf("\n", minimumStart);
    logText.value = logText.value.slice(nextLine >= 0 ? nextLine + 1 : minimumStart);
    bufferTrimmed.value = true;
  }

  const lines = logText.value.split("\n");
  if (lines.length > MAX_BUFFER_LINES) {
    logText.value = lines.slice(lines.length - MAX_BUFFER_LINES).join("\n");
    bufferTrimmed.value = true;
  }
}

function scrollToBottom() {
  if (!stickToBottom.value) return;
  void nextTick(() => {
    const output = outputRef.value;
    if (output) output.scrollTop = output.scrollHeight;
  });
}

function handleOutputScroll() {
  const output = outputRef.value;
  if (!output) return;
  stickToBottom.value = output.scrollHeight - output.scrollTop - output.clientHeight < 24;
}

async function readLog(mode: SftpLogReadMode) {
  if (loading.value || disposed) return;
  clearFollowTimer();
  loading.value = true;
  error.value = "";
  const shouldScroll = stickToBottom.value;
  let followDelay: number | null = null;
  try {
    const result = await api.sftpReadLog(props.connectionId, {
      path: props.path,
      mode,
      max_bytes: READ_BYTES,
    });
    if (disposed) return;

    fileSize.value = result.file_size;
    if (result.reset) {
      decoder = new TextDecoder("utf-8");
      logText.value = "";
      bufferTrimmed.value = false;
      notice.value = "检测到远程文件已变短，已从文件开头继续读取";
    }

    const decoded = decoder.decode(base64ToBytes(result.content_base64), { stream: true });
    if (mode.mode === "tail" || result.reset) logText.value = decoded;
    else logText.value += decoded;
    nextOffset.value = result.next_offset;

    if (result.truncated_start) {
      notice.value = "请求的末尾行数超过单次读取范围，已省略开头的不完整内容";
    }
    trimBuffer();
    if (shouldScroll) scrollToBottom();
    followDelay = result.has_more ? 0 : FOLLOW_INTERVAL_MS;
  } catch (readError) {
    error.value = readError instanceof Error ? readError.message : String(readError);
    following.value = false;
    clearFollowTimer();
  } finally {
    loading.value = false;
    if (followDelay !== null && following.value) scheduleFollow(followDelay);
  }
}

function restart() {
  if (!Number.isInteger(tailLines.value) || tailLines.value < 1 || tailLines.value > 5000) {
    error.value = "末尾行数必须是 1 到 5000 之间的整数";
    following.value = false;
    return;
  }
  clearFollowTimer();
  decoder = new TextDecoder("utf-8");
  logText.value = "";
  error.value = "";
  notice.value = "";
  bufferTrimmed.value = false;
  nextOffset.value = null;
  stickToBottom.value = true;
  following.value = true;
  void readLog({ mode: "tail", lines: tailLines.value });
}

function pause() {
  following.value = false;
  clearFollowTimer();
}

function resume() {
  if (following.value || loading.value) return;
  following.value = true;
  error.value = "";
  const offset = nextOffset.value;
  if (offset === null) restart();
  else void readLog({ mode: "follow", offset });
}

function clearOutput() {
  logText.value = "";
  bufferTrimmed.value = false;
  notice.value = "";
}

async function copyVisibleLog() {
  const text = visibleLines.value.map((line) => line.text).join("\n");
  if (!text) return;
  await copyToClipboard(text);
  toast(`已复制 ${visibleLines.value.length} 行日志`, 1600);
}

function closeViewer() {
  pause();
  emit("close");
}

onMounted(restart);

onDeactivated(() => {
  clearFollowTimer();
});

onActivated(() => {
  if (following.value && !loading.value) {
    scheduleFollow(FOLLOW_INTERVAL_MS);
  }
});

onBeforeUnmount(() => {
  disposed = true;
  clearFollowTimer();
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex min-h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <span class="text-xs text-muted-foreground">末尾</span>
      <Input v-model.number="tailLines" type="number" min="1" max="5000" class="h-7 w-20 text-xs" />
      <span class="text-xs text-muted-foreground">行</span>
      <Button variant="ghost" size="icon" class="size-7" :disabled="loading" title="重新读取" @click="restart">
        <RefreshCw class="size-3.5" />
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5 px-2"
        :disabled="!following && loading"
        :title="following ? '暂停追踪' : '继续追踪'"
        @click="following ? pause() : resume()"
      >
        <Pause v-if="following" class="size-3.5" />
        <Play v-else class="size-3.5" />
        {{ following ? "暂停" : "继续" }}
      </Button>
      <Button variant="ghost" size="icon" class="size-7" title="复制可见日志" @click="copyVisibleLog">
        <Copy class="size-3.5" />
      </Button>
      <Button variant="ghost" size="icon" class="size-7" title="清屏" @click="clearOutput">
        <Trash2 class="size-3.5" />
      </Button>
      <div class="ml-auto flex min-w-0 items-center gap-2 text-xs text-muted-foreground">
        <Loader2 v-if="loading" class="size-3.5 animate-spin" />
        <span>{{ statusText }}</span>
        <span class="tabular-nums">{{ formatSize(fileSize) }}</span>
        <Button variant="ghost" size="icon" class="size-7" title="关闭日志查看" @click="closeViewer">
          <X class="size-3.5" />
        </Button>
      </div>
    </div>

    <div class="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <Input v-model="filterText" class="h-7 min-w-[140px] flex-1 font-mono text-xs" placeholder="过滤当前日志关键字" />
      <div class="inline-flex shrink-0 rounded border bg-background p-0.5 text-[11px]">
        <button
          type="button"
          class="rounded px-2 py-0.5 transition-colors"
          :class="levelFilter === 'all' ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:text-foreground'"
          @click="levelFilter = 'all'"
        >
          全部
        </button>
        <button
          type="button"
          class="rounded px-2 py-0.5 transition-colors"
          :class="levelFilter === 'warn' ? 'bg-amber-500 text-white' : 'text-muted-foreground hover:text-foreground'"
          @click="levelFilter = 'warn'"
        >
          WARN+
        </button>
        <button
          type="button"
          class="rounded px-2 py-0.5 transition-colors"
          :class="levelFilter === 'error' ? 'bg-destructive text-destructive-foreground' : 'text-muted-foreground hover:text-foreground'"
          @click="levelFilter = 'error'"
        >
          ERROR
        </button>
      </div>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>
    <div v-else-if="notice" class="shrink-0 border-b bg-amber-500/10 px-3 py-2 text-xs text-amber-700">
      {{ notice }}
    </div>

    <div ref="outputRef" class="min-h-0 flex-1 overflow-auto bg-muted/20 p-3" @scroll="handleOutputScroll">
      <div v-if="visibleLines.length" class="min-w-full w-max font-mono text-xs leading-5">
        <div
          v-for="(line, idx) in visibleLines"
          :key="idx"
          class="whitespace-pre"
          :class="{
            'text-red-500 dark:text-red-400': line.level === 'error',
            'text-amber-600 dark:text-amber-400': line.level === 'warn',
            'text-emerald-600 dark:text-emerald-400': line.level === 'info',
            'text-foreground': line.level === 'default',
          }"
        >
          {{ line.text || " " }}
        </div>
      </div>
      <div v-else class="flex h-full items-center justify-center text-xs text-muted-foreground">
        {{ filterText.trim() || levelFilter !== "all" ? "没有匹配日志" : loading ? "正在读取日志" : "暂无日志内容" }}
      </div>
    </div>

    <div v-if="bufferTrimmed" class="shrink-0 border-t px-3 py-1 text-[11px] text-muted-foreground">
      较早日志已从本地显示缓冲区移除
    </div>
  </div>
</template>
