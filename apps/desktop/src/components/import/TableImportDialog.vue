<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { uuid } from "@/lib/utils";
import { useI18n } from "vue-i18n";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { Dialog, DialogHeader, DialogTitle, DialogFooter, DialogScrollContent } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { FileUp, Loader2, Square, Upload, X } from "@lucide/vue";
import { useConnectionStore } from "@/stores/connectionStore";
import { useQueryStore } from "@/stores/queryStore";
import { useToast } from "@/composables/useToast";
import { autoMapImportColumns, EXCEL_IMPORT_SIZE_WARN_BYTES, isExcelImportFile, isImportDataFile, requiredUnmappedColumns, takePendingDroppedImport } from "@/lib/tableImport";
import { formatJobBytes, formatJobDuration } from "@/lib/jobProgress";
import type { ColumnInfo } from "@/types/database";
import * as api from "@/lib/api";
import { useExportTracker } from "@/composables/useExportTracker";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";

const IMPORT_ENCODING_KEY = "dbx.tableImport.encoding";
const SKIP_VALUE = "__skip__";

const { t } = useI18n();
const store = useConnectionStore();
const queryStore = useQueryStore();
const { toast } = useToast();
const { attachTask, updateTask } = useExportTracker();
const open = defineModel<boolean>("open", { default: false });

const props = defineProps<{
  prefillConnectionId?: string;
  prefillDatabase?: string;
  prefillSchema?: string;
  prefillTable?: string;
}>();

const targetColumns = ref<ColumnInfo[]>([]);
const preview = ref<api.TableImportPreview | null>(null);
const columnMapping = ref<Record<string, string>>({});
const loadingTarget = ref(false);
const loadingPreview = ref(false);
const importMode = ref<api.TableImportMode>("append");
const encoding = ref(localStorage.getItem(IMPORT_ENCODING_KEY) || "utf-8");
const batchSize = ref(500);
const running = ref(false);
const cancelling = ref(false);
const importId = ref("");
const progress = ref<api.TableImportProgress | null>(null);
const errorMessage = ref("");
const fileInput = ref<HTMLInputElement | null>(null);
const mappingExpanded = ref(false);
const truncateConfirmOpen = ref(false);
const showRefreshPrompt = ref(false);
const completedSummary = ref<{ rowsImported: number; elapsedMs: number } | null>(null);
const lastPickedFile = ref<string | File | null>(null);

const selectedConnection = computed(() =>
  props.prefillConnectionId ? store.getConfig(props.prefillConnectionId) : undefined,
);
const targetColumnNames = computed(() => targetColumns.value.map((column) => column.name));
const mappedColumns = computed<api.TableImportColumnMapping[]>(() => {
  const currentPreview = preview.value;
  if (!currentPreview) return [];
  return currentPreview.columns
    .map((sourceColumn) => ({
      sourceColumn,
      targetColumn: columnMapping.value[sourceColumn] ?? "",
    }))
    .filter((mapping) => mapping.targetColumn);
});
const mappedCount = computed(() => mappedColumns.value.length);
const canImport = computed(
  () =>
    !!preview.value &&
    !!props.prefillConnectionId &&
    !!props.prefillTable &&
    mappedColumns.value.length > 0 &&
    !running.value,
);
const requiredMissing = computed(() => requiredUnmappedColumns(targetColumns.value, mappedColumns.value));
const excelSizeWarning = computed(() => {
  const current = preview.value;
  if (!current || !isExcelImportFile(current.fileName, current.fileType)) return "";
  if (current.sizeBytes < EXCEL_IMPORT_SIZE_WARN_BYTES) return "";
  return t("tableImport.excelLargeHint", { size: formatJobBytes(current.sizeBytes) });
});
const targetLabel = computed(() => {
  const pieces = [
    selectedConnection.value?.name,
    props.prefillDatabase,
    props.prefillSchema,
    props.prefillTable,
  ].filter(Boolean);
  return pieces.join(" / ");
});
const progressActive = computed(() => running.value || !!progress.value);

function persistEncoding(value: string) {
  encoding.value = value;
  localStorage.setItem(IMPORT_ENCODING_KEY, value);
}

function resetState() {
  targetColumns.value = [];
  preview.value = null;
  columnMapping.value = {};
  importMode.value = "append";
  lastPickedFile.value = null;
  encoding.value = localStorage.getItem(IMPORT_ENCODING_KEY) || "utf-8";
  batchSize.value = 500;
  running.value = false;
  cancelling.value = false;
  importId.value = "";
  progress.value = null;
  errorMessage.value = "";
  mappingExpanded.value = false;
  showRefreshPrompt.value = false;
  completedSummary.value = null;
}

function applyAutoMapping() {
  const currentPreview = preview.value;
  if (!currentPreview) return;
  columnMapping.value = autoMapImportColumns(currentPreview.columns, targetColumnNames.value);
}

async function loadTargetColumns() {
  if (!props.prefillConnectionId || !props.prefillDatabase || !props.prefillTable) return;
  loadingTarget.value = true;
  errorMessage.value = "";
  try {
    await store.ensureConnected(props.prefillConnectionId);
    targetColumns.value = await api.getColumns(
      props.prefillConnectionId,
      props.prefillDatabase,
      props.prefillSchema || props.prefillDatabase,
      props.prefillTable,
    );
    applyAutoMapping();
  } catch (e: any) {
    errorMessage.value = String(e?.message || e);
  } finally {
    loadingTarget.value = false;
  }
}

async function previewSelectedImportFile(fileOrPath: string | File) {
  if (isTauriRuntime()) {
    return api.previewTableImportFile(fileOrPath as string, encoding.value);
  }
  const { previewTableImportFile } = await import("@/lib/http");
  return previewTableImportFile(fileOrPath as File, encoding.value);
}

async function loadPreview(fileOrPath: string | File) {
  lastPickedFile.value = fileOrPath;
  loadingPreview.value = true;
  errorMessage.value = "";
  completedSummary.value = null;
  showRefreshPrompt.value = false;
  try {
    preview.value = await previewSelectedImportFile(fileOrPath);
    applyAutoMapping();
    mappingExpanded.value = mappedColumns.value.length !== (preview.value?.columns.length || 0);
  } catch (e: any) {
    preview.value = null;
    columnMapping.value = {};
    errorMessage.value = String(e?.message || e);
  } finally {
    loadingPreview.value = false;
  }
}

async function selectFile() {
  if (!isTauriRuntime()) {
    fileInput.value?.click();
    return;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    filters: [
      { name: "Data files", extensions: ["csv", "tsv", "json", "xlsx", "xlsm", "xls"] },
      { name: "CSV", extensions: ["csv", "tsv"] },
      { name: "JSON", extensions: ["json"] },
      { name: "Excel", extensions: ["xlsx", "xlsm", "xls"] },
    ],
  });
  if (!selected || Array.isArray(selected)) return;

  await loadPreview(selected);
}

async function handleFileInputChange(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || running.value) return;
  await loadPreview(file);
}

function updateMapping(sourceColumn: string, value: any) {
  const target = String(value);
  columnMapping.value = {
    ...columnMapping.value,
    [sourceColumn]: target === SKIP_VALUE ? "" : target,
  };
}

function requestStartImport() {
  if (!canImport.value) return;
  if (requiredMissing.value.length) {
    errorMessage.value = t("tableImport.requiredColumns", {
      columns: requiredMissing.value.map((column) => column.name).join(", "),
    });
    mappingExpanded.value = true;
    return;
  }
  if (importMode.value === "truncate") {
    truncateConfirmOpen.value = true;
    return;
  }
  void startImport();
}

function onImportDragOver(event: DragEvent) {
  if (running.value || !event.dataTransfer) return;
  if (![...event.dataTransfer.types].includes("Files")) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "copy";
}

async function onImportDrop(event: DragEvent) {
  if (running.value) return;
  const file = event.dataTransfer?.files?.[0];
  if (!file || !isImportDataFile(file)) return;
  event.preventDefault();
  const path = (file as File & { path?: string }).path;
  await loadPreview(isTauriRuntime() && path ? path : file);
}

async function startImport() {
  const currentPreview = preview.value;
  if (!canImport.value || !currentPreview || !props.prefillConnectionId || !props.prefillTable) return;
  running.value = true;
  cancelling.value = false;
  errorMessage.value = "";
  showRefreshPrompt.value = false;
  completedSummary.value = null;
  importId.value = uuid();
  progress.value = {
    importId: importId.value,
    status: "running",
    rowsImported: 0,
    totalRows: currentPreview.totalRows,
    elapsedMs: 0,
    bytesRead: 0,
    bytesTotal: currentPreview.sizeBytes,
  };

  try {
    const summary = await api.importTableFile(
      {
        importId: importId.value,
        connectionId: props.prefillConnectionId,
        database: props.prefillDatabase || "",
        schema: props.prefillSchema || "",
        table: props.prefillTable,
        filePath: currentPreview.filePath,
        mappings: mappedColumns.value,
        mode: importMode.value,
        batchSize: Math.max(1, Number(batchSize.value) || 500),
        totalRows: currentPreview.totalRows || null,
        encoding: encoding.value,
      },
      (nextProgress) => {
        progress.value = nextProgress;
        updateTask(importId.value, {
          rowsExported: nextProgress.rowsImported,
          totalRows: nextProgress.totalRows || null,
          elapsedMs: nextProgress.elapsedMs ?? 0,
          status: nextProgress.status,
          errorMessage: nextProgress.error || null,
        });
      },
    );
    const elapsedMs = progress.value?.elapsedMs ?? 0;
    completedSummary.value = { rowsImported: summary.rowsImported, elapsedMs };
    updateTask(importId.value, {
      rowsExported: summary.rowsImported,
      elapsedMs,
      status: "done",
    });
    if (open.value) {
      toast(t("tableImport.successDetail", { count: summary.rowsImported, time: formatJobDuration(elapsedMs) }), 3500);
    }
    showRefreshPrompt.value = true;
  } catch (e: any) {
    errorMessage.value = String(e?.message || e);
    updateTask(importId.value, {
      status: "error",
      errorMessage: errorMessage.value,
    });
  } finally {
    running.value = false;
    cancelling.value = false;
  }
}

function minimizeImport() {
  if (!importId.value) return;
  attachTask({
    exportId: importId.value,
    tableName: props.prefillTable || t("tableImport.title"),
    format: "import",
    filePath: preview.value?.fileName ?? "",
    rowsExported: progress.value?.rowsImported ?? 0,
    totalRows: progress.value?.totalRows || null,
    elapsedMs: progress.value?.elapsedMs ?? 0,
    status: progress.value?.status || "running",
    errorMessage: progress.value?.error || errorMessage.value || null,
    kind: "import",
    notifyOnComplete: true,
  });
  open.value = false;
}

function handleOpenChange(nextOpen: boolean) {
  if (!nextOpen && running.value) {
    minimizeImport();
    return;
  }
  open.value = nextOpen;
}

async function cancelImport() {
  if (!importId.value) return;
  cancelling.value = true;
  await api.cancelTableImport(importId.value);
}

function refreshCurrentTable() {
  void queryStore.executeCurrentTab();
  showRefreshPrompt.value = false;
  open.value = false;
}

watch(
  open,
  (value) => {
    if (!value || running.value) return;
    resetState();
    void loadTargetColumns();
    const pending = takePendingDroppedImport();
    if (pending) void loadPreview(pending);
  },
  { immediate: true },
);

watch(encoding, () => {
  if (lastPickedFile.value && !running.value) {
    void loadPreview(lastPickedFile.value);
  }
});
</script>

<template>
  <Dialog :open="open" @update:open="handleOpenChange">
    <DialogScrollContent
      class="sm:max-w-[640px]"
      :trap-focus="false"
      @interact-outside.prevent
      @dragover="onImportDragOver"
      @drop="onImportDrop"
    >
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2">
          <FileUp class="h-4 w-4" />
          {{ t("tableImport.title") }}
        </DialogTitle>
      </DialogHeader>

      <div class="space-y-4 py-2">
        <div class="grid grid-cols-[1fr_auto] gap-2">
          <input
            ref="fileInput"
            type="file"
            accept=".csv,.tsv,.json,.xlsx,.xlsm,.xls"
            class="hidden"
            @change="handleFileInputChange"
          />
          <div
            class="min-w-0 rounded-md border border-dashed bg-muted/20 px-3 py-2"
            @dragover="onImportDragOver"
            @drop="onImportDrop"
          >
            <div class="truncate text-xs text-muted-foreground">{{ t("tableImport.target") }}</div>
            <div class="truncate text-sm font-medium">
              {{ targetLabel || t("editor.noDatabase") }}
            </div>
            <div class="mt-1 text-[11px] text-muted-foreground">{{ t("tableImport.dropHint") }}</div>
          </div>
          <Button variant="outline" size="sm" :disabled="running || loadingPreview" @click="selectFile">
            <Loader2 v-if="loadingPreview" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            <Upload v-else class="mr-1.5 h-3.5 w-3.5" />
            {{ t("tableImport.selectFile") }}
          </Button>
        </div>

        <div v-if="preview" class="grid grid-cols-2 gap-2 text-xs">
          <div class="rounded-md border px-3 py-2">
            <div class="text-muted-foreground">{{ t("tableImport.file") }}</div>
            <div class="truncate font-medium" :title="preview.fileName">{{ preview.fileName }}</div>
          </div>
          <div class="rounded-md border px-3 py-2">
            <div class="text-muted-foreground">{{ t("tableImport.mapped") }}</div>
            <div class="font-medium">
              {{ t("tableImport.mappedAuto", { mapped: mappedCount, total: preview.columns.length }) }}
            </div>
          </div>
        </div>

        <div v-if="preview" class="grid grid-cols-3 gap-3">
          <div class="space-y-1.5">
            <Label class="text-xs">{{ t("tableImport.mode") }}</Label>
            <Select :model-value="importMode" :disabled="running" @update:model-value="(value: any) => (importMode = value)">
              <SelectTrigger class="h-8 text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="append">{{ t("tableImport.append") }}</SelectItem>
                <SelectItem value="truncate">{{ t("tableImport.truncate") }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{{ t("tableImport.encoding") }}</Label>
            <Select :model-value="encoding" :disabled="running" @update:model-value="(value: any) => persistEncoding(String(value))">
              <SelectTrigger class="h-8 text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="utf-8">{{ t("tableImport.encodingUtf8") }}</SelectItem>
                <SelectItem value="gbk">{{ t("tableImport.encodingGbk") }}</SelectItem>
                <SelectItem value="gb18030">{{ t("tableImport.encodingGb18030") }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{{ t("transfer.batchSize") }}</Label>
            <Input v-model.number="batchSize" type="number" min="1" class="h-8 text-xs" :disabled="running" />
          </div>
        </div>

        <div v-if="excelSizeWarning" class="rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-700 dark:text-amber-400">
          {{ excelSizeWarning }}
        </div>
        <div v-if="requiredMissing.length && preview" class="rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-700 dark:text-amber-400">
          {{ t("tableImport.requiredColumns", { columns: requiredMissing.map((column) => column.name).join(", ") }) }}
        </div>

        <div v-if="preview" class="rounded-md border">
          <button
            type="button"
            class="flex w-full items-center justify-between px-3 py-2 text-xs font-medium"
            @click="mappingExpanded = !mappingExpanded"
          >
            <span>{{ t("tableImport.mapping") }}</span>
            <span class="text-muted-foreground">{{ mappingExpanded ? t("common.close") : t("tableImport.mapped") }}</span>
          </button>
          <div v-if="mappingExpanded" class="max-h-[220px] overflow-auto border-t p-2">
            <div
              v-for="sourceColumn in preview.columns"
              :key="sourceColumn"
              class="grid grid-cols-[1fr_1fr] items-center gap-2 py-1"
            >
              <div class="truncate font-mono text-xs" :title="sourceColumn">{{ sourceColumn }}</div>
              <Select
                :model-value="columnMapping[sourceColumn] || SKIP_VALUE"
                :disabled="running"
                @update:model-value="(value: any) => updateMapping(sourceColumn, value)"
              >
                <SelectTrigger class="h-7 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem :value="SKIP_VALUE">{{ t("tableImport.skipColumn") }}</SelectItem>
                  <SelectItem v-for="column in targetColumns" :key="column.name" :value="column.name">
                    {{ column.name }}
                    <span v-if="column.is_primary_key" class="text-muted-foreground"> PK</span>
                    <span v-if="column.is_nullable === false" class="text-muted-foreground"> *</span>
                    <span class="text-muted-foreground"> {{ column.data_type }}</span>
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
        </div>

        <JobProgressPanel
          v-if="progressActive && progress"
          :rows-done="progress.rowsImported"
          :total-rows="progress.totalRows || null"
          :bytes-read="progress.bytesRead"
          :bytes-total="progress.bytesTotal"
          :elapsed-ms="progress.elapsedMs ?? 0"
          :status="progress.status"
          :error-message="progress.error"
          :running-label="t('tableImport.progress')"
          :done-label="
            completedSummary
              ? t('tableImport.successDetail', {
                  count: completedSummary.rowsImported,
                  time: formatJobDuration(completedSummary.elapsedMs),
                })
              : t('jobProgress.done')
          "
        />

        <div
          v-if="showRefreshPrompt && !running"
          class="flex items-center justify-between gap-2 rounded-md border bg-muted/20 px-3 py-2 text-xs"
        >
          <span>{{ t("tableImport.refreshPrompt") }}</span>
          <Button size="sm" class="h-7" @click="refreshCurrentTable">{{ t("tableImport.refreshTable") }}</Button>
        </div>

        <div v-if="loadingTarget" class="flex items-center gap-2 text-xs text-muted-foreground">
          <Loader2 class="h-3.5 w-3.5 animate-spin" />
          {{ t("common.loading") }}
        </div>
        <div
          v-if="errorMessage"
          class="rounded-md border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
        >
          {{ errorMessage }}
        </div>
      </div>

      <DialogFooter>
        <template v-if="running">
          <Button variant="outline" @click="minimizeImport">
            {{ t("exportProgress.runInBackground") }}
          </Button>
          <Button variant="destructive" :disabled="cancelling" @click="cancelImport">
            <Loader2 v-if="cancelling" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            <Square v-else class="mr-1.5 h-3.5 w-3.5 fill-current" />
            {{ t("sqlFile.cancel") }}
          </Button>
        </template>
        <template v-else>
          <Button variant="outline" @click="open = false">
            <X class="mr-1.5 h-3.5 w-3.5" />
            {{ t("dangerDialog.cancel") }}
          </Button>
          <Button :disabled="!canImport" @click="requestStartImport">
            <Upload class="mr-1.5 h-3.5 w-3.5" />
            {{ t("tableImport.start") }}
          </Button>
        </template>
      </DialogFooter>
    </DialogScrollContent>
  </Dialog>

  <DangerConfirmDialog
    v-model:open="truncateConfirmOpen"
    :title="t('tableImport.truncateConfirmTitle')"
    :message="t('tableImport.truncateConfirm', { table: props.prefillTable || '' })"
    :confirm-label="t('tableImport.start')"
    @confirm="startImport"
  />
</template>
