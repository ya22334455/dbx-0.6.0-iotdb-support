import { computed, ref, type ComputedRef, type Ref } from "vue";
import { useI18n } from "vue-i18n";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import * as api from "@/lib/api";
import {
  formatSelectionAsCsv,
  formatSelectionAsJson,
  formatSelectionAsSqlInList,
  formatSelectionAsTsv,
  type CellSelectionRange,
  type SelectionData,
} from "@/lib/gridSelection";
import { useToast } from "@/composables/useToast";
import { displayCellValue, type CellValue } from "@/lib/cellValue";
import { tryStartExclusiveActivation, type ActionActivationGuard } from "@/lib/actionActivation";
import { copyToClipboard } from "@/lib/clipboard";
import {
  buildDataGridCopyInsertStatement,
  buildDataGridCopyUpdateStatements,
  type DataGridTableMeta,
} from "@/lib/dataGridSql";
import { formatHtml, formatSqlInsert } from "@/lib/exportFormats";
import { insertToReplaceInto, insertWithDatabase, isMysqlFamilyDatabase, sqlWithoutComments } from "@/lib/sqlCopy";
import { uuid } from "@/lib/utils";
import type { DatabaseType, QueryResult } from "@/types/database";
import { useExportTracker, revealExportFolder } from "@/composables/useExportTracker";
import { useQueryStore } from "@/stores/queryStore";
import {
  createQueryPageExportWriter,
  type QueryPageExportFormat,
} from "@/lib/queryResultPageExport";

interface RowItem {
  id: number;
  sourceIndex?: number;
  newIndex?: number;
  data: CellValue[];
  isNew: boolean;
  isDeleted: boolean;
  isDirtyCol: boolean[];
  status: string;
}

export interface UseDataGridExportOptions {
  columns: ComputedRef<string[]>;
  displayItems: ComputedRef<RowItem[]>;
  sql: ComputedRef<string | undefined>;
  tableMeta: ComputedRef<DataGridTableMeta | undefined>;
  databaseType: ComputedRef<DatabaseType | undefined>;
  connectionId: ComputedRef<string | undefined>;
  database: ComputedRef<string | undefined>;
  context: ComputedRef<"results" | "table-data" | undefined>;
  sourceColumns: ComputedRef<Array<string | undefined> | undefined>;
  columnTypes: ComputedRef<Array<string | undefined> | undefined>;
  whereInput: ComputedRef<string | undefined>;
  orderBy: ComputedRef<string | undefined>;
  exportBatchSize: ComputedRef<number>;
  hasCellSelection: ComputedRef<boolean>;
  selectedCells: ComputedRef<SelectionData>;
  selectedRange: ComputedRef<CellSelectionRange | null>;
  contextCell:
    | Ref<{ rowId: number; rowIndex: number; col: number } | null>
    | ComputedRef<{ rowId: number; rowIndex: number; col: number } | null>;
  getRowItem: (rowId: number) => RowItem | undefined;
  selectedRowIds: Ref<Set<number>> | ComputedRef<Set<number>>;
  hasRowSelection: ComputedRef<boolean>;
  fullExportResult?: () => Promise<QueryResult | undefined>;
  queryTabId?: ComputedRef<string | undefined> | Ref<string | undefined>;
  exportProgressDialog?: Ref<boolean>;
  exportProgressState?: Ref<{
    title: string;
    tableName: string;
    format: string;
    rowsExported: number;
    totalRows: number | null;
    elapsedMs: number;
    exportId: string;
    filePath: string;
    status: string;
    errorMessage: string | null;
  }>;
}

interface CopyStatementCache {
  key: string;
  text: string;
  loading: boolean;
  ready: boolean;
}

export function useDataGridExport(options: UseDataGridExportOptions) {
  const { t } = useI18n();
  const { toast } = useToast();
  const { attachTask, updateTask } = useExportTracker();
  const queryStore = useQueryStore();
  let activeQueryExportCancel: (() => void) | undefined;
  const exportGuard: ActionActivationGuard = {};
  const copyRowInsertCache = ref<CopyStatementCache>({
    key: "",
    text: "",
    loading: false,
    ready: false,
  });
  const copyRowInsertWithoutPrimaryKeysCache = ref<CopyStatementCache>({
    key: "",
    text: "",
    loading: false,
    ready: false,
  });
  const copyRowUpdateCache = ref<CopyStatementCache>({
    key: "",
    text: "",
    loading: false,
    ready: false,
  });

  const {
    columns,
    displayItems,
    sql,
    tableMeta,
    sourceColumns,
    databaseType,
    connectionId,
    database,
    context,
    whereInput,
    orderBy,
    columnTypes,
    exportBatchSize,
    hasCellSelection,
    selectedCells,
    selectedRange,
    contextCell,
    getRowItem,
    selectedRowIds,
    hasRowSelection,
    fullExportResult,
    queryTabId,
    exportProgressDialog,
    exportProgressState,
  } = options;

  async function copyText(text: string) {
    try {
      await copyToClipboard(text);
      toast(t("grid.copied"));
    } catch (e: any) {
      toast(t("grid.copyFailed", { message: e?.message || String(e) }), 5000);
    }
  }

  function rowsToExport(rowIds?: number[]): RowItem[] {
    if (!rowIds?.length) return displayItems.value;
    const rowIdSet = new Set(rowIds);
    return displayItems.value.filter((item) => rowIdSet.has(item.id));
  }

  async function resultToExport(rowIds?: number[]): Promise<{ columns: string[]; rows: CellValue[][] }> {
    if (!rowIds?.length && fullExportResult) {
      const result = await fullExportResult();
      if (result) {
        return { columns: result.columns, rows: result.rows };
      }
    }
    return {
      columns: columns.value,
      rows: rowsToExport(rowIds).map((item) => item.data),
    };
  }

  function targetedRows(): RowItem[] {
    if (hasRowSelection.value && selectedRowIds.value.size > 0) {
      return displayItems.value.filter((item) => selectedRowIds.value.has(item.id));
    }
    const range = selectedRange.value;
    if (range && range.startRow !== range.endRow) {
      return displayItems.value.slice(range.startRow, range.endRow + 1);
    }
    if (!contextCell.value) return [];
    const item = getRowItem(contextCell.value.rowId);
    return item ? [item] : [];
  }

  function updateEligibleRows(): RowItem[] {
    return targetedRows().filter((item) => !item.isNew && !item.isDeleted);
  }

  function updateCopyKey(): string {
    const rows = updateEligibleRows().map((item) => item.id);
    return JSON.stringify({
      databaseType: databaseType.value ?? null,
      schema: tableMeta.value?.schema ?? null,
      tableName: tableMeta.value?.tableName ?? null,
      primaryKeys: tableMeta.value?.primaryKeys ?? [],
      columns: columns.value,
      sourceColumns: sourceColumns.value ?? null,
      rows,
    });
  }

  function insertCopyKey(excludePrimaryKeys: boolean): string {
    const rows = insertEligibleRows().map((item) => item.id);
    return JSON.stringify({
      databaseType: databaseType.value ?? null,
      schema: tableMeta.value?.schema ?? null,
      tableName: tableMeta.value?.tableName ?? null,
      columns: columns.value,
      sourceColumns: sourceColumns.value ?? null,
      excludePrimaryKeys,
      rows,
    });
  }

  function insertCopyCache(excludePrimaryKeys: boolean): CopyStatementCache {
    return excludePrimaryKeys ? copyRowInsertWithoutPrimaryKeysCache.value : copyRowInsertCache.value;
  }

  function setInsertCopyCache(excludePrimaryKeys: boolean, cache: CopyStatementCache) {
    if (excludePrimaryKeys) {
      copyRowInsertWithoutPrimaryKeysCache.value = cache;
    } else {
      copyRowInsertCache.value = cache;
    }
  }

  function setUpdateCopyCache(cache: CopyStatementCache) {
    copyRowUpdateCache.value = cache;
  }

  async function prefetchRowAsInsertStatement(excludePrimaryKeys: boolean) {
    const rows = insertEligibleRows();
    if (!rows.length) {
      setInsertCopyCache(excludePrimaryKeys, {
        key: "",
        text: "",
        loading: false,
        ready: false,
      });
      return;
    }
    const key = insertCopyKey(excludePrimaryKeys);
    const current = insertCopyCache(excludePrimaryKeys);
    if ((current.loading || current.ready) && current.key === key) return;

    setInsertCopyCache(excludePrimaryKeys, {
      key,
      text: "",
      loading: true,
      ready: false,
    });

    try {
      const statement = await buildDataGridCopyInsertStatement({
        databaseType: databaseType.value,
        tableMeta: tableMeta.value,
        columns: columns.value,
        sourceColumns: sourceColumns.value,
        rows: rows.map((item) => item.data),
        excludePrimaryKeys,
      });
      const latest = insertCopyCache(excludePrimaryKeys);
      if (latest.key !== key) return;
      setInsertCopyCache(excludePrimaryKeys, {
        key,
        text: statement ?? "",
        loading: false,
        ready: !!statement,
      });
    } catch {
      const latest = insertCopyCache(excludePrimaryKeys);
      if (latest.key !== key) return;
      setInsertCopyCache(excludePrimaryKeys, {
        key,
        text: "",
        loading: false,
        ready: false,
      });
    }
  }

  function canCopyPreparedInsert(excludePrimaryKeys: boolean): boolean {
    const cache = insertCopyCache(excludePrimaryKeys);
    return cache.ready && cache.key === insertCopyKey(excludePrimaryKeys);
  }

  function copyPreparedRowAsInsert(excludePrimaryKeys: boolean): boolean {
    if (!canCopyPreparedInsert(excludePrimaryKeys)) return false;
    void copyText(insertCopyCache(excludePrimaryKeys).text);
    return true;
  }

  async function prefetchRowAsUpdateStatement() {
    if (!tableMeta.value?.primaryKeys.length) {
      setUpdateCopyCache({
        key: "",
        text: "",
        loading: false,
        ready: false,
      });
      return;
    }
    const rows = updateEligibleRows();
    if (!rows.length) {
      setUpdateCopyCache({
        key: "",
        text: "",
        loading: false,
        ready: false,
      });
      return;
    }
    const key = updateCopyKey();
    const current = copyRowUpdateCache.value;
    if ((current.loading || current.ready) && current.key === key) return;

    setUpdateCopyCache({
      key,
      text: "",
      loading: true,
      ready: false,
    });

    try {
      const statements = await buildDataGridCopyUpdateStatements({
        databaseType: databaseType.value,
        tableMeta: tableMeta.value,
        columns: columns.value,
        sourceColumns: sourceColumns.value,
        rows: rows.map((item) => item.data),
      });
      const latest = copyRowUpdateCache.value;
      if (latest.key !== key) return;
      const text = statements.join("\n");
      setUpdateCopyCache({
        key,
        text,
        loading: false,
        ready: statements.length > 0,
      });
    } catch {
      const latest = copyRowUpdateCache.value;
      if (latest.key !== key) return;
      setUpdateCopyCache({
        key,
        text: "",
        loading: false,
        ready: false,
      });
    }
  }

  function canCopyPreparedUpdate(): boolean {
    const cache = copyRowUpdateCache.value;
    return cache.ready && cache.key === updateCopyKey();
  }

  function copyPreparedRowAsUpdate(): boolean {
    if (!canCopyPreparedUpdate()) return false;
    void copyText(copyRowUpdateCache.value.text);
    return true;
  }

  // --- Selection copy functions ---
  async function copySelectionTsv() {
    if (!hasCellSelection.value) return;
    await copyText(formatSelectionAsTsv(selectedCells.value));
  }

  async function copySelectionCsv() {
    if (!hasCellSelection.value) return;
    await copyText(formatSelectionAsCsv(selectedCells.value));
  }

  async function copySelectionJson() {
    if (!hasCellSelection.value) return;
    await copyText(formatSelectionAsJson(selectedCells.value));
  }

  async function copySelectionSqlInList() {
    if (!hasCellSelection.value) return;
    await copyText(formatSelectionAsSqlInList(selectedCells.value));
  }

  async function copySelectedRowsTsv() {
    if (!hasRowSelection.value || selectedRowIds.value.size === 0) return;
    const rows = displayItems.value.filter((item) => selectedRowIds.value.has(item.id)).map((item) => item.data);
    await copyText(formatSelectionAsTsv({ columns: columns.value, rows }));
  }

  function rowToJsonObject(item: RowItem): Record<string, unknown> {
    const obj: Record<string, unknown> = {};
    columns.value.forEach((col, i) => {
      obj[col] = item.data[i];
    });
    return obj;
  }

  async function copyRowsAsJson(items: RowItem[]) {
    if (items.length === 0) return;
    const value = items.length === 1 ? rowToJsonObject(items[0]) : items.map(rowToJsonObject);
    await copyText(JSON.stringify(value, null, 2));
  }

  // --- Cell/row copy ---
  async function copyCell() {
    if (!contextCell.value || contextCell.value.col < 0) return;
    const item = getRowItem(contextCell.value.rowId);
    const val = item?.data[contextCell.value.col] ?? null;
    await copyText(displayCellValue(val));
  }

  async function copyRow() {
    if (hasRowSelection.value && selectedRowIds.value.size > 0) {
      const items = displayItems.value.filter((item) => selectedRowIds.value.has(item.id));
      await copyRowsAsJson(items);
      return;
    }
    const range = selectedRange.value;
    if (range && range.startRow !== range.endRow) {
      const items = displayItems.value.slice(range.startRow, range.endRow + 1);
      await copyRowsAsJson(items);
      return;
    }
    if (!contextCell.value) return;
    const item = getRowItem(contextCell.value.rowId);
    if (!item) return;
    await copyRowsAsJson([item]);
  }

  function insertEligibleRows(): RowItem[] {
    return targetedRows();
  }

  async function copyRowAsInsert() {
    copyPreparedRowAsInsert(false);
  }

  const canCopyRowAsReplaceInto = computed(() => isMysqlFamilyDatabase(databaseType.value));

  async function copyRowAsReplaceInto() {
    const cached = insertCopyCache(false);
    if (!cached.ready || !cached.text) return;
    await copyText(insertToReplaceInto(cached.text));
  }

  async function copyRowAsInsertWithDatabase() {
    const cached = insertCopyCache(false);
    if (!cached.ready || !cached.text) return;
    const name = database.value?.trim();
    await copyText(name ? insertWithDatabase(cached.text, name) : cached.text);
  }

  async function copyRowAsInsertWithoutPrimaryKeys() {
    copyPreparedRowAsInsert(true);
  }

  async function copyRowAsUpdate() {
    copyPreparedRowAsUpdate();
  }

  const canCopyRowAsUpdate = computed(() => {
    if (!tableMeta.value?.primaryKeys.length) return false;
    const rows = updateEligibleRows();
    if (!rows.length) return false;
    if (databaseType.value === "neo4j" || databaseType.value === "tdengine") return false;
    const saveColumns = effectiveColumns(sourceColumns.value, columns.value);
    const primaryKeys = tableMeta.value.primaryKeys;
    if (primaryKeys.some((primaryKey) => findColumnIndex(saveColumns, primaryKey) === -1)) return false;
    const primaryKeySet = new Set(primaryKeys.map(normalizeColumnName));
    return saveColumns.some((column) => column && !primaryKeySet.has(normalizeColumnName(column)));
  });

  const canCopyRowAsInsertWithoutPrimaryKeys = computed(() => {
    if (!tableMeta.value?.primaryKeys.length) return false;
    const rows = insertEligibleRows();
    if (!rows.length) return false;
    const saveColumns = effectiveColumns(sourceColumns.value, columns.value);
    const primaryKeySet = new Set(tableMeta.value.primaryKeys.map(normalizeColumnName));
    const insertableCount = saveColumns.filter(Boolean).length;
    const insertColumnsCount = saveColumns.filter(
      (column) => column && !primaryKeySet.has(normalizeColumnName(column)),
    ).length;
    return insertColumnsCount > 0 && insertColumnsCount < insertableCount;
  });

  async function copyAll() {
    const header = columns.value.join("\t");
    const body = displayItems.value.map((item) => item.data.map((c) => displayCellValue(c)).join("\t")).join("\n");
    await copyText(`${header}\n${body}`);
  }

  // --- Export functions ---
  async function runExclusiveExport(action: () => Promise<void>) {
    const finish = tryStartExclusiveActivation(exportGuard);
    if (!finish) return;
    try {
      await action();
    } finally {
      finish();
    }
  }

  async function exportAllQueryResults(format: QueryPageExportFormat, rowIds?: number[]): Promise<boolean> {
    const tabId = queryTabId?.value;
    if (rowIds?.length || context.value === "table-data" || !tabId || !connectionId.value) return false;

    const extension = format === "markdown" ? "md" : format;
    const filterName =
      format === "csv" ? "CSV" : format === "json" ? "JSON" : format === "markdown" ? "Markdown" : "SQL";
    let outputPath = `export.${extension}`;
    if (isTauriRuntime()) {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({
        defaultPath: outputPath,
        filters: [{ name: filterName, extensions: [extension] }],
      });
      if (!path) return true;
      outputPath = path as string;
    }

    const exportId = uuid();
    const startedAt = Date.now();
    let cancelled = false;
    const isCancelled = () => cancelled;
    if (exportProgressState) {
      exportProgressState.value = {
        title: t("exportProgress.title"),
        tableName: tableMeta.value?.tableName || "query",
        format,
        rowsExported: 0,
        totalRows: null,
        elapsedMs: 0,
        exportId,
        filePath: outputPath,
        status: "Running",
        errorMessage: null,
      };
    }
    if (exportProgressDialog) exportProgressDialog.value = true;
    activeQueryExportCancel = () => {
      cancelled = true;
    };

    const writer = createQueryPageExportWriter({
      filePath: outputPath,
      format,
      databaseType: databaseType.value,
      schema: tableMeta.value?.schema,
      tableName: tableMeta.value?.tableName,
      columnTypes: columnTypes.value,
    });

    try {
      const result = await queryStore.forEachTabQueryExportPage(
        tabId,
        exportBatchSize.value,
        async (page, rowsDone) => {
          await writer.writePage(page.columns, page.rows);
          const elapsedMs = Date.now() - startedAt;
          if (exportProgressState) {
            exportProgressState.value = {
              ...exportProgressState.value,
              rowsExported: rowsDone,
              elapsedMs,
              status: "Writing",
              filePath: outputPath,
              exportId,
            };
          }
          updateTask(exportId, { rowsExported: rowsDone, elapsedMs, status: "Writing" });
        },
        isCancelled,
      );
      await writer.finish();
      const elapsedMs = Date.now() - startedAt;
      const status = result.cancelled ? "Cancelled" : "Done";
      if (exportProgressState) {
        exportProgressState.value = {
          ...exportProgressState.value,
          rowsExported: result.rowsDone,
          totalRows: result.rowsDone,
          elapsedMs,
          status,
        };
      }
      updateTask(exportId, {
        rowsExported: result.rowsDone,
        totalRows: result.rowsDone,
        elapsedMs,
        status,
        notifyOnComplete: !exportProgressDialog?.value,
      });
      if (exportProgressDialog?.value && !result.cancelled) toast(t("grid.exported"));
    } catch (error: any) {
      const message = error?.message || String(error);
      if (exportProgressState) {
        exportProgressState.value = {
          ...exportProgressState.value,
          status: "Error",
          errorMessage: message,
        };
      }
      updateTask(exportId, {
        status: "Error",
        errorMessage: message,
        notifyOnComplete: !exportProgressDialog?.value,
      });
      if (exportProgressDialog?.value) toast(t("grid.exportFailed", { message }), 5000);
      else throw error;
    } finally {
      activeQueryExportCancel = undefined;
    }
    return true;
  }

  async function exportCsv(rowIds?: number[], allResults = false) {
    await runExclusiveExport(async () => {
      try {
        if (await exportFullTableDataViaBackend("csv", rowIds)) return;
        if (allResults && (await exportAllQueryResults("csv", rowIds))) return;

        const needsFullExport = !rowIds?.length && !!fullExportResult;
        if (needsFullExport && exportProgressDialog && exportProgressState) {
          exportProgressState.value = {
            title: t("exportProgress.title"),
            tableName: tableMeta.value?.tableName || "",
            format: "csv",
            rowsExported: 0,
            totalRows: null,
            elapsedMs: 0,
            exportId: "",
            filePath: "",
            status: "Running",
            errorMessage: null,
          };
          exportProgressDialog.value = true;
        }
        const result = await resultToExport(rowIds);
        const rows = result.rows.map((row) => row.map((c) => displayCellValue(c)));
        if (needsFullExport && exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Writing",
            rowsExported: result.rows.length,
          };
        }
        let outputPath = "export.csv";
        if (isTauriRuntime()) {
          const { save } = await import("@tauri-apps/plugin-dialog");
          const path = await save({
            defaultPath: outputPath,
            filters: [{ name: "CSV", extensions: ["csv"] }],
          });
          if (!path) {
            if (exportProgressDialog) exportProgressDialog.value = false;
            return;
          }
          outputPath = path as string;
        }
        await api.exportQueryResultCsv(outputPath, result.columns, rows);
        if (needsFullExport && exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Done",
            rowsExported: result.rows.length,
            totalRows: result.rows.length,
          };
        }
        toast(t("grid.exported"));
      } catch (e: any) {
        if (exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Error",
            errorMessage: e?.message || String(e),
          };
        }
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  async function exportJson(rowIds?: number[], allResults = false) {
    await runExclusiveExport(async () => {
      try {
        if (await exportFullTableDataViaBackend("json", rowIds)) return;
        if (allResults && (await exportAllQueryResults("json", rowIds))) return;

        let outputPath = "export.json";
        if (isTauriRuntime()) {
          const { save } = await import("@tauri-apps/plugin-dialog");
          const path = await save({
            defaultPath: outputPath,
            filters: [{ name: "JSON", extensions: ["json"] }],
          });
          if (!path) return;
          outputPath = path as string;
        }
        const result = await resultToExport(rowIds);
        await api.exportQueryResultJson(outputPath, result.columns, result.rows);
        toast(t("grid.exported"));
      } catch (e: any) {
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  async function exportMarkdown(rowIds?: number[], allResults = false) {
    await runExclusiveExport(async () => {
      try {
        if (await exportFullTableDataViaBackend("markdown", rowIds)) return;
        if (allResults && (await exportAllQueryResults("markdown", rowIds))) return;

        let outputPath = "export.md";
        if (isTauriRuntime()) {
          const { save } = await import("@tauri-apps/plugin-dialog");
          const path = await save({
            defaultPath: outputPath,
            filters: [{ name: "Markdown", extensions: ["md"] }],
          });
          if (!path) return;
          outputPath = path as string;
        }
        const result = await resultToExport(rowIds);
        await api.exportQueryResultMarkdown(outputPath, result.columns, result.rows);
        toast(t("grid.exported"));
      } catch (e: any) {
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  async function exportXlsx(rowIds?: number[], allResults = false) {
    await runExclusiveExport(async () => {
      try {
        if (allResults && context.value !== "table-data") {
          toast(t("grid.exportAllXlsxHint"), 4000);
          return;
        }
        if (await exportFullTableDataViaBackend("xlsx", rowIds)) return;

        let outputPath = "export.xlsx";
        if (isTauriRuntime()) {
          const { save } = await import("@tauri-apps/plugin-dialog");
          const path = await save({
            defaultPath: outputPath,
            filters: [{ name: "Excel", extensions: ["xlsx"] }],
          });
          if (!path) return;
          outputPath = path as string;
        }
        const needsFullExport = !rowIds?.length && !!fullExportResult;
        if (needsFullExport && exportProgressDialog && exportProgressState) {
          exportProgressState.value = {
            title: t("exportProgress.title"),
            tableName: tableMeta.value?.tableName || "",
            format: "xlsx",
            rowsExported: 0,
            totalRows: null,
            elapsedMs: 0,
            exportId: "",
            filePath: "",
            status: "Running",
            errorMessage: null,
          };
          exportProgressDialog.value = true;
        }
        const result = await resultToExport(rowIds);
        if (needsFullExport && exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Writing",
            rowsExported: result.rows.length,
          };
        }
        await api.exportQueryResultXlsx(
          outputPath,
          tableMeta.value?.tableName || "Export",
          result.columns,
          result.rows,
        );
        if (needsFullExport && exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Done",
            rowsExported: result.rows.length,
            totalRows: result.rows.length,
          };
        }
        toast(t("grid.exported"));
      } catch (e: any) {
        if (exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            status: "Error",
            errorMessage: e?.message || String(e),
          };
        }
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  async function exportFullTableDataViaBackend(
    format: "csv" | "xlsx" | "json" | "markdown" | "sql",
    rowIds?: number[],
  ): Promise<boolean> {
    const meta = tableMeta.value;
    if (rowIds?.length || context.value !== "table-data" || !meta || !connectionId.value || !database.value) {
      return false;
    }

    const extension = format === "markdown" ? "md" : format;
    const filterName =
      format === "csv"
        ? "CSV"
        : format === "xlsx"
          ? "Excel"
          : format === "json"
            ? "JSON"
            : format === "markdown"
              ? "Markdown"
              : "SQL";
    let outputPath = `${meta.tableName || "export"}.${extension}`;
    if (isTauriRuntime()) {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({
        defaultPath: outputPath,
        filters: [{ name: filterName, extensions: [extension] }],
      });
      if (!path) return true;
      outputPath = path as string;
    }

    const exportId = uuid();
    if (exportProgressState) {
      exportProgressState.value = {
        title: t("exportProgress.title"),
        tableName: meta.tableName,
        format,
        rowsExported: 0,
        totalRows: null,
        elapsedMs: 0,
        exportId,
        filePath: outputPath,
        status: "Running",
        errorMessage: null,
      };
    }
    if (exportProgressDialog) exportProgressDialog.value = true;

    await api.startTableExport(
      {
        exportId,
        connectionId: connectionId.value,
        database: database.value,
        schema: meta.schema,
        tableName: meta.tableName,
        filePath: outputPath,
        format,
        columns: columns.value,
        columnTypes: columnTypes.value,
        primaryKeys: meta.primaryKeys,
        whereInput: whereInput.value,
        orderBy: orderBy.value,
        skipCount: true,
        batchSize: exportBatchSize.value,
      },
      (progress) => {
        if (exportProgressState) {
          exportProgressState.value = {
            ...exportProgressState.value,
            tableName: progress.tableName || meta.tableName,
            rowsExported: progress.rowsExported,
            totalRows: progress.totalRows,
            elapsedMs: progress.elapsedMs ?? exportProgressState.value.elapsedMs,
            status: progress.status,
            errorMessage: progress.errorMessage || null,
            filePath: outputPath,
            exportId,
          };
        }
        updateTask(exportId, {
          rowsExported: progress.rowsExported,
          totalRows: progress.totalRows,
          elapsedMs: progress.elapsedMs ?? 0,
          status: progress.status,
          errorMessage: progress.errorMessage || null,
        });
      },
    );
    if (exportProgressDialog?.value) toast(t("grid.exported"));
    return true;
  }

  async function cancelGridExport() {
    const exportId = exportProgressState?.value.exportId;
    if (!exportId) return;
    await api.cancelTableExport(exportId);
  }

  function minimizeGridExport() {
    const current = exportProgressState?.value;
    if (current?.exportId) {
      attachTask(
        {
          exportId: current.exportId,
          tableName: current.tableName,
          format: current.format,
          filePath: current.filePath,
          rowsExported: current.rowsExported,
          totalRows: current.totalRows,
          elapsedMs: current.elapsedMs,
          status: current.status,
          errorMessage: current.errorMessage,
          kind: activeQueryExportCancel ? "query-export" : "export",
          notifyOnComplete: true,
        },
        activeQueryExportCancel ? { onCancel: activeQueryExportCancel } : undefined,
      );
    }
    if (exportProgressDialog) exportProgressDialog.value = false;
  }

  async function revealGridExportFolder() {
    const filePath = exportProgressState?.value.filePath;
    if (!filePath) return;
    await revealExportFolder(filePath);
  }

  function qualifiedInsertTable(): string | undefined {
    const name = database.value?.trim();
    const table = tableMeta.value?.tableName?.trim();
    if (!name || !table || table.startsWith(`${name}.`)) return undefined;
    const schema = tableMeta.value?.schema?.trim();
    if (schema && schema !== name) return `${name}.${schema}.${table}`;
    if (schema === name) return undefined;
    return `${name}.${table}`;
  }

  async function exportSql(rowIds?: number[], allResults = false, withDatabase = false) {
    await runExclusiveExport(async () => {
      try {
        if (!withDatabase && (await exportFullTableDataViaBackend("sql", rowIds))) return;
        if (!withDatabase && allResults && (await exportAllQueryResults("sql", rowIds))) return;

        const result = await resultToExport(rowIds);
        const exportData = sqlInsertExportData(result);
        const content = await formatSqlInsert({
          databaseType: databaseType.value,
          schema: tableMeta.value?.schema,
          tableName: tableMeta.value?.tableName || "table_name",
          qualifiedTableName: withDatabase ? qualifiedInsertTable() : undefined,
          columns: exportData.columns,
          columnTypes: exportData.columnTypes,
          rows: exportData.rows,
        });
        await saveTextFile(content, `${tableMeta.value?.tableName || "export"}.sql`, "SQL", "sql");
        toast(t("grid.exported"));
      } catch (e: any) {
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  async function copySql() {
    if (!sql.value) return;
    await copyText(sql.value);
  }

  async function copySqlWithoutComments() {
    if (!sql.value) return;
    await copyText(sqlWithoutComments(sql.value));
  }

  async function exportHtml(rowIds?: number[]) {
    await runExclusiveExport(async () => {
      try {
        const result = await resultToExport(rowIds);
        const content = formatHtml(result.columns, result.rows, { title: tableMeta.value?.tableName });
        await saveTextFile(content, `${tableMeta.value?.tableName || "export"}.html`, "HTML", "html");
        toast(t("grid.exported"));
      } catch (e: any) {
        toast(t("grid.exportFailed", { message: e?.message || String(e) }), 5000);
      }
    });
  }

  function sqlInsertExportData(result: { columns: string[]; rows: CellValue[][] }): {
    columns: string[];
    columnTypes?: Array<string | undefined>;
    rows: CellValue[][];
  } {
    const exportColumns = tableMeta.value ? effectiveColumns(sourceColumns.value, result.columns) : result.columns;
    const columnIndexes = exportColumns
      .map((column, index) => ({ column, index }))
      .filter((item): item is { column: string; index: number } => !!item.column);
    return {
      columns: columnIndexes.map((item) => item.column),
      columnTypes: tableMeta.value ? columnIndexes.map((item) => columnTypes.value?.[item.index]) : undefined,
      rows: result.rows.map((row) => columnIndexes.map((item) => row[item.index] ?? null)),
    };
  }

  return {
    copyText,
    copyCell,
    copyRow,
    copyRowAsInsert,
    canCopyRowAsReplaceInto,
    copyRowAsReplaceInto,
    copyRowAsInsertWithDatabase,
    copyRowAsInsertWithoutPrimaryKeys,
    prefetchRowAsInsertStatement,
    canCopyPreparedInsert,
    copyPreparedRowAsInsert,
    prefetchRowAsUpdateStatement,
    canCopyPreparedUpdate,
    copyPreparedRowAsUpdate,
    copyRowAsUpdate,
    canCopyRowAsInsertWithoutPrimaryKeys,
    canCopyRowAsUpdate,
    copyAll,
    copySelectionTsv,
    copySelectionCsv,
    copySelectionJson,
    copySelectionSqlInList,
    copySelectedRowsTsv,
    exportCsv,
    exportJson,
    exportMarkdown,
    exportXlsx,
    exportSql,
    exportSqlWithDatabase: () => exportSql(undefined, false, true),
    exportHtml,
    exportCsvAll: () => exportCsv(undefined, true),
    exportJsonAll: () => exportJson(undefined, true),
    exportMarkdownAll: () => exportMarkdown(undefined, true),
    exportSqlAll: () => exportSql(undefined, true),
    copySql,
    copySqlWithoutComments,
    cancelGridExport,
    minimizeGridExport,
    revealGridExportFolder,
  };
}

async function saveTextFile(content: string, defaultFileName: string, filterName: string, filterExt: string) {
  if (isTauriRuntime()) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const { writeTextFile } = await import("@tauri-apps/plugin-fs");
    const path = await save({
      defaultPath: defaultFileName,
      filters: [{ name: filterName, extensions: [filterExt] }],
    });
    if (path) await writeTextFile(path, content);
    return;
  }

  const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = defaultFileName;
  a.click();
  URL.revokeObjectURL(url);
}

function effectiveColumns(
  sourceColumns: Array<string | undefined> | undefined,
  columns: string[],
): Array<string | undefined> {
  if (!sourceColumns || sourceColumns.length !== columns.length) return columns;
  return sourceColumns;
}

function findColumnIndex(columns: Array<string | undefined>, target: string): number {
  const normalizedTarget = normalizeColumnName(target);
  return columns.findIndex((column) => (column ? normalizeColumnName(column) : "") === normalizedTarget);
}

function normalizeColumnName(name: string): string {
  return name.toUpperCase();
}
