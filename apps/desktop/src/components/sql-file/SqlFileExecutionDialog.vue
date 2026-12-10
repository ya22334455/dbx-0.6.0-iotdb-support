<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { uuid } from "@/lib/utils";
import { useI18n } from "vue-i18n";
import { useSqlHighlighter } from "@/composables/useSqlHighlighter";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { Dialog, DialogFooter, DialogHeader, DialogScrollContent, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import { useToast } from "@/composables/useToast";
import { useConnectionStore } from "@/stores/connectionStore";
import {
  cancelSqlFileExecution,
  executeSqlFile,
  listenSqlFileProgress,
  listDatabases,
  previewSqlFile,
  inspectSqlImport,
  materializeSqlImport,
  type SqlFilePreview,
  type SqlFileProgress,
  type SqlFileStatementFailure,
  type SqlFileStatus,
} from "@/lib/api";
import { CheckSquare, FileCode, FolderOpen, Loader2, Play, Square, X } from "@lucide/vue";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { useExportTracker } from "@/composables/useExportTracker";

const { t } = useI18n();
const { toast } = useToast();
const { attachTask, updateTask } = useExportTracker();
const { highlight } = useSqlHighlighter();
const open = defineModel<boolean>("open", { default: false });

const props = defineProps<{
  prefillConnectionId?: string;
  prefillDatabase?: string;
}>();

const store = useConnectionStore();

const fileInput = ref<HTMLInputElement | null>(null);
const filePath = ref("");
const preview = ref<SqlFilePreview | null>(null);
const selectingFile = ref(false);
const loadingPreview = ref(false);
const connectionId = ref("");
const database = ref("");
const databaseOptions = ref<string[]>([]);
const loadingDatabases = ref(false);
const continueOnError = ref(false);
const importTables = ref<string[]>([]);
const selectedImportTables = ref<string[]>([]);
const importPartNames = ref<string[]>([]);
const importTableQuery = ref("");
const filteredImportTables = computed(() => {
  const query = importTableQuery.value.trim().toLowerCase();
  if (!query) return importTables.value;
  return importTables.value.filter((table) => table.toLowerCase().includes(query));
});

const running = ref(false);
const cancelling = ref(false);
const cancelRequested = ref(false);
const executionStarted = ref(false);
const executionId = ref("");
const progress = ref<SqlFileProgress | null>(null);
const terminalStatus = ref<SqlFileStatus | "idle">("idle");
const terminalError = ref("");
const refreshedTarget = ref(false);

const sqlConnections = computed(() =>
  store.connections.filter((c) => !["redis", "mongodb", "elasticsearch"].includes(c.db_type)),
);

const selectedConnection = computed(() => sqlConnections.value.find((c) => c.id === connectionId.value));

const canStart = computed(() =>
  Boolean(
    preview.value &&
    selectedConnection.value &&
    database.value.trim() &&
    !running.value &&
    !loadingPreview.value &&
    !loadingDatabases.value,
  ),
);

const previewLineCount = computed(() => preview.value?.preview.split(/\r\n|\r|\n/).length ?? 0);
const previewLineNumbers = computed(() => Array.from({ length: previewLineCount.value }, (_, index) => index + 1));
const previewIsTruncated = computed(() => {
  if (!preview.value) return false;
  return preview.value.sizeBytes > preview.value.preview.length;
});
const previewLineSummary = computed(() =>
  previewIsTruncated.value
    ? t("sqlFile.previewingFirstLines", { count: previewLineCount.value })
    : t("sqlFile.previewingLines", { count: previewLineCount.value }),
);

const failureLog = computed<SqlFileStatementFailure[]>(() => progress.value?.failures ?? []);

function connectionIconType(id: string) {
  const config = store.getConfig(id);
  return config?.driver_profile || config?.db_type || "mysql";
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let unit = units[0];
  for (let i = 1; i < units.length && value >= 1024; i += 1) {
    value /= 1024;
    unit = units[i];
  }
  return `${value >= 10 ? value.toFixed(1) : value.toFixed(2)} ${unit}`;
}

function statusLabel(status: SqlFileStatus | "idle") {
  return t(`sqlFile.status.${status}`);
}

function isTerminalStatus(status: SqlFileStatus | "idle") {
  return status === "done" || status === "error" || status === "cancelled";
}

function resolveInitialConnectionId() {
  if (props.prefillConnectionId && sqlConnections.value.some((c) => c.id === props.prefillConnectionId)) {
    return props.prefillConnectionId;
  }
  return sqlConnections.value[0]?.id ?? "";
}

function chooseDatabase(names: string[], id: string) {
  const configDatabase = store.getConfig(id)?.database ?? "";
  if (names.length > 0) {
    if (props.prefillDatabase && names.includes(props.prefillDatabase)) return props.prefillDatabase;
    if (configDatabase && names.includes(configDatabase)) return configDatabase;
    return names.length === 1 ? names[0] : "";
  }
  return props.prefillDatabase ?? configDatabase;
}

function resetExecution() {
  running.value = false;
  cancelling.value = false;
  cancelRequested.value = false;
  executionStarted.value = false;
  executionId.value = "";
  progress.value = null;
  terminalStatus.value = "idle";
  terminalError.value = "";
  refreshedTarget.value = false;
}

function resetState() {
  filePath.value = "";
  preview.value = null;
  selectingFile.value = false;
  loadingPreview.value = false;
  connectionId.value = resolveInitialConnectionId();
  database.value = "";
  databaseOptions.value = [];
  loadingDatabases.value = false;
  continueOnError.value = false;
  importTables.value = [];
  selectedImportTables.value = [];
  importPartNames.value = [];
  importTableQuery.value = "";
  resetExecution();
}

let databaseLoadToken = 0;

async function loadDatabasesForConnection(id: string) {
  const token = databaseLoadToken + 1;
  databaseLoadToken = token;
  databaseOptions.value = [];

  if (!sqlConnections.value.some((c) => c.id === id)) {
    database.value = "";
    return;
  }

  loadingDatabases.value = true;
  try {
    await store.ensureConnected(id);
    const names = (await listDatabases(id)).map((db) => db.name);
    if (token !== databaseLoadToken) return;
    databaseOptions.value = names;
    database.value = chooseDatabase(names, id);
  } catch {
    if (token !== databaseLoadToken) return;
    databaseOptions.value = [];
    database.value = chooseDatabase([], id);
  } finally {
    if (token === databaseLoadToken) {
      loadingDatabases.value = false;
    }
  }
}

async function previewSelectedSqlFile(fileOrPath: string | File) {
  if (isTauriRuntime()) {
    return previewSqlFile(fileOrPath as string);
  }
  const { previewSqlFile: previewWebSqlFile } = await import("@/lib/http");
  return previewWebSqlFile(fileOrPath as File);
}

function toggleImportTable(table: string) {
  if (selectedImportTables.value.includes(table)) {
    selectedImportTables.value = selectedImportTables.value.filter((item) => item !== table);
  } else {
    selectedImportTables.value = [...selectedImportTables.value, table];
  }
}

function isZipPath(path: string): boolean {
  return path.toLowerCase().endsWith(".zip");
}

async function loadImportTables(path: string) {
  importTables.value = [];
  selectedImportTables.value = [];
  importPartNames.value = [];
  try {
    const inspection = await inspectSqlImport(path);
    importTables.value = inspection.tables;
    selectedImportTables.value = [...inspection.tables];
    importPartNames.value = inspection.partNames;
  } catch {
    importTables.value = [];
  }
}

async function loadPreview(fileOrPath: string | File) {
  loadingPreview.value = true;
  preview.value = null;
  try {
    if (typeof fileOrPath === "string" && isZipPath(fileOrPath)) {
      const fileName = fileOrPath.split(/[/\\]/).pop() || fileOrPath;
      preview.value = { fileName, filePath: fileOrPath, sizeBytes: 0, preview: "" };
      filePath.value = fileOrPath;
      resetExecution();
      await loadImportTables(fileOrPath);
      return;
    }
    preview.value = await previewSelectedSqlFile(fileOrPath);
    filePath.value = preview.value.filePath;
    resetExecution();
    await loadImportTables(preview.value.filePath);
  } catch (e: any) {
    toast(e?.message || String(e), 5000);
  } finally {
    loadingPreview.value = false;
  }
}

async function selectFile() {
  if (running.value) return;
  if (!isTauriRuntime()) {
    fileInput.value?.click();
    return;
  }
  selectingFile.value = true;
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      multiple: false,
      filters: [{ name: "SQL", extensions: ["sql", "zip"] }],
    });
    if (typeof selected === "string") {
      await loadPreview(selected);
    }
  } catch (e: any) {
    toast(e?.message || String(e), 5000);
  } finally {
    selectingFile.value = false;
  }
}

async function handleFileInputChange(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || running.value) return;
  selectingFile.value = true;
  try {
    await loadPreview(file);
  } finally {
    selectingFile.value = false;
  }
}

async function listenProgress(id: string, handler: (next: SqlFileProgress) => void): Promise<() => void> {
  if (isTauriRuntime()) {
    return listenSqlFileProgress(handler);
  }
  const { listenSqlFileProgressById } = await import("@/lib/httpSqlFileProgress");
  return listenSqlFileProgressById(id, handler);
}

async function refreshTargetAfterImport() {
  if (refreshedTarget.value) return;
  refreshedTarget.value = true;
  try {
    await store.refreshDatabaseTreeNode(connectionId.value, database.value.trim());
  } catch (e: any) {
    toast(e?.message || String(e), 5000);
  }
}

async function startExecution() {
  if (!canStart.value || !preview.value) return;

  const id = uuid();
  executionId.value = id;
  running.value = true;
  cancelling.value = false;
  cancelRequested.value = false;
  executionStarted.value = false;
  terminalStatus.value = "running";
  terminalError.value = "";
  progress.value = null;

  let unlisten: (() => void) | undefined;
  try {
    await store.ensureConnected(connectionId.value);
    if (cancelRequested.value) {
      terminalStatus.value = "cancelled";
      return;
    }

    unlisten = await listenProgress(id, (next) => {
      if (next.executionId !== id) return;
      progress.value = next;
      terminalStatus.value = next.status;
      terminalError.value = next.error ?? terminalError.value;
      const attempted = Math.max(next.statementIndex, next.successCount + next.failureCount);
      updateTask(id, {
        rowsExported: attempted,
        totalRows: next.statementTotal ?? null,
        elapsedMs: next.elapsedMs ?? 0,
        status: next.status,
        errorMessage: next.error || null,
      });
      if (isTerminalStatus(next.status)) {
        running.value = false;
        cancelling.value = false;
      }
      if (next.status === "done") {
        void refreshTargetAfterImport();
        if (open.value) {
          toast(t("sqlFile.status.done"), 3000);
        }
      }
    });

    if (cancelRequested.value) {
      terminalStatus.value = "cancelled";
      return;
    }

    let fileToRun = preview.value.filePath;
    if (
      importTables.value.length > 0 &&
      (isZipPath(fileToRun) || selectedImportTables.value.length !== importTables.value.length)
    ) {
      if (selectedImportTables.value.length === 0) {
        toast(t("sqlFile.selectTables"), 3000);
        running.value = false;
        terminalStatus.value = "idle";
        return;
      }
      fileToRun = await materializeSqlImport(fileToRun, selectedImportTables.value);
    }
    executionStarted.value = true;
    await executeSqlFile({
      executionId: id,
      connectionId: connectionId.value,
      database: database.value.trim(),
      filePath: fileToRun,
      continueOnError: continueOnError.value,
    });
    if (!isTerminalStatus(terminalStatus.value)) {
      terminalStatus.value = cancelRequested.value ? "cancelled" : "done";
      if (terminalStatus.value === "done") {
        await refreshTargetAfterImport();
      }
    }
  } catch (e: any) {
    terminalStatus.value = cancelRequested.value ? "cancelled" : "error";
    terminalError.value = e?.message || String(e);
    updateTask(id, {
      status: terminalStatus.value,
      errorMessage: terminalError.value,
    });
    if (!cancelRequested.value && open.value) {
      toast(terminalError.value, 5000);
    }
  } finally {
    unlisten?.();
    running.value = false;
    cancelling.value = false;
    executionStarted.value = false;
  }
}

async function cancelExecution() {
  if (!executionId.value || !running.value || cancelling.value) return;
  cancelRequested.value = true;
  cancelling.value = true;
  if (!executionStarted.value) return;
  try {
    const cancelled = await cancelSqlFileExecution(executionId.value);
    if (!cancelled) {
      throw new Error("Cancel request was not accepted");
    }
  } catch (e: any) {
    cancelRequested.value = false;
    cancelling.value = false;
    toast(e?.message || String(e), 5000);
  }
}

function minimizeExecution() {
  if (!executionId.value) return;
  const current = progress.value;
  const attempted = current
    ? Math.max(current.statementIndex, current.successCount + current.failureCount)
    : 0;
  attachTask({
    exportId: executionId.value,
    tableName: preview.value?.fileName || t("sqlFile.title"),
    format: "sql",
    filePath: "",
    rowsExported: attempted,
    totalRows: current?.statementTotal ?? null,
    elapsedMs: current?.elapsedMs ?? 0,
    status: terminalStatus.value === "idle" ? "running" : terminalStatus.value,
    errorMessage: terminalError.value || current?.error || null,
    kind: "sql-file",
    notifyOnComplete: true,
  });
  open.value = false;
}

function handleOpenChange(nextOpen: boolean) {
  if (!nextOpen && running.value) {
    minimizeExecution();
    return;
  }
  open.value = nextOpen;
}

watch(connectionId, (id) => {
  loadDatabasesForConnection(id);
});

watch(sqlConnections, () => {
  if (!open.value || running.value || selectedConnection.value) return;
  connectionId.value = resolveInitialConnectionId();
});

watch(
  open,
  (value) => {
    if (!value || running.value) return;
    resetState();
    if (connectionId.value) {
      loadDatabasesForConnection(connectionId.value);
    }
  },
  { immediate: true },
);
</script>

<template>
  <Dialog :open="open" @update:open="handleOpenChange">
    <DialogScrollContent class="sm:max-w-[860px] min-w-0 overflow-hidden" :trap-focus="false" @interact-outside.prevent>
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2">
          <FileCode class="w-4 h-4" />
          {{ t("sqlFile.title") }}
        </DialogTitle>
      </DialogHeader>

      <div class="grid min-w-0 gap-4 py-3">
        <div class="min-w-0 space-y-3">
          <div class="text-xs font-medium text-muted-foreground uppercase tracking-wider">
            {{ t("sqlFile.file") }}
          </div>

          <div class="flex items-center gap-2">
            <input ref="fileInput" type="file" accept=".sql,.zip,text/sql,application/zip" class="hidden" @change="handleFileInputChange" />
            <Input
              :model-value="filePath"
              readonly
              class="h-8 text-xs font-mono"
              :placeholder="t('sqlFile.selectSqlFile')"
            />
            <Button
              variant="outline"
              size="sm"
              class="h-8 shrink-0"
              :disabled="running || selectingFile"
              @click="selectFile"
            >
              <Loader2 v-if="selectingFile || loadingPreview" class="w-3.5 h-3.5 mr-1.5 animate-spin" />
              <FolderOpen v-else class="w-3.5 h-3.5 mr-1.5" />
              {{ t("sqlFile.browse") }}
            </Button>
          </div>

          <div v-if="preview" class="min-w-0 max-w-full overflow-hidden rounded-md border">
            <div class="flex items-center justify-between gap-3 px-3 py-2 text-xs border-b bg-muted/40">
              <div class="min-w-0 flex items-center gap-2">
                <FileCode class="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                <span class="font-medium truncate">{{ preview.fileName }}</span>
              </div>
              <div class="flex shrink-0 items-center gap-2 text-muted-foreground">
                <span>{{ previewLineSummary }}</span>
                <span class="h-3 w-px bg-border" />
                <span>{{ formatBytes(preview.sizeBytes) }}</span>
              </div>
            </div>
            <div
              class="sql-file-preview-viewer flex min-h-56 max-h-[min(42vh,360px)] max-w-full overflow-auto bg-muted/15 text-xs"
            >
              <div
                class="sticky left-0 z-10 select-none border-r bg-background/95 px-2 py-3 text-right font-mono leading-5 text-muted-foreground/70"
              >
                <div v-for="lineNumber in previewLineNumbers" :key="lineNumber">{{ lineNumber }}</div>
              </div>
              <pre
                class="min-w-max flex-1 p-3 font-mono leading-5 whitespace-pre"
                v-html="highlight(preview.preview)"
              ></pre>
            </div>
          </div>
        </div>

        <div class="min-w-0 space-y-3">
          <div class="text-xs font-medium text-muted-foreground uppercase tracking-wider">
            {{ t("sqlFile.target") }}
          </div>

          <div class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5">
              <Label class="text-xs">{{ t("sqlFile.connection") }}</Label>
              <Select v-model="connectionId" :disabled="running">
                <SelectTrigger class="h-8 text-xs">
                  <div v-if="connectionId" class="flex items-center gap-1.5 min-w-0">
                    <DatabaseIcon :db-type="connectionIconType(connectionId)" class="w-3.5 h-3.5 shrink-0" />
                    <span class="truncate">{{ selectedConnection?.name ?? connectionId }}</span>
                  </div>
                  <SelectValue v-else :placeholder="t('sqlFile.selectConnection')" />
                </SelectTrigger>
                <SelectContent position="popper">
                  <SelectItem v-for="c in sqlConnections" :key="c.id" :value="c.id">
                    <div class="flex items-center gap-1.5">
                      <DatabaseIcon :db-type="c.driver_profile || c.db_type" class="w-3.5 h-3.5" />
                      {{ c.name }}
                    </div>
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div class="space-y-1.5">
              <Label class="text-xs">{{ t("sqlFile.database") }}</Label>
              <Select v-if="databaseOptions.length" v-model="database" :disabled="running || loadingDatabases">
                <SelectTrigger class="h-8 text-xs">
                  <SelectValue :placeholder="t('sqlFile.selectDatabase')" />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem v-for="db in databaseOptions" :key="db" :value="db">{{ db }}</SelectItem>
                </SelectContent>
              </Select>
              <div v-else class="relative">
                <Input
                  v-model="database"
                  class="h-8 text-xs"
                  :disabled="running || loadingDatabases"
                  :placeholder="t('sqlFile.databasePlaceholder')"
                />
                <Loader2
                  v-if="loadingDatabases"
                  class="absolute right-2 top-2 w-3.5 h-3.5 animate-spin text-muted-foreground"
                />
              </div>
            </div>
          </div>
        </div>

        <div class="min-w-0 space-y-2.5">
          <div class="text-xs font-medium text-muted-foreground uppercase tracking-wider">
            {{ t("sqlFile.options") }}
          </div>

          <div v-if="importTables.length" class="space-y-1.5">
            <div class="flex items-center justify-between gap-2">
              <Label class="text-xs">{{ t("sqlFile.importTables", { count: selectedImportTables.length, total: importTables.length }) }}</Label>
              <span v-if="importPartNames.length" class="text-[11px] text-muted-foreground">{{ t("sqlFile.importParts", { count: importPartNames.length }) }}</span>
            </div>
            <Input v-model="importTableQuery" class="h-7 text-xs" :placeholder="t('sqlFile.searchTables')" />
            <div class="max-h-28 overflow-auto rounded border p-2 text-xs">
              <label v-for="table in filteredImportTables" :key="table" class="flex items-center gap-2 py-0.5">
                <input
                  type="checkbox"
                  class="accent-primary"
                  :checked="selectedImportTables.includes(table)"
                  :disabled="running"
                  @change="toggleImportTable(table)"
                />
                <span class="font-mono">{{ table }}</span>
              </label>
            </div>
          </div>
          <button
            type="button"
            class="flex items-center gap-2 text-xs text-left"
            :disabled="running"
            @click="continueOnError = !continueOnError"
          >
            <CheckSquare v-if="continueOnError" class="w-3.5 h-3.5 text-primary shrink-0" />
            <Square v-else class="w-3.5 h-3.5 text-muted-foreground/40 shrink-0" />
            {{ t("sqlFile.continueOnError") }}
          </button>
        </div>

        <div v-if="running || terminalStatus !== 'idle' || progress" class="min-w-0 space-y-3">
          <JobProgressPanel
            :rows-done="progress ? Math.max(progress.statementIndex, progress.successCount + progress.failureCount) : 0"
            :total-rows="progress?.statementTotal ?? null"
            :elapsed-ms="progress?.elapsedMs ?? 0"
            :status="cancelling ? 'running' : terminalStatus === 'idle' ? 'running' : terminalStatus"
            :running-label="cancelling ? t('sqlFile.cancelling') : statusLabel(terminalStatus)"
            :extra-label="
              t('sqlFile.statementProgress', {
                current: progress?.statementIndex ?? 0,
                total: progress?.statementTotal ?? '—',
              })
            "
            hide-rows
          />

          <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
            <div class="border rounded-md px-2 py-1.5 min-w-0">
              <div class="text-muted-foreground truncate">{{ t("sqlFile.statement") }}</div>
              <div class="font-medium truncate">{{ progress?.statementIndex ?? 0 }}</div>
            </div>
            <div class="border rounded-md px-2 py-1.5 min-w-0">
              <div class="text-muted-foreground truncate">{{ t("sqlFile.succeeded") }}</div>
              <div class="font-medium text-green-600 truncate">
                {{ progress?.successCount ?? 0 }}
              </div>
            </div>
            <div class="border rounded-md px-2 py-1.5 min-w-0">
              <div class="text-muted-foreground truncate">{{ t("sqlFile.failed") }}</div>
              <div class="font-medium text-destructive truncate">
                {{ progress?.failureCount ?? 0 }}
              </div>
            </div>
            <div class="border rounded-md px-2 py-1.5 min-w-0">
              <div class="text-muted-foreground truncate">{{ t("sqlFile.affectedRows") }}</div>
              <div class="font-medium truncate">
                {{ (progress?.affectedRows ?? 0).toLocaleString() }}
              </div>
            </div>
          </div>

          <div v-if="progress?.statementSummary" class="space-y-1">
            <Label class="text-xs">{{ t("sqlFile.currentStatement") }}</Label>
            <div
              class="max-h-20 max-w-full overflow-auto rounded-md border bg-muted/15 p-2 text-xs font-mono whitespace-pre"
            >
              {{ progress.statementSummary }}
            </div>
          </div>

          <div v-if="failureLog.length" class="space-y-1">
            <Label class="text-xs">{{ t("sqlFile.failureLog", { count: failureLog.length }) }}</Label>
            <div
              class="max-h-72 max-w-full overflow-auto rounded-md border bg-destructive/5 p-2 space-y-3"
            >
              <div v-for="(item, index) in failureLog" :key="`${item.statementIndex}-${index}`" class="space-y-1">
                <div class="text-xs font-medium text-destructive whitespace-pre-wrap">
                  {{ t("sqlFile.failedStatement", { index: item.statementIndex }) }}
                  {{ item.error }}
                </div>
                <pre
                  class="max-w-full overflow-auto rounded bg-background/60 p-2 text-[11px] leading-5 font-mono text-muted-foreground whitespace-pre-wrap"
                >{{ item.sql }}</pre>
              </div>
            </div>
          </div>
          <div
            v-else-if="progress?.error || terminalError"
            class="max-w-full overflow-auto rounded-md border bg-destructive/5 p-2 text-xs text-destructive whitespace-pre-wrap"
          >
            {{ progress?.error || terminalError }}
          </div>
        </div>
      </div>

      <DialogFooter>
        <template v-if="running">
          <Button variant="outline" size="sm" @click="minimizeExecution">
            {{ t("sqlFile.minimize") }}
          </Button>
          <Button variant="destructive" size="sm" :disabled="cancelling" @click="cancelExecution">
            <Loader2 v-if="cancelling" class="w-3.5 h-3.5 mr-1.5 animate-spin" />
            <X v-else class="w-3.5 h-3.5 mr-1.5" />
            {{ cancelling ? t("sqlFile.cancelling") : t("sqlFile.cancel") }}
          </Button>
        </template>
        <template v-else>
          <Button variant="outline" size="sm" @click="open = false">
            {{ t("common.close") }}
          </Button>
          <Button size="sm" :disabled="!canStart" @click="startExecution">
            <Play class="w-3.5 h-3.5 mr-1.5" />
            {{ t("sqlFile.execute") }}
          </Button>
        </template>
      </DialogFooter>
    </DialogScrollContent>
  </Dialog>
</template>
