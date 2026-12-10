<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Activity, Copy, Loader2, RefreshCw } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import * as api from "@/lib/api";
import type { MongoCollectionStats } from "@/lib/tauri";
import { useQueryStore } from "@/stores/queryStore";
import { useConnectionStore } from "@/stores/connectionStore";
import { connectionOpsLinkLabel } from "@/lib/connectionPresentation";
import { copyToClipboard } from "@/lib/clipboard";
import { useToast } from "@/composables/useToast";

const props = defineProps<{
  connectionId: string;
  database: string;
}>();

const queryStore = useQueryStore();
const connectionStore = useConnectionStore();
const { toast } = useToast();
const loading = ref(false);
const error = ref("");
const rows = ref<MongoCollectionStats[]>([]);
const nameFilter = ref("");
const sortBy = ref<"size" | "count" | "indexes" | "name">("size");
const selectedName = ref("");

const connectionLinkLabel = computed(() =>
  connectionOpsLinkLabel(connectionStore.getConfig(props.connectionId), props.connectionId),
);

const filteredRows = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  const list = rows.value.filter((row) => !name || row.name.toLowerCase().includes(name));
  const sorted = [...list];
  sorted.sort((left, right) => {
    if (sortBy.value === "name") return left.name.localeCompare(right.name);
    if (sortBy.value === "count")
      return (right.count ?? -1) - (left.count ?? -1) || left.name.localeCompare(right.name);
    if (sortBy.value === "indexes") {
      return (right.nindexes ?? -1) - (left.nindexes ?? -1) || left.name.localeCompare(right.name);
    }
    return (right.size ?? -1) - (left.size ?? -1) || left.name.localeCompare(right.name);
  });
  return sorted;
});

const selectedRow = computed(
  () => filteredRows.value.find((row) => row.name === selectedName.value) || filteredRows.value[0] || null,
);

const summary = computed(() => {
  const total = rows.value.length;
  const docs = rows.value.reduce((sum, row) => sum + (row.count ?? 0), 0);
  const size = rows.value.reduce((sum, row) => sum + (row.size ?? 0), 0);
  const failed = rows.value.filter((row) => !!row.error).length;
  return { total, docs, size, failed };
});

async function refresh() {
  loading.value = true;
  error.value = "";
  try {
    rows.value = await api.mongoListCollectionStats(props.connectionId, props.database);
    if (selectedName.value && !rows.value.some((row) => row.name === selectedName.value)) {
      selectedName.value = rows.value[0]?.name || "";
    } else if (!selectedName.value && rows.value[0]) {
      selectedName.value = rows.value[0].name;
    }
  } catch (err) {
    rows.value = [];
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}

function formatBytes(value: number | null | undefined) {
  if (value == null || !Number.isFinite(value)) return "-";
  if (value < 1024) return `${value} B`;
  if (value < 1024 ** 2) return `${(value / 1024).toFixed(1)} KB`;
  if (value < 1024 ** 3) return `${(value / 1024 ** 2).toFixed(1)} MB`;
  return `${(value / 1024 ** 3).toFixed(2)} GB`;
}

function buildMarkdown(): string {
  const lines = [
    "# Mongo Collection 统计",
    "",
    `连接: ${connectionLinkLabel.value}`,
    `数据库: ${props.database}`,
    `汇总: 集合 ${summary.value.total} · 文档 ${summary.value.docs} · 数据大小 ${formatBytes(summary.value.size)} · 失败 ${summary.value.failed}`,
    "",
    "| Collection | Count | Size | Storage | Index Size | Indexes | Error |",
    "| --- | ---: | ---: | ---: | ---: | ---: | --- |",
  ];
  for (const row of filteredRows.value) {
    lines.push(
      `| ${row.name} | ${row.count ?? "-"} | ${row.size ?? "-"} | ${row.storage_size ?? "-"} | ${row.total_index_size ?? "-"} | ${row.nindexes ?? "-"} | ${row.error || "-"} |`,
    );
  }
  if (selectedRow.value) {
    lines.push("", `## Indexes of ${selectedRow.value.name}`, "");
    lines.push("| Name | Keys | Unique |", "| --- | --- | --- |");
    for (const index of selectedRow.value.indexes || []) {
      lines.push(
        `| ${index.name} | ${JSON.stringify(index.keys)} | ${index.unique == null ? "-" : String(index.unique)} |`,
      );
    }
  }
  return lines.join("\n");
}

async function copyMarkdown() {
  await copyToClipboard(buildMarkdown());
  toast("已复制 Mongo Collection 统计 Markdown", 2000);
}

function openCollection(name: string) {
  const tabId = queryStore.createTab(props.connectionId, props.database, `${props.database}.${name}`, "mongo");
  queryStore.updateSql(tabId, name);
}

onMounted(() => {
  void refresh();
});

watch(
  () => [props.connectionId, props.database] as const,
  () => {
    void refresh();
  },
);
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3">
      <div class="flex min-w-0 items-center gap-2">
        <span class="inline-flex h-6 w-6 items-center justify-center rounded border bg-muted/40">
          <Activity class="h-3.5 w-3.5" />
        </span>
        <div class="min-w-0">
          <div class="truncate text-sm font-medium">Mongo Collection 统计</div>
          <div class="truncate text-[11px] text-muted-foreground">
            {{ props.database }} · 集合 {{ summary.total }} · 文档 {{ summary.docs }} · 数据
            {{ formatBytes(summary.size) }}
            <span v-if="summary.failed"> · 失败 {{ summary.failed }}</span>
          </div>
        </div>
      </div>
      <div class="ml-auto flex flex-wrap items-center gap-2">
        <Input v-model="nameFilter" class="h-7 w-40 text-xs" placeholder="按集合名筛选" />
        <Select v-model="sortBy">
          <SelectTrigger class="h-7 w-32 text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="size">按数据大小</SelectItem>
            <SelectItem value="count">按文档数</SelectItem>
            <SelectItem value="indexes">按索引数</SelectItem>
            <SelectItem value="name">按名称</SelectItem>
          </SelectContent>
        </Select>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5 px-2 text-xs"
          :disabled="filteredRows.length === 0"
          @click="copyMarkdown"
        >
          <Copy class="h-3.5 w-3.5" />
          复制 Markdown
        </Button>
        <Button variant="outline" size="sm" class="h-7 gap-1.5 px-2 text-xs" :disabled="loading" @click="refresh">
          <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
          <RefreshCw v-else class="h-3.5 w-3.5" />
          刷新
        </Button>
      </div>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="grid min-h-0 flex-1 grid-cols-[minmax(0,1.4fr)_minmax(16rem,0.8fr)]">
      <div class="min-h-0 overflow-auto border-r">
        <table class="w-full min-w-[720px] border-collapse text-xs">
          <thead class="sticky top-0 z-10 bg-muted/80 backdrop-blur">
            <tr class="border-b text-left text-muted-foreground">
              <th class="px-3 py-2 font-medium">Collection</th>
              <th class="px-3 py-2 font-medium">Count</th>
              <th class="px-3 py-2 font-medium">Size</th>
              <th class="px-3 py-2 font-medium">Storage</th>
              <th class="px-3 py-2 font-medium">Index Size</th>
              <th class="px-3 py-2 font-medium">Indexes</th>
              <th class="px-3 py-2 font-medium">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="!loading && filteredRows.length === 0">
              <td colspan="7" class="px-3 py-8 text-center text-muted-foreground">没有匹配的集合</td>
            </tr>
            <tr
              v-for="row in filteredRows"
              :key="row.name"
              class="cursor-pointer border-b hover:bg-muted/30"
              :class="selectedRow?.name === row.name ? 'bg-muted/40' : ''"
              @click="selectedName = row.name"
            >
              <td class="px-3 py-2 font-mono">
                {{ row.name }}
                <div v-if="row.error" class="text-[10px] text-destructive">{{ row.error }}</div>
              </td>
              <td class="px-3 py-2 font-mono">{{ row.count ?? "-" }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.size) }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.storage_size) }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.total_index_size) }}</td>
              <td class="px-3 py-2 font-mono">{{ row.nindexes ?? "-" }}</td>
              <td class="px-3 py-2">
                <Button variant="ghost" size="sm" class="h-6 px-2 text-xs" @click.stop="openCollection(row.name)">
                  打开文档
                </Button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="min-h-0 overflow-auto p-3 text-xs">
        <div class="mb-2 text-sm font-medium">索引列表</div>
        <div v-if="!selectedRow" class="text-muted-foreground">选择左侧集合查看索引</div>
        <div v-else class="space-y-2">
          <div class="font-mono text-muted-foreground">{{ selectedRow.name }}</div>
          <div v-if="(selectedRow.indexes || []).length === 0" class="text-muted-foreground">无索引信息</div>
          <div
            v-for="index in selectedRow.indexes || []"
            :key="index.name"
            class="rounded border px-2 py-1.5 font-mono"
          >
            <div class="font-medium">{{ index.name }}</div>
            <div class="text-muted-foreground">{{ JSON.stringify(index.keys) }}</div>
            <div v-if="index.unique != null" class="text-[11px]">unique={{ index.unique }}</div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
