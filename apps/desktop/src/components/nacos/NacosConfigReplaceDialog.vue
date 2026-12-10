<script setup lang="ts">
import { ref } from "vue";
import { Loader2, RotateCcw, Search } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import * as api from "@/lib/api";
import type { NacosConfigInfo } from "@/lib/api";
import { matchSnippet, replaceAllLiteral } from "@/lib/nacosContentTools";
import { nacosConfigPageHasMore } from "@/lib/nacosConfigPage";
import { normalizeNacosConfigType } from "@/lib/nacosConfigType";

const open = defineModel<boolean>("open", { required: true });

const props = defineProps<{
  connectionId: string;
  namespaceId: string | null;
  group?: string;
  dataId?: string;
  requestWrite: (actionLabel: string, run: () => void) => boolean;
}>();

const emit = defineEmits<{ applied: [] }>();

interface ReplaceHit extends NacosConfigInfo {
  before: string;
  after: string;
  count: number;
  snippet: string;
  selected: boolean;
}

interface ReplaceBatch {
  id: string;
  at: string;
  namespaceId: string | null;
  find: string;
  replace: string;
  items: Array<{ data_id: string; group: string; config_type: string; before: string }>;
}

const findText = ref("");
const replaceText = ref("");
const caseSensitive = ref(false);
const scanning = ref(false);
const publishing = ref(false);
const error = ref("");
const hits = ref<ReplaceHit[]>([]);
const batches = ref<ReplaceBatch[]>(loadBatches());

function storageKey() {
  return `dbx.nacos.replaceBatches.${props.connectionId}`;
}

function loadBatches(): ReplaceBatch[] {
  try {
    const parsed = JSON.parse(localStorage.getItem(storageKey()) || "[]");
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function saveBatches(next: ReplaceBatch[]) {
  const trimmed = next.slice(0, 5);
  localStorage.setItem(storageKey(), JSON.stringify(trimmed));
  batches.value = trimmed;
}

async function scan() {
  const find = findText.value;
  if (!find) {
    error.value = "先填写要查找的内容";
    return;
  }
  scanning.value = true;
  error.value = "";
  hits.value = [];
  try {
    const found: ReplaceHit[] = [];
    const pageSize = 100;
    for (let pageNo = 1; pageNo <= 20; pageNo += 1) {
      const page = await api.nacosListConfigs(props.connectionId, {
        namespace_id: props.namespaceId,
        data_id: props.dataId?.trim() || null,
        group: props.group?.trim() || null,
        content: find,
        page_no: pageNo,
        page_size: pageSize,
      });
      for (const config of page.configs) {
        const before =
          typeof config.content === "string"
            ? config.content
            : await api.nacosGetConfig(props.connectionId, props.namespaceId, config.data_id, config.group);
        const replaced = replaceAllLiteral(before, find, replaceText.value, caseSensitive.value);
        if (replaced.count < 1) continue;
        found.push({
          ...config,
          before,
          after: replaced.content,
          count: replaced.count,
          snippet: matchSnippet(before, find),
          selected: true,
        });
      }
      if (!nacosConfigPageHasMore(page)) break;
    }
    hits.value = found;
    if (!found.length) error.value = "没有配置包含这段内容";
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    scanning.value = false;
  }
}

async function publishSelected() {
  const selected = hits.value.filter((hit) => hit.selected);
  if (!selected.length) return;
  if (!props.requestWrite("nacosGlobalReplace", () => void publishSelected())) return;
  if (!window.confirm(`发布 ${selected.length} 条配置的替换结果？`)) return;
  publishing.value = true;
  error.value = "";
  const published: ReplaceBatch["items"] = [];
  try {
    for (const hit of selected) {
      await api.nacosPublishConfig(props.connectionId, {
        namespace_id: props.namespaceId,
        data_id: hit.data_id,
        group: hit.group,
        content: hit.after,
        config_type: normalizeNacosConfigType(hit.config_type, hit.data_id),
      });
      published.push({
        data_id: hit.data_id,
        group: hit.group,
        config_type: hit.config_type,
        before: hit.before,
      });
    }
    saveBatches([
      {
        id: `${Date.now()}`,
        at: new Date().toLocaleString(),
        namespaceId: props.namespaceId,
        find: findText.value,
        replace: replaceText.value,
        items: published,
      },
      ...loadBatches(),
    ]);
    hits.value = hits.value.filter((hit) => !hit.selected);
    emit("applied");
  } catch (err) {
    error.value = `已发布 ${published.length}/${selected.length}。${err instanceof Error ? err.message : String(err)}`;
  } finally {
    publishing.value = false;
  }
}

async function rollback(batch: ReplaceBatch) {
  if (!props.requestWrite("nacosGlobalReplaceRollback", () => void rollback(batch))) return;
  if (!window.confirm(`回滚 ${batch.at} 的 ${batch.items.length} 条配置？`)) return;
  publishing.value = true;
  error.value = "";
  try {
    for (const item of batch.items) {
      await api.nacosPublishConfig(props.connectionId, {
        namespace_id: batch.namespaceId,
        data_id: item.data_id,
        group: item.group,
        content: item.before,
        config_type: normalizeNacosConfigType(item.config_type, item.data_id),
      });
    }
    saveBatches(loadBatches().filter((item) => item.id !== batch.id));
    emit("applied");
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    publishing.value = false;
  }
}
</script>

<template>
  <div v-if="open" class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-6">
    <div class="flex max-h-full w-full max-w-3xl flex-col overflow-hidden rounded-md border bg-background shadow-lg">
      <div class="flex h-10 shrink-0 items-center gap-2 border-b px-3">
        <span class="text-sm font-medium">全局替换</span>
        <div class="flex-1" />
        <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="open = false">关闭</Button>
      </div>
      <div class="grid shrink-0 gap-2 border-b p-3">
        <Input v-model="findText" class="h-8 text-xs" placeholder="查找" />
        <Input v-model="replaceText" class="h-8 text-xs" placeholder="替换为" />
        <div class="flex items-center gap-2">
          <label class="inline-flex items-center gap-1.5 text-[11px] text-muted-foreground">
            <input v-model="caseSensitive" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
            区分大小写
          </label>
          <div class="flex-1" />
          <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="scanning" @click="scan">
            <Loader2 v-if="scanning" class="h-3.5 w-3.5 animate-spin" />
            <Search v-else class="h-3.5 w-3.5" />
            预览差异
          </Button>
          <Button size="sm" class="h-7" :disabled="publishing || !hits.some((hit) => hit.selected)" @click="publishSelected">
            发布选中
          </Button>
        </div>
        <p class="text-[11px] text-muted-foreground">范围是当前命名空间。Data ID 和 Group 沿用左侧筛选。发布前可取消单条。</p>
      </div>
      <p v-if="error" class="shrink-0 px-3 py-2 text-xs text-destructive">{{ error }}</p>
      <div class="min-h-0 flex-1 overflow-auto">
        <label v-for="hit in hits" :key="`${hit.group}:${hit.data_id}`" class="flex gap-2 border-b px-3 py-2 text-xs">
          <input v-model="hit.selected" type="checkbox" class="mt-0.5 h-3.5 w-3.5 accent-primary" />
          <span class="min-w-0 flex-1">
            <span class="font-medium">{{ hit.data_id }}</span>
            <span class="ml-2 text-muted-foreground">{{ hit.group }}</span>
            <Badge variant="outline" class="ml-2 h-4 px-1 text-[10px]">{{ hit.count }} 处</Badge>
            <span class="mt-1 block truncate font-mono text-[11px] text-muted-foreground">{{ hit.snippet }}</span>
          </span>
        </label>
        <div v-if="batches.length" class="border-t px-3 py-2">
          <div class="mb-1 text-[11px] font-medium text-muted-foreground">可回滚的批次</div>
          <div v-for="batch in batches" :key="batch.id" class="flex items-center gap-2 py-1 text-xs">
            <span class="min-w-0 flex-1 truncate">{{ batch.at }} · {{ batch.find }} → {{ batch.replace || "(空)" }} · {{ batch.items.length }} 条</span>
            <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-[11px]" :disabled="publishing" @click="rollback(batch)">
              <RotateCcw class="h-3 w-3" />
              回滚
            </Button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
