<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Braces, ClipboardPaste, Copy, Loader2, Pin, Play, RotateCcw, Sparkles, Wand2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import {
  DEFAULT_TEXT_TOOL_PREFS,
  TEXT_TOOL_ACTIONS,
  detectTextToolAction,
  loadTextToolPrefs,
  rememberTextToolAction,
  runTextToolAction,
  saveTextToolPrefs,
  textStats,
  togglePinnedTextToolAction,
  type TextToolAction,
  type TextToolPrefs,
} from "@/lib/textFormatters";
import {
  inferSqlFormatDialect,
  pickWorkspaceSqlFormatConnectionId,
  shouldSkipSqlFormat,
  sqlFormatDialectForDatabase,
} from "@/lib/sqlFormatter";
import { effectiveDatabaseTypeForConnection } from "@/lib/jdbcDialect";
import { useConnectionStore } from "@/stores/connectionStore";
import { useQueryStore } from "@/stores/queryStore";
import type { TreeNode } from "@/types/database";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const prefs = ref<TextToolPrefs>(loadTextToolPrefs());
const input = ref("");
const output = ref("");
const action = ref<TextToolAction>(prefs.value.lastAction || DEFAULT_TEXT_TOOL_PREFS.lastAction);
const running = ref(false);
const error = ref("");
const detectedHint = ref<TextToolAction | null>(null);
const {
  sizes: panelSizes,
  onResized: onPanelResized,
  reset: resetPanelSizes,
} = useSplitPaneSizes("dbx-split:text-tool", [50, 50]);

const actionMeta = computed(() => TEXT_TOOL_ACTIONS.find((item) => item.value === action.value));
const inputStats = computed(() => textStats(input.value));
const outputStats = computed(() => textStats(output.value));
const pinnedActions = computed(() =>
  prefs.value.pinnedActions
    .map((value) => TEXT_TOOL_ACTIONS.find((item) => item.value === value))
    .filter((item): item is (typeof TEXT_TOOL_ACTIONS)[number] => !!item),
);
const recentActions = computed(() =>
  prefs.value.recentActions
    .map((value) => TEXT_TOOL_ACTIONS.find((item) => item.value === value))
    .filter((item): item is (typeof TEXT_TOOL_ACTIONS)[number] => !!item),
);
const queryStore = useQueryStore();
const connectionStore = useConnectionStore();

function findTreeNode(nodes: TreeNode[], id: string): TreeNode | null {
  for (const node of nodes) {
    if (node.id === id) return node;
    if (node.children?.length) {
      const found = findTreeNode(node.children, id);
      if (found) return found;
    }
  }
  return null;
}

function selectedConnectionId(): string | undefined {
  const selectedId = connectionStore.selectedTreeNodeId;
  if (!selectedId) return undefined;
  if (connectionStore.getConfig(selectedId)) return selectedId;
  return findTreeNode(connectionStore.treeNodes, selectedId)?.connectionId;
}

const sqlFormatDatabaseType = computed(() => {
  const connectionId = pickWorkspaceSqlFormatConnectionId({
    tabs: queryStore.tabs,
    activeTabId: queryStore.activeTabId,
    selectedConnectionId: selectedConnectionId(),
  });
  if (!connectionId) return undefined;
  return effectiveDatabaseTypeForConnection(connectionStore.getConfig(connectionId));
});

const sqlFormatHint = computed(() => {
  if (action.value !== "sql-format") return "";
  const sql = input.value;
  const databaseType = sqlFormatDatabaseType.value;
  if (shouldSkipSqlFormat(sql, databaseType)) {
    return "该语句暂不格式化，避免改坏 IoTDB / ClickHouse 特征语法";
  }
  if (databaseType) {
    return `按当前连接 ${databaseType}（${sqlFormatDialectForDatabase(databaseType)}）格式化`;
  }
  if (!sql.trim()) return "无当前连接时按语句特征选择方言";
  const inferred = inferSqlFormatDialect(sql);
  if (inferred === "generic") return "未识别方言，使用通用格式化";
  return `按语句特征使用 ${inferred}`;
});

const groupedActions = computed(() => {
  const groups: Array<{ key: string; label: string; items: typeof TEXT_TOOL_ACTIONS }> = [
    { key: "format", label: "格式", items: [] as any },
    { key: "encode", label: "编解码", items: [] as any },
    { key: "hash", label: "哈希", items: [] as any },
    { key: "text", label: "文本", items: [] as any },
    { key: "time", label: "时间", items: [] as any },
  ];
  for (const item of TEXT_TOOL_ACTIONS) {
    const group = groups.find((entry) => entry.key === item.group);
    group?.items.push(item);
  }
  return groups.filter((group) => group.items.length > 0);
});

async function run() {
  running.value = true;
  error.value = "";
  try {
    output.value = await runTextToolAction(action.value, input.value, {
      databaseType: action.value === "sql-format" ? sqlFormatDatabaseType.value : undefined,
    });
    prefs.value = rememberTextToolAction(action.value, prefs.value);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    running.value = false;
  }
}

function useOutput() {
  input.value = output.value;
  output.value = "";
}

function swapPanels() {
  const nextInput = output.value;
  const nextOutput = input.value;
  input.value = nextInput;
  output.value = nextOutput;
}

async function copyOutput() {
  if (!output.value) return;
  await navigator.clipboard?.writeText(output.value);
}

async function pasteInput() {
  try {
    const text = await navigator.clipboard?.readText();
    if (text != null) input.value = text;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

function clearAll() {
  input.value = "";
  output.value = "";
  error.value = "";
}

function applyDetect() {
  const detected = detectTextToolAction(input.value);
  detectedHint.value = detected;
  if (detected) {
    action.value = detected;
    if (prefs.value.autoRun) void run();
  }
}

function togglePin(current: TextToolAction) {
  prefs.value = togglePinnedTextToolAction(current, prefs.value);
}

function updatePref<K extends keyof TextToolPrefs>(key: K, value: TextToolPrefs[K]) {
  prefs.value = { ...prefs.value, [key]: value };
  saveTextToolPrefs(prefs.value);
}

watch(action, (value) => {
  prefs.value = { ...prefs.value, lastAction: value };
  saveTextToolPrefs(prefs.value);
});

watch(input, () => {
  detectedHint.value = detectTextToolAction(input.value);
  if (prefs.value.autoRun && input.value.trim()) {
    void run();
  }
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex h-10 shrink-0 items-center gap-2 border-b px-3">
      <Braces class="h-4 w-4 text-muted-foreground" />
      <span class="text-sm font-medium">Format 工具</span>
      <div class="flex-1" />
      <label class="inline-flex items-center gap-1.5 text-[11px] text-muted-foreground">
        <input
          type="checkbox"
          class="h-3.5 w-3.5 accent-primary"
          :checked="prefs.autoRun"
          @change="updatePref('autoRun', ($event.target as HTMLInputElement).checked)"
        />
        自动执行
      </label>
      <label class="inline-flex items-center gap-1.5 text-[11px] text-muted-foreground">
        <input
          type="checkbox"
          class="h-3.5 w-3.5 accent-primary"
          :checked="prefs.wordWrap"
          @change="updatePref('wordWrap', ($event.target as HTMLInputElement).checked)"
        />
        自动换行
      </label>
      <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" title="重置分栏" @click="resetPanelSizes">
        重置分栏
      </Button>
    </div>

    <div class="flex shrink-0 flex-wrap items-center gap-1.5 border-b bg-muted/10 px-3 py-1.5">
      <span class="text-[11px] text-muted-foreground">常用</span>
      <Button
        v-for="item in pinnedActions"
        :key="`pin-${item.value}`"
        size="sm"
        variant="outline"
        class="h-7 gap-1 px-2 text-xs"
        :class="action === item.value ? 'border-primary bg-primary/10' : ''"
        @click="action = item.value"
      >
        {{ item.labelZh }}
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-xs"
        :title="prefs.pinnedActions.includes(action) ? '取消置顶当前动作' : '置顶当前动作'"
        @click="togglePin(action)"
      >
        <Pin class="h-3.5 w-3.5" :class="prefs.pinnedActions.includes(action) ? 'fill-current text-primary' : ''" />
        置顶
      </Button>
      <template v-if="recentActions.length">
        <span class="ml-1 text-[11px] text-muted-foreground">最近</span>
        <Button
          v-for="item in recentActions.slice(0, 4)"
          :key="`recent-${item.value}`"
          size="sm"
          variant="ghost"
          class="h-7 px-2 text-xs"
          @click="action = item.value"
        >
          {{ item.labelZh }}
        </Button>
      </template>
    </div>

    <div class="flex h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3">
      <select v-model="action" class="h-7 min-w-[180px] rounded border bg-background px-2 text-xs">
        <optgroup v-for="group in groupedActions" :key="group.key" :label="group.label">
          <option v-for="item in group.items" :key="item.value" :value="item.value">{{ item.labelZh }}</option>
        </optgroup>
      </select>
      <Button size="sm" class="h-7 gap-1.5 px-2 text-xs" :disabled="running" @click="run">
        <Loader2 v-if="running" class="h-3.5 w-3.5 animate-spin" />
        <Play v-else class="h-3.5 w-3.5" />
        执行
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5 px-2 text-xs"
        :disabled="!input.trim()"
        @click="applyDetect"
      >
        <Wand2 class="h-3.5 w-3.5" />
        智能识别
      </Button>
      <span v-if="detectedHint" class="text-[11px] text-muted-foreground">
        建议：{{ TEXT_TOOL_ACTIONS.find((item) => item.value === detectedHint)?.labelZh || detectedHint }}
      </span>
      <span v-if="sqlFormatHint" class="text-[11px] text-muted-foreground">{{ sqlFormatHint }}</span>
      <div class="flex-1" />
      <span class="text-[11px] text-muted-foreground">{{ actionMeta?.labelZh }}</span>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onPanelResized">
      <Pane :size="panelSizes[0]" :min-size="25" class="min-h-0">
        <section class="flex h-full min-h-0 flex-col gap-2 p-3">
          <div class="flex h-7 shrink-0 items-center gap-2 text-xs">
            <span class="font-medium">输入</span>
            <span class="text-muted-foreground">
              {{ inputStats.chars.toLocaleString() }} 字符 · {{ inputStats.lines }} 行 · {{ inputStats.words }} 词
            </span>
            <div class="flex-1" />
            <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-xs" @click="pasteInput">
              <ClipboardPaste class="h-3.5 w-3.5" />
              粘贴
            </Button>
            <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-xs" @click="clearAll">清空</Button>
          </div>
          <textarea
            v-model="input"
            class="min-h-0 flex-1 resize-none rounded border bg-background p-3 font-mono text-xs outline-none focus:ring-1 focus:ring-ring"
            :class="prefs.wordWrap ? 'whitespace-pre-wrap break-words' : 'whitespace-pre overflow-auto'"
            spellcheck="false"
            placeholder="粘贴 JSON / URL / Base64 / JWT / SQL / 时间戳…"
          ></textarea>
        </section>
      </Pane>
      <Pane :size="panelSizes[1]" :min-size="25" class="min-h-0">
        <section class="flex h-full min-h-0 flex-col gap-2 border-l p-3">
          <div class="flex h-7 shrink-0 items-center gap-2 text-xs">
            <span class="font-medium">输出</span>
            <span class="text-muted-foreground">
              {{ outputStats.chars.toLocaleString() }} 字符 · {{ outputStats.lines }} 行
            </span>
            <div class="flex-1" />
            <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-xs" :disabled="!output" @click="copyOutput">
              <Copy class="h-3.5 w-3.5" />
              复制
            </Button>
            <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-xs" :disabled="!output" @click="useOutput">
              <RotateCcw class="h-3.5 w-3.5" />
              用作输入
            </Button>
            <Button
              variant="ghost"
              size="sm"
              class="h-6 gap-1 px-2 text-xs"
              :disabled="!input && !output"
              @click="swapPanels"
            >
              <Sparkles class="h-3.5 w-3.5" />
              交换
            </Button>
          </div>
          <textarea
            v-model="output"
            class="min-h-0 flex-1 resize-none rounded border bg-background p-3 font-mono text-xs outline-none focus:ring-1 focus:ring-ring"
            :class="prefs.wordWrap ? 'whitespace-pre-wrap break-words' : 'whitespace-pre overflow-auto'"
            spellcheck="false"
            placeholder="结果会显示在这里"
          ></textarea>
        </section>
      </Pane>
    </Splitpanes>
  </div>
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
</style>
