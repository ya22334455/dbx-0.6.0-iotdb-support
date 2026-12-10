<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { matchesNameFilter } from "@/lib/listNameFilter";
import {
  Archive,
  ArrowDown,
  ArrowRight,
  ArrowUp,
  Bookmark,
  ChevronDown,
  CheckSquare,
  Copy,
  Download,
  FileText,
  Folder,
  FolderUp,
  Loader2,
  RefreshCw,
  RotateCcw,
  Search,
  Square,
  Trash2,
  Upload,
  X,
} from "@lucide/vue";
import { RecycleScroller } from "vue-virtual-scroller";
import "vue-virtual-scroller/dist/vue-virtual-scroller.css";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";
import { Button } from "@/components/ui/button";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { useToast } from "@/composables/useToast";
import { useBatchJob } from "@/composables/useBatchJob";
import { copyToClipboard } from "@/lib/clipboard";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { loadRecentList, rememberRecentItem, saveRecentList } from "@/lib/sshRecentList";
import * as api from "@/lib/api";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import type { SftpEntry, SftpTransferDirection, SftpTransferProgress, SftpTransferStatus } from "@/lib/api";
import { useOperationHistoryStore } from "@/stores/operationHistoryStore";
import { useFavoriteStore } from "@/stores/favoriteStore";
import type { QueryTab } from "@/types/database";
import SshLogViewer from "./SshLogViewer.vue";
import SftpSearchDialog from "./SftpSearchDialog.vue";
import SftpChmodDialog from "./SftpChmodDialog.vue";
import SftpSyncDialog from "./SftpSyncDialog.vue";
import { joinLocalSyncPath, joinRemotePath, type SftpSyncAction } from "@/lib/sftpSyncPlan";
import { collectLocalSyncNodes } from "@/lib/sftpSyncWalk";
import {
  buildCompressCommand,
  buildExtractCommand,
  isExtractableArchive,
  sortSftpEntries,
  type SftpSortBy,
  type SftpSortDir,
} from "@/lib/sftpArchive";

const props = defineProps<{
  connectionId: string;
  pathTarget?: QueryTab["sftpPathTarget"];
}>();

const emit = defineEmits<{
  terminalCommand: [command: string];
  commandTemplate: [label: string, values: Record<string, string>];
}>();

type OperationHistoryEntry = {
  id: string;
  name: string;
  target: string;
  durationMs: number;
  status: "success" | "error" | "cancelled";
  error?: string;
  atMs: number;
};

const { t } = useI18n();
const { toast } = useToast();
const {
  running: batchRunning,
  cancelled: batchCancelled,
  done: batchDone,
  total: batchTotal,
  begin: beginBatch,
  tick: tickBatch,
  stop: stopBatch,
  finish: finishBatch,
} = useBatchJob();
const { sizes: sftpDetailSizes, onResized: onSftpDetailResized } = useSplitPaneSizes("dbx-split:sftp-detail", [58, 42]);
const operationHistoryStore = useOperationHistoryStore();
const favoriteStore = useFavoriteStore();

const currentPath = ref("/");
const nameFilter = ref("");
const pathInput = ref("/");
const entries = ref<SftpEntry[]>([]);
const selected = ref<SftpEntry | null>(null);
const selectedPaths = ref<string[]>([]);
const previewText = ref("");
const editorText = ref("");
const editingPreview = ref(false);
const previewMessage = ref("");
const logPath = ref("");
const error = ref("");
const loading = ref(false);
const previewing = ref(false);
const writing = ref(false);
const newFolderName = ref("");
const renameName = ref("");
const transfer = ref<SftpTransferProgress | null>(null);
const activeTransferId = ref<string | null>(null);
const operationHistory = ref<OperationHistoryEntry[]>([]);
const searchOpen = ref(false);
const chmodOpen = ref(false);
const syncOpen = ref(false);
const batchFileDone = ref(0);
const batchFileTotal = ref(0);
const recentPaths = ref<string[]>([]);
const sftpRootRef = ref<HTMLElement | null>(null);
const isDragOver = ref(false);
let unlistenTransfer: (() => void) | null = null;
let unlistenDragDrop: (() => void) | null = null;

const SFTP_ROW_HEIGHT = 40;
// Virtualize a bit earlier so medium directories stay smooth without waiting for thousands of rows.
const SFTP_VIRTUAL_THRESHOLD = 80;

const sortBy = ref<SftpSortBy>("name");
const sortDir = ref<SftpSortDir>("asc");

function toggleSort(nextBy: SftpSortBy) {
  if (sortBy.value === nextBy) {
    sortDir.value = sortDir.value === "asc" ? "desc" : "asc";
  } else {
    sortBy.value = nextBy;
    sortDir.value = nextBy === "name" ? "asc" : "desc";
  }
}

const sortedEntries = computed(() => sortSftpEntries(entries.value, sortBy.value, sortDir.value));

const canExtractSelected = computed(
  () => Boolean(selected.value && selected.value.kind !== "directory" && isExtractableArchive(selected.value.name)),
);

function compressSelectedEntries() {
  const targets = selectedEntries.value.length
    ? selectedEntries.value
    : selected.value
      ? [selected.value]
      : [];
  if (!targets.length) {
    toast("请先勾选或选中需要打包的文件/目录", 1800);
    return;
  }
  const defaultName = targets.length === 1 ? `${targets[0].name}.tar.gz` : `archive-${Date.now().toString().slice(-6)}.tar.gz`;
  const archiveName = window.prompt("输入生成的压缩包名称 (.tar.gz)", defaultName)?.trim();
  if (!archiveName) return;
  const cmd = buildCompressCommand(
    currentPath.value,
    targets.map((entry) => entry.name),
    archiveName,
  );
  if (!cmd) return;
  emit("terminalCommand", cmd);
  toast("已在终端执行打包命令", 1800);
}

function extractSelectedArchive() {
  if (!selected.value || !isExtractableArchive(selected.value.name)) return;
  const cmd = buildExtractCommand(currentPath.value, selected.value.name);
  if (!cmd) return;
  emit("terminalCommand", cmd);
  toast(`已在终端执行解压: ${selected.value.name}`, 1800);
}

const visibleEntries = computed(() =>
  sortedEntries.value.filter((entry) => matchesNameFilter(entry.name, nameFilter.value)),
);
const useVirtualFileList = computed(() => visibleEntries.value.length >= SFTP_VIRTUAL_THRESHOLD);

watch(currentPath, () => {
  nameFilter.value = "";
});

const selectedDownloadEntries = computed(() =>
  sortedEntries.value.filter((entry) => selectedPaths.value.includes(entry.path) && entry.kind !== "directory"),
);

const selectedEntries = computed(() => sortedEntries.value.filter((entry) => selectedPaths.value.includes(entry.path)));
const currentPathIsFavorite = computed(() =>
  favoriteStore.isResourceFavorite("sftp-path", props.connectionId, currentPath.value),
);
const chmodPaths = computed(() => {
  if (selectedEntries.value.length) return selectedEntries.value.map((entry) => entry.path);
  if (selected.value) return [selected.value.path];
  return [currentPath.value];
});
const chmodKind = computed(() => {
  const entry = selectedEntries.value.length === 1 ? selectedEntries.value[0] : selected.value;
  return entry?.kind === "directory" ? "directory" : entry ? "file" : "directory";
});

const transferActive = computed(() => {
  return transfer.value?.status === "started" || transfer.value?.status === "running";
});

const transferTitle = computed(() => {
  const current = transfer.value;
  if (!current) return "";
  const action = transferActionLabel(current.direction);
  if (current.status === "done") return `${action}完成`;
  if (current.status === "cancelled") return `${action}已取消`;
  if (current.status === "error") return `${action}失败`;
  return `${action}中`;
});

const batchFileLabel = computed(() => {
  if (batchFileTotal.value <= 1) return "";
  return t("jobProgress.batchFiles", { done: Math.max(1, batchFileDone.value), total: batchFileTotal.value });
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

function joinLocalPath(base: string, name: string) {
  const normalizedBase = base.replace(/[\\/]+$/, "");
  const separator = normalizedBase.includes("\\") ? "\\" : "/";
  return `${normalizedBase}${separator}${name}`;
}

function shellQuotePath(path: string) {
  return `'${path.replace(/'/g, "'\\''")}'`;
}

function recentPathKey() {
  return `dbx-sftp-recent:${props.connectionId}`;
}

function loadRecentPaths() {
  recentPaths.value = loadRecentList(recentPathKey());
}

function rememberCurrentPath() {
  const path = currentPath.value;
  recentPaths.value = rememberRecentItem(recentPaths.value, path, 12);
  saveRecentList(recentPathKey(), recentPaths.value);
}

async function copyRemotePath(path = selected.value?.path || currentPath.value) {
  if (!path) return;
  try {
    await copyToClipboard(path);
    toast("路径已复制", 1600);
  } catch (err) {
    toast(err instanceof Error ? err.message : String(err), 2500);
  }
}

function openRecentPath(path: string) {
  void loadEntries(path, "打开最近路径");
}

function selectedTerminalDirectory() {
  if (!selected.value) return currentPath.value;
  if (selected.value.kind === "directory") return selected.value.path;
  return parentPath(selected.value.path);
}

function sendTerminalCd() {
  emit("terminalCommand", `cd ${shellQuotePath(selectedTerminalDirectory())}`);
}

function sendTerminalTail() {
  if (!selected.value || selected.value.kind === "directory") return;
  emit("terminalCommand", `tail -f ${shellQuotePath(selected.value.path)}`);
}

function sendTerminalChmod() {
  if (!selected.value || selected.value.kind === "directory") return;
  emit("terminalCommand", `chmod +x ${shellQuotePath(selected.value.path)}`);
}

function applyChmodCommand(command: string) {
  emit("terminalCommand", command);
}

async function ensureLocalDirectory(path: string) {
  const { mkdir } = await import("@tauri-apps/plugin-fs");
  await mkdir(path, { recursive: true });
}

function isExistingPathError(error: unknown) {
  const message = error instanceof Error ? error.message : String(error);
  return /exist|already|file exists/i.test(message);
}

async function runSyncPlan(plan: SftpSyncAction[], localRoot: string, remoteRoot: string) {
  if (!plan.length) return;
  writing.value = true;
  error.value = "";
  beginBatch("同步目录", plan.length, { bubbleMin: 8 });
  try {
    for (const [index, action] of plan.entries()) {
      if (batchCancelled.value || transfer.value?.status === "cancelled") break;
      if (action.type === "mkdir-remote") {
        try {
          await api.sftpMkdir(props.connectionId, { path: joinRemotePath(remoteRoot, action.relativePath) });
        } catch (mkdirError) {
          if (!isExistingPathError(mkdirError)) throw mkdirError;
        }
      } else if (action.type === "mkdir-local") {
        await ensureLocalDirectory(joinLocalSyncPath(localRoot, action.relativePath));
      } else if (action.type === "upload") {
        await runSftpTransfer(
          "upload",
          joinLocalSyncPath(localRoot, action.relativePath),
          joinRemotePath(remoteRoot, action.relativePath),
        );
      } else {
        const localPath = joinLocalSyncPath(localRoot, action.relativePath);
        const parent = localPath.replace(/[\\/][^\\/]+$/, "");
        if (parent && parent !== localPath) await ensureLocalDirectory(parent).catch(() => {});
        await runSftpTransfer("download", localPath, joinRemotePath(remoteRoot, action.relativePath));
      }
      tickBatch(index + 1);
    }
    finishBatch(batchCancelled.value ? "Cancelled" : "Done");
    toast(batchCancelled.value ? "同步已停止" : "同步完成", 2000);
    await loadEntries(currentPath.value, "同步后刷新");
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    finishBatch("Error", message);
  } finally {
    writing.value = false;
  }
}

function sendTerminalVim() {
  if (!selected.value || selected.value.kind === "directory") return;
  emit("terminalCommand", `vim ${shellQuotePath(selected.value.path)}`);
}

function toggleCurrentPathFavorite() {
  const added = favoriteStore.toggleResource({
    kind: "sftp-path",
    connectionId: props.connectionId,
    value: currentPath.value,
  });
  toast(added ? "已收藏 SFTP 路径" : "已取消收藏 SFTP 路径", 2000);
}

function prefillFindCommand() {
  const directory =
    selected.value && selected.value.kind !== "directory" ? parentPath(selected.value.path) : currentPath.value;
  emit("commandTemplate", "查找文件", { path: directory });
}

function prefillDirectoryUsageCommand() {
  const path =
    selected.value && selected.value.kind !== "directory" ? parentPath(selected.value.path) : currentPath.value;
  emit("commandTemplate", "目录占用", { path });
}

function prefillFileLogCommand() {
  if (!selected.value || selected.value.kind === "directory") return;
  emit("commandTemplate", "文件日志", { file: selected.value.path });
}

function prefillFileUsageCommand() {
  if (!selected.value || selected.value.kind === "directory") return;
  emit("commandTemplate", "查看占用文件", { file: selected.value.path });
}

function formatSize(size?: number | null) {
  if (size == null) return "";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

function isTransferCancelled() {
  return transfer.value?.status === "cancelled";
}

function formatOperationTime(atMs: number) {
  return new Date(atMs).toLocaleTimeString();
}

function formatDuration(ms: number) {
  if (ms < 1000) return `${Math.max(1, Math.round(ms))} ms`;
  return `${(ms / 1000).toFixed(ms < 10_000 ? 2 : 1)} s`;
}

function transferActionLabel(direction: SftpTransferDirection) {
  return direction === "upload" ? "上传" : "下载";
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

function localFileName(path: string) {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || "upload.bin";
}

function createTransferId(direction: SftpTransferDirection) {
  const random =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2)}`;
  return `sftp-${direction}-${random}`;
}

function isTerminalTransferStatus(status: SftpTransferStatus) {
  return status === "done" || status === "error" || status === "cancelled";
}

function clearPreviewState() {
  previewText.value = "";
  editorText.value = "";
  editingPreview.value = false;
  previewMessage.value = "";
}

function closeLogViewer() {
  logPath.value = "";
}

function openLogViewer() {
  if (!selected.value || selected.value.kind === "directory") return;
  clearPreviewState();
  logPath.value = selected.value.path;
}

function clearSelections() {
  selectedPaths.value = [];
}

function selectAllEntries() {
  selectedPaths.value = visibleEntries.value.map((entry) => entry.path);
}

function invertEntrySelection() {
  const selectedSet = new Set(selectedPaths.value);
  selectedPaths.value = visibleEntries.value.filter((entry) => !selectedSet.has(entry.path)).map((entry) => entry.path);
}

function pushOperationHistory(
  name: string,
  target: string,
  durationMs: number,
  status: "success" | "error" | "cancelled",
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
    source: "SFTP",
    connectionId: props.connectionId,
    operation: name,
    target,
    durationMs,
    status,
    error: errorMessage,
  });
}

function isSelectedPath(path: string) {
  return selectedPaths.value.includes(path);
}

function toggleSelectedPath(path: string, checked: boolean) {
  selectedPaths.value = checked
    ? Array.from(new Set([...selectedPaths.value, path]))
    : selectedPaths.value.filter((item) => item !== path);
}

function toggleEditing() {
  if (!selected.value || selected.value.kind === "directory" || !previewText.value) return;
  editorText.value = previewText.value;
  editingPreview.value = true;
}

async function saveEditedPreview() {
  if (!selected.value || selected.value.kind === "directory") return;
  const startedAt = performance.now();
  writing.value = true;
  error.value = "";
  try {
    await api.sftpWriteFile(props.connectionId, {
      path: selected.value.path,
      content_base64: bytesToBase64(new TextEncoder().encode(editorText.value)),
    });
    previewText.value = editorText.value;
    editingPreview.value = false;
    toast("文件已保存");
    pushOperationHistory("保存文件", selected.value.path, performance.now() - startedAt, "success");
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory("保存文件", selected.value.path, performance.now() - startedAt, "error", message);
  } finally {
    writing.value = false;
  }
}

function cancelEditing() {
  editorText.value = previewText.value;
  editingPreview.value = false;
}

function handleTransferProgress(progress: SftpTransferProgress) {
  if (progress.transfer_id !== activeTransferId.value) return;
  transfer.value = progress;
  if (!isTerminalTransferStatus(progress.status)) return;

  activeTransferId.value = null;
  if (progress.status === "error") {
    error.value = progress.error || "SFTP transfer failed";
  } else if (progress.status === "done") {
    toast(`${transferActionLabel(progress.direction)}完成`);
  }
}

async function runSftpTransfer(direction: SftpTransferDirection, localPath: string, remotePath: string) {
  const startedAt = performance.now();
  const transferId = createTransferId(direction);
  activeTransferId.value = transferId;
  transfer.value = {
    transfer_id: transferId,
    connection_id: props.connectionId,
    direction,
    remote_path: remotePath,
    local_path: localPath,
    bytes_transferred: 0,
    total_bytes: null,
    status: "started",
    error: null,
  };
  try {
    if (direction === "download") {
      await api.sftpDownloadFile(props.connectionId, {
        transfer_id: transferId,
        remote_path: remotePath,
        local_path: localPath,
      });
    } else {
      await api.sftpUploadFile(props.connectionId, {
        transfer_id: transferId,
        remote_path: remotePath,
        local_path: localPath,
      });
    }
    pushOperationHistory(
      direction === "download" ? "下载文件" : "上传文件",
      direction === "download" ? remotePath : localPath,
      performance.now() - startedAt,
      "success",
    );
  } catch (err) {
    const cancelled = transfer.value?.status === "cancelled";
    const message = err instanceof Error ? err.message : String(err);
    if (!cancelled) {
      error.value = message;
    }
    pushOperationHistory(
      direction === "download" ? "下载文件" : "上传文件",
      direction === "download" ? remotePath : localPath,
      performance.now() - startedAt,
      cancelled ? "cancelled" : "error",
      cancelled ? "" : message,
    );
    if (activeTransferId.value === transferId) activeTransferId.value = null;
    if (!cancelled) throw err;
  }
}

async function loadEntries(path = currentPath.value, operationName = "读取目录") {
  const startedAt = performance.now();
  loading.value = true;
  error.value = "";
  try {
    currentPath.value = normalizePath(path);
    pathInput.value = currentPath.value;
    entries.value = await api.sftpList(props.connectionId, { path: currentPath.value });
    selected.value = null;
    closeLogViewer();
    clearPreviewState();
    renameName.value = "";
    clearSelections();
    pushOperationHistory(operationName, currentPath.value, performance.now() - startedAt, "success");
    rememberCurrentPath();
    return true;
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory(operationName, normalizePath(path), performance.now() - startedAt, "error", message);
    return false;
  } finally {
    loading.value = false;
  }
}

async function locateSearchResult(entry: SftpEntry) {
  const loaded = await loadEntries(parentPath(entry.path), "定位搜索结果");
  if (!loaded) return;
  const target = entries.value.find((candidate) => candidate.path === entry.path);
  if (!target) {
    error.value = `搜索结果已不存在：${entry.path}`;
    return;
  }
  selected.value = target;
  renameName.value = target.name;
}

async function openTypedPath() {
  const path = normalizePath(pathInput.value);
  pathInput.value = path;
  await loadEntries(path, "打开路径");
}

async function previewSelected() {
  if (!selected.value || selected.value.kind === "directory") return;
  const startedAt = performance.now();
  previewing.value = true;
  error.value = "";
  try {
    const file = await api.sftpReadFile(props.connectionId, { path: selected.value.path, max_bytes: 1024 * 1024 });
    const bytes = base64ToBytes(file.content_base64);
    previewText.value = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    editorText.value = previewText.value;
    editingPreview.value = false;
    pushOperationHistory("预览文件", selected.value.path, performance.now() - startedAt, "success");
  } catch (err) {
    clearPreviewState();
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory("预览文件", selected.value.path, performance.now() - startedAt, "error", message);
  } finally {
    previewing.value = false;
  }
}

async function selectEntry(entry: SftpEntry) {
  closeLogViewer();
  selected.value = entry;
  renameName.value = entry.name;
  clearPreviewState();
  if (entry.kind === "directory") {
    await loadEntries(entry.path, "打开目录");
    return;
  }
  if (entry.kind === "symlink") {
    const startedAt = performance.now();
    try {
      const linkedEntries = await api.sftpList(props.connectionId, { path: entry.path });
      currentPath.value = normalizePath(entry.path);
      pathInput.value = currentPath.value;
      entries.value = linkedEntries;
      selected.value = null;
      clearSelections();
      pushOperationHistory("跟随链接", entry.path, performance.now() - startedAt, "success");
      return;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      pushOperationHistory("跟随链接", entry.path, performance.now() - startedAt, "error", message);
    }
  }
  if (!isTextPreviewFile(entry.name)) {
    previewMessage.value = t("ftpBrowser.binaryPreviewSkipped");
    return;
  }
  await previewSelected();
}

async function downloadSelected() {
  if (!selected.value || selected.value.kind === "directory") return;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const localPath = await save({ defaultPath: selected.value.name });
  if (!localPath) return;
  writing.value = true;
  error.value = "";
  try {
    await runSftpTransfer("download", localPath, selected.value.path);
  } catch {
    // Error is already recorded in transfer history.
  } finally {
    writing.value = false;
  }
}

async function downloadCheckedEntries() {
  if (!selectedDownloadEntries.value.length) return;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const directory = await open({ directory: true, multiple: false });
  if (!directory || Array.isArray(directory)) return;
  writing.value = true;
  error.value = "";
  batchFileDone.value = 0;
  batchFileTotal.value = selectedDownloadEntries.value.length;
  let completed = 0;
  try {
    for (const entry of selectedDownloadEntries.value) {
      if (isTransferCancelled()) break;
      batchFileDone.value = completed + 1;
      const localPath = joinLocalPath(directory, entry.name);
      await runSftpTransfer("download", localPath, entry.path);
      completed += 1;
      if (isTransferCancelled()) break;
    }
    if (completed > 0) {
      toast(`已下载 ${completed} 个文件`);
    }
  } finally {
    writing.value = false;
    batchFileDone.value = 0;
    batchFileTotal.value = 0;
  }
}

async function deleteCheckedEntries() {
  const entriesToDelete = [...selectedEntries.value];
  if (
    !entriesToDelete.length ||
    !window.confirm(`确认删除选中的 ${entriesToDelete.length} 个项目？目录只删除空目录。`)
  ) {
    return;
  }

  const startedAt = performance.now();
  writing.value = true;
  error.value = "";
  beginBatch(t("jobProgress.batchDelete"), entriesToDelete.length);
  let completed = 0;
  let deleteErrorMessage = "";
  let failedPath = "";
  try {
    for (const entry of entriesToDelete) {
      if (batchCancelled.value) break;
      failedPath = entry.path;
      await api.sftpDelete(props.connectionId, {
        path: entry.path,
        directory: entry.kind === "directory",
      });
      completed += 1;
      tickBatch(completed);
    }
    finishBatch(batchCancelled.value ? "Cancelled" : "Done");
    if (completed > 0 && !batchCancelled.value) {
      clearSelections();
      selected.value = null;
    }
    if (completed > 0) toast(`已删除 ${completed} 个项目`);
    pushOperationHistory(
      "批量删除",
      currentPath.value,
      performance.now() - startedAt,
      batchCancelled.value ? "cancelled" : "success",
    );
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    deleteErrorMessage = `失败项：${failedPath || "未知"}。已删除 ${completed} 个项目，后续删除已停止：${message}`;
    error.value = deleteErrorMessage;
    finishBatch("Error", message);
    pushOperationHistory("批量删除", failedPath || currentPath.value, performance.now() - startedAt, "error", message);
  } finally {
    writing.value = false;
    await loadEntries(currentPath.value, "刷新目录");
    if (deleteErrorMessage) {
      error.value = deleteErrorMessage;
    }
  }
}

async function ensureRemoteDirectory(remoteDir: string) {
  try {
    await api.sftpMkdir(props.connectionId, { path: remoteDir });
  } catch {
    // Directory may already exist on the remote host.
  }
}

async function uploadLocalPaths(paths: string[]) {
  if (!paths.length || writing.value || transferActive.value) return;
  writing.value = true;
  error.value = "";
  const fileQueue: Array<{ localPath: string; remotePath: string }> = [];
  const dirsToCreate: string[] = [];
  try {
    if (isTauriRuntime(globalThis)) {
      const { stat } = await import("@tauri-apps/plugin-fs");
      for (const localPath of paths) {
        let isDirectory = false;
        try {
          const info = await stat(localPath);
          isDirectory = !!info.isDirectory;
        } catch {
          isDirectory = false;
        }
        if (isDirectory) {
          const remoteBase = joinPath(currentPath.value, localFileName(localPath));
          dirsToCreate.push(remoteBase);
          const nodes = await collectLocalSyncNodes(localPath);
          for (const node of nodes) {
            if (node.kind === "directory") {
              dirsToCreate.push(joinRemotePath(remoteBase, node.relativePath));
            } else {
              fileQueue.push({
                localPath: joinLocalSyncPath(localPath, node.relativePath),
                remotePath: joinRemotePath(remoteBase, node.relativePath),
              });
            }
          }
        } else {
          fileQueue.push({
            localPath,
            remotePath: joinPath(currentPath.value, localFileName(localPath)),
          });
        }
      }
    } else {
      for (const localPath of paths) {
        fileQueue.push({
          localPath,
          remotePath: joinPath(currentPath.value, localFileName(localPath)),
        });
      }
    }

    // Create directories shallowest-first so nested paths succeed.
    const uniqueDirs = [...new Set(dirsToCreate)].sort((a, b) => a.split("/").length - b.split("/").length);
    for (const remoteDir of uniqueDirs) {
      await ensureRemoteDirectory(remoteDir);
    }

    batchFileDone.value = 0;
    batchFileTotal.value = fileQueue.length;
    let uploaded = 0;
    for (const item of fileQueue) {
      if (isTransferCancelled()) break;
      batchFileDone.value = uploaded + 1;
      await runSftpTransfer("upload", item.localPath, item.remotePath);
      if (isTransferCancelled()) break;
      uploaded += 1;
    }
    if (uploaded > 0 || uniqueDirs.length > 0) {
      toast(
        uniqueDirs.length > 0
          ? `已上传 ${uploaded} 个文件（含 ${uniqueDirs.length} 个目录）`
          : t("ftpBrowser.uploaded", { count: uploaded }),
      );
      await loadEntries(currentPath.value, "刷新目录");
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
    batchFileDone.value = 0;
    batchFileTotal.value = 0;
  }
}

async function uploadBrowserFiles(files: File[]) {
  if (!files.length || writing.value || transferActive.value) return;
  writing.value = true;
  error.value = "";
  let uploaded = 0;
  try {
    const createdDirs = new Set<string>();
    for (const file of files) {
      const relPath = ((file as File & { webkitRelativePath?: string }).webkitRelativePath || file.name).replace(
        /^\/+/,
        "",
      );
      const segments = relPath.split("/").filter(Boolean);
      if (segments.length > 1) {
        let dirCursor = currentPath.value;
        for (const segment of segments.slice(0, -1)) {
          dirCursor = joinPath(dirCursor, segment);
          if (!createdDirs.has(dirCursor)) {
            await ensureRemoteDirectory(dirCursor);
            createdDirs.add(dirCursor);
          }
        }
      }
      const targetPath = segments.reduce((acc, segment) => joinPath(acc, segment), currentPath.value);
      const bytes = new Uint8Array(await file.arrayBuffer());
      await api.sftpWriteFile(props.connectionId, {
        path: targetPath,
        content_base64: bytesToBase64(bytes),
      });
      uploaded += 1;
    }
    if (uploaded > 0) {
      toast(t("ftpBrowser.uploaded", { count: uploaded }));
      await loadEntries(currentPath.value, "刷新目录");
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

function pickBrowserFiles(directory: boolean): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    if (directory) {
      (input as HTMLInputElement & { webkitdirectory?: boolean }).webkitdirectory = true;
    }
    input.onchange = () => resolve(Array.from(input.files ?? []));
    input.click();
  });
}

async function uploadLocalFiles() {
  if (!isTauriRuntime(globalThis)) {
    const files = await pickBrowserFiles(false);
    await uploadBrowserFiles(files);
    return;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selectedPathsRaw = await open({ multiple: true, directory: false });
  const paths = Array.isArray(selectedPathsRaw) ? selectedPathsRaw : selectedPathsRaw ? [selectedPathsRaw] : [];
  await uploadLocalPaths(paths);
}

async function uploadLocalFolder() {
  if (!isTauriRuntime(globalThis)) {
    const files = await pickBrowserFiles(true);
    await uploadBrowserFiles(files);
    return;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selectedDir = await open({ multiple: true, directory: true });
  const paths = Array.isArray(selectedDir) ? selectedDir : selectedDir ? [selectedDir] : [];
  await uploadLocalPaths(paths);
}

function pointHitsSshWorkspace(position?: { x: number; y: number }): boolean {
  const root = sftpRootRef.value;
  if (!root) return false;
  const host = (root.closest(".ssh-workspace-splitpanes") as HTMLElement | null) ?? root;
  const rect = host.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return false;
  if (!position) return true;
  const dpr = window.devicePixelRatio || 1;
  const candidates = [
    { x: position.x, y: position.y },
    { x: position.x / dpr, y: position.y / dpr },
  ];
  return candidates.some((pt) => pt.x >= rect.left && pt.x <= rect.right && pt.y >= rect.top && pt.y <= rect.bottom);
}

async function handleWebDrop(event: DragEvent) {
  isDragOver.value = false;
  if (isTauriRuntime(globalThis)) return;
  const files = Array.from(event.dataTransfer?.files ?? []);
  if (!files.length || writing.value || transferActive.value) return;
  writing.value = true;
  error.value = "";
  let uploaded = 0;
  try {
    for (const file of files) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      await api.sftpWriteFile(props.connectionId, {
        path: joinPath(currentPath.value, file.name),
        content_base64: bytesToBase64(bytes),
      });
      uploaded += 1;
    }
    if (uploaded > 0) {
      toast(t("ftpBrowser.uploaded", { count: uploaded }));
      await loadEntries(currentPath.value, "刷新目录");
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    writing.value = false;
  }
}

async function cancelTransfer() {
  const transferId = activeTransferId.value;
  if (!transferId) return;
  await api.sftpCancelTransfer(transferId);
}

async function createFolder() {
  const name = newFolderName.value.trim();
  if (!name) return;
  const startedAt = performance.now();
  writing.value = true;
  error.value = "";
  try {
    await api.sftpMkdir(props.connectionId, { path: joinPath(currentPath.value, name) });
    newFolderName.value = "";
    await loadEntries(currentPath.value, "刷新目录");
    pushOperationHistory("新建文件夹", joinPath(currentPath.value, name), performance.now() - startedAt, "success");
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory(
      "新建文件夹",
      joinPath(currentPath.value, name),
      performance.now() - startedAt,
      "error",
      message,
    );
  } finally {
    writing.value = false;
  }
}

async function renameSelected() {
  if (!selected.value) return;
  const name = renameName.value.trim();
  if (!name || name === selected.value.name) return;
  const startedAt = performance.now();
  writing.value = true;
  error.value = "";
  try {
    await api.sftpRename(props.connectionId, {
      from_path: selected.value.path,
      to_path: joinPath(parentPath(selected.value.path), name),
    });
    pushOperationHistory("重命名", selected.value.path, performance.now() - startedAt, "success");
    await loadEntries(currentPath.value, "刷新目录");
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory("重命名", selected.value.path, performance.now() - startedAt, "error", message);
  } finally {
    writing.value = false;
  }
}

async function deleteSelected() {
  if (!selected.value || !window.confirm(t("ftpBrowser.deleteConfirm", { name: selected.value.name }))) return;
  const startedAt = performance.now();
  writing.value = true;
  error.value = "";
  try {
    await api.sftpDelete(props.connectionId, {
      path: selected.value.path,
      directory: selected.value.kind === "directory",
    });
    pushOperationHistory("删除", selected.value.path, performance.now() - startedAt, "success");
    await loadEntries(currentPath.value, "刷新目录");
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    pushOperationHistory("删除", selected.value.path, performance.now() - startedAt, "error", message);
  } finally {
    writing.value = false;
  }
}

onMounted(() => {
  loadRecentPaths();
  void loadEntries(props.pathTarget?.path || "/", "读取目录");
  void api
    .listenSftpTransferProgress(handleTransferProgress)
    .then((unlisten) => {
      unlistenTransfer = unlisten;
    })
    .catch(() => {});
  if (isTauriRuntime(globalThis)) {
    void import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((event) => {
          const payload = event.payload;
          if (payload.type === "enter" || payload.type === "over") {
            isDragOver.value = pointHitsSshWorkspace(payload.position);
            return;
          }
          if (payload.type === "leave") {
            isDragOver.value = false;
            return;
          }
          if (payload.type === "drop") {
            isDragOver.value = false;
            if (!pointHitsSshWorkspace(payload.position)) return;
            void uploadLocalPaths(payload.paths);
          }
        }),
      )
      .then((unlisten) => {
        unlistenDragDrop = unlisten;
      })
      .catch(() => {});
  }
});

watch(
  () => props.connectionId,
  () => {
    loadRecentPaths();
  },
);

watch(
  () => props.pathTarget?.requestId,
  () => {
    if (props.pathTarget) void loadEntries(props.pathTarget.path, "打开收藏路径");
  },
);

onBeforeUnmount(() => {
  unlistenTransfer?.();
  unlistenDragDrop?.();
  if (activeTransferId.value) void api.sftpCancelTransfer(activeTransferId.value);
});
</script>

<template>
  <div
    ref="sftpRootRef"
    data-sftp-dropzone="active"
    class="relative flex h-full min-h-0 flex-col bg-background"
    @dragover.prevent="isDragOver = true"
    @dragleave.self="isDragOver = false"
    @drop.prevent="handleWebDrop"
  >
    <div
      v-if="isDragOver"
      class="pointer-events-none absolute inset-2 z-30 flex flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed border-primary bg-primary/10 backdrop-blur-xs"
    >
      <Upload class="size-7 text-primary" />
      <div class="text-xs font-medium text-primary">松开鼠标上传文件或文件夹到 {{ currentPath }}</div>
    </div>
    <div class="flex min-h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <span class="shrink-0 text-sm font-medium">SFTP</span>
      <Input
        v-model="pathInput"
        class="h-7 min-w-[160px] flex-1 font-mono text-xs"
        :placeholder="t('ftpBrowser.pathPlaceholder')"
        @keydown.enter.prevent="openTypedPath"
      />
      <DropdownMenu v-if="recentPaths.length">
        <DropdownMenuTrigger as-child>
          <Button variant="ghost" size="icon" class="size-7" title="最近打开的目录">
            <ChevronDown class="size-3.5" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" class="min-w-56 max-w-80">
          <DropdownMenuItem
            v-for="path in recentPaths"
            :key="path"
            class="font-mono text-xs"
            @click="openRecentPath(path)"
          >
            {{ path }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Button
        variant="ghost"
        size="icon"
        class="size-7"
        title="复制当前路径"
        @click="copyRemotePath(currentPath)"
      >
        <Copy class="size-3.5" />
      </Button>
      <Button
        variant="outline"
        size="icon"
        class="size-7"
        :disabled="loading"
        :title="t('ftpBrowser.openPath')"
        @click="openTypedPath"
      >
        <ArrowRight class="size-3.5" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        :disabled="loading"
        :title="t('mqUi.refresh')"
        @click="loadEntries(pathInput, '刷新目录')"
      >
        <Loader2 v-if="loading" class="size-4 animate-spin" />
        <RefreshCw v-else class="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="sm"
        class="h-8 px-2"
        :disabled="currentPath === '/'"
        @click="loadEntries(parentPath(currentPath), '返回上级')"
      >
        ..
      </Button>
      <Button variant="ghost" size="icon" class="size-7" title="搜索当前目录" @click="searchOpen = true">
        <Search class="size-4" />
      </Button>
      <Input v-model="nameFilter" class="h-7 w-36 text-xs" :placeholder="t('common.nameFilter')" />
      <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" title="修改权限" @click="chmodOpen = true">
        chmod
      </Button>
      <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" title="同步本地和远程目录" @click="syncOpen = true">
        同步
      </Button>
      <Button
        variant="ghost"
        size="icon"
        class="size-7"
        :title="currentPathIsFavorite ? '取消收藏当前路径' : '收藏当前路径'"
        @click="toggleCurrentPathFavorite"
      >
        <Bookmark class="size-4" :class="currentPathIsFavorite ? 'fill-current text-primary' : ''" />
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger as-child>
          <Button variant="ghost" size="sm" class="h-7 gap-1 px-2 text-xs" title="填入运维命令栏">
            命令
            <ChevronDown class="size-3" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="min-w-40">
          <DropdownMenuItem @click="prefillFindCommand">在当前目录查找</DropdownMenuItem>
          <DropdownMenuItem @click="prefillDirectoryUsageCommand">查看当前目录占用</DropdownMenuItem>
          <DropdownMenuItem v-if="selected && selected.kind !== 'directory'" @click="prefillFileLogCommand">
            追踪所选文件日志
          </DropdownMenuItem>
          <DropdownMenuItem v-if="selected && selected.kind !== 'directory'" @click="prefillFileUsageCommand">
            查看所选文件占用
          </DropdownMenuItem>
          <DropdownMenuItem :disabled="selectedEntries.length === 0 && !selected" @click="compressSelectedEntries">
            打包选中项为 .tar.gz
          </DropdownMenuItem>
          <DropdownMenuItem v-if="canExtractSelected" @click="extractSelectedArchive">
            解压当前压缩包
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>

    <SftpSearchDialog
      v-model:open="searchOpen"
      :connection-id="props.connectionId"
      :root-path="currentPath"
      @locate="locateSearchResult"
    />
    <SftpChmodDialog v-model:open="chmodOpen" :paths="chmodPaths" :kind="chmodKind" @apply="applyChmodCommand" />
    <SftpSyncDialog
      v-model:open="syncOpen"
      :connection-id="props.connectionId"
      :remote-path="currentPath"
      @run="runSyncPlan"
    />

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div v-if="transfer" class="shrink-0 border-b px-3 py-2 text-xs">
      <div class="mb-1 flex items-center justify-between gap-2">
        <div class="min-w-0">
          <div class="truncate font-medium">{{ transferTitle }}</div>
          <div class="truncate font-mono text-muted-foreground">
            {{ transfer.direction === "upload" ? transfer.local_path : transfer.remote_path }}
          </div>
        </div>
        <Button
          v-if="transferActive"
          variant="ghost"
          size="icon"
          class="size-7"
          :title="t('mqUi.cancel')"
          @click="cancelTransfer"
        >
          <X class="size-3.5" />
        </Button>
      </div>
      <JobProgressPanel
        compact
        hide-rows
        :rows-done="0"
        :bytes-read="transfer.bytes_transferred"
        :bytes-total="transfer.total_bytes || null"
        :status="transfer.status === 'started' ? 'running' : transfer.status"
        :extra-label="batchFileLabel"
      />
    </div>
    <div v-else-if="batchRunning" class="shrink-0 border-b px-3 py-2 flex items-start gap-2">
      <JobProgressPanel
        class="min-w-0 flex-1"
        compact
        :rows-done="batchDone"
        :total-rows="batchTotal"
        status="Running"
        :running-label="t('jobProgress.batchDelete')"
      />
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="stopBatch">
        <Square class="h-3.5 w-3.5" />
        {{ t("jobProgress.stop") }}
      </Button>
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
              : item.status === 'cancelled'
                ? 'border-amber-500/30 bg-amber-500/10 text-amber-700'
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
            <span>{{ item.status === "success" ? "OK" : item.status === "cancelled" ? "Cancelled" : "Error" }}</span>
          </div>
          <div v-if="item.error" class="mt-1 break-words text-[11px]">{{ item.error }}</div>
        </div>
      </div>
    </details>

    <div class="flex min-h-0 flex-1 flex-col">
      <div class="flex min-h-10 shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
        <Input
          v-model="newFolderName"
          class="h-7 min-w-0 flex-1"
          :placeholder="t('ftpBrowser.newFolderPlaceholder')"
          @keydown.enter="createFolder"
        />
        <Button size="sm" class="h-7" :disabled="writing || !newFolderName.trim()" @click="createFolder">
          {{ t("ftpBrowser.mkdir") }}
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="writing || transferActive"
          @click="uploadLocalFiles"
        >
          <Upload class="size-3.5" />
          {{ t("ftpBrowser.upload") }}
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5"
          title="选择本地文件夹递归上传"
          :disabled="writing || transferActive"
          @click="uploadLocalFolder"
        >
          <FolderUp class="size-3.5" />
          传目录
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5"
          title="将选中项打包为 .tar.gz"
          :disabled="writing || (selectedEntries.length === 0 && !selected)"
          @click="compressSelectedEntries"
        >
          <Archive class="size-3.5" />
          打包
        </Button>
        <Button
          v-if="canExtractSelected"
          variant="outline"
          size="sm"
          class="h-7 gap-1.5"
          title="在终端解压当前压缩包"
          @click="extractSelectedArchive"
        >
          <Archive class="size-3.5" />
          解压
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="writing || sortedEntries.length === 0"
          title="全选当前目录"
          @click="selectAllEntries"
        >
          <CheckSquare class="size-3.5" />
          全选
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="writing || sortedEntries.length === 0"
          title="反选当前目录"
          @click="invertEntrySelection"
        >
          <RotateCcw class="size-3.5" />
          反选
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="writing || selectedEntries.length === 0"
          title="清空选择"
          @click="clearSelections"
        >
          <X class="size-3.5" />
          清空
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="writing || transferActive || selectedDownloadEntries.length === 0"
          @click="downloadCheckedEntries"
        >
          <Download class="size-3.5" />
          批量下载
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1.5 text-destructive"
          :disabled="writing || transferActive || selectedEntries.length === 0"
          @click="deleteCheckedEntries"
        >
          <Trash2 class="size-3.5" />
          批量删除
        </Button>
        <span v-if="selectedEntries.length" class="text-xs text-muted-foreground">
          已选 {{ selectedEntries.length }} 项<span v-if="selectedDownloadEntries.length">
            / {{ selectedDownloadEntries.length }} 个可下载文件</span
          >
        </span>
      </div>

      <Splitpanes horizontal class="sftp-workspace-splitpanes min-h-0 flex-1" @resized="onSftpDetailResized">
        <Pane :size="sftpDetailSizes[0]" :min-size="28" class="min-h-0">
          <div class="flex h-full min-h-0 flex-col">
            <div class="flex h-7 shrink-0 items-center gap-2 overflow-hidden border-b bg-muted/20 px-3 text-[11px] text-muted-foreground select-none">
              <button
                type="button"
                class="inline-flex shrink-0 items-center gap-0.5 hover:text-foreground"
                :class="{ 'font-medium text-foreground': sortBy === 'name' }"
                @click="toggleSort('name')"
              >
                名称
                <ArrowUp v-if="sortBy === 'name' && sortDir === 'asc'" class="size-3" />
                <ArrowDown v-else-if="sortBy === 'name' && sortDir === 'desc'" class="size-3" />
              </button>
              <div class="ml-auto flex shrink-0 items-center gap-2.5">
                <button
                  type="button"
                  class="inline-flex shrink-0 items-center gap-0.5 hover:text-foreground"
                  :class="{ 'font-medium text-foreground': sortBy === 'modified' }"
                  @click="toggleSort('modified')"
                >
                  时间
                  <ArrowUp v-if="sortBy === 'modified' && sortDir === 'asc'" class="size-3" />
                  <ArrowDown v-else-if="sortBy === 'modified' && sortDir === 'desc'" class="size-3" />
                </button>
                <button
                  type="button"
                  class="inline-flex shrink-0 items-center gap-0.5 hover:text-foreground"
                  :class="{ 'font-medium text-foreground': sortBy === 'size' }"
                  @click="toggleSort('size')"
                >
                  大小
                  <ArrowUp v-if="sortBy === 'size' && sortDir === 'asc'" class="size-3" />
                  <ArrowDown v-else-if="sortBy === 'size' && sortDir === 'desc'" class="size-3" />
                </button>
              </div>
              <span v-if="useVirtualFileList" class="shrink-0 text-[10px]">({{ visibleEntries.length }})</span>
            </div>
            <RecycleScroller
              v-if="useVirtualFileList && visibleEntries.length > 0"
              class="sftp-file-scroller min-h-0 flex-1"
              :items="visibleEntries"
              :item-size="SFTP_ROW_HEIGHT"
              :buffer="240"
              :prerender="24"
              :skip-hover="true"
              key-field="path"
            >
              <template #default="{ item: entry }">
                <div
                  class="sftp-file-row grid grid-cols-[20px_22px_minmax(0,1fr)_74px] items-center gap-2 border-b px-3 text-sm hover:bg-muted/50"
                  :class="selected?.path === entry.path ? 'bg-primary/10' : ''"
                  :style="{ height: `${SFTP_ROW_HEIGHT}px` }"
                >
                  <input
                    type="checkbox"
                    class="size-3.5"
                    :checked="isSelectedPath(entry.path)"
                    @click.stop
                    @change="toggleSelectedPath(entry.path, ($event.target as HTMLInputElement).checked)"
                  />
                  <button type="button" class="contents" @click="selectEntry(entry)">
                    <Folder v-if="entry.kind === 'directory'" class="size-4 text-blue-500" />
                    <FileText v-else class="size-4 text-muted-foreground" />
                    <span class="truncate" :class="entry.kind === 'directory' ? 'font-medium' : ''">
                      {{ entry.name }}
                      <span v-if="entry.kind === 'symlink'" class="ml-1 text-[11px] text-amber-600">link</span>
                    </span>
                    <span class="text-right text-xs tabular-nums text-muted-foreground">{{
                      formatSize(entry.size)
                    }}</span>
                  </button>
                </div>
              </template>
            </RecycleScroller>
            <div v-else class="min-h-0 flex-1 overflow-auto">
              <div
                v-for="entry in visibleEntries"
                :key="entry.path"
                class="grid grid-cols-[20px_22px_minmax(0,1fr)_74px] items-center gap-2 border-b px-3 py-2 text-sm hover:bg-muted/50"
                :class="selected?.path === entry.path ? 'bg-primary/10' : ''"
              >
                <input
                  type="checkbox"
                  class="size-3.5"
                  :checked="isSelectedPath(entry.path)"
                  @click.stop
                  @change="toggleSelectedPath(entry.path, ($event.target as HTMLInputElement).checked)"
                />
                <button type="button" class="contents" @click="selectEntry(entry)">
                  <Folder v-if="entry.kind === 'directory'" class="size-4 text-blue-500" />
                  <FileText v-else class="size-4 text-muted-foreground" />
                  <span class="truncate" :class="entry.kind === 'directory' ? 'font-medium' : ''">
                    {{ entry.name }}
                    <span v-if="entry.kind === 'symlink'" class="ml-1 text-[11px] text-amber-600">link</span>
                  </span>
                  <span class="text-right text-xs tabular-nums text-muted-foreground">{{
                    formatSize(entry.size)
                  }}</span>
                </button>
              </div>
              <div v-if="!loading && visibleEntries.length === 0" class="p-6 text-center text-sm text-muted-foreground">
                {{ t("ftpBrowser.empty") }}
              </div>
            </div>
          </div>
        </Pane>
        <Pane :size="sftpDetailSizes[1]" :min-size="18" class="min-h-0">
          <div class="flex h-full min-h-0 flex-col">
            <div class="flex h-9 items-center justify-between gap-2 border-b px-3 text-xs font-medium">
              <span>{{ t("ftpBrowser.detailTitle") }}</span>
              <div v-if="selected" class="flex shrink-0 items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 text-xs"
                  title="复制远程路径"
                  @click="copyRemotePath(selected.path)"
                >
                  路径
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 font-mono text-xs"
                  title="cd 到终端"
                  @click="sendTerminalCd"
                >
                  cd
                </Button>
                <Button
                  v-if="selected.kind !== 'directory'"
                  :variant="logPath === selected.path ? 'secondary' : 'ghost'"
                  size="sm"
                  class="h-7 px-2 text-xs"
                  title="在日志查看器中打开"
                  @click="openLogViewer"
                >
                  日志
                </Button>
                <Button
                  v-if="selected.kind !== 'directory'"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 font-mono text-xs"
                  title="tail -f 到终端"
                  @click="sendTerminalTail"
                >
                  tail
                </Button>
                <Button
                  v-if="selected.kind !== 'directory'"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 font-mono text-xs"
                  title="chmod +x 到终端"
                  @click="sendTerminalChmod"
                >
                  +x
                </Button>
                <Button
                  v-if="selected.kind !== 'directory'"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 font-mono text-xs"
                  title="vim 到终端"
                  @click="sendTerminalVim"
                >
                  vim
                </Button>
                <Button
                  v-if="selected.kind !== 'directory' && !logPath"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 text-xs"
                  :disabled="writing || !previewText"
                  @click="toggleEditing"
                >
                  编辑
                </Button>
                <Button
                  v-if="editingPreview"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 text-xs text-emerald-700"
                  :disabled="writing"
                  @click="saveEditedPreview"
                >
                  保存
                </Button>
                <Button
                  v-if="editingPreview"
                  variant="ghost"
                  size="sm"
                  class="h-7 px-2 text-xs"
                  :disabled="writing"
                  @click="cancelEditing"
                >
                  取消
                </Button>
                <Button
                  v-if="selected.kind !== 'directory'"
                  variant="ghost"
                  size="icon"
                  class="size-7"
                  :disabled="writing || transferActive"
                  :title="t('ftpBrowser.download')"
                  @click="downloadSelected"
                >
                  <Download class="size-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  class="size-7 text-destructive"
                  :disabled="writing || transferActive"
                  :title="t('mqUi.delete')"
                  @click="deleteSelected"
                >
                  <Trash2 class="size-3.5" />
                </Button>
              </div>
            </div>
            <div v-if="selected" class="border-b p-2">
              <div class="truncate text-sm font-medium">{{ selected.name }}</div>
              <div class="truncate font-mono text-xs text-muted-foreground">{{ selected.path }}</div>
              <div class="mt-2 flex items-center gap-2">
                <Input
                  v-model="renameName"
                  class="h-7 min-w-0 flex-1"
                  :placeholder="t('ftpBrowser.renamePlaceholder')"
                />
                <Button
                  variant="outline"
                  size="sm"
                  class="h-7"
                  :disabled="writing || !renameName.trim()"
                  @click="renameSelected"
                >
                  {{ t("ftpBrowser.rename") }}
                </Button>
              </div>
            </div>
            <div class="min-h-0 flex-1 overflow-auto" :class="logPath ? 'p-0' : 'p-3'">
              <SshLogViewer
                v-if="logPath && selected?.path === logPath"
                :key="logPath"
                :connection-id="props.connectionId"
                :path="logPath"
                @close="closeLogViewer"
              />
              <div v-else-if="previewing" class="flex h-full items-center justify-center text-sm text-muted-foreground">
                <Loader2 class="mr-2 size-4 animate-spin" />
                {{ t("ftpBrowser.loadingPreview") }}
              </div>
              <textarea
                v-else-if="editingPreview"
                v-model="editorText"
                class="h-full min-h-[160px] w-full resize-none rounded border bg-background p-3 font-mono text-xs outline-none"
              />
              <pre
                v-else-if="previewText"
                class="whitespace-pre-wrap break-words rounded bg-muted/30 p-3 font-mono text-xs"
                >{{ previewText }}</pre
              >
              <div v-else class="flex h-full items-center justify-center text-center text-sm text-muted-foreground">
                {{
                  selected?.kind === "directory"
                    ? t("ftpBrowser.directorySelected")
                    : previewMessage || t("ftpBrowser.noPreview")
                }}
              </div>
            </div>
          </div>
        </Pane>
      </Splitpanes>
    </div>
  </div>
</template>

<style scoped>
.sftp-workspace-splitpanes :deep(.splitpanes--horizontal > .splitpanes__splitter) {
  height: 5px !important;
  border-top: 0;
  background: var(--border);
  cursor: row-resize;
}

.sftp-workspace-splitpanes :deep(.splitpanes__splitter:hover),
.sftp-workspace-splitpanes :deep(.splitpanes__splitter:active) {
  background: var(--primary) !important;
}

.sftp-file-scroller {
  height: 100%;
  overflow-y: auto;
}
</style>
