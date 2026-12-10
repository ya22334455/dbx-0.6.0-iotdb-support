<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Activity, ArrowRight, Download, FileText, Folder, Loader2, RefreshCw, Trash2, Upload } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import * as api from "@/lib/api";
import type { FtpEntry } from "@/lib/api";
import { useToast } from "@/composables/useToast";
import { useOperationHistoryStore } from "@/stores/operationHistoryStore";
import { useExportTracker } from "@/composables/useExportTracker";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { matchesNameFilter } from "@/lib/listNameFilter";

const props = defineProps<{
  connectionId: string;
}>();

const { t } = useI18n();
const { toast } = useToast();
const { attachTask, updateTask } = useExportTracker();
const operationHistoryStore = useOperationHistoryStore();

type OperationHistoryEntry = {
  id: string;
  name: string;
  target: string;
  durationMs: number;
  status: "success" | "error";
  error?: string;
  atMs: number;
};

const currentPath = ref("/");
const nameFilter = ref("");
const pathInput = ref("/");
const entries = ref<FtpEntry[]>([]);
const selected = ref<FtpEntry | null>(null);
const previewText = ref("");
const previewMessage = ref("");
const error = ref("");
const loading = ref(false);
const previewing = ref(false);
const writing = ref(false);
const transferBytes = ref(0);
const transferTotal = ref<number | null>(null);
const transferLabel = ref("");
const newFolderName = ref("");
const renameName = ref("");
const uploadInput = ref<HTMLInputElement | null>(null);
const operationName = ref("");
const operationElapsedMs = ref<number | null>(null);
const operationRunning = ref(false);
const diagnosingReuse = ref(false);
const reuseDiagnosticText = ref("");
const operationHistory = ref<OperationHistoryEntry[]>([]);
let operationStartedAt = 0;
let operationTimer: number | undefined;
let operationToken = 0;

const sortedEntries = computed(() =>
  [...entries.value].sort((a, b) => {
    if (a.kind !== b.kind) {
      if (a.kind === "directory") return -1;
      if (b.kind === "directory") return 1;
    }
    return a.name.localeCompare(b.name);
  }),
);

const visibleEntries = computed(() =>
  sortedEntries.value.filter((entry) => matchesNameFilter(entry.name, nameFilter.value)),
);

watch(currentPath, () => {
  nameFilter.value = "";
});

const operationStatusText = computed(() => {
  if (!operationName.value || operationElapsedMs.value == null) return "";
  return t(operationRunning.value ? "ftpBrowser.operationRunning" : "ftpBrowser.operationDone", {
    name: operationName.value,
    time: formatDuration(operationElapsedMs.value),
  });
});

function normalizePath(path: string) {
  const parts: string[] = [];
  for (const part of path.replace(/\\/g, "/").split("/")) {
    const trimmed = part.trim();
    if (!trimmed || trimmed === ".") continue;
    if (trimmed === "..") parts.pop();
    else parts.push(trimmed);
  }
  return parts.length ? `/${parts.join("/")}` : "/";
}

function joinPath(parent: string, name: string) {
  return normalizePath(parent === "/" ? `/${name}` : `${parent}/${name}`);
}

function parentPath(path: string) {
  const normalized = normalizePath(path);
  if (normalized === "/") return "/";
  return normalizePath(normalized.split("/").slice(0, -1).join("/"));
}

function formatSize(size?: number | null) {
  if (size == null) return "";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

function formatDuration(ms: number) {
  if (ms < 1000) return `${Math.max(1, Math.round(ms))} ms`;
  return `${(ms / 1000).toFixed(ms < 10_000 ? 2 : 1)} s`;
}

function isTextPreviewFile(name: string) {
  const ext = name.split(".").pop()?.toLowerCase();
  return (
    !!ext &&
    [
      "bat",
      "conf",
      "css",
      "csv",
      "env",
      "go",
      "html",
      "ini",
      "java",
      "js",
      "json",
      "log",
      "md",
      "properties",
      "ps1",
      "py",
      "rs",
      "sh",
      "sql",
      "ts",
      "tsv",
      "txt",
      "vue",
      "xml",
      "yaml",
      "yml",
    ].includes(ext)
  );
}

function stopOperationTimer() {
  if (operationTimer != null) {
    window.clearInterval(operationTimer);
    operationTimer = undefined;
  }
}

function beginOperation(name: string) {
  stopOperationTimer();
  const token = ++operationToken;
  operationName.value = name;
  operationStartedAt = performance.now();
  operationElapsedMs.value = 0;
  operationRunning.value = true;
  operationTimer = window.setInterval(() => {
    if (token === operationToken) {
      operationElapsedMs.value = performance.now() - operationStartedAt;
    }
  }, 100);
  return token;
}

function finishOperation(token: number) {
  if (token !== operationToken) return null;
  operationElapsedMs.value = performance.now() - operationStartedAt;
  operationRunning.value = false;
  stopOperationTimer();
  return operationElapsedMs.value;
}

function pushOperationHistory(
  name: string,
  target: string,
  durationMs: number,
  status: "success" | "error",
  errorMessage = "",
) {
  operationHistory.value = [
    {
      id: `${Date.now()}-${Math.random().toString(36).slice(2)}`,
      name,
      target,
      durationMs,
      status,
      error: errorMessage || undefined,
      atMs: Date.now(),
    },
    ...operationHistory.value,
  ].slice(0, 20);
  operationHistoryStore.add({
    source: "FTP",
    connectionId: props.connectionId,
    operation: name,
    target,
    durationMs,
    status,
    error: errorMessage,
  });
}

function formatOperationTime(atMs: number) {
  return new Date(atMs).toLocaleTimeString();
}

function bytesToBase64(bytes: Uint8Array) {
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.slice(i, i + chunkSize));
  }
  return btoa(binary);
}

function base64ToBytes(base64: string) {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

async function measuredList(path: string) {
  const startedAt = performance.now();
  const result = await api.ftpList(props.connectionId, { path });
  return { result, elapsedMs: performance.now() - startedAt };
}

async function loadEntries(path = currentPath.value, operationLabel = t("ftpBrowser.operationList")) {
  const token = beginOperation(operationLabel);
  loading.value = true;
  error.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    currentPath.value = normalizePath(path);
    pathInput.value = currentPath.value;
    entries.value = (await measuredList(currentPath.value)).result;
    selected.value = null;
    previewText.value = "";
    previewMessage.value = "";
    renameName.value = "";
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    loading.value = false;
    const duration = finishOperation(token);
    if (duration != null) {
      pushOperationHistory(operationLabel, normalizePath(path), duration, operationStatus, operationError);
    }
  }
}

async function openTypedPath() {
  const path = normalizePath(pathInput.value);
  pathInput.value = path;
  await loadEntries(path);
}

async function runReuseDiagnostic() {
  const path = currentPath.value;
  const token = beginOperation(t("ftpBrowser.operationReuseDiagnostic"));
  diagnosingReuse.value = true;
  loading.value = true;
  error.value = "";
  reuseDiagnosticText.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    const first = await measuredList(path);
    const second = await measuredList(path);
    if (currentPath.value === path) {
      entries.value = second.result;
      selected.value = null;
      previewText.value = "";
      previewMessage.value = "";
      renameName.value = "";
    }
    reuseDiagnosticText.value = t("ftpBrowser.reuseDiagnosticResult", {
      first: formatDuration(first.elapsedMs),
      second: formatDuration(second.elapsedMs),
    });
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    diagnosingReuse.value = false;
    loading.value = false;
    const duration = finishOperation(token);
    if (duration != null) {
      pushOperationHistory(t("ftpBrowser.operationReuseDiagnostic"), path, duration, operationStatus, operationError);
    }
  }
}

async function selectEntry(entry: FtpEntry) {
  selected.value = entry;
  renameName.value = entry.name;
  previewText.value = "";
  previewMessage.value = "";
  if (entry.kind === "directory") {
    await loadEntries(entry.path, t("ftpBrowser.operationOpenFolder"));
    return;
  }
  if (!isTextPreviewFile(entry.name)) {
    previewMessage.value = t("ftpBrowser.binaryPreviewSkipped");
    return;
  }
  await previewSelected();
}

async function previewSelected() {
  if (!selected.value || selected.value.kind === "directory") return;
  const token = beginOperation(t("ftpBrowser.operationPreview"));
  previewing.value = true;
  error.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    const file = await api.ftpReadFile(props.connectionId, { path: selected.value.path, max_bytes: 1024 * 1024 });
    const bytes = base64ToBytes(file.content_base64);
    previewText.value = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch (err) {
    previewText.value = "";
    previewMessage.value = "";
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    previewing.value = false;
    const duration = finishOperation(token);
    if (duration != null && selected.value) {
      pushOperationHistory(
        t("ftpBrowser.operationPreview"),
        selected.value.path,
        duration,
        operationStatus,
        operationError,
      );
    }
  }
}

async function downloadSelected() {
  if (!selected.value || selected.value.kind === "directory") return;
  const token = beginOperation(t("ftpBrowser.operationDownload"));
  writing.value = true;
  error.value = "";
  transferLabel.value = t("ftpBrowser.operationDownload");
  transferBytes.value = 0;
  transferTotal.value = selected.value.size ?? null;
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  const transferId = crypto.randomUUID();
  let unlisten: (() => void) | undefined;
  try {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const localPath = await save({ defaultPath: selected.value.name });
    if (!localPath) {
      operationStatus = "success";
      return;
    }
    attachTask({
      exportId: transferId,
      tableName: selected.value.path,
      format: "",
      filePath: localPath,
      rowsExported: 0,
      totalRows: null,
      bytesRead: 0,
      bytesTotal: transferTotal.value,
      elapsedMs: 0,
      status: "Running",
      kind: "job",
      notifyOnComplete: true,
    });
    const startedAt = Date.now();
    unlisten = await api.listenFtpTransferProgress((progress) => {
      if (progress.transfer_id !== transferId) return;
      transferBytes.value = progress.bytes_transferred;
      transferTotal.value = progress.total_bytes ?? transferTotal.value;
      updateTask(transferId, {
        bytesRead: progress.bytes_transferred,
        bytesTotal: progress.total_bytes ?? transferTotal.value,
        elapsedMs: Date.now() - startedAt,
        status: progress.status === "done" ? "Done" : progress.status === "error" ? "Error" : "Running",
        errorMessage: progress.error ?? null,
      });
    });
    const summary = await api.ftpDownloadFile(props.connectionId, {
      remote_path: selected.value.path,
      local_path: localPath,
      transfer_id: transferId,
    });
    transferBytes.value = summary.bytes_transferred;
    updateTask(transferId, {
      bytesRead: summary.bytes_transferred,
      bytesTotal: summary.bytes_transferred,
      elapsedMs: Date.now() - startedAt,
      status: "Done",
    });
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
    updateTask(transferId, { status: "Error", errorMessage: operationError });
  } finally {
    writing.value = false;
    transferLabel.value = "";
    unlisten?.();
    const duration = finishOperation(token);
    if (duration != null && selected.value) {
      pushOperationHistory(
        t("ftpBrowser.operationDownload"),
        selected.value.path,
        duration,
        operationStatus,
        operationError,
      );
    }
  }
}

async function uploadFiles(files: FileList | null) {
  if (!files?.length) return;
  const token = beginOperation(t("ftpBrowser.operationUpload"));
  writing.value = true;
  error.value = "";
  transferLabel.value = t("ftpBrowser.operationUpload");
  transferBytes.value = 0;
  transferTotal.value = Array.from(files).reduce((sum, file) => sum + file.size, 0);
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  const transferId = crypto.randomUUID();
  let unlisten: (() => void) | undefined;
  const startedAt = Date.now();
  try {
    attachTask({
      exportId: transferId,
      tableName: t("ftpBrowser.operationUpload"),
      format: "",
      filePath: "",
      rowsExported: 0,
      totalRows: files.length,
      bytesRead: 0,
      bytesTotal: transferTotal.value,
      elapsedMs: 0,
      status: "Running",
      kind: "job",
      notifyOnComplete: true,
    });
    unlisten = await api.listenFtpTransferProgress((progress) => {
      transferBytes.value = progress.bytes_transferred;
      transferTotal.value = progress.total_bytes ?? transferTotal.value;
      updateTask(transferId, {
        bytesRead: progress.bytes_transferred,
        bytesTotal: progress.total_bytes ?? transferTotal.value,
        elapsedMs: Date.now() - startedAt,
        status: "Running",
      });
    });
    let filesDone = 0;
    for (const file of Array.from(files)) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      await api.ftpWriteFile(props.connectionId, {
        path: joinPath(currentPath.value, file.name),
        content_base64: bytesToBase64(bytes),
      });
      filesDone += 1;
      updateTask(transferId, {
        rowsExported: filesDone,
        elapsedMs: Date.now() - startedAt,
        status: "Running",
      });
    }
    updateTask(transferId, {
      rowsExported: files.length,
      elapsedMs: Date.now() - startedAt,
      status: "Done",
    });
    toast(t("ftpBrowser.uploaded", { count: files.length }));
    await loadEntries();
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
    updateTask(transferId, { status: "Error", errorMessage: operationError });
  } finally {
    writing.value = false;
    transferLabel.value = "";
    unlisten?.();
    const duration = finishOperation(token);
    if (duration != null) {
      pushOperationHistory(
        t("ftpBrowser.operationUpload"),
        `${files.length} file(s) -> ${currentPath.value}`,
        duration,
        operationStatus,
        operationError,
      );
    }
    if (uploadInput.value) uploadInput.value.value = "";
  }
}

function onUploadChange(event: Event) {
  void uploadFiles((event.target as HTMLInputElement).files);
}

async function createFolder() {
  const name = newFolderName.value.trim();
  if (!name) return;
  const token = beginOperation(t("ftpBrowser.operationMkdir"));
  writing.value = true;
  error.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    await api.ftpMkdir(props.connectionId, { path: joinPath(currentPath.value, name) });
    newFolderName.value = "";
    await loadEntries();
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    writing.value = false;
    const duration = finishOperation(token);
    if (duration != null) {
      pushOperationHistory(
        t("ftpBrowser.operationMkdir"),
        joinPath(currentPath.value, name),
        duration,
        operationStatus,
        operationError,
      );
    }
  }
}

async function renameSelected() {
  if (!selected.value) return;
  const name = renameName.value.trim();
  if (!name || name === selected.value.name) return;
  const token = beginOperation(t("ftpBrowser.operationRename"));
  writing.value = true;
  error.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    await api.ftpRename(props.connectionId, {
      from_path: selected.value.path,
      to_path: joinPath(parentPath(selected.value.path), name),
    });
    await loadEntries();
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    writing.value = false;
    const duration = finishOperation(token);
    if (duration != null && selected.value) {
      pushOperationHistory(
        t("ftpBrowser.operationRename"),
        selected.value.path,
        duration,
        operationStatus,
        operationError,
      );
    }
  }
}

async function deleteSelected() {
  if (!selected.value || !window.confirm(t("ftpBrowser.deleteConfirm", { name: selected.value.name }))) return;
  const token = beginOperation(t("ftpBrowser.operationDelete"));
  writing.value = true;
  error.value = "";
  let operationStatus: "success" | "error" = "success";
  let operationError = "";
  try {
    await api.ftpDelete(props.connectionId, {
      path: selected.value.path,
      directory: selected.value.kind === "directory",
    });
    await loadEntries();
  } catch (err) {
    operationStatus = "error";
    operationError = err instanceof Error ? err.message : String(err);
    error.value = operationError;
  } finally {
    writing.value = false;
    const duration = finishOperation(token);
    if (duration != null && selected.value) {
      pushOperationHistory(
        t("ftpBrowser.operationDelete"),
        selected.value.path,
        duration,
        operationStatus,
        operationError,
      );
    }
  }
}

onMounted(() => {
  void loadEntries("/");
});

onUnmounted(() => {
  stopOperationTimer();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="min-h-10 shrink-0 border-b flex flex-wrap items-center gap-2 px-3 py-1.5">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">FTP</span>
        <Input
          v-model="pathInput"
          class="h-7 min-w-[200px] flex-1 font-mono text-xs"
          :placeholder="t('ftpBrowser.pathPlaceholder')"
          @keydown.enter.prevent="openTypedPath"
        />
        <Input v-model="nameFilter" class="h-7 w-36 text-xs" :placeholder="t('common.nameFilter')" />
      </div>
      <Button
        variant="outline"
        size="icon"
        class="size-7"
        :disabled="loading"
        :title="t('ftpBrowser.openPath')"
        @click="openTypedPath"
      >
        <ArrowRight class="h-3.5 w-3.5" />
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loading" @click="loadEntries(pathInput)">
        <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.refresh") }}
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="loading || writing"
        @click="runReuseDiagnostic"
      >
        <Loader2 v-if="diagnosingReuse" class="h-3.5 w-3.5 animate-spin" />
        <Activity v-else class="h-3.5 w-3.5" />
        {{ t("ftpBrowser.reuseDiagnostic") }}
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7"
        :disabled="currentPath === '/'"
        @click="loadEntries(parentPath(currentPath), t('ftpBrowser.operationParentFolder'))"
      >
        ..
      </Button>
    </div>
    <JobProgressPanel
      v-if="writing && transferLabel"
      class="border-b px-3 py-2"
      compact
      :rows-done="0"
      hide-rows
      :bytes-read="transferBytes"
      :bytes-total="transferTotal"
      status="Running"
      :running-label="t('ftpBrowser.transferRunning', { action: transferLabel })"
    />

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>
    <div v-if="reuseDiagnosticText" class="shrink-0 border-b bg-muted/20 px-3 py-1.5 text-xs text-muted-foreground">
      {{ reuseDiagnosticText }}
    </div>
    <details v-if="operationHistory.length" class="shrink-0 border-b bg-muted/10">
      <summary class="cursor-pointer px-3 py-1.5 text-xs font-medium">操作历史</summary>
      <div class="max-h-40 overflow-auto px-3 py-2">
        <div
          v-for="item in operationHistory"
          :key="item.id"
          class="mb-2 rounded border px-2 py-1.5 text-xs last:mb-0"
          :class="
            item.status === 'success'
              ? 'border-border bg-background text-foreground'
              : 'border-destructive/30 bg-destructive/10 text-destructive'
          "
        >
          <div class="flex items-center justify-between gap-2">
            <span class="font-medium">{{ item.name }}</span>
            <span class="text-[11px] text-muted-foreground">{{ formatOperationTime(item.atMs) }}</span>
          </div>
          <div class="truncate font-mono text-[11px] text-muted-foreground">{{ item.target }}</div>
          <div class="mt-1 flex items-center justify-between gap-2">
            <span>{{ formatDuration(item.durationMs) }}</span>
            <span>{{ item.status === "success" ? "OK" : "Error" }}</span>
          </div>
          <div v-if="item.error" class="mt-1 break-words text-[11px]">{{ item.error }}</div>
        </div>
      </div>
    </details>

    <div class="grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-[minmax(380px,1.1fr)_minmax(300px,0.9fr)]">
      <div class="min-h-0 border-r flex flex-col">
        <div class="min-h-10 shrink-0 border-b px-3 py-1.5 flex flex-wrap items-center gap-2">
          <Input
            v-model="newFolderName"
            class="h-7 w-44"
            :placeholder="t('ftpBrowser.newFolderPlaceholder')"
            @keydown.enter="createFolder"
          />
          <Button size="sm" class="h-7" :disabled="writing || !newFolderName.trim()" @click="createFolder">
            {{ t("ftpBrowser.mkdir") }}
          </Button>
          <input ref="uploadInput" type="file" multiple class="hidden" @change="onUploadChange" />
          <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="writing" @click="uploadInput?.click()">
            <Upload class="h-3.5 w-3.5" />
            {{ t("ftpBrowser.upload") }}
          </Button>
        </div>

        <div class="min-h-0 flex-1 overflow-auto">
          <button
            v-for="entry in visibleEntries"
            :key="entry.path"
            type="button"
            class="grid w-full grid-cols-[24px_minmax(0,1fr)_90px] items-center gap-2 border-b px-3 py-2 text-left text-sm hover:bg-muted/50"
            :class="selected?.path === entry.path ? 'bg-primary/10' : ''"
            @click="selectEntry(entry)"
          >
            <Folder v-if="entry.kind === 'directory'" class="h-4 w-4 text-blue-500" />
            <FileText v-else class="h-4 w-4 text-muted-foreground" />
            <span class="truncate" :class="entry.kind === 'directory' ? 'font-medium' : ''">{{ entry.name }}</span>
            <span class="text-right text-xs tabular-nums text-muted-foreground">{{ formatSize(entry.size) }}</span>
          </button>
          <div v-if="!loading && visibleEntries.length === 0" class="p-6 text-center text-sm text-muted-foreground">
            {{ t("ftpBrowser.empty") }}
          </div>
        </div>
      </div>

      <div class="min-h-0 flex flex-col">
        <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center justify-between gap-2">
          <span>{{ t("ftpBrowser.detailTitle") }}</span>
          <span
            v-if="operationStatusText"
            class="inline-flex min-w-0 items-center gap-1.5 rounded border bg-muted/30 px-2 py-0.5 font-normal text-muted-foreground"
          >
            <Loader2 v-if="operationRunning" class="h-3 w-3 shrink-0 animate-spin" />
            <span class="truncate">{{ operationStatusText }}</span>
          </span>
        </div>
        <div v-if="selected" class="shrink-0 border-b p-3 space-y-2">
          <div class="min-w-0">
            <div class="truncate text-sm font-medium">{{ selected.name }}</div>
            <div class="truncate font-mono text-xs text-muted-foreground">{{ selected.path }}</div>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <Input v-model="renameName" class="h-7 w-48" :placeholder="t('ftpBrowser.renamePlaceholder')" />
            <Button
              variant="outline"
              size="sm"
              class="h-7"
              :disabled="writing || !renameName.trim()"
              @click="renameSelected"
            >
              {{ t("ftpBrowser.rename") }}
            </Button>
            <Button
              v-if="selected.kind !== 'directory'"
              variant="outline"
              size="sm"
              class="h-7 gap-1.5"
              :disabled="previewing"
              @click="downloadSelected"
            >
              <Download class="h-3.5 w-3.5" />
              {{ t("ftpBrowser.download") }}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="writing"
              @click="deleteSelected"
            >
              <Trash2 class="h-3.5 w-3.5" />
              {{ t("mqUi.delete") }}
            </Button>
          </div>
        </div>

        <div class="min-h-0 flex-1 overflow-auto p-3">
          <div v-if="previewing" class="flex h-full items-center justify-center text-sm text-muted-foreground">
            <Loader2 class="mr-2 h-4 w-4 animate-spin" />
            {{ t("ftpBrowser.loadingPreview") }}
          </div>
          <pre
            v-else-if="previewText"
            class="min-h-full whitespace-pre-wrap break-words rounded-md bg-muted/30 p-3 font-mono text-xs"
            >{{ previewText }}</pre
          >
          <div v-else class="flex h-full items-center justify-center text-sm text-muted-foreground">
            {{
              selected?.kind === "directory"
                ? t("ftpBrowser.directorySelected")
                : previewMessage || t("ftpBrowser.noPreview")
            }}
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
