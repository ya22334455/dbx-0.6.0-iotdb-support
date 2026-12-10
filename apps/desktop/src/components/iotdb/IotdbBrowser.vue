<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  ChevronDown,
  ChevronRight,
  Database,
  Download,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Send,
  Square,
  Trash2,
  Upload,
} from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import DataGrid from "@/components/grid/DataGrid.vue";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import QueryChart from "@/components/chart/QueryChart.vue";
import * as api from "@/lib/api";
import { formatCsv, type ExportCellValue } from "@/lib/exportFormats";
import { createQueryPageExportWriter } from "@/lib/queryResultPageExport";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { buildXlsxWorkbook } from "@/lib/xlsxExport";
import type { QueryResult } from "@/types/database";
import type { IotdbDatabaseInfo, IotdbDeviceInfo, IotdbMeasurementValue, IotdbTimeseriesInfo } from "@/lib/tauri";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useToast } from "@/composables/useToast";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
}>();

type DeviceTab = "structure" | "preview";
type PreviewView = "table" | "chart";

const { toast } = useToast();
const { t } = useI18n();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { sizes: iotdbMainSizes, onResized: onIotdbMainResized } = useSplitPaneSizes("dbx-split:iotdb-main", [28, 72]);

const exporting = ref(false);
const exportCancelRequested = ref(false);
const exportedRowCount = ref(0);
const exportFormatLabel = ref("");

const databases = ref<IotdbDatabaseInfo[]>([]);
const devices = ref<IotdbDeviceInfo[]>([]);
const deviceTimeseries = ref<IotdbTimeseriesInfo[]>([]);
const previewResult = ref<QueryResult | null>(null);
const loadingDatabases = ref(false);
const loadingDatabase = ref(false);
const loadingDevice = ref(false);
const loadingMoreDevices = ref(false);
const loadingMoreFields = ref(false);
const loadingPreview = ref(false);
const writing = ref(false);
const error = ref("");

const selectedDatabase = ref("");
const selectedDevice = ref<IotdbDeviceInfo | null>(null);
const deviceTab = ref<DeviceTab>("structure");
const previewPath = ref("root");
const previewWhere = ref("");
const previewLimitInput = ref("100");
const metadataLimitInput = ref("100");
const previewView = ref<PreviewView>("table");
const previewPageOffset = ref(0);
const previewPageLimit = ref(100);
const databaseSearchInput = ref("");
const deviceSearchInput = ref("");
const fieldSearchInput = ref("");
const lastPreviewSql = ref("");
const deviceOffset = ref(0);
const deviceHasMore = ref(false);
const fieldOffset = ref(0);
const fieldHasMore = ref(false);

const createOpen = ref(false);
const createPath = ref("");
const createDataType = ref("DOUBLE");
const createEncoding = ref("GORILLA");
const createCompression = ref("SNAPPY");
const createAlias = ref("");
const createTags = ref("");
const createAttributes = ref("");
const createAlignedOpen = ref(false);
const createAlignedDevice = ref("");
const createAlignedMeasurements = ref("temperature|DOUBLE|GORILLA|SNAPPY");

const insertDevice = ref("");
const insertTimestamp = ref("now()");
const insertMeasurements = ref("temperature=21.5");

const ttlOpen = ref(false);
const ttlPath = ref("");
const ttlMs = ref("");
const csvImportOpen = ref(false);
const csvImportFilePath = ref("");
const csvImportDevice = ref("");
const csvImportTimestampColumn = ref("time");
const csvImportBatchSize = ref("500");

const deleteTimeseriesOpen = ref(false);
const deleteTimeseriesPath = ref("");
const deleteDataOpen = ref(false);
const deleteDataPath = ref("");
const deleteDataWhere = ref("");

const emptyResult = computed<QueryResult>(() => ({
  columns: [],
  rows: [],
  affected_rows: 0,
  execution_time_ms: 0,
  truncated: false,
}));

const metadataLimit = computed(() => parseLimit(metadataLimitInput.value, 100));

const previewLimit = computed(() => parseLimit(previewLimitInput.value, 100));

const selectedDatabaseInfo = computed(
  () => databases.value.find((database) => database.name === selectedDatabase.value) ?? null,
);

const filteredDatabases = computed(() => {
  const keyword = databaseSearchInput.value.trim().toLowerCase();
  if (!keyword) return databases.value;
  return databases.value.filter((database) => database.name.toLowerCase().includes(keyword));
});

const filteredDevices = computed(() => {
  const keyword = deviceSearchInput.value.trim().toLowerCase();
  if (!keyword) return devices.value;
  return devices.value.filter((device) => device.path.toLowerCase().includes(keyword));
});

const filteredDeviceTimeseries = computed(() => {
  const keyword = fieldSearchInput.value.trim().toLowerCase();
  if (!keyword) return deviceTimeseries.value;
  return deviceTimeseries.value.filter((series) => {
    return (
      measurementName(series).toLowerCase().includes(keyword) ||
      series.path.toLowerCase().includes(keyword) ||
      (series.dataType ?? "").toLowerCase().includes(keyword)
    );
  });
});

const previewSql = computed(() => {
  const path = previewPath.value.trim() || selectedDevice.value?.path || selectedDatabase.value || "root";
  const where = previewWhere.value.trim();
  const offset = previewPageOffset.value;
  const paging = offset > 0 ? ` LIMIT ${previewLimit.value} OFFSET ${offset}` : ` LIMIT ${previewLimit.value}`;
  return (
    lastPreviewSql.value || (where ? `SELECT * FROM ${path} WHERE ${where}${paging}` : `SELECT * FROM ${path}${paging}`)
  );
});

const selectedTitle = computed(
  () => selectedDevice.value?.path || selectedDatabase.value || t("iotdbBrowser.selectedTitleDefault"),
);

const previewKnownTotalRows = computed(() => {
  const result = previewResult.value;
  if (!result || result.has_more === true) return undefined;
  return previewPageOffset.value + result.rows.length;
});

function parseLimit(value: string, fallback: number): number {
  const parsed = Number(value.trim());
  return Number.isFinite(parsed) && parsed > 0 ? Math.floor(parsed) : fallback;
}

function parsePairs(value: string): [string, string][] {
  return value
    .split(/[,\n]/)
    .map((item) => item.trim())
    .filter(Boolean)
    .map((item) => {
      const index = item.indexOf("=");
      if (index <= 0) throw new Error(t("iotdbBrowser.keyValueFormatError"));
      return [item.slice(0, index).trim(), item.slice(index + 1).trim()];
    });
}

function parseMeasurements(value: string): IotdbMeasurementValue[] {
  return parsePairs(value).map(([measurement, measurementValue]) => ({ measurement, value: measurementValue }));
}

function measurementName(series: IotdbTimeseriesInfo): string {
  const devicePath = selectedDevice.value?.path;
  if (devicePath && series.path.startsWith(`${devicePath}.`)) {
    return series.path.slice(devicePath.length + 1);
  }
  return series.path.split(".").filter(Boolean).pop() || series.path;
}

function selectedDeviceMeasurementBadge(devicePath: string): string {
  if (selectedDevice.value?.path !== devicePath) return "";
  const count = deviceTimeseries.value.length;
  return count > 0 ? `${count}${fieldHasMore.value ? "+" : ""}` : "";
}

function parsePositiveInteger(value: string, label: string): number {
  const parsed = Number(value.trim());
  if (!Number.isInteger(parsed) || parsed <= 0) {
    throw new Error(`${label} must be a positive integer`);
  }
  return parsed;
}

function parseAlignedMeasurements(value: string) {
  return value
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const parts = line.split("|").map((part) => part.trim());
      if (parts.length !== 4 || parts.some((part) => !part)) {
        throw new Error("Aligned measurement format must be measurement|dataType|encoding|compression");
      }
      return {
        measurement: parts[0],
        dataType: parts[1],
        encoding: parts[2],
        compression: parts[3],
      };
    });
}

function previewPathLabel(): string {
  return previewPath.value.trim() || selectedDevice.value?.path || selectedDatabase.value || "root";
}

async function loadDatabases() {
  loadingDatabases.value = true;
  error.value = "";
  try {
    databases.value = await api.iotdbListDatabases(props.connectionId);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingDatabases.value = false;
  }
}

async function selectDatabase(database: IotdbDatabaseInfo) {
  selectedDatabase.value = database.name;
  selectedDevice.value = null;
  previewResult.value = null;
  deviceTimeseries.value = [];
  fieldOffset.value = 0;
  fieldHasMore.value = false;
  previewPath.value = database.name;
  createPath.value ||= `${database.name}.device1.temperature`;
  insertDevice.value ||= `${database.name}.device1`;
  await loadSelectedDatabase(true);
}

function mergeDevices(current: IotdbDeviceInfo[], incoming: IotdbDeviceInfo[]): IotdbDeviceInfo[] {
  const seen = new Set(current.map((device) => device.path));
  const merged = current.slice();
  for (const device of incoming) {
    if (!seen.has(device.path)) {
      seen.add(device.path);
      merged.push(device);
    }
  }
  return merged;
}

function mergeTimeseries(current: IotdbTimeseriesInfo[], incoming: IotdbTimeseriesInfo[]): IotdbTimeseriesInfo[] {
  const seen = new Set(current.map((series) => series.path));
  const merged = current.slice();
  for (const series of incoming) {
    if (!seen.has(series.path)) {
      seen.add(series.path);
      merged.push(series);
    }
  }
  return merged;
}

async function loadSelectedDatabase(reset = true) {
  if (!selectedDatabase.value) return;
  if (reset) {
    deviceOffset.value = 0;
    deviceHasMore.value = false;
    devices.value = [];
  }
  loadingDatabase.value = reset;
  loadingMoreDevices.value = !reset;
  error.value = "";
  try {
    const offset = reset ? 0 : deviceOffset.value;
    const nextDevices = await api.iotdbListDevices(
      props.connectionId,
      selectedDatabase.value,
      metadataLimit.value,
      offset,
    );
    devices.value = reset ? nextDevices : mergeDevices(devices.value, nextDevices);
    deviceOffset.value = offset + nextDevices.length;
    deviceHasMore.value = nextDevices.length >= metadataLimit.value;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingDatabase.value = false;
    loadingMoreDevices.value = false;
  }
}

async function selectDevice(device: IotdbDeviceInfo) {
  selectedDevice.value = device;
  deviceTab.value = "structure";
  previewPath.value = device.path;
  previewResult.value = null;
  insertDevice.value = device.path;
  await loadSelectedDevice(true);
}

async function loadSelectedDevice(reset = true) {
  if (!selectedDevice.value) return;
  if (reset) {
    fieldOffset.value = 0;
    fieldHasMore.value = false;
    deviceTimeseries.value = [];
  }
  loadingDevice.value = reset;
  loadingMoreFields.value = !reset;
  error.value = "";
  try {
    const offset = reset ? 0 : fieldOffset.value;
    const nextTimeseries = await api.iotdbListTimeseries(
      props.connectionId,
      selectedDevice.value.path,
      metadataLimit.value,
      offset,
    );
    deviceTimeseries.value = reset ? nextTimeseries : mergeTimeseries(deviceTimeseries.value, nextTimeseries);
    fieldOffset.value = offset + nextTimeseries.length;
    fieldHasMore.value = nextTimeseries.length >= metadataLimit.value;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingDevice.value = false;
    loadingMoreFields.value = false;
  }
}

async function previewData(path = previewPath.value, offset = 0, limit = previewLimit.value) {
  const queryPath = path.trim();
  if (!queryPath) {
    error.value = t("iotdbBrowser.pathRequired");
    return;
  }
  previewPath.value = queryPath;
  previewPageOffset.value = Math.max(0, offset);
  previewPageLimit.value = Math.max(1, limit);
  previewLimitInput.value = String(previewPageLimit.value);
  deviceTab.value = "preview";
  loadingPreview.value = true;
  error.value = "";
  previewResult.value = null;
  lastPreviewSql.value = "";
  try {
    const response = await api.iotdbPreviewData(props.connectionId, {
      path: queryPath,
      limit: previewPageLimit.value,
      offset: previewPageOffset.value,
      whereClause: previewWhere.value.trim() || null,
      timeseriesPaths: loadedTimeseriesPathsForPreview(queryPath),
    });
    previewResult.value = response.result;
    lastPreviewSql.value = response.sql;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    previewResult.value = null;
    lastPreviewSql.value = "";
  } finally {
    loadingPreview.value = false;
  }
}

async function paginatePreview(offset: number, limit: number) {
  await previewData(previewPath.value, offset, limit);
}

function previewTimeseries(series: IotdbTimeseriesInfo) {
  previewWhere.value = "";
  void previewData(series.path);
}

function openCreateTimeseries() {
  if (!createPath.value.trim()) createPath.value = `${selectedDatabase.value || "root"}.device1.temperature`;
  createOpen.value = true;
}

function openCreateAlignedTimeseries() {
  createAlignedDevice.value = selectedDevice.value?.path || selectedDatabase.value || "root.sg.device1";
  createAlignedOpen.value = true;
}

function loadedTimeseriesPathsForPreview(path: string): string[] | null {
  if (!selectedDevice.value || deviceTimeseries.value.length === 0) return null;
  const devicePath = selectedDevice.value.path;
  if (path !== devicePath && !path.startsWith(`${devicePath}.`)) return null;
  return deviceTimeseries.value.map((series) => series.path);
}

function openSetTtl() {
  ttlPath.value = selectedDatabase.value || previewPathLabel();
  ttlMs.value = selectedDatabaseInfo.value?.ttl || "";
  ttlOpen.value = true;
}

function openImportCsv() {
  csvImportDevice.value =
    selectedDevice.value?.path || insertDevice.value || `${selectedDatabase.value || "root.sg"}.device1`;
  csvImportOpen.value = true;
}

function openDeleteTimeseries(series: IotdbTimeseriesInfo) {
  deleteTimeseriesPath.value = series.path;
  deleteTimeseriesOpen.value = true;
}

function openDeleteData() {
  deleteDataPath.value = previewPathLabel();
  deleteDataOpen.value = true;
}

async function createTimeseries() {
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbCreateTimeseries(props.connectionId, {
      path: createPath.value.trim(),
      dataType: createDataType.value.trim(),
      encoding: createEncoding.value.trim(),
      compression: createCompression.value.trim(),
      alias: createAlias.value.trim() || null,
      tags: parsePairs(createTags.value),
      attributes: parsePairs(createAttributes.value),
    });
    createOpen.value = false;
    toast(t("iotdbBrowser.timeseriesCreated", { path: createPath.value.trim() }));
    await loadSelectedDatabase(true);
    await loadSelectedDevice(true);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function createAlignedTimeseries() {
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbCreateAlignedTimeseries(props.connectionId, {
      device: createAlignedDevice.value.trim(),
      measurements: parseAlignedMeasurements(createAlignedMeasurements.value),
    });
    createAlignedOpen.value = false;
    toast(`已创建对齐时序: ${createAlignedDevice.value.trim()}`);
    await loadSelectedDatabase(true);
    await loadSelectedDevice(true);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function setTtl() {
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbSetTtl(props.connectionId, {
      path: ttlPath.value.trim(),
      ttlMs: parsePositiveInteger(ttlMs.value, "TTL"),
    });
    ttlOpen.value = false;
    toast(`已更新 TTL: ${ttlPath.value.trim()}`);
    await loadDatabases();
    if (selectedDatabase.value) await loadSelectedDatabase(true);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function chooseCsvImportFile() {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  });
  if (Array.isArray(selected)) return;
  csvImportFilePath.value = selected || "";
}

async function importCsv() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `IoTDB import CSV to ${csvImportDevice.value.trim()}`,
      onUnlocked: () => {
        void importCsv();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  writing.value = true;
  error.value = "";
  try {
    const summary = await api.iotdbImportCsv(props.connectionId, {
      device: csvImportDevice.value.trim(),
      filePath: csvImportFilePath.value.trim(),
      timestampColumn: csvImportTimestampColumn.value.trim(),
      batchSize: parsePositiveInteger(csvImportBatchSize.value, "Batch size"),
    });
    csvImportOpen.value = false;
    toast(`CSV 导入完成，共写入 ${summary.rowsInserted} 行`);
    await previewData(csvImportDevice.value.trim());
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

type IotdbExportFormat = "csv" | "json" | "xlsx";

function iotdbExportDefaultFilename(format: IotdbExportFormat, fullRange: boolean): string {
  const base = previewPathLabel().replace(/[^a-zA-Z0-9._-]+/g, "_") || "iotdb-data";
  const scope = fullRange ? "all" : "page";
  const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
  return `${base}-${scope}-${stamp}.${format}`;
}

async function pickExportTarget(format: IotdbExportFormat, fullRange: boolean): Promise<string | null> {
  const filename = iotdbExportDefaultFilename(format, fullRange);
  if (!isTauriRuntime(globalThis)) return filename;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const filterName = format === "xlsx" ? "Excel Workbook" : format.toUpperCase();
  const chosen = await save({
    defaultPath: filename,
    filters: [{ name: filterName, extensions: [format] }],
  });
  return chosen || null;
}

async function writeExportBlobOrNative(
  targetPath: string,
  content: string | Uint8Array,
  mimeType: string,
): Promise<void> {
  if (isTauriRuntime(globalThis)) {
    const { writeFile, writeTextFile } = await import("@tauri-apps/plugin-fs");
    if (typeof content === "string") {
      await writeTextFile(targetPath, content);
    } else {
      await writeFile(targetPath, content);
    }
    return;
  }
  const blob =
    typeof content === "string"
      ? new Blob([content], { type: mimeType })
      : new Blob([new Uint8Array(content)], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = targetPath;
  link.click();
  URL.revokeObjectURL(url);
}

function cancelIotdbExport() {
  exportCancelRequested.value = true;
}

async function exportPreviewPage(format: IotdbExportFormat) {
  const result = previewResult.value;
  if (!result) return;
  error.value = "";
  try {
    const targetPath = await pickExportTarget(format, false);
    if (!targetPath) return;
    if (format === "csv") {
      if (isTauriRuntime(globalThis)) {
        await api.exportQueryResultCsv(targetPath, result.columns, result.rows);
      } else {
        await writeExportBlobOrNative(
          targetPath,
          formatCsv(result.columns, result.rows as ExportCellValue[][]),
          "text/csv;charset=utf-8",
        );
      }
    } else if (format === "json") {
      const records = result.rows.map((row) => {
        const obj: Record<string, unknown> = {};
        result.columns.forEach((col, i) => {
          obj[col] = row[i] ?? null;
        });
        return obj;
      });
      await writeExportBlobOrNative(targetPath, JSON.stringify(records, null, 2), "application/json;charset=utf-8");
    } else {
      const bytes = buildXlsxWorkbook({
        sheetName: previewPathLabel().split(".").pop() || "IoTDB",
        columns: result.columns,
        rows: result.rows as ExportCellValue[][],
      });
      await writeExportBlobOrNative(
        targetPath,
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      );
    }
    toast(`已导出当前页 ${result.rows.length} 行 (${format.toUpperCase()})`);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  }
}

async function exportFullRange(format: IotdbExportFormat) {
  const path = previewPath.value.trim() || selectedDevice.value?.path || selectedDatabase.value;
  if (!path || exporting.value) return;
  error.value = "";
  const targetPath = await pickExportTarget(format, true);
  if (!targetPath) return;

  exporting.value = true;
  exportCancelRequested.value = false;
  exportedRowCount.value = 0;
  exportFormatLabel.value = format.toUpperCase();

  const pageSize = 2000;
  const whereClause = previewWhere.value.trim() || undefined;
  const timeseriesPaths =
    selectedDevice.value?.path === path && deviceTimeseries.value.length > 0 && !fieldHasMore.value
      ? deviceTimeseries.value.map((s) => s.path)
      : undefined;

  let offset = 0;
  let totalRows = 0;
  let columns: string[] = [];
  const xlsxRows: ExportCellValue[][] = [];
  const pageWriter =
    format === "csv" || format === "json"
      ? createQueryPageExportWriter({
          filePath: targetPath,
          format,
          databaseType: "iotdb",
          tableName: path,
        })
      : null;

  try {
    while (!exportCancelRequested.value) {
      const response = await api.iotdbPreviewData(props.connectionId, {
        path,
        limit: pageSize,
        offset,
        whereClause,
        timeseriesPaths,
      });
      const page = response.result;
      if (!columns.length) columns = page.columns;
      if (page.rows.length === 0) {
        if (offset === 0 && pageWriter) {
          await pageWriter.writePage(columns, []);
        }
        break;
      }
      if (pageWriter) {
        await pageWriter.writePage(columns, page.rows);
      } else {
        for (const row of page.rows) {
          xlsxRows.push(row as ExportCellValue[]);
        }
      }
      totalRows += page.rows.length;
      exportedRowCount.value = totalRows;
      offset += page.rows.length;
      if (page.has_more === false || page.rows.length < pageSize) {
        break;
      }
    }

    if (pageWriter) {
      await pageWriter.finish();
    } else if (!exportCancelRequested.value || xlsxRows.length > 0) {
      const bytes = buildXlsxWorkbook({
        sheetName: path.split(".").pop() || "IoTDB",
        columns,
        rows: xlsxRows,
      });
      await writeExportBlobOrNative(
        targetPath,
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      );
    }

    toast(
      exportCancelRequested.value
        ? `已停止导出，已写入 ${totalRows} 行 (${format.toUpperCase()})`
        : `全量导出完成，共 ${totalRows} 行 (${format.toUpperCase()})`,
      2600,
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    exporting.value = false;
    exportCancelRequested.value = false;
  }
}

async function insertRecord() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `IoTDB insert record into ${insertDevice.value.trim()}`,
      onUnlocked: () => {
        void insertRecord();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbInsertRecord(props.connectionId, {
      device: insertDevice.value.trim(),
      timestamp: insertTimestamp.value.trim(),
      measurements: parseMeasurements(insertMeasurements.value),
    });
    toast(t("iotdbBrowser.recordInserted", { device: insertDevice.value.trim() }));
    await previewData(insertDevice.value.trim());
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function deleteTimeseries() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `IoTDB delete timeseries ${deleteTimeseriesPath.value.trim()}`,
      onUnlocked: () => {
        void deleteTimeseries();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbDeleteTimeseries(props.connectionId, deleteTimeseriesPath.value.trim());
    deleteTimeseriesOpen.value = false;
    toast(t("iotdbBrowser.timeseriesDeleted", { path: deleteTimeseriesPath.value.trim() }));
    await loadSelectedDatabase(true);
    await loadSelectedDevice(true);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function deleteData() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `IoTDB delete data ${deleteDataPath.value.trim()}`,
      onUnlocked: () => {
        void deleteData();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  writing.value = true;
  error.value = "";
  try {
    await api.iotdbDeleteData(props.connectionId, {
      path: deleteDataPath.value.trim(),
      whereClause: deleteDataWhere.value.trim(),
    });
    deleteDataOpen.value = false;
    toast(t("iotdbBrowser.dataDeleted", { path: deleteDataPath.value.trim() }));
    await previewData(deleteDataPath.value.trim());
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

onMounted(() => {
  void loadDatabases();
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onIotdbMainResized">
      <Pane :size="iotdbMainSizes[0]" :min-size="16" class="min-h-0">
        <aside class="h-full min-h-0 border-r bg-muted/10 flex flex-col">
          <div class="h-11 shrink-0 border-b px-3 flex items-center gap-2">
            <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ t("iotdbBrowser.dataList") }}</span>
            <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingDatabases" @click="loadDatabases">
              <Loader2 v-if="loadingDatabases" class="h-3.5 w-3.5 animate-spin" />
              <RefreshCw v-else class="h-3.5 w-3.5" />
              {{ t("iotdbBrowser.load") }}
            </Button>
          </div>

          <div class="shrink-0 border-b p-2">
            <div class="relative">
              <Search
                class="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
              />
              <Input
                v-model="databaseSearchInput"
                class="h-8 pl-7"
                :placeholder="t('iotdbBrowser.databaseSearchPlaceholder')"
              />
            </div>
          </div>

          <div class="min-h-0 flex-1 overflow-auto">
            <button
              v-for="database in filteredDatabases"
              :key="database.name"
              type="button"
              class="grid w-full grid-cols-[1rem_minmax(0,1fr)_auto] items-center gap-2 border-l-2 border-transparent px-3 py-2 text-left text-xs transition-colors hover:bg-accent"
              :class="{
                'border-primary bg-primary/10 text-foreground shadow-[inset_0_0_0_1px_hsl(var(--primary)/0.12)]':
                  selectedDatabase === database.name && !selectedDevice,
              }"
              @click="selectDatabase(database)"
            >
              <ChevronRight
                class="h-3 w-3 text-muted-foreground transition-transform"
                :class="{ 'rotate-90': selectedDatabase === database.name }"
              />
              <span class="truncate font-mono">{{ database.name }}</span>
              <Database class="h-3.5 w-3.5 text-muted-foreground" />
            </button>

            <div v-if="selectedDatabase" class="border-y bg-background/50 py-1">
              <button
                v-for="device in filteredDevices"
                :key="device.path"
                type="button"
                class="grid w-full grid-cols-[1.25rem_minmax(0,1fr)_auto] items-center gap-2 border-l-2 border-transparent px-3 py-1.5 text-left text-xs transition-colors hover:bg-accent"
                :class="{
                  'border-primary bg-primary/10 text-foreground shadow-[inset_0_0_0_1px_hsl(var(--primary)/0.12)]':
                    selectedDevice?.path === device.path,
                }"
                @click="selectDevice(device)"
              >
                <span class="ml-1 h-2 w-2 rounded-full border border-cyan-500" />
                <span class="truncate font-mono">{{ device.path }}</span>
                <span class="text-muted-foreground tabular-nums">{{
                  selectedDeviceMeasurementBadge(device.path)
                }}</span>
              </button>
            </div>
          </div>
        </aside>
      </Pane>
      <Pane :size="iotdbMainSizes[1]" :min-size="35" class="min-h-0">
        <main class="h-full min-h-0 bg-muted/20 p-4 overflow-auto">
          <div
            v-if="error"
            class="mb-3 flex max-h-24 items-start gap-2 overflow-auto border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            <span class="min-w-0 flex-1 break-all">{{ error }}</span>
            <button
              type="button"
              class="shrink-0 rounded px-1.5 text-xs leading-none hover:bg-destructive/15"
              title="关闭报错提示"
              @click="error = ''"
            >
              ×
            </button>
          </div>

          <section class="mb-4 border bg-background px-8 py-6 shadow-sm">
            <div class="flex items-center gap-3">
              <div class="min-w-0 flex-1">
                <h2 class="truncate text-lg font-semibold">{{ selectedTitle }}</h2>
                <div class="mt-2 flex flex-wrap gap-x-6 gap-y-1 text-xs text-muted-foreground">
                  <span>{{ t("iotdbBrowser.databasesLabel") }}: {{ databases.length }}</span>
                  <span v-if="selectedDatabase">{{ t("iotdbBrowser.devicesLabel") }}: {{ devices.length }}</span>
                  <span v-if="selectedDevice">{{ t("iotdbBrowser.fieldsLabel") }}: {{ deviceTimeseries.length }}</span>
                  <span v-if="selectedDatabaseInfo?.ttl">TTL: {{ selectedDatabaseInfo.ttl }}</span>
                  <span v-if="selectedDevice?.isAligned"
                    >{{ t("iotdbBrowser.alignedLabel") }}: {{ selectedDevice.isAligned }}</span
                  >
                </div>
              </div>
              <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openCreateTimeseries">
                <Plus class="h-3.5 w-3.5" />
                {{ t("iotdbBrowser.createTimeseriesButton") }}
              </Button>
              <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openCreateAlignedTimeseries">
                <Plus class="h-3.5 w-3.5" />
                Aligned
              </Button>
              <Button variant="outline" size="sm" class="h-8" :disabled="!selectedDatabase" @click="openSetTtl">
                TTL
              </Button>
              <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openImportCsv">
                <Upload class="h-3.5 w-3.5" />
                CSV
              </Button>
            </div>
          </section>

          <section v-if="!selectedDatabase" class="border bg-background px-6 py-5 shadow-sm">
            <div class="mb-3 flex items-center gap-2">
              <h3 class="text-sm font-semibold">{{ t("iotdbBrowser.databasesTitle") }}</h3>
              <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ databases.length }}</Badge>
            </div>
            <div class="overflow-auto">
              <table class="w-full min-w-[720px] text-xs">
                <thead class="border-b bg-muted/40 text-muted-foreground">
                  <tr>
                    <th class="px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.databaseColumn") }}</th>
                    <th class="w-36 px-3 py-2 text-left font-medium">TTL</th>
                    <th class="w-36 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.schemaRegionsColumn") }}</th>
                    <th class="w-36 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.dataRegionsColumn") }}</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="database in filteredDatabases"
                    :key="database.name"
                    class="cursor-pointer border-b hover:bg-accent"
                    @click="selectDatabase(database)"
                  >
                    <td class="px-3 py-2 font-mono">{{ database.name }}</td>
                    <td class="px-3 py-2">{{ database.ttl || "" }}</td>
                    <td class="px-3 py-2">{{ database.schemaRegionGroupNum || "" }}</td>
                    <td class="px-3 py-2">{{ database.dataRegionGroupNum || "" }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>

          <section v-else-if="!selectedDevice" class="border bg-background px-6 py-5 shadow-sm">
            <div class="mb-4 flex items-center gap-3">
              <Button size="sm" class="h-8 gap-1.5" @click="openCreateTimeseries">
                <Plus class="h-3.5 w-3.5" />
                {{ t("iotdbBrowser.newField") }}
              </Button>
              <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openCreateAlignedTimeseries">
                <Plus class="h-3.5 w-3.5" />
                Aligned
              </Button>
              <Button variant="outline" size="sm" class="h-8" @click="openSetTtl">TTL</Button>
              <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openImportCsv">
                <Upload class="h-3.5 w-3.5" />
                CSV
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-8 gap-1.5"
                :disabled="loadingDatabase"
                @click="loadSelectedDatabase(true)"
              >
                <Loader2 v-if="loadingDatabase" class="h-3.5 w-3.5 animate-spin" />
                <RefreshCw v-else class="h-3.5 w-3.5" />
                {{ t("iotdbBrowser.refresh") }}
              </Button>
              <Input
                v-model="metadataLimitInput"
                class="h-8 w-20"
                :placeholder="t('iotdbBrowser.pageSizePlaceholder')"
              />
              <span class="text-xs text-muted-foreground">{{
                t("iotdbBrowser.loadedCount", { count: devices.length })
              }}</span>
              <div class="relative ml-auto w-72">
                <Search
                  class="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
                />
                <Input
                  v-model="deviceSearchInput"
                  class="h-8 pl-7"
                  :placeholder="t('iotdbBrowser.deviceSearchPlaceholder')"
                />
              </div>
            </div>
            <div class="overflow-auto">
              <table class="w-full min-w-[820px] text-xs">
                <thead class="border-b bg-muted/40 text-muted-foreground">
                  <tr>
                    <th class="px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.deviceColumn") }}</th>
                    <th class="w-32 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.fieldsColumn") }}</th>
                    <th class="w-32 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.alignedColumn") }}</th>
                    <th class="w-36 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.templateColumn") }}</th>
                    <th class="w-28 px-3 py-2 text-left font-medium">TTL</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="device in filteredDevices"
                    :key="device.path"
                    class="cursor-pointer border-b hover:bg-accent"
                    @click="selectDevice(device)"
                  >
                    <td class="px-3 py-2 font-mono">{{ device.path }}</td>
                    <td class="px-3 py-2 tabular-nums">{{ selectedDeviceMeasurementBadge(device.path) }}</td>
                    <td class="px-3 py-2">{{ device.isAligned || "" }}</td>
                    <td class="px-3 py-2">{{ device.template || "" }}</td>
                    <td class="px-3 py-2">{{ device.ttl || "" }}</td>
                  </tr>
                </tbody>
              </table>
              <div
                v-if="!loadingDatabase && filteredDevices.length === 0"
                class="px-3 py-8 text-center text-xs text-muted-foreground"
              >
                {{ t("iotdbBrowser.noDevices") }}
              </div>
            </div>
            <div v-if="deviceHasMore" class="border-t px-3 py-2">
              <Button
                variant="outline"
                size="sm"
                class="h-8 w-full gap-1.5"
                :disabled="loadingMoreDevices"
                @click="loadSelectedDatabase(false)"
              >
                <Loader2 v-if="loadingMoreDevices" class="h-3.5 w-3.5 animate-spin" />
                <RefreshCw v-else class="h-3.5 w-3.5" />
                {{ t("iotdbBrowser.loadMoreDevices") }}
              </Button>
            </div>
          </section>

          <section v-else class="border bg-background shadow-sm">
            <Tabs v-model="deviceTab" class="gap-0">
              <div class="flex h-12 items-end justify-between border-b px-6">
                <TabsList variant="line" class="h-11">
                  <TabsTrigger value="structure" class="text-xs">{{
                    t("iotdbBrowser.deviceStructureTab")
                  }}</TabsTrigger>
                  <TabsTrigger value="preview" class="text-xs">{{ t("iotdbBrowser.dataPreviewTab") }}</TabsTrigger>
                </TabsList>
                <div class="pb-2 flex items-center gap-2">
                  <Input
                    v-model="metadataLimitInput"
                    class="h-8 w-20"
                    :placeholder="t('iotdbBrowser.pageSizePlaceholder')"
                  />
                  <span class="text-xs text-muted-foreground">{{
                    t("iotdbBrowser.loadedCount", { count: deviceTimeseries.length })
                  }}</span>
                  <Button
                    variant="outline"
                    size="sm"
                    class="h-8 gap-1.5"
                    :disabled="loadingDevice"
                    @click="loadSelectedDevice(true)"
                  >
                    <Loader2 v-if="loadingDevice" class="h-3.5 w-3.5 animate-spin" />
                    <RefreshCw v-else class="h-3.5 w-3.5" />
                    {{ t("iotdbBrowser.refresh") }}
                  </Button>
                </div>
              </div>

              <TabsContent value="structure" class="m-0 p-6">
                <div class="mb-4 flex items-center gap-3">
                  <Button size="sm" class="h-8 gap-1.5" @click="openCreateTimeseries">
                    <Plus class="h-3.5 w-3.5" />
                    {{ t("iotdbBrowser.newField") }}
                  </Button>
                  <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openCreateAlignedTimeseries">
                    <Plus class="h-3.5 w-3.5" />
                    Aligned
                  </Button>
                  <Button variant="outline" size="sm" class="h-8" @click="openSetTtl">TTL</Button>
                  <Button variant="outline" size="sm" class="h-8 gap-1.5" @click="openImportCsv">
                    <Upload class="h-3.5 w-3.5" />
                    CSV
                  </Button>
                  <div class="relative ml-auto w-72">
                    <Search
                      class="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
                    />
                    <Input
                      v-model="fieldSearchInput"
                      class="h-8 pl-7"
                      :placeholder="t('iotdbBrowser.fieldSearchPlaceholder')"
                    />
                  </div>
                </div>
                <div class="overflow-auto">
                  <table class="w-full min-w-[1080px] text-xs">
                    <thead class="border-b bg-muted/40 text-muted-foreground">
                      <tr>
                        <th class="w-48 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.fieldColumn") }}</th>
                        <th class="w-32 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.aliasColumn") }}</th>
                        <th class="w-28 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.dataTypeColumn") }}</th>
                        <th class="w-32 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.encodingColumn") }}</th>
                        <th class="w-32 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.compressionColumn") }}</th>
                        <th class="px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.tagsColumn") }}</th>
                        <th class="px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.attributesColumn") }}</th>
                        <th class="w-28 px-3 py-2 text-left font-medium">{{ t("iotdbBrowser.actionColumn") }}</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr
                        v-for="series in filteredDeviceTimeseries"
                        :key="series.path"
                        class="border-b hover:bg-accent"
                      >
                        <td class="px-3 py-2 font-mono">{{ measurementName(series) }}</td>
                        <td class="px-3 py-2">{{ series.alias || "" }}</td>
                        <td class="px-3 py-2">{{ series.dataType || "" }}</td>
                        <td class="px-3 py-2">{{ series.encoding || "" }}</td>
                        <td class="px-3 py-2">{{ series.compression || "" }}</td>
                        <td class="max-w-[220px] truncate px-3 py-2">{{ series.tags || "" }}</td>
                        <td class="max-w-[220px] truncate px-3 py-2">{{ series.attributes || "" }}</td>
                        <td class="px-3 py-2">
                          <div class="flex items-center gap-2">
                            <button
                              type="button"
                              class="text-primary hover:underline"
                              @click="previewTimeseries(series)"
                            >
                              {{ t("iotdbBrowser.previewAction") }}
                            </button>
                            <button
                              type="button"
                              class="text-destructive hover:underline"
                              @click="openDeleteTimeseries(series)"
                            >
                              {{ t("iotdbBrowser.deleteAction") }}
                            </button>
                          </div>
                        </td>
                      </tr>
                    </tbody>
                  </table>
                  <div
                    v-if="!loadingDevice && filteredDeviceTimeseries.length === 0"
                    class="px-3 py-8 text-center text-xs text-muted-foreground"
                  >
                    {{ t("iotdbBrowser.noFields") }}
                  </div>
                </div>
                <div v-if="fieldHasMore" class="border-t px-3 py-2">
                  <Button
                    variant="outline"
                    size="sm"
                    class="h-8 w-full gap-1.5"
                    :disabled="loadingMoreFields"
                    @click="loadSelectedDevice(false)"
                  >
                    <Loader2 v-if="loadingMoreFields" class="h-3.5 w-3.5 animate-spin" />
                    <RefreshCw v-else class="h-3.5 w-3.5" />
                    {{ t("iotdbBrowser.loadMoreFields") }}
                  </Button>
                </div>
              </TabsContent>

              <TabsContent value="preview" class="m-0">
                <div class="border-b p-3">
                  <div class="grid grid-cols-[minmax(260px,1fr)_220px_88px_auto_auto_auto] gap-2">
                    <Input
                      v-model="previewPath"
                      class="h-8 font-mono"
                      :placeholder="t('iotdbBrowser.previewPathPlaceholder')"
                    />
                    <Input
                      v-model="previewWhere"
                      class="h-8"
                      :placeholder="t('iotdbBrowser.previewWherePlaceholder')"
                    />
                    <Input
                      v-model="previewLimitInput"
                      class="h-8"
                      :placeholder="t('iotdbBrowser.previewLimitPlaceholder')"
                    />
                    <Button
                      size="sm"
                      class="h-8 gap-1.5"
                      :disabled="loadingPreview || !previewPath.trim()"
                      @click="previewData()"
                    >
                      <Loader2 v-if="loadingPreview" class="h-3.5 w-3.5 animate-spin" />
                      <Search v-else class="h-3.5 w-3.5" />
                      {{ t("iotdbBrowser.queryButton") }}
                    </Button>
                    <Button variant="outline" size="sm" class="h-8 gap-1.5 text-destructive" @click="openDeleteData">
                      <Trash2 class="h-3.5 w-3.5" />
                      {{ t("iotdbBrowser.deleteDataButton") }}
                    </Button>
                    <DropdownMenu>
                      <DropdownMenuTrigger as-child>
                        <Button
                          variant="outline"
                          size="sm"
                          class="h-8 gap-1.5"
                          :disabled="exporting || (!previewResult && !previewPath.trim())"
                        >
                          <Loader2 v-if="exporting" class="h-3.5 w-3.5 animate-spin" />
                          <Download v-else class="h-3.5 w-3.5" />
                          导出
                          <ChevronDown class="h-3 w-3 opacity-70" />
                        </Button>
                      </DropdownMenuTrigger>
                      <DropdownMenuContent align="end" class="min-w-52">
                        <DropdownMenuItem :disabled="!previewResult" @select="exportPreviewPage('csv')">
                          导出当前页 (CSV)
                        </DropdownMenuItem>
                        <DropdownMenuItem :disabled="!previewResult" @select="exportPreviewPage('xlsx')">
                          导出当前页 (Excel .xlsx)
                        </DropdownMenuItem>
                        <DropdownMenuItem :disabled="!previewResult" @select="exportPreviewPage('json')">
                          导出当前页 (JSON)
                        </DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem :disabled="!previewPath.trim()" @select="exportFullRange('csv')">
                          导出全量匹配数据 (CSV)
                        </DropdownMenuItem>
                        <DropdownMenuItem :disabled="!previewPath.trim()" @select="exportFullRange('xlsx')">
                          导出全量匹配数据 (Excel .xlsx)
                        </DropdownMenuItem>
                        <DropdownMenuItem :disabled="!previewPath.trim()" @select="exportFullRange('json')">
                          导出全量匹配数据 (JSON)
                        </DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </div>
                  <div
                    v-if="exporting"
                    class="mt-2 flex items-center gap-2 rounded border bg-muted/30 px-2.5 py-1.5 text-xs"
                  >
                    <Loader2 class="h-3.5 w-3.5 animate-spin text-primary" />
                    <span class="flex-1 tabular-nums">
                      正在全量导出 {{ exportFormatLabel }}，已写入 {{ exportedRowCount }} 行...
                    </span>
                    <Button variant="outline" size="sm" class="h-6 gap-1 px-2 text-[11px]" @click="cancelIotdbExport">
                      <Square class="h-3 w-3" />
                      停止
                    </Button>
                  </div>
                  <div class="mt-2 flex flex-wrap items-center gap-2">
                    <div class="min-w-0 flex-1 truncate font-mono text-[11px] text-muted-foreground">
                      {{ previewSql }}
                    </div>
                    <Button
                      variant="ghost"
                      size="sm"
                      class="h-7 px-2 text-xs"
                      :class="previewView === 'table' ? 'bg-muted' : ''"
                      @click="previewView = 'table'"
                    >
                      Table
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      class="h-7 px-2 text-xs"
                      :class="previewView === 'chart' ? 'bg-muted' : ''"
                      :disabled="!previewResult?.rows.length"
                      @click="previewView = 'chart'"
                    >
                      Chart
                    </Button>
                  </div>
                </div>
                <div class="h-[520px] min-h-0">
                  <DataGrid
                    v-if="previewView === 'table' && (previewResult || loadingPreview || !error)"
                    :result="previewResult || emptyResult"
                    :loading="loadingPreview"
                    :sql="lastPreviewSql || undefined"
                    :page-offset="previewPageOffset"
                    :page-limit="previewPageLimit"
                    :total-row-count="previewKnownTotalRows"
                    @paginate="paginatePreview"
                  />
                  <QueryChart v-else-if="previewView === 'chart'" :result="previewResult || emptyResult" />
                </div>
                <details class="border-t bg-muted/20">
                  <summary class="cursor-pointer px-3 py-2 text-xs font-medium">
                    {{ t("iotdbBrowser.writeRecord") }}
                  </summary>
                  <div class="grid grid-cols-[minmax(180px,1fr)_120px_minmax(220px,1.2fr)_auto] gap-2 border-t p-3">
                    <Input
                      v-model="insertDevice"
                      class="h-8 font-mono"
                      :placeholder="t('iotdbBrowser.insertDevicePlaceholder')"
                    />
                    <Input v-model="insertTimestamp" class="h-8" placeholder="now()" />
                    <Input
                      v-model="insertMeasurements"
                      class="h-8"
                      :placeholder="t('iotdbBrowser.insertMeasurementsPlaceholder')"
                    />
                    <Button size="sm" class="h-8 gap-1.5" :disabled="writing" @click="insertRecord">
                      <Loader2 v-if="writing" class="h-3.5 w-3.5 animate-spin" />
                      <Send v-else class="h-3.5 w-3.5" />
                      {{ t("iotdbBrowser.insertButton") }}
                    </Button>
                  </div>
                </details>
              </TabsContent>
            </Tabs>
          </section>

          <div v-if="lastPreviewSql && previewResult?.rows.length === 0" class="mt-3 text-xs text-muted-foreground">
            {{ t("iotdbBrowser.zeroRows") }}: <span class="font-mono">{{ lastPreviewSql }}</span>
          </div>
        </main>
      </Pane>
    </Splitpanes>

    <Dialog v-model:open="createOpen">
      <DialogContent class="sm:max-w-[620px]">
        <DialogHeader>
          <DialogTitle>{{ t("iotdbBrowser.createTimeseriesTitle") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="createPath" class="font-mono" :placeholder="t('iotdbBrowser.createPathPlaceholder')" />
          <div class="grid grid-cols-3 gap-2">
            <Input v-model="createDataType" placeholder="DOUBLE" />
            <Input v-model="createEncoding" placeholder="GORILLA" />
            <Input v-model="createCompression" placeholder="SNAPPY" />
          </div>
          <Input v-model="createAlias" :placeholder="t('iotdbBrowser.createAliasPlaceholder')" />
          <Input v-model="createTags" :placeholder="t('iotdbBrowser.createTagsPlaceholder')" />
          <Input v-model="createAttributes" :placeholder="t('iotdbBrowser.createAttributesPlaceholder')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createOpen = false">{{ t("iotdbBrowser.cancel") }}</Button>
          <Button :disabled="writing" @click="createTimeseries">{{ t("iotdbBrowser.create") }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="createAlignedOpen">
      <DialogContent class="sm:max-w-[620px]">
        <DialogHeader>
          <DialogTitle>Create Aligned Timeseries</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="createAlignedDevice" class="font-mono" placeholder="root.sg.device1" />
          <textarea
            v-model="createAlignedMeasurements"
            class="min-h-[180px] w-full rounded-md border bg-background p-3 font-mono text-sm outline-none"
            placeholder="temperature|DOUBLE|GORILLA|SNAPPY"
          />
          <div class="text-xs text-muted-foreground">
            One line per measurement: <span class="font-mono">measurement|dataType|encoding|compression</span>
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createAlignedOpen = false">{{ t("iotdbBrowser.cancel") }}</Button>
          <Button :disabled="writing" @click="createAlignedTimeseries">Create</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="ttlOpen">
      <DialogContent class="sm:max-w-[560px]">
        <DialogHeader>
          <DialogTitle>Set TTL</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="ttlPath" class="font-mono" placeholder="root.sg" />
          <Input v-model="ttlMs" placeholder="86400000" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="ttlOpen = false">{{ t("iotdbBrowser.cancel") }}</Button>
          <Button :disabled="writing" @click="setTtl">Save</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="csvImportOpen">
      <DialogContent class="sm:max-w-[620px]">
        <DialogHeader>
          <DialogTitle>Import CSV</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <div class="flex items-center gap-2">
            <Input v-model="csvImportFilePath" class="font-mono" placeholder="select csv file" />
            <Button variant="outline" class="shrink-0" @click="chooseCsvImportFile">Browse</Button>
          </div>
          <Input v-model="csvImportDevice" class="font-mono" placeholder="root.sg.device1" />
          <div class="grid grid-cols-2 gap-2">
            <Input v-model="csvImportTimestampColumn" placeholder="timestamp column" />
            <Input v-model="csvImportBatchSize" placeholder="batch size" />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="csvImportOpen = false">{{ t("iotdbBrowser.cancel") }}</Button>
          <Button :disabled="writing" @click="importCsv">Import</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <DangerConfirmDialog
      v-model:open="deleteTimeseriesOpen"
      :title="t('iotdbBrowser.deleteTimeseriesTitle')"
      :description="t('iotdbBrowser.deleteTimeseriesDescription')"
      :confirm-label="t('iotdbBrowser.delete')"
      :target-name="deleteTimeseriesPath"
      :loading="writing"
      @confirm="deleteTimeseries"
    />

    <Dialog v-model:open="deleteDataOpen">
      <DialogContent class="sm:max-w-[560px]">
        <DialogHeader>
          <DialogTitle>{{ t("iotdbBrowser.deleteDataTitle") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input
            v-model="deleteDataPath"
            class="font-mono"
            :placeholder="t('iotdbBrowser.deleteDataPathPlaceholder')"
          />
          <Input v-model="deleteDataWhere" :placeholder="t('iotdbBrowser.deleteDataWherePlaceholder')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="deleteDataOpen = false">{{ t("iotdbBrowser.cancel") }}</Button>
          <Button variant="destructive" :disabled="writing" @click="deleteData">{{ t("iotdbBrowser.delete") }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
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
