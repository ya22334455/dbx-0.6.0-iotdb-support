import { reactive, computed } from "vue";
import { useI18n } from "vue-i18n";
import * as api from "@/lib/api";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { useToast } from "@/composables/useToast";

export type ExportTaskKind =
  | "export"
  | "transfer"
  | "import"
  | "sql-file"
  | "db-export"
  | "query-export"
  | "job";

export interface ExportTask {
  exportId: string;
  tableName: string;
  format: string;
  filePath: string;
  rowsExported: number;
  totalRows: number | null;
  bytesRead?: number | null;
  bytesTotal?: number | null;
  elapsedMs: number;
  startedAt: number;
  status: string;
  errorMessage: string | null;
  kind?: ExportTaskKind;
  cancellable?: boolean;
  notifyOnComplete?: boolean;
  notified?: boolean;
}

const taskMap = reactive<Map<string, ExportTask>>(new Map());
const cancelHandlers = new Map<string, () => Promise<void> | void>();

export function isExportTaskActive(status: string): boolean {
  const value = status.toLowerCase();
  return (
    value === "running" ||
    value === "writing" ||
    value === "started" ||
    value === "statementdone" ||
    value === "statementfailed"
  );
}

export function isExportTaskFinished(status: string): boolean {
  const value = status.toLowerCase();
  return value === "done" || value === "error" || value === "cancelled";
}

export function isRevealableExportPath(task: Pick<ExportTask, "filePath" | "kind">): boolean {
  const path = task.filePath?.trim();
  if (!path || path.startsWith("__web_export_")) return false;
  if (task.kind === "import" || task.kind === "sql-file" || task.kind === "transfer") return false;
  return true;
}

export function canRevealExportFolder(task: Pick<ExportTask, "filePath" | "kind">): boolean {
  return isTauriRuntime() && isRevealableExportPath(task);
}

export async function revealExportFolder(filePath: string): Promise<void> {
  if (!filePath || !isTauriRuntime()) return;
  const { open } = await import("@tauri-apps/plugin-shell");
  const dir = filePath.replace(/[/\\][^/\\]+$/, "");
  if (dir) await open(dir);
}

export function useExportTracker() {
  const { t } = useI18n();
  const { toast } = useToast();
  const tasks = computed(() => Array.from(taskMap.values()));

  const activeCount = computed(() => tasks.value.filter((task) => isExportTaskActive(task.status)).length);

  const hasActive = computed(() => activeCount.value > 0);

  function addTask(tableName: string, format: string, filePath: string, exportId?: string): ExportTask {
    const id = exportId || crypto.randomUUID();
    const existing = taskMap.get(id);
    if (existing) return existing;
    const task = reactive<ExportTask>({
      exportId: id,
      tableName,
      format,
      filePath,
      rowsExported: 0,
      totalRows: null,
      elapsedMs: 0,
      startedAt: Date.now(),
      status: "Running",
      errorMessage: null,
      kind: "export",
    });
    taskMap.set(id, task);
    return task;
  }

  function attachTask(
    partial: Partial<ExportTask> & { exportId: string; tableName: string },
    options?: { onCancel?: () => Promise<void> | void },
  ): ExportTask {
    if (options?.onCancel) cancelHandlers.set(partial.exportId, options.onCancel);
    const existing = taskMap.get(partial.exportId);
    if (existing) {
      Object.assign(existing, partial);
      return existing;
    }
    const task = reactive<ExportTask>({
      format: "csv",
      filePath: "",
      rowsExported: 0,
      totalRows: null,
      elapsedMs: 0,
      startedAt: Date.now() - (partial.elapsedMs ?? 0),
      status: "Running",
      errorMessage: null,
      kind: "export",
      ...partial,
    });
    taskMap.set(partial.exportId, task);
    return task;
  }

  function notifyIfNeeded(task: ExportTask) {
    if (!task.notifyOnComplete || task.notified || !isExportTaskFinished(task.status)) return;
    task.notified = true;
    const name = task.tableName || t("exportProgress.popoverTitle");
    const status = task.status.toLowerCase();
    if (status === "done") {
      toast(t("exportProgress.backgroundDone", { name }), 4000);
    } else if (status === "cancelled") {
      toast(t("exportProgress.backgroundCancelled", { name }), 4000);
    } else {
      toast(t("exportProgress.backgroundError", { name, message: task.errorMessage || "" }), 5000);
    }
  }

  function updateTask(exportId: string, patch: Partial<ExportTask>) {
    const task = taskMap.get(exportId);
    if (!task) return;
    Object.assign(task, patch);
    notifyIfNeeded(task);
  }

  function removeTask(exportId: string) {
    taskMap.delete(exportId);
    cancelHandlers.delete(exportId);
  }

  function clearFinished() {
    for (const [id, task] of taskMap) {
      if (isExportTaskFinished(task.status)) {
        taskMap.delete(id);
        cancelHandlers.delete(id);
      }
    }
  }

  async function cancelTask(exportId: string) {
    const extra = cancelHandlers.get(exportId);
    if (extra) {
      try {
        await extra();
      } catch {
        // ignore
      }
      return;
    }
    const task = taskMap.get(exportId);
    if (!task || task.cancellable === false || task.kind === "job") return;
    try {
      if (task.kind === "transfer") {
        await api.cancelTransfer(exportId);
      } else if (task.kind === "import") {
        await api.cancelTableImport(exportId);
      } else if (task.kind === "sql-file") {
        await api.cancelSqlFileExecution(exportId);
      } else if (task.kind === "db-export") {
        await api.cancelDatabaseExport(exportId);
      } else {
        await api.cancelTableExport(exportId);
      }
    } catch {
      // ignore
    }
  }

  async function revealTaskFolder(exportId: string) {
    const task = taskMap.get(exportId);
    if (!task || !canRevealExportFolder(task)) return;
    await revealExportFolder(task.filePath);
  }

  return {
    tasks,
    activeCount,
    hasActive,
    addTask,
    attachTask,
    updateTask,
    removeTask,
    clearFinished,
    cancelTask,
    revealTaskFolder,
  };
}
