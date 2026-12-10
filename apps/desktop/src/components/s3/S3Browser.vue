<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  Copy,
  Folder,
  File,
  Loader2,
  RefreshCw,
  Trash2,
  Upload,
  Link2,
  ChevronRight,
  Home,
  Download,
  Star,
  FolderPlus,
} from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import * as api from "@/lib/api";
import type { S3BucketInfo, S3ObjectContent, S3ObjectEntry } from "@/lib/tauri";
import { copyToClipboard } from "@/lib/clipboard";
import { useToast } from "@/composables/useToast";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useFavoriteStore } from "@/stores/favoriteStore";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { formatJobDuration } from "@/lib/jobProgress";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { useExportTracker } from "@/composables/useExportTracker";

const props = defineProps<{
  connectionId: string;
}>();

const { toast } = useToast();
const { attachTask, updateTask } = useExportTracker();
const favoriteStore = useFavoriteStore();
const { unlockOpen, unlockDetails, ensureOpsWriteAllowed, confirmProductionUnlock } = useProductionOpsWriteGate();

const loadingBuckets = ref(false);
const loadingObjects = ref(false);
const loadingObject = ref(false);
const error = ref("");
const buckets = ref<S3BucketInfo[]>([]);
const selectedBucket = ref("");
const prefix = ref("");
const entries = ref<S3ObjectEntry[]>([]);
const selectedKey = ref("");
const objectDetail = ref<S3ObjectContent | null>(null);
const presignUrl = ref("");
const presignExpiresSecs = ref("3600");
const nameFilter = ref("");
const uploadKey = ref("");
const uploadText = ref("");
const createPrefixName = ref("");
const downloading = ref(false);
const downloadBytes = ref(0);
const downloadTotal = ref<number | null>(null);
const downloadStartedAt = ref(0);
const downloadNowMs = ref(Date.now());
const uploading = ref(false);
let downloadTicker: number | undefined;

const downloadElapsedLabel = computed(() => {
  if (!downloading.value || !downloadStartedAt.value) return "";
  return formatJobDuration(downloadNowMs.value - downloadStartedAt.value);
});

const crumbs = computed(() => {
  const parts = prefix.value.split("/").filter(Boolean);
  const items: { label: string; prefix: string }[] = [{ label: selectedBucket.value || "Buckets", prefix: "" }];
  let acc = "";
  for (const part of parts) {
    acc = acc ? `${acc}${part}/` : `${part}/`;
    items.push({ label: part, prefix: acc });
  }
  return items;
});

const filteredEntries = computed(() => {
  const q = nameFilter.value.trim().toLowerCase();
  if (!q) return entries.value;
  return entries.value.filter((entry) => entry.name.toLowerCase().includes(q) || entry.key.toLowerCase().includes(q));
});

const selectedEntry = computed(() => entries.value.find((entry) => entry.key === selectedKey.value) || null);

function formatBytes(size: number | null | undefined) {
  if (size == null) return "-";
  if (size < 1024) return `${size} B`;
  if (size < 1024 ** 2) return `${(size / 1024).toFixed(1)} KB`;
  if (size < 1024 ** 3) return `${(size / 1024 ** 2).toFixed(1)} MB`;
  return `${(size / 1024 ** 3).toFixed(2)} GB`;
}

function resourcePath(bucket: string, key?: string) {
  if (!key) return bucket;
  return `${bucket}/${key}`;
}

function isBucketFavorite(bucket: string) {
  return favoriteStore.isResourceFavorite("s3-path", props.connectionId, resourcePath(bucket));
}

function isSelectedFavorite() {
  if (!selectedBucket.value) return false;
  if (selectedKey.value && !selectedEntry.value?.is_prefix) {
    return favoriteStore.isResourceFavorite(
      "s3-path",
      props.connectionId,
      resourcePath(selectedBucket.value, selectedKey.value),
    );
  }
  if (prefix.value) {
    return favoriteStore.isResourceFavorite(
      "s3-path",
      props.connectionId,
      resourcePath(selectedBucket.value, prefix.value),
    );
  }
  return isBucketFavorite(selectedBucket.value);
}

function toggleSelectedFavorite() {
  if (!selectedBucket.value) return;
  let value = resourcePath(selectedBucket.value);
  if (selectedKey.value && !selectedEntry.value?.is_prefix) {
    value = resourcePath(selectedBucket.value, selectedKey.value);
  } else if (prefix.value) {
    value = resourcePath(selectedBucket.value, prefix.value);
  }
  const added = favoriteStore.toggleResource({
    kind: "s3-path",
    connectionId: props.connectionId,
    value,
  });
  toast(added ? "已加入收藏夹" : "已从收藏夹移除", 2000);
}

async function downloadSelected() {
  if (!selectedBucket.value || !selectedKey.value || selectedEntry.value?.is_prefix) return;
  if (!isTauriRuntime()) {
    toast("浏览器端请使用预签名 URL 下载", 3000);
    return;
  }
  const fileName = selectedKey.value.split("/").filter(Boolean).pop() || "object.bin";
  const transferId = crypto.randomUUID();
  let unlisten: (() => void) | undefined;
  try {
    downloading.value = true;
    downloadBytes.value = 0;
    downloadTotal.value = selectedEntry.value?.size ?? null;
    downloadStartedAt.value = Date.now();
    downloadNowMs.value = Date.now();
    downloadTicker = window.setInterval(() => {
      downloadNowMs.value = Date.now();
    }, 250);
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({ defaultPath: fileName });
    if (!path) return;
    attachTask({
      exportId: transferId,
      tableName: selectedKey.value,
      format: "",
      filePath: path,
      rowsExported: 0,
      totalRows: null,
      bytesRead: 0,
      bytesTotal: downloadTotal.value,
      elapsedMs: 0,
      status: "Running",
      kind: "job",
      notifyOnComplete: true,
    });
    unlisten = await api.listenS3TransferProgress((progress) => {
      if (progress.transfer_id !== transferId) return;
      downloadBytes.value = progress.bytes_transferred;
      downloadTotal.value = progress.total_bytes ?? downloadTotal.value;
      updateTask(transferId, {
        bytesRead: progress.bytes_transferred,
        bytesTotal: progress.total_bytes ?? downloadTotal.value,
        elapsedMs: Date.now() - downloadStartedAt.value,
        status: progress.status === "done" ? "Done" : progress.status === "error" ? "Error" : "Running",
        errorMessage: progress.error ?? null,
      });
    });
    const result = await api.s3DownloadObject(props.connectionId, {
      bucket: selectedBucket.value,
      key: selectedKey.value,
      path,
      transfer_id: transferId,
    });
    downloadBytes.value = result.bytes;
    downloadTotal.value = result.bytes;
    updateTask(transferId, {
      bytesRead: result.bytes,
      bytesTotal: result.bytes,
      elapsedMs: Date.now() - downloadStartedAt.value,
      status: "Done",
    });
    toast(`已下载 ${formatBytes(result.bytes)}`, 2500);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    updateTask(transferId, {
      status: "Error",
      errorMessage: error.value,
      elapsedMs: Date.now() - downloadStartedAt.value,
    });
  } finally {
    downloading.value = false;
    downloadStartedAt.value = 0;
    if (downloadTicker) {
      window.clearInterval(downloadTicker);
      downloadTicker = undefined;
    }
    unlisten?.();
  }
}

async function createPrefix() {
  if (!selectedBucket.value) return;
  const name = createPrefixName.value.trim().replace(/^\/+|\/+$/g, "");
  if (!name) {
    toast("请填写前缀名称", 2000);
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "S3 Create Prefix",
      onUnlocked: () => {
        void createPrefix();
      },
    })
  ) {
    return;
  }
  const fullPrefix = `${prefix.value || ""}${name}/`;
  try {
    await api.s3CreatePrefix(props.connectionId, {
      bucket: selectedBucket.value,
      prefix: fullPrefix,
    });
    createPrefixName.value = "";
    toast("前缀已创建", 2000);
    await refreshObjects();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

async function refreshBuckets() {
  loadingBuckets.value = true;
  error.value = "";
  try {
    buckets.value = await api.s3ListBuckets(props.connectionId);
    if (selectedBucket.value && !buckets.value.some((bucket) => bucket.name === selectedBucket.value)) {
      selectedBucket.value = "";
      entries.value = [];
      prefix.value = "";
      selectedKey.value = "";
      objectDetail.value = null;
    }
    if (!selectedBucket.value && buckets.value.length === 1) {
      selectedBucket.value = buckets.value[0].name;
      await refreshObjects();
    }
  } catch (err) {
    buckets.value = [];
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingBuckets.value = false;
  }
}

async function refreshObjects() {
  if (!selectedBucket.value) {
    entries.value = [];
    return;
  }
  loadingObjects.value = true;
  error.value = "";
  try {
    const result = await api.s3ListObjects(props.connectionId, {
      bucket: selectedBucket.value,
      prefix: prefix.value || null,
      delimiter: "/",
      max_keys: 1000,
    });
    entries.value = result.entries;
    if (selectedKey.value && !entries.value.some((entry) => entry.key === selectedKey.value)) {
      selectedKey.value = "";
      objectDetail.value = null;
      presignUrl.value = "";
    }
  } catch (err) {
    entries.value = [];
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingObjects.value = false;
  }
}

async function selectBucket(name: string) {
  selectedBucket.value = name;
  prefix.value = "";
  selectedKey.value = "";
  objectDetail.value = null;
  presignUrl.value = "";
  await refreshObjects();
}

async function openEntry(entry: S3ObjectEntry) {
  if (entry.is_prefix) {
    prefix.value = entry.key.endsWith("/") ? entry.key : `${entry.key}/`;
    selectedKey.value = "";
    objectDetail.value = null;
    presignUrl.value = "";
    await refreshObjects();
    return;
  }
  selectedKey.value = entry.key;
  loadingObject.value = true;
  objectDetail.value = null;
  presignUrl.value = "";
  error.value = "";
  try {
    objectDetail.value = await api.s3GetObject(props.connectionId, {
      bucket: selectedBucket.value,
      key: entry.key,
      max_bytes: 512 * 1024,
    });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingObject.value = false;
  }
}

async function goPrefix(nextPrefix: string) {
  prefix.value = nextPrefix;
  selectedKey.value = "";
  objectDetail.value = null;
  presignUrl.value = "";
  await refreshObjects();
}

async function copyPresign() {
  if (!selectedBucket.value || !selectedKey.value) return;
  const expires = Number(presignExpiresSecs.value);
  if (!Number.isFinite(expires) || expires <= 0) {
    toast("请填写有效的过期秒数", 2000);
    return;
  }
  try {
    const result = await api.s3PresignGet(props.connectionId, {
      bucket: selectedBucket.value,
      key: selectedKey.value,
      expires_secs: Math.trunc(expires),
    });
    presignUrl.value = result.url;
    await copyToClipboard(result.url);
    toast("已复制预签名 URL", 2000);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

async function deleteSelected() {
  if (!selectedBucket.value || !selectedKey.value || selectedEntry.value?.is_prefix) return;
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "S3 Delete Object",
      onUnlocked: () => {
        void deleteSelected();
      },
    })
  ) {
    return;
  }
  try {
    await api.s3DeleteObject(props.connectionId, {
      bucket: selectedBucket.value,
      key: selectedKey.value,
    });
    toast("对象已删除", 2000);
    selectedKey.value = "";
    objectDetail.value = null;
    await refreshObjects();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

function utf8ToBase64(text: string) {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary);
}

function base64ToUtf8Preview(content: S3ObjectContent | null) {
  if (!content) return "";
  try {
    const binary = atob(content.content_base64);
    const bytes = Uint8Array.from(binary, (ch) => ch.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: false }).decode(bytes);
  } catch {
    return "(无法按 UTF-8 预览，请下载/查看 base64 元数据)";
  }
}

async function uploadTextObject() {
  const key = uploadKey.value.trim();
  if (!selectedBucket.value || !key) {
    toast("请填写 bucket 与 object key", 2000);
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "S3 Put Object",
      onUnlocked: () => {
        void uploadTextObject();
      },
    })
  ) {
    return;
  }
  try {
    uploading.value = true;
    const payload = utf8ToBase64(uploadText.value);
    const bytes = Math.round((payload.length * 3) / 4);
    downloadBytes.value = 0;
    downloadTotal.value = bytes;
    await api.s3PutObject(props.connectionId, {
      bucket: selectedBucket.value,
      key,
      content_base64: payload,
      content_type: "text/plain; charset=utf-8",
    });
    downloadBytes.value = bytes;
    toast("对象已上传", 2000);
    if (key.includes("/")) {
      const parent = key.slice(0, key.lastIndexOf("/") + 1);
      prefix.value = parent;
    }
    await refreshObjects();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    uploading.value = false;
  }
}

onMounted(() => {
  void refreshBuckets();
});

watch(
  () => props.connectionId,
  () => {
    selectedBucket.value = "";
    prefix.value = "";
    entries.value = [];
    selectedKey.value = "";
    objectDetail.value = null;
    void refreshBuckets();
  },
);
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3">
      <div class="min-w-0 flex-1 truncate text-sm font-medium">S3 对象存储</div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingBuckets" @click="refreshBuckets">
        <Loader2 v-if="loadingBuckets" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        刷新 Buckets
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="!selectedBucket || loadingObjects"
        @click="refreshObjects"
      >
        <Loader2 v-if="loadingObjects" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        刷新对象
      </Button>
    </div>
    <JobProgressPanel
      v-if="downloading || uploading"
      class="border-b px-3 py-2"
      compact
      :rows-done="0"
      hide-rows
      :bytes-read="downloadBytes"
      :bytes-total="downloadTotal"
      status="Running"
      :running-label="downloading ? '正在下载…' : '正在上传…'"
    />

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="min-h-0 flex-1 grid grid-cols-12">
      <div class="col-span-3 min-h-0 border-r flex flex-col">
        <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">Buckets</div>
        <div class="min-h-0 flex-1 overflow-auto">
          <button
            v-for="bucket in buckets"
            :key="bucket.name"
            type="button"
            class="flex w-full items-center gap-2 border-b px-3 py-2 text-left text-xs hover:bg-muted/40"
            :class="selectedBucket === bucket.name ? 'bg-muted/50' : ''"
            @click="selectBucket(bucket.name)"
          >
            <Folder class="h-3.5 w-3.5 shrink-0" />
            <span class="min-w-0 truncate font-mono">{{ bucket.name }}</span>
          </button>
          <div
            v-if="!loadingBuckets && buckets.length === 0"
            class="px-3 py-6 text-center text-xs text-muted-foreground"
          >
            无 Bucket
          </div>
        </div>
      </div>

      <div class="col-span-5 min-h-0 border-r flex flex-col">
        <div class="h-8 shrink-0 border-b px-2 flex items-center gap-1 overflow-auto text-[11px]">
          <button
            type="button"
            class="inline-flex items-center gap-1 hover:text-foreground text-muted-foreground"
            @click="goPrefix('')"
          >
            <Home class="h-3 w-3" />
          </button>
          <template v-for="(crumb, index) in crumbs" :key="crumb.prefix + crumb.label">
            <ChevronRight v-if="index > 0" class="h-3 w-3 text-muted-foreground" />
            <button
              type="button"
              class="font-mono hover:text-foreground"
              :class="index === crumbs.length - 1 ? 'text-foreground' : 'text-muted-foreground'"
              @click="index === 0 ? selectBucket(selectedBucket) : goPrefix(crumb.prefix)"
            >
              {{ crumb.label || "-" }}
            </button>
          </template>
        </div>
        <div class="shrink-0 border-b px-2 py-1.5">
          <Input v-model="nameFilter" class="h-7 text-xs" placeholder="筛选名称" />
        </div>
        <div class="min-h-0 flex-1 overflow-auto">
          <button
            v-for="entry in filteredEntries"
            :key="entry.key"
            type="button"
            class="flex w-full items-center gap-2 border-b px-3 py-2 text-left text-xs hover:bg-muted/40"
            :class="selectedKey === entry.key ? 'bg-muted/50' : ''"
            @click="openEntry(entry)"
            @dblclick="openEntry(entry)"
          >
            <Folder v-if="entry.is_prefix" class="h-3.5 w-3.5 shrink-0" />
            <File v-else class="h-3.5 w-3.5 shrink-0" />
            <span class="min-w-0 flex-1 truncate font-mono">{{ entry.name }}</span>
            <span class="shrink-0 text-muted-foreground">{{ entry.is_prefix ? "" : formatBytes(entry.size) }}</span>
          </button>
          <div
            v-if="selectedBucket && !loadingObjects && filteredEntries.length === 0"
            class="px-3 py-6 text-center text-xs text-muted-foreground"
          >
            当前前缀下没有对象
          </div>
          <div v-if="!selectedBucket" class="px-3 py-6 text-center text-xs text-muted-foreground">请选择 Bucket</div>
        </div>
      </div>

      <div class="col-span-4 min-h-0 flex flex-col">
        <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center justify-between">
          <span>详情</span>
          <div class="flex items-center gap-1">
            <Button
              variant="ghost"
              size="sm"
              class="h-6 px-1.5"
              :disabled="!selectedBucket"
              :title="isSelectedFavorite() ? '取消收藏' : '收藏当前位置'"
              @click="toggleSelectedFavorite"
            >
              <Star class="h-3.5 w-3.5" :class="isSelectedFavorite() ? 'fill-current text-amber-500' : ''" />
            </Button>
            <Button
              variant="ghost"
              size="sm"
              class="h-6 px-1.5"
              :disabled="!selectedKey || !!selectedEntry?.is_prefix || downloading"
              title="下载到本地"
              @click="downloadSelected"
            >
              <Download class="h-3.5 w-3.5" />
              <span v-if="downloadElapsedLabel" class="ml-1 text-[10px] tabular-nums">
                {{ downloadElapsedLabel }}
                <template v-if="selectedEntry?.size"> · {{ formatBytes(selectedEntry.size) }}</template>
              </span>
            </Button>
            <Button
              variant="ghost"
              size="sm"
              class="h-6 px-1.5"
              :disabled="!selectedKey || !!selectedEntry?.is_prefix"
              title="复制预签名 URL"
              @click="copyPresign"
            >
              <Link2 class="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="ghost"
              size="sm"
              class="h-6 px-1.5 text-destructive"
              :disabled="!selectedKey || !!selectedEntry?.is_prefix"
              title="删除对象"
              @click="deleteSelected"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </Button>
          </div>
        </div>
        <div class="min-h-0 flex-1 overflow-auto p-3 space-y-3 text-xs">
          <div v-if="loadingObject" class="text-muted-foreground inline-flex items-center gap-2">
            <Loader2 class="h-3.5 w-3.5 animate-spin" /> 加载对象...
          </div>
          <template v-else-if="objectDetail">
            <div class="space-y-1">
              <div class="text-muted-foreground">Key</div>
              <div class="font-mono break-all">{{ objectDetail.key }}</div>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div>
                <div class="text-muted-foreground">Size</div>
                <div class="font-mono">{{ formatBytes(objectDetail.bytes) }}</div>
              </div>
              <div>
                <div class="text-muted-foreground">Type</div>
                <div class="font-mono break-all">{{ objectDetail.content_type || "-" }}</div>
              </div>
              <div>
                <div class="text-muted-foreground">ETag</div>
                <div class="font-mono break-all">{{ objectDetail.etag || "-" }}</div>
              </div>
              <div>
                <div class="text-muted-foreground">Modified</div>
                <div class="font-mono break-all">{{ objectDetail.last_modified || "-" }}</div>
              </div>
            </div>
            <Badge v-if="objectDetail.truncated" variant="outline" class="h-5">预览已截断</Badge>
            <div>
              <div class="mb-1 text-muted-foreground">预览</div>
              <pre
                class="max-h-48 overflow-auto rounded border bg-muted/20 p-2 font-mono text-[11px] whitespace-pre-wrap break-all"
                >{{ base64ToUtf8Preview(objectDetail) }}</pre
              >
            </div>
            <div class="flex items-end gap-2">
              <div class="flex-1">
                <div class="mb-1 text-muted-foreground">预签名过期(秒)</div>
                <Input v-model="presignExpiresSecs" class="h-7" />
              </div>
              <Button size="sm" class="h-7 gap-1" @click="copyPresign">
                <Copy class="h-3.5 w-3.5" />
                预签名
              </Button>
            </div>
            <div v-if="presignUrl" class="font-mono break-all text-[11px] text-muted-foreground">{{ presignUrl }}</div>
          </template>
          <div v-else class="text-muted-foreground">选择对象查看详情</div>

          <div class="border-t pt-3 space-y-2">
            <div class="font-medium inline-flex items-center gap-1">
              <FolderPlus class="h-3.5 w-3.5" />
              创建前缀
            </div>
            <div class="flex items-center gap-2">
              <Input v-model="createPrefixName" class="h-7 font-mono" placeholder="folder-name" />
              <Button
                size="sm"
                class="h-7"
                :disabled="!selectedBucket || !createPrefixName.trim()"
                @click="createPrefix"
              >
                创建
              </Button>
            </div>
          </div>

          <div class="border-t pt-3 space-y-2">
            <div class="font-medium inline-flex items-center gap-1">
              <Upload class="h-3.5 w-3.5" />
              上传文本对象
            </div>
            <Input
              v-model="uploadKey"
              class="h-7 font-mono"
              :placeholder="prefix ? prefix + 'example.txt' : 'path/example.txt'"
            />
            <textarea
              v-model="uploadText"
              class="min-h-20 w-full resize-y rounded-md border border-input bg-background px-2 py-1.5 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring"
              placeholder="对象内容"
            />
            <Button size="sm" class="h-7" :disabled="!selectedBucket || !uploadKey.trim()" @click="uploadTextObject">
              上传
            </Button>
          </div>
        </div>
      </div>
    </div>

    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
  </div>
</template>
