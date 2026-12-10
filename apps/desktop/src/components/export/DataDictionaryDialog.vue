<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { BookOpen, Copy, Download, Loader2, Square } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useConnectionStore } from "@/stores/connectionStore";
import { useToast } from "@/composables/useToast";
import * as api from "@/lib/api";
import { copyToClipboard } from "@/lib/clipboard";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import {
  buildDataDictionaryXlsx,
  renderDataDictionaryMarkdown,
  suggestDataDictionaryFilename,
  type DataDictionaryDocument,
  type DataDictionaryFormat,
  type DataDictionaryTable,
} from "@/lib/dataDictionary";
import type { TableInfo } from "@/types/database";

const props = defineProps<{
  prefillConnectionId: string;
  prefillDatabase: string;
  prefillSchema?: string;
}>();

const open = defineModel<boolean>("open", { default: false });
const connectionStore = useConnectionStore();
const { toast } = useToast();

const format = ref<DataDictionaryFormat>("markdown");
const includeIndexes = ref(true);
const includeForeignKeys = ref(true);
const tableFilter = ref("");
const tables = ref<TableInfo[]>([]);
const selectedNames = ref<Set<string>>(new Set());
const loadingTables = ref(false);
const exporting = ref(false);
const cancelled = ref(false);
const doneCount = ref(0);
const totalCount = ref(0);
const error = ref("");

const connectionConfig = computed(() => connectionStore.getConfig(props.prefillConnectionId));
const scopeLabel = computed(() =>
  props.prefillSchema ? `${props.prefillDatabase} / ${props.prefillSchema}` : props.prefillDatabase,
);

const filteredTables = computed(() => {
  const keyword = tableFilter.value.trim().toLowerCase();
  if (!keyword) return tables.value;
  return tables.value.filter(
    (item) =>
      item.name.toLowerCase().includes(keyword) || (item.comment || "").toLowerCase().includes(keyword),
  );
});

const selectedTables = computed(() => tables.value.filter((item) => selectedNames.value.has(item.name)));

async function loadTables() {
  if (!props.prefillConnectionId || !props.prefillDatabase) return;
  loadingTables.value = true;
  error.value = "";
  try {
    await connectionStore.ensureConnected(props.prefillConnectionId);
    const list = await api.listTables(props.prefillConnectionId, props.prefillDatabase, props.prefillSchema || "");
    tables.value = list;
    selectedNames.value = new Set(list.map((item) => item.name));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    tables.value = [];
    selectedNames.value = new Set();
  } finally {
    loadingTables.value = false;
  }
}

function toggleTable(name: string) {
  const next = new Set(selectedNames.value);
  if (next.has(name)) next.delete(name);
  else next.add(name);
  selectedNames.value = next;
}

function selectVisible() {
  const next = new Set(selectedNames.value);
  for (const item of filteredTables.value) next.add(item.name);
  selectedNames.value = next;
}

function clearSelection() {
  selectedNames.value = new Set();
}

async function collectDictionaryDocument(): Promise<DataDictionaryDocument | null> {
  const targets = [...selectedTables.value];
  if (targets.length === 0) {
    error.value = "请至少选择一张表";
    return null;
  }
  exporting.value = true;
  cancelled.value = false;
  doneCount.value = 0;
  totalCount.value = targets.length;
  error.value = "";

  const collected: Array<DataDictionaryTable | null> = new Array(targets.length).fill(null);
  let cursor = 0;
  let firstError: string | null = null;

  const worker = async () => {
    while (!cancelled.value && !firstError) {
      const idx = cursor++;
      const table = targets[idx];
      if (!table) return;
      const schema = props.prefillSchema || "";
      try {
        const columns = await api.getColumns(props.prefillConnectionId, props.prefillDatabase, schema, table.name);
        const [indexes, foreignKeys] = await Promise.all([
          includeIndexes.value
            ? api.listIndexes(props.prefillConnectionId, props.prefillDatabase, schema, table.name).catch(() => [])
            : Promise.resolve([]),
          includeForeignKeys.value
            ? api
                .listForeignKeys(props.prefillConnectionId, props.prefillDatabase, schema, table.name)
                .catch(() => [])
            : Promise.resolve([]),
        ]);
        collected[idx] = {
          name: table.name,
          schema: schema || undefined,
          comment: table.comment ?? undefined,
          columns,
          indexes,
          foreignKeys,
        };
        doneCount.value += 1;
      } catch (err) {
        firstError = `读取表 ${table.name} 结构失败：${err instanceof Error ? err.message : String(err)}`;
        return;
      }
    }
  };

  try {
    await Promise.all(Array.from({ length: Math.min(4, targets.length) }, () => worker()));
    if (firstError) {
      error.value = firstError;
      return null;
    }
    if (cancelled.value) {
      toast("已取消数据字典导出", 2000);
      return null;
    }
    return {
      connectionName: connectionConfig.value?.name || props.prefillConnectionId,
      database: props.prefillDatabase,
      schema: props.prefillSchema || undefined,
      generatedAt: new Date().toLocaleString(),
      includeIndexes: includeIndexes.value,
      includeForeignKeys: includeForeignKeys.value,
      tables: collected.filter((item): item is DataDictionaryTable => item !== null),
    };
  } finally {
    exporting.value = false;
  }
}

async function saveFileBytes(filename: string, content: string | Uint8Array, isXlsx: boolean) {
  if (isTauriRuntime(globalThis)) {
    const [{ save }, { writeTextFile, writeFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await save({
      defaultPath: filename,
      filters: isXlsx
        ? [{ name: "Excel Workbook", extensions: ["xlsx"] }]
        : [{ name: "Markdown", extensions: ["md"] }],
    });
    if (!path) return false;
    if (typeof content === "string") {
      await writeTextFile(path, content);
    } else {
      await writeFile(path, content);
    }
    return true;
  }

  const blob =
    typeof content === "string"
      ? new Blob([content], { type: "text/markdown;charset=utf-8" })
      : new Blob([new Uint8Array(content)], {
          type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
  return true;
}

async function runExport() {
  const doc = await collectDictionaryDocument();
  if (!doc) return;
  try {
    const filename = suggestDataDictionaryFilename(props.prefillDatabase, props.prefillSchema, format.value);
    if (format.value === "xlsx") {
      const bytes = buildDataDictionaryXlsx(doc);
      const saved = await saveFileBytes(filename, bytes, true);
      if (saved) toast(`已导出 Excel 数据字典（${doc.tables.length} 张表）`, 3000);
    } else {
      const markdown = renderDataDictionaryMarkdown(doc);
      const saved = await saveFileBytes(filename, markdown, false);
      if (saved) toast(`已导出 Markdown 数据字典（${doc.tables.length} 张表）`, 3000);
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

async function copyMarkdown() {
  const doc = await collectDictionaryDocument();
  if (!doc) return;
  try {
    await copyToClipboard(renderDataDictionaryMarkdown(doc));
    toast(`已复制 Markdown 数据字典（${doc.tables.length} 张表）`, 2500);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

watch(
  open,
  (isOpen) => {
    if (isOpen) {
      tableFilter.value = "";
      void loadTables();
    } else {
      cancelled.value = true;
    }
  },
  { immediate: true },
);
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-[680px] flex max-h-[82vh] flex-col gap-3">
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2 text-sm">
          <BookOpen class="h-4 w-4 text-primary" />
          <span>导出数据字典</span>
          <Badge variant="outline" class="h-5 px-1.5 font-mono text-[11px]">{{ scopeLabel }}</Badge>
        </DialogTitle>
      </DialogHeader>

      <div class="flex flex-wrap items-center gap-3 text-xs">
        <div class="flex items-center gap-1.5">
          <span class="text-muted-foreground">格式</span>
          <select v-model="format" class="h-7 rounded border bg-background px-2 text-xs" :disabled="exporting">
            <option value="markdown">Markdown (.md)</option>
            <option value="xlsx">Excel (.xlsx 多 Sheet)</option>
          </select>
        </div>
        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input v-model="includeIndexes" type="checkbox" class="h-3.5 w-3.5 accent-primary" :disabled="exporting" />
          包含索引
        </label>
        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            v-model="includeForeignKeys"
            type="checkbox"
            class="h-3.5 w-3.5 accent-primary"
            :disabled="exporting"
          />
          包含外键
        </label>
      </div>

      <div class="flex items-center gap-2">
        <Input v-model="tableFilter" class="h-7 flex-1 text-xs" placeholder="筛选表名或注释" :disabled="exporting" />
        <Button variant="outline" size="sm" class="h-7 text-xs" :disabled="exporting" @click="selectVisible">
          全选可见
        </Button>
        <Button variant="outline" size="sm" class="h-7 text-xs" :disabled="exporting" @click="clearSelection">
          清空
        </Button>
        <span class="text-xs text-muted-foreground">已选 {{ selectedNames.size }} / {{ tables.length }}</span>
      </div>

      <div
        v-if="error"
        class="rounded border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
      >
        {{ error }}
      </div>

      <div v-if="exporting" class="flex items-center gap-2 rounded border bg-muted/40 px-3 py-2 text-xs">
        <Loader2 class="h-3.5 w-3.5 animate-spin text-primary" />
        <span class="flex-1">正在读取表结构：{{ doneCount }} / {{ totalCount }}</span>
        <Button variant="outline" size="sm" class="h-6 gap-1 px-2 text-[11px]" @click="cancelled = true">
          <Square class="h-3 w-3" />
          取消
        </Button>
      </div>

      <div class="min-h-0 flex-1 overflow-auto rounded border">
        <div v-if="loadingTables" class="flex items-center justify-center gap-2 py-10 text-xs text-muted-foreground">
          <Loader2 class="h-4 w-4 animate-spin" />
          正在加载表列表...
        </div>
        <div v-else-if="!filteredTables.length" class="py-10 text-center text-xs text-muted-foreground">
          暂无可导出的表
        </div>
        <div v-else class="divide-y">
          <label
            v-for="table in filteredTables"
            :key="table.name"
            class="flex cursor-pointer items-center gap-2 px-3 py-1.5 text-xs hover:bg-accent/40"
          >
            <input
              type="checkbox"
              class="h-3.5 w-3.5 accent-primary"
              :checked="selectedNames.has(table.name)"
              :disabled="exporting"
              @change="toggleTable(table.name)"
            />
            <span class="font-mono">{{ table.name }}</span>
            <span v-if="table.comment" class="min-w-0 flex-1 truncate text-muted-foreground">{{ table.comment }}</span>
          </label>
        </div>
      </div>

      <DialogFooter class="gap-2">
        <Button variant="outline" size="sm" :disabled="exporting" @click="open = false">关闭</Button>
        <Button
          v-if="format === 'markdown'"
          variant="outline"
          size="sm"
          class="gap-1.5"
          :disabled="exporting || loadingTables || selectedNames.size === 0"
          @click="copyMarkdown"
        >
          <Copy class="h-3.5 w-3.5" />
          复制 Markdown
        </Button>
        <Button
          size="sm"
          class="gap-1.5"
          :disabled="exporting || loadingTables || selectedNames.size === 0"
          @click="runExport"
        >
          <Loader2 v-if="exporting" class="h-3.5 w-3.5 animate-spin" />
          <Download v-else class="h-3.5 w-3.5" />
          导出 {{ format === "xlsx" ? "Excel" : "Markdown" }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
