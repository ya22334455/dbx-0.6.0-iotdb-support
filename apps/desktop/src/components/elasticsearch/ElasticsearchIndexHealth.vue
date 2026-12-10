<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Activity, Copy, Loader2, RefreshCw } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import * as api from "@/lib/api";
import type {
  ElasticsearchAllocationOverview,
  ElasticsearchClusterHealth,
  ElasticsearchIlmPolicy,
  ElasticsearchIndexHealth,
  ElasticsearchIndexMapping,
  ElasticsearchIndexTemplateInfo,
  ElasticsearchShardInfo,
} from "@/lib/tauri";
import { useQueryStore } from "@/stores/queryStore";
import { useConnectionStore } from "@/stores/connectionStore";
import { connectionOpsLinkLabel } from "@/lib/connectionPresentation";
import { copyToClipboard } from "@/lib/clipboard";
import { useToast } from "@/composables/useToast";

const props = defineProps<{
  connectionId: string;
}>();

const queryStore = useQueryStore();
const connectionStore = useConnectionStore();
const { toast } = useToast();
const connectionLinkLabel = computed(() =>
  connectionOpsLinkLabel(connectionStore.getConfig(props.connectionId), props.connectionId),
);
const loading = ref(false);
const error = ref("");
const viewMode = ref<"indices" | "shards" | "allocation" | "ilm" | "templates" | "mapping">("indices");
const cluster = ref<ElasticsearchClusterHealth | null>(null);
const rows = ref<ElasticsearchIndexHealth[]>([]);
const shards = ref<ElasticsearchShardInfo[]>([]);
const allocation = ref<ElasticsearchAllocationOverview | null>(null);
const allocationError = ref("");
const allocationLoading = ref(false);
const ilmPolicies = ref<ElasticsearchIlmPolicy[]>([]);
const ilmError = ref("");
const ilmLoading = ref(false);
const selectedIlm = ref("");
const templates = ref<ElasticsearchIndexTemplateInfo[]>([]);
const templatesError = ref("");
const templatesLoading = ref(false);
const selectedTemplate = ref("");
const mappingIndex = ref("");
const mapping = ref<ElasticsearchIndexMapping | null>(null);
const mappingError = ref("");
const mappingLoading = ref(false);
const nameFilter = ref("");
const healthFilter = ref("all");
const shardStateFilter = ref("all");
const lastRefreshedAt = ref<number | null>(null);

const filteredRows = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  return rows.value.filter((row) => {
    if (healthFilter.value !== "all" && row.health.toLowerCase() !== healthFilter.value) return false;
    if (name && !row.index.toLowerCase().includes(name)) return false;
    return true;
  });
});

const filteredShards = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  return shards.value.filter((row) => {
    if (shardStateFilter.value !== "all" && row.state.toUpperCase() !== shardStateFilter.value) return false;
    if (name && !row.index.toLowerCase().includes(name) && !(row.node || "").toLowerCase().includes(name)) {
      return false;
    }
    return true;
  });
});

const filteredAllocationNodes = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  const nodes = allocation.value?.nodes ?? [];
  if (!name) return nodes;
  return nodes.filter(
    (row) =>
      row.node.toLowerCase().includes(name) ||
      (row.host || "").toLowerCase().includes(name) ||
      (row.ip || "").toLowerCase().includes(name),
  );
});

const filteredIlm = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  if (!name) return ilmPolicies.value;
  return ilmPolicies.value.filter((row) => row.name.toLowerCase().includes(name));
});

const filteredTemplates = computed(() => {
  const name = nameFilter.value.trim().toLowerCase();
  if (!name) return templates.value;
  return templates.value.filter(
    (row) => row.name.toLowerCase().includes(name) || row.index_patterns.some((p) => p.toLowerCase().includes(name)),
  );
});

const selectedIlmPolicy = computed(() => ilmPolicies.value.find((p) => p.name === selectedIlm.value) || null);
const selectedTemplateInfo = computed(() => templates.value.find((t) => t.name === selectedTemplate.value) || null);

const summary = computed(() => {
  const total = rows.value.length;
  const red = rows.value.filter((row) => row.health.toLowerCase() === "red").length;
  const yellow = rows.value.filter((row) => row.health.toLowerCase() === "yellow").length;
  const green = rows.value.filter((row) => row.health.toLowerCase() === "green").length;
  const unassigned = rows.value.reduce((sum, row) => sum + (row.unassigned_shards ?? 0), 0);
  const unassignedShards = shards.value.filter((row) => row.state.toUpperCase() === "UNASSIGNED").length;
  return { total, red, yellow, green, unassigned, unassignedShards };
});

async function refresh() {
  loading.value = true;
  error.value = "";
  try {
    const [clusterHealth, indexHealth, shardRows] = await Promise.all([
      api.elasticsearchClusterHealth(props.connectionId),
      api.elasticsearchListIndexHealth(props.connectionId),
      api.elasticsearchListShards(props.connectionId),
    ]);
    cluster.value = clusterHealth;
    rows.value = indexHealth;
    shards.value = shardRows;
    lastRefreshedAt.value = Date.now();
  } catch (err) {
    cluster.value = null;
    rows.value = [];
    shards.value = [];
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
  // secondary panels: independent errors, no fake empty success
  if (viewMode.value === "allocation") void loadAllocation();
  if (viewMode.value === "ilm") void loadIlm();
  if (viewMode.value === "templates") void loadTemplates();
  if (viewMode.value === "mapping" && mappingIndex.value.trim()) void loadMapping();
}

async function loadAllocation() {
  allocationLoading.value = true;
  allocationError.value = "";
  try {
    allocation.value = await api.elasticsearchListAllocationOverview(props.connectionId);
  } catch (err) {
    allocation.value = null;
    allocationError.value = err instanceof Error ? err.message : String(err);
  } finally {
    allocationLoading.value = false;
  }
}

async function loadIlm() {
  ilmLoading.value = true;
  ilmError.value = "";
  try {
    ilmPolicies.value = await api.elasticsearchListIlmPolicies(props.connectionId);
    if (!selectedIlm.value && ilmPolicies.value[0]) selectedIlm.value = ilmPolicies.value[0].name;
  } catch (err) {
    ilmPolicies.value = [];
    selectedIlm.value = "";
    ilmError.value = err instanceof Error ? err.message : String(err);
  } finally {
    ilmLoading.value = false;
  }
}

async function loadTemplates() {
  templatesLoading.value = true;
  templatesError.value = "";
  try {
    templates.value = await api.elasticsearchListIndexTemplates(props.connectionId);
    if (!selectedTemplate.value && templates.value[0]) selectedTemplate.value = templates.value[0].name;
  } catch (err) {
    templates.value = [];
    selectedTemplate.value = "";
    templatesError.value = err instanceof Error ? err.message : String(err);
  } finally {
    templatesLoading.value = false;
  }
}

async function loadMapping() {
  const index = mappingIndex.value.trim();
  if (!index) {
    mappingError.value = "请输入索引名";
    mapping.value = null;
    return;
  }
  mappingLoading.value = true;
  mappingError.value = "";
  try {
    mapping.value = await api.elasticsearchGetIndexMapping(props.connectionId, index);
  } catch (err) {
    mapping.value = null;
    mappingError.value = err instanceof Error ? err.message : String(err);
  } finally {
    mappingLoading.value = false;
  }
}

function switchView(mode: typeof viewMode.value) {
  viewMode.value = mode;
  if (mode === "allocation" && !allocationLoading.value && allocation.value == null) void loadAllocation();
  if (mode === "ilm" && !ilmLoading.value && ilmPolicies.value.length === 0) void loadIlm();
  if (mode === "templates" && !templatesLoading.value && templates.value.length === 0) void loadTemplates();
}

function healthBadgeClass(health: string) {
  switch (health.toLowerCase()) {
    case "green":
      return "border-emerald-500/40 text-emerald-600";
    case "yellow":
      return "border-amber-500/40 text-amber-600";
    case "red":
      return "border-destructive/40 text-destructive";
    default:
      return "";
  }
}

function shardStateClass(state: string) {
  switch (state.toUpperCase()) {
    case "STARTED":
      return "border-emerald-500/40 text-emerald-600";
    case "RELOCATING":
    case "INITIALIZING":
      return "border-amber-500/40 text-amber-600";
    case "UNASSIGNED":
      return "border-destructive/40 text-destructive";
    default:
      return "";
  }
}

function formatBytes(value: string | null) {
  if (!value) return "-";
  const n = Number(value);
  if (!Number.isFinite(n)) return value;
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

function formatPercent(value: number | null | undefined) {
  if (value == null || !Number.isFinite(value)) return "-";
  return `${value.toFixed(1)}%`;
}

function buildHealthMarkdown(): string {
  const lines = ["# ES 集群 / 索引健康", "", `连接: ${connectionLinkLabel.value}`];
  if (cluster.value) {
    lines.push(
      `集群: ${cluster.value.cluster_name} | ${cluster.value.status}`,
      `节点: ${cluster.value.number_of_nodes} (data ${cluster.value.number_of_data_nodes})`,
      `分片: active ${cluster.value.active_shards} / primary ${cluster.value.active_primary_shards} / unassigned ${cluster.value.unassigned_shards} / relocating ${cluster.value.relocating_shards} / initializing ${cluster.value.initializing_shards}`,
      `可用分片比例: ${formatPercent(cluster.value.active_shards_percent_as_number)}`,
      "",
    );
  }
  lines.push(
    `索引汇总: 共 ${summary.value.total} | 红 ${summary.value.red} | 黄 ${summary.value.yellow} | 绿 ${summary.value.green} | 未分配 ${summary.value.unassigned}`,
    "",
    "| 索引 | Health | Status | Docs | Store | Pri | Rep | Unassigned |",
    "| --- | --- | --- | ---: | --- | ---: | ---: | ---: |",
  );
  for (const row of filteredRows.value) {
    lines.push(
      `| ${row.index} | ${row.health || "-"} | ${row.status || "-"} | ${row.docs_count ?? "-"} | ${row.store_size || "-"} | ${row.pri ?? "-"} | ${row.rep ?? "-"} | ${row.unassigned_shards ?? "-"} |`,
    );
  }
  lines.push(
    "",
    "| Index | Shard | P/R | State | Docs | Store | Node | Unassigned Reason |",
    "| --- | ---: | --- | --- | ---: | --- | --- | --- |",
  );
  for (const row of filteredShards.value) {
    lines.push(
      `| ${row.index} | ${row.shard || "-"} | ${row.prirep || "-"} | ${row.state || "-"} | ${row.docs ?? "-"} | ${row.store || "-"} | ${row.node || "-"} | ${row.unassigned_reason || "-"} |`,
    );
  }
  return lines.join("\n");
}

async function copyMarkdown() {
  await copyToClipboard(buildHealthMarkdown());
  toast("已复制 ES 集群健康 Markdown", 2000);
}

function openMappingForIndex(indexName: string) {
  mappingIndex.value = indexName;
  viewMode.value = "mapping";
  void loadMapping();
}

function openIndex(indexName: string) {
  const tabId = queryStore.createTab(props.connectionId, "default", `default.${indexName}`, "mongo");
  queryStore.updateSql(tabId, indexName);
}

onMounted(() => {
  void refresh();
});

watch(
  () => props.connectionId,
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
          <div class="truncate text-sm font-medium">ES 集群健康</div>
          <div class="truncate text-[11px] text-muted-foreground">
            <template v-if="cluster">
              {{ cluster.cluster_name }} | {{ cluster.status }} | 节点 {{ cluster.number_of_nodes }} | 未分配
              {{ cluster.unassigned_shards }} | 可用 {{ formatPercent(cluster.active_shards_percent_as_number) }}
            </template>
            <template v-else>
              索引 {{ summary.total }} | 红 {{ summary.red }} | 黄 {{ summary.yellow }} | 绿 {{ summary.green }} |
              未分配
              {{ summary.unassigned }}
            </template>
          </div>
        </div>
      </div>
      <div class="ml-auto flex flex-wrap items-center gap-2">
        <div class="inline-flex max-w-full flex-wrap rounded-md border p-0.5">
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'indices' ? 'default' : 'ghost'"
            @click="switchView('indices')"
            >索引</Button
          >
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'shards' ? 'default' : 'ghost'"
            @click="switchView('shards')"
            >分片</Button
          >
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'allocation' ? 'default' : 'ghost'"
            @click="switchView('allocation')"
            >磁盘/分配</Button
          >
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'ilm' ? 'default' : 'ghost'"
            @click="switchView('ilm')"
            >ILM</Button
          >
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'templates' ? 'default' : 'ghost'"
            @click="switchView('templates')"
            >模板</Button
          >
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="viewMode === 'mapping' ? 'default' : 'ghost'"
            @click="switchView('mapping')"
            >Mapping</Button
          >
        </div>
        <Input v-model="nameFilter" class="h-7 w-40 text-xs" placeholder="按索引/节点筛选" />
        <Select v-if="viewMode === 'indices'" v-model="healthFilter">
          <SelectTrigger class="h-7 w-28 text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">全部健康</SelectItem>
            <SelectItem value="red">Red</SelectItem>
            <SelectItem value="yellow">Yellow</SelectItem>
            <SelectItem value="green">Green</SelectItem>
          </SelectContent>
        </Select>
        <Select v-if="viewMode === 'shards'" v-model="shardStateFilter">
          <SelectTrigger class="h-7 w-32 text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">全部分片</SelectItem>
            <SelectItem value="UNASSIGNED">Unassigned</SelectItem>
            <SelectItem value="INITIALIZING">Initializing</SelectItem>
            <SelectItem value="RELOCATING">Relocating</SelectItem>
            <SelectItem value="STARTED">Started</SelectItem>
          </SelectContent>
        </Select>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5 px-2 text-xs"
          :disabled="rows.length === 0 && shards.length === 0"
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
      v-if="cluster"
      class="shrink-0 border-b px-3 py-2 grid grid-cols-2 gap-2 text-[11px] sm:grid-cols-4 lg:grid-cols-8"
    >
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Status</div>
        <Badge variant="outline" class="mt-1 h-5 px-1.5 capitalize" :class="healthBadgeClass(cluster.status)">
          {{ cluster.status }}
        </Badge>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Nodes</div>
        <div class="mt-1 font-mono">{{ cluster.number_of_nodes }} / data {{ cluster.number_of_data_nodes }}</div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Active Shards</div>
        <div class="mt-1 font-mono">{{ cluster.active_shards }}</div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Primary</div>
        <div class="mt-1 font-mono">{{ cluster.active_primary_shards }}</div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Unassigned</div>
        <div class="mt-1 font-mono" :class="cluster.unassigned_shards > 0 ? 'text-destructive' : ''">
          {{ cluster.unassigned_shards }}
        </div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Relocating</div>
        <div class="mt-1 font-mono">{{ cluster.relocating_shards }}</div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Initializing</div>
        <div class="mt-1 font-mono">{{ cluster.initializing_shards }}</div>
      </div>
      <div class="rounded border bg-muted/20 px-2 py-1.5">
        <div class="text-muted-foreground">Active %</div>
        <div class="mt-1 font-mono">{{ formatPercent(cluster.active_shards_percent_as_number) }}</div>
      </div>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div v-if="viewMode === 'indices' || viewMode === 'shards'" class="min-h-0 flex-1 overflow-auto">
      <table v-if="viewMode === 'indices'" class="w-full min-w-[760px] border-collapse text-xs">
        <thead class="sticky top-0 z-10 bg-muted/80 backdrop-blur">
          <tr class="border-b text-left text-muted-foreground">
            <th class="px-3 py-2 font-medium">Index</th>
            <th class="px-3 py-2 font-medium">Health</th>
            <th class="px-3 py-2 font-medium">Status</th>
            <th class="px-3 py-2 font-medium">Docs</th>
            <th class="px-3 py-2 font-medium">Store</th>
            <th class="px-3 py-2 font-medium">Pri</th>
            <th class="px-3 py-2 font-medium">Rep</th>
            <th class="px-3 py-2 font-medium">Unassigned</th>
            <th class="px-3 py-2 font-medium">操作</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="!loading && filteredRows.length === 0">
            <td colspan="9" class="px-3 py-8 text-center text-muted-foreground">没有匹配的索引</td>
          </tr>
          <tr v-for="row in filteredRows" :key="row.index" class="border-b hover:bg-muted/30">
            <td class="px-3 py-2 font-mono">{{ row.index }}</td>
            <td class="px-3 py-2">
              <Badge variant="outline" class="h-5 px-1.5 capitalize" :class="healthBadgeClass(row.health)">
                {{ row.health || "-" }}
              </Badge>
            </td>
            <td class="px-3 py-2">{{ row.status || "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ row.docs_count ?? "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ formatBytes(row.store_size) }}</td>
            <td class="px-3 py-2 font-mono">{{ row.pri ?? "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ row.rep ?? "-" }}</td>
            <td class="px-3 py-2 font-mono" :class="(row.unassigned_shards ?? 0) > 0 ? 'text-destructive' : ''">
              {{ row.unassigned_shards ?? "-" }}
            </td>
            <td class="px-3 py-2">
              <Button variant="ghost" size="sm" class="h-6 px-2 text-xs" @click="openIndex(row.index)">打开文档</Button>
              <Button variant="ghost" size="sm" class="h-6 px-2 text-xs" @click="openMappingForIndex(row.index)"
                >Mapping</Button
              >
            </td>
          </tr>
        </tbody>
      </table>

      <table v-else-if="viewMode === 'shards'" class="w-full min-w-[900px] border-collapse text-xs">
        <thead class="sticky top-0 z-10 bg-muted/80 backdrop-blur">
          <tr class="border-b text-left text-muted-foreground">
            <th class="px-3 py-2 font-medium">Index</th>
            <th class="px-3 py-2 font-medium">Shard</th>
            <th class="px-3 py-2 font-medium">P/R</th>
            <th class="px-3 py-2 font-medium">State</th>
            <th class="px-3 py-2 font-medium">Docs</th>
            <th class="px-3 py-2 font-medium">Store</th>
            <th class="px-3 py-2 font-medium">IP</th>
            <th class="px-3 py-2 font-medium">Node</th>
            <th class="px-3 py-2 font-medium">Unassigned Reason</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="!loading && filteredShards.length === 0">
            <td colspan="9" class="px-3 py-8 text-center text-muted-foreground">没有匹配的分片</td>
          </tr>
          <tr
            v-for="row in filteredShards"
            :key="`${row.index}:${row.shard}:${row.prirep}:${row.node || ''}`"
            class="border-b hover:bg-muted/30"
          >
            <td class="px-3 py-2 font-mono">{{ row.index }}</td>
            <td class="px-3 py-2 font-mono">{{ row.shard || "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ row.prirep || "-" }}</td>
            <td class="px-3 py-2">
              <Badge variant="outline" class="h-5 px-1.5 uppercase" :class="shardStateClass(row.state)">
                {{ row.state || "-" }}
              </Badge>
            </td>
            <td class="px-3 py-2 font-mono">{{ row.docs ?? "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ formatBytes(row.store) }}</td>
            <td class="px-3 py-2 font-mono">{{ row.ip || "-" }}</td>
            <td class="px-3 py-2 font-mono">{{ row.node || "-" }}</td>
            <td class="px-3 py-2 font-mono text-destructive">{{ row.unassigned_reason || "-" }}</td>
          </tr>
        </tbody>
      </table>
    </div>

    <div v-else-if="viewMode === 'allocation'" class="min-h-0 flex-1 overflow-auto p-3 space-y-3">
      <div v-if="allocationError" class="text-xs text-destructive whitespace-pre-wrap">{{ allocationError }}</div>
      <div class="flex items-center gap-2">
        <Button size="sm" class="h-7 text-xs" :disabled="allocationLoading" @click="loadAllocation">
          <Loader2 v-if="allocationLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
          读取磁盘/分配
        </Button>
        <span class="text-[11px] text-muted-foreground">_cat/allocation + disk watermark 相关 cluster settings</span>
      </div>
      <div v-if="allocation" class="rounded border">
        <div class="border-b px-2 py-1 text-xs font-medium">水位 / 分配设置</div>
        <div class="grid grid-cols-1 md:grid-cols-2 gap-1 p-2 text-[11px] font-mono">
          <div v-for="item in allocation.settings" :key="item.key" class="rounded border bg-muted/20 px-2 py-1">
            <div class="text-muted-foreground">
              {{ item.key }} <span class="text-[10px]">({{ item.source }})</span>
            </div>
            <div class="font-semibold">{{ item.value }}</div>
          </div>
          <div v-if="allocation.settings.length === 0" class="text-muted-foreground px-1 py-2">未读到相关设置键</div>
        </div>
      </div>
      <div class="overflow-auto rounded border">
        <table class="w-full text-left text-xs">
          <thead class="sticky top-0 bg-muted/60">
            <tr class="border-b">
              <th class="px-3 py-2 font-medium">Node</th>
              <th class="px-3 py-2 font-medium">Shards</th>
              <th class="px-3 py-2 font-medium">Disk%</th>
              <th class="px-3 py-2 font-medium">Used</th>
              <th class="px-3 py-2 font-medium">Avail</th>
              <th class="px-3 py-2 font-medium">Total</th>
              <th class="px-3 py-2 font-medium">Indices</th>
              <th class="px-3 py-2 font-medium">Host</th>
              <th class="px-3 py-2 font-medium">IP</th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="!allocationLoading && filteredAllocationNodes.length === 0">
              <td colspan="9" class="px-3 py-8 text-center text-muted-foreground">
                {{ allocation ? "没有匹配节点" : "点击读取" }}
              </td>
            </tr>
            <tr v-for="row in filteredAllocationNodes" :key="row.node" class="border-b hover:bg-muted/30">
              <td class="px-3 py-2 font-mono">{{ row.node }}</td>
              <td class="px-3 py-2 font-mono">{{ row.shards ?? "-" }}</td>
              <td class="px-3 py-2 font-mono">{{ row.disk_percent || "-" }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.disk_used) }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.disk_avail) }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.disk_total) }}</td>
              <td class="px-3 py-2 font-mono">{{ formatBytes(row.disk_indices) }}</td>
              <td class="px-3 py-2 font-mono">{{ row.host || "-" }}</td>
              <td class="px-3 py-2 font-mono">{{ row.ip || "-" }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div
      v-else-if="viewMode === 'ilm'"
      class="min-h-0 flex-1 overflow-hidden p-3 grid grid-cols-1 md:grid-cols-2 gap-3"
    >
      <div class="min-h-0 flex flex-col rounded border">
        <div class="flex items-center gap-2 border-b px-2 py-1">
          <div class="text-xs font-medium">ILM 策略</div>
          <Button size="sm" class="ml-auto h-7 text-xs" :disabled="ilmLoading" @click="loadIlm">
            <Loader2 v-if="ilmLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            读取
          </Button>
        </div>
        <div v-if="ilmError" class="px-2 py-1 text-xs text-destructive whitespace-pre-wrap">{{ ilmError }}</div>
        <div class="min-h-0 flex-1 overflow-auto text-xs">
          <button
            v-for="policy in filteredIlm"
            :key="policy.name"
            class="w-full border-b px-2 py-1.5 text-left hover:bg-muted/40"
            :class="selectedIlm === policy.name ? 'bg-muted/50' : ''"
            @click="selectedIlm = policy.name"
          >
            <div class="font-mono font-medium">{{ policy.name }}</div>
            <div class="text-[11px] text-muted-foreground">
              phases: {{ policy.phases.join(", ") || "-" }}
              <span v-if="policy.version != null"> · v{{ policy.version }}</span>
            </div>
          </button>
          <div v-if="!ilmLoading && filteredIlm.length === 0" class="p-6 text-center text-muted-foreground">
            {{ ilmError ? "" : "无策略或未读取" }}
          </div>
        </div>
      </div>
      <div class="min-h-0 flex flex-col rounded border">
        <div class="border-b px-2 py-1 text-xs font-medium">策略 JSON（只读）</div>
        <pre class="min-h-0 flex-1 overflow-auto p-2 text-[11px] font-mono whitespace-pre-wrap">{{
          selectedIlmPolicy?.policy_json || ""
        }}</pre>
      </div>
    </div>

    <div
      v-else-if="viewMode === 'templates'"
      class="min-h-0 flex-1 overflow-hidden p-3 grid grid-cols-1 md:grid-cols-2 gap-3"
    >
      <div class="min-h-0 flex flex-col rounded border">
        <div class="flex items-center gap-2 border-b px-2 py-1">
          <div class="text-xs font-medium">Index Templates</div>
          <Button size="sm" class="ml-auto h-7 text-xs" :disabled="templatesLoading" @click="loadTemplates">
            <Loader2 v-if="templatesLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            读取
          </Button>
        </div>
        <div v-if="templatesError" class="px-2 py-1 text-xs text-destructive whitespace-pre-wrap">
          {{ templatesError }}
        </div>
        <div class="min-h-0 flex-1 overflow-auto text-xs">
          <button
            v-for="tpl in filteredTemplates"
            :key="(tpl.legacy ? 'legacy:' : '') + tpl.name"
            class="w-full border-b px-2 py-1.5 text-left hover:bg-muted/40"
            :class="selectedTemplate === tpl.name ? 'bg-muted/50' : ''"
            @click="selectedTemplate = tpl.name"
          >
            <div class="font-mono font-medium">
              {{ tpl.name }}
              <Badge v-if="tpl.legacy" variant="outline" class="ml-1 h-4 px-1 text-[10px]">legacy</Badge>
              <Badge v-if="tpl.data_stream" variant="outline" class="ml-1 h-4 px-1 text-[10px]">data_stream</Badge>
            </div>
            <div class="text-[11px] text-muted-foreground truncate">
              patterns: {{ tpl.index_patterns.join(", ") || "-" }}
              <span v-if="tpl.priority != null"> · priority {{ tpl.priority }}</span>
            </div>
          </button>
          <div v-if="!templatesLoading && filteredTemplates.length === 0" class="p-6 text-center text-muted-foreground">
            {{ templatesError ? "" : "无模板或未读取" }}
          </div>
        </div>
      </div>
      <div class="min-h-0 flex flex-col rounded border">
        <div class="border-b px-2 py-1 text-xs font-medium">模板 JSON（只读）</div>
        <pre class="min-h-0 flex-1 overflow-auto p-2 text-[11px] font-mono whitespace-pre-wrap">{{
          selectedTemplateInfo?.template_json || ""
        }}</pre>
      </div>
    </div>

    <div v-else-if="viewMode === 'mapping'" class="min-h-0 flex-1 overflow-hidden p-3 space-y-2 flex flex-col">
      <div class="flex flex-wrap items-center gap-2">
        <Input v-model="mappingIndex" class="h-8 w-64 text-xs" placeholder="索引名，如 logs-2026.01" />
        <Button size="sm" class="h-8 text-xs" :disabled="mappingLoading" @click="loadMapping">
          <Loader2 v-if="mappingLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
          读取 Mapping
        </Button>
        <span class="text-[11px] text-muted-foreground">GET /{index}/_mapping · 只读</span>
      </div>
      <div v-if="mappingError" class="text-xs text-destructive whitespace-pre-wrap">{{ mappingError }}</div>
      <pre class="min-h-0 flex-1 overflow-auto rounded border p-2 text-[11px] font-mono whitespace-pre-wrap">{{
        mapping?.mapping_json || ""
      }}</pre>
    </div>
  </div>
</template>
