<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import { FileText, Folder, Loader2, LocateFixed, Search, X } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import * as api from "@/lib/api";
import type { SftpEntry, SftpSearchKind, SftpSearchResult } from "@/lib/api";

const props = defineProps<{
  connectionId: string;
  rootPath: string;
}>();

const emit = defineEmits<{
  locate: [entry: SftpEntry];
}>();

const open = defineModel<boolean>("open", { default: false });
const query = ref("");
const kind = ref<SftpSearchKind>("all");
const extension = ref("");
const maxDepth = ref("5");
const maxResults = ref("200");
const result = ref<SftpSearchResult | null>(null);
const error = ref("");
const searching = ref(false);
const cancelling = ref(false);
const activeSearchId = ref<string | null>(null);

function parseInteger(value: string, label: string, min: number, max: number) {
  const parsed = Number(value.trim());
  if (!Number.isInteger(parsed) || parsed < min || parsed > max) {
    throw new Error(`${label}必须是 ${min} 到 ${max} 之间的整数`);
  }
  return parsed;
}

function formatSize(size?: number | null) {
  if (size == null) return "";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

async function runSearch() {
  if (searching.value) return;
  error.value = "";
  result.value = null;
  const searchId = crypto.randomUUID();
  let started = false;

  try {
    const trimmedQuery = query.value.trim();
    if (!trimmedQuery) throw new Error("请输入文件名关键字");
    activeSearchId.value = searchId;
    searching.value = true;
    started = true;
    const searchResult = await api.sftpSearch(props.connectionId, searchId, {
      path: props.rootPath,
      query: trimmedQuery,
      max_depth: parseInteger(maxDepth.value, "搜索深度", 0, 20),
      max_results: parseInteger(maxResults.value, "最大结果数", 1, 1000),
      kind: kind.value,
      extension: extension.value.trim() || null,
    });
    if (activeSearchId.value === searchId) result.value = searchResult;
  } catch (searchError) {
    if (!started || activeSearchId.value === searchId) {
      error.value = searchError instanceof Error ? searchError.message : String(searchError);
    }
  } finally {
    if (activeSearchId.value === searchId) {
      activeSearchId.value = null;
      searching.value = false;
      cancelling.value = false;
    }
  }
}

async function cancelSearch() {
  const searchId = activeSearchId.value;
  if (!searchId || cancelling.value) return;
  cancelling.value = true;
  try {
    await api.sftpCancelSearch(searchId);
  } catch (cancelError) {
    error.value = cancelError instanceof Error ? cancelError.message : String(cancelError);
    cancelling.value = false;
  }
}

function locate(entry: SftpEntry) {
  emit("locate", entry);
  open.value = false;
}

function cancelAndDiscard() {
  const searchId = activeSearchId.value;
  activeSearchId.value = null;
  searching.value = false;
  cancelling.value = false;
  if (searchId) void api.sftpCancelSearch(searchId);
}

watch(open, (isOpen) => {
  if (isOpen) {
    result.value = null;
    error.value = "";
  } else {
    cancelAndDiscard();
  }
});

watch(kind, (value) => {
  if (value === "directory") extension.value = "";
});

onBeforeUnmount(cancelAndDiscard);
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="flex max-h-[82vh] flex-col overflow-hidden sm:max-w-4xl">
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2"><Search class="size-4" />SFTP 文件搜索</DialogTitle>
      </DialogHeader>

      <div class="flex min-h-0 flex-1 flex-col gap-3">
        <div class="truncate rounded border bg-muted/30 px-3 py-2 font-mono text-xs" :title="rootPath">
          {{ rootPath }}
        </div>

        <div class="grid grid-cols-1 gap-2 md:grid-cols-[minmax(220px,1fr)_120px_120px_100px_110px_auto]">
          <Input
            v-model="query"
            class="h-8"
            placeholder="文件名关键字"
            :disabled="searching"
            @keydown.enter.prevent="runSearch"
          />
          <Select v-model="kind" :disabled="searching">
            <SelectTrigger class="h-8"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="all">全部类型</SelectItem>
              <SelectItem value="file">文件</SelectItem>
              <SelectItem value="directory">目录</SelectItem>
            </SelectContent>
          </Select>
          <Input
            v-model="extension"
            class="h-8"
            placeholder="后缀，如 log"
            :disabled="searching || kind === 'directory'"
            @keydown.enter.prevent="runSearch"
          />
          <Input
            v-model="maxDepth"
            class="h-8"
            type="number"
            min="0"
            max="20"
            title="搜索深度"
            placeholder="深度"
            :disabled="searching"
          />
          <Input
            v-model="maxResults"
            class="h-8"
            type="number"
            min="1"
            max="1000"
            title="最大结果数"
            placeholder="结果上限"
            :disabled="searching"
          />
          <Button v-if="!searching" class="h-8 gap-1.5" :disabled="!query.trim()" @click="runSearch">
            <Search class="size-3.5" />搜索
          </Button>
          <Button v-else variant="destructive" class="h-8 gap-1.5" :disabled="cancelling" @click="cancelSearch">
            <Loader2 v-if="cancelling" class="size-3.5 animate-spin" />
            <X v-else class="size-3.5" />
            {{ cancelling ? "停止中" : "停止" }}
          </Button>
        </div>

        <div v-if="error" class="border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive">
          {{ error }}
        </div>

        <div class="flex min-h-0 flex-1 flex-col overflow-hidden border">
          <div class="flex h-9 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs">
            <span v-if="result">
              找到 {{ result.entries.length }} 项 · 扫描 {{ result.scanned_directories }} 个目录
            </span>
            <span v-else-if="searching" class="inline-flex items-center gap-1.5 text-muted-foreground">
              <Loader2 class="size-3.5 animate-spin" />正在搜索
            </span>
            <span v-else class="text-muted-foreground">搜索结果</span>
            <span v-if="result?.limit_reached" class="text-amber-700">已达到结果上限</span>
            <span v-else-if="result?.cancelled" class="text-amber-700">搜索已停止</span>
          </div>

          <div class="min-h-0 flex-1 overflow-auto">
            <button
              v-for="entry in result?.entries || []"
              :key="entry.path"
              type="button"
              class="grid w-full grid-cols-[20px_minmax(0,1fr)_90px_32px] items-center gap-2 border-b px-3 py-2 text-left text-xs hover:bg-muted/50"
              @click="locate(entry)"
            >
              <Folder v-if="entry.kind === 'directory'" class="size-4 text-blue-500" />
              <FileText v-else class="size-4 text-muted-foreground" />
              <span class="min-w-0">
                <span class="block truncate font-medium">{{ entry.name }}</span>
                <span class="block truncate font-mono text-[11px] text-muted-foreground">{{ entry.path }}</span>
              </span>
              <span class="text-right tabular-nums text-muted-foreground">{{ formatSize(entry.size) }}</span>
              <LocateFixed class="size-3.5 text-muted-foreground" />
            </button>

            <div
              v-if="result && result.entries.length === 0"
              class="flex h-32 items-center justify-center text-sm text-muted-foreground"
            >
              没有匹配项
            </div>
          </div>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
