<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  ArrowDown,
  ClipboardCopy,
  ClipboardPaste,
  Command,
  Eraser,
  FileDown,
  FolderSync,
  Plus,
  RefreshCw,
  Search,
  X,
} from "@lucide/vue";
import { Terminal, type ILink } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { copyToClipboard, readTextFromClipboard } from "@/lib/clipboard";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { findMatchesInLines, nextMatchIndex, stripAnsi, type TerminalSearchMatch } from "@/lib/sshTerminalSearch";
import { highlightTerminalChunk } from "@/lib/sshLogHighlight";
import {
  isDangerousMultiLinePaste,
  resolveSshTerminalTheme,
  type SshCursorStyle,
  type SshRightClickMode,
  type SshTerminalThemeId,
} from "@/lib/sshTerminalThemes";
import { useToast } from "@/composables/useToast";
import type { SshTerminalTabState } from "@/stores/sshWorkspaceStore";

const props = withDefaults(
  defineProps<{
    tab: SshTerminalTabState | null;
    isDark: boolean;
    fontSize: number;
    fontFamily: string;
    copyOnSelect?: boolean;
    themeId?: SshTerminalThemeId;
    cursorStyle?: SshCursorStyle;
    cursorBlink?: boolean;
    rightClickMode?: SshRightClickMode;
    logHighlight?: boolean;
    autoReconnectCountdown?: number | null;
  }>(),
  {
    copyOnSelect: false,
    themeId: "auto",
    cursorStyle: "block",
    cursorBlink: true,
    rightClickMode: "menu",
    logHighlight: false,
    autoReconnectCountdown: null,
  },
);

const emit = defineEmits<{
  data: [value: string];
  resize: [cols: number, rows: number];
  clear: [];
  focus: [];
  reconnect: [];
  zoom: [delta: number];
  cwdChange: [path: string];
  openCommandPalette: [];
  syncSftp: [];
  exportLog: [];
  newTab: [];
  cancelAutoReconnect: [];
}>();

const { toast } = useToast();
const hostEl = ref<HTMLElement | null>(null);
const findInputRef = ref<HTMLInputElement | null>(null);
const findOpen = ref(false);
const findQuery = ref("");
const findIndex = ref(-1);
const findMatches = ref<TerminalSearchMatch[]>([]);
const showScrollToBottom = ref(false);
const isDisconnected = computed(() => props.tab?.status === "disconnected" || props.tab?.status === "error");

// Multi-line paste confirmation state
const pendingPasteOpen = ref(false);
const pendingPasteText = ref("");
const pendingPasteLineCount = ref(0);
const pendingPastePreview = ref<string[]>([]);

// Context menu state
const contextMenuOpen = ref(false);
const contextMenuX = ref(0);
const contextMenuY = ref(0);
const contextMenuHasSelection = ref(false);

let terminal: Terminal | null = null;
let fitAddon: FitAddon | null = null;
let resizeObserver: ResizeObserver | null = null;
let inputDisposable: { dispose: () => void } | null = null;
let resizeDisposable: { dispose: () => void } | null = null;
let osc7Disposable: { dispose: () => void } | null = null;
let scrollDisposable: { dispose: () => void } | null = null;
let writeParsedDisposable: { dispose: () => void } | null = null;
let linkProviderDisposable: { dispose: () => void } | null = null;
let globalClickCloseHandler: (() => void) | null = null;
let fitFrame = 0;
let fitTimers: number[] = [];
let renderedTabId = "";
let renderedVersion = -1;
let clipboardBusy = false;
let lastAutoCopiedSelection = "";

const URL_REGEX = /https?:\/\/[^\s"'<>`)\]}]+/g;

const findStatusText = () => {
  if (!findQuery.value.trim()) return "";
  if (!findMatches.value.length) return "无匹配";
  return `${findIndex.value + 1}/${findMatches.value.length}`;
};

const activeThemePreset = computed(() => resolveSshTerminalTheme(props.themeId, props.isDark));

function updateScrollButtonState() {
  if (!terminal) {
    showScrollToBottom.value = false;
    return;
  }
  const buf = terminal.buffer.active;
  showScrollToBottom.value = buf.baseY - buf.viewportY > 2;
}

function scrollToBottom() {
  terminal?.scrollToBottom();
  showScrollToBottom.value = false;
  terminal?.focus();
}

function applyAppearance() {
  if (!terminal) return;
  const preset = activeThemePreset.value;
  terminal.options.fontSize = props.fontSize;
  terminal.options.fontFamily = props.fontFamily;
  terminal.options.theme = preset.theme;
  terminal.options.cursorStyle = props.cursorStyle;
  terminal.options.cursorBlink = props.cursorBlink;
  if (hostEl.value) hostEl.value.style.background = preset.theme.background || "#1a1b26";
  scheduleSettledFit();
}

async function openExternalUrl(url: string) {
  try {
    if (isTauriRuntime(globalThis)) {
      const { open } = await import("@tauri-apps/plugin-shell");
      await open(url);
      return;
    }
    window.open(url, "_blank", "noopener,noreferrer");
  } catch (error) {
    toast(`打开链接失败: ${error instanceof Error ? error.message : String(error)}`, 2400);
  }
}

function registerUrlLinks(term: Terminal) {
  return term.registerLinkProvider({
    provideLinks(bufferLineNumber, callback) {
      const line = term.buffer.active.getLine(bufferLineNumber - 1);
      if (!line) {
        callback(undefined);
        return;
      }
      const text = line.translateToString(true);
      if (!text.includes("http://") && !text.includes("https://")) {
        callback(undefined);
        return;
      }
      const links: ILink[] = [];
      URL_REGEX.lastIndex = 0;
      let match: RegExpExecArray | null;
      while ((match = URL_REGEX.exec(text)) !== null) {
        let url = match[0];
        while (url.length > 0 && /[.,;:!?]$/.test(url)) {
          url = url.slice(0, -1);
        }
        if (url.length < 10) continue;
        const startX = match.index + 1;
        const endX = match.index + url.length;
        links.push({
          text: url,
          range: {
            start: { x: startX, y: bufferLineNumber },
            end: { x: endX, y: bufferLineNumber },
          },
          activate(event, linkText) {
            if (event.ctrlKey || event.metaKey) {
              void openExternalUrl(linkText);
            } else {
              toast("按住 Ctrl + 点击链接在浏览器中打开", 1600);
            }
          },
        });
      }
      callback(links.length ? links : undefined);
    },
  });
}

function ensureTerminal() {
  if (terminal || !hostEl.value) return;
  const preset = activeThemePreset.value;
  fitAddon = new FitAddon();
  terminal = new Terminal({
    cursorBlink: props.cursorBlink,
    cursorStyle: props.cursorStyle,
    convertEol: true,
    fontFamily: props.fontFamily,
    fontSize: props.fontSize,
    lineHeight: 1.25,
    scrollback: 8000,
    theme: preset.theme,
  });
  terminal.loadAddon(fitAddon);
  terminal.open(hostEl.value);
  hostEl.value.style.background = preset.theme.background || "#1a1b26";
  terminal.attachCustomKeyEventHandler((event) => {
    if (event.type !== "keydown") return true;
    return !handleShortcut(event);
  });
  inputDisposable = terminal.onData((data) => emit("data", data));
  resizeDisposable = terminal.onResize(({ cols, rows }) => emit("resize", cols, rows));
  osc7Disposable = terminal.parser.registerOscHandler(7, (data) => {
    const parsed = parseOsc7Path(data);
    if (parsed) emit("cwdChange", parsed);
    return false;
  });
  scrollDisposable = terminal.onScroll(updateScrollButtonState);
  writeParsedDisposable = terminal.onWriteParsed(updateScrollButtonState);
  linkProviderDisposable = registerUrlLinks(terminal);
  resizeObserver = new ResizeObserver(scheduleFit);
  resizeObserver.observe(hostEl.value);
  scheduleSettledFit();
  sync(true);
}

function scheduleFit() {
  if (fitFrame) window.cancelAnimationFrame(fitFrame);
  fitFrame = window.requestAnimationFrame(() => {
    fitFrame = 0;
    if (!terminal || !fitAddon || !hostEl.value) return;
    const rect = hostEl.value.getBoundingClientRect();
    if (rect.width < 24 || rect.height < 24) return;
    try {
      fitAddon.fit();
      updateScrollButtonState();
    } catch {
      // Retry on the next layout tick.
    }
  });
}

function clearFitTimers() {
  for (const timer of fitTimers) window.clearTimeout(timer);
  fitTimers = [];
}

function scheduleSettledFit() {
  clearFitTimers();
  scheduleFit();
  for (const delay of [40, 120, 260, 480, 900]) {
    fitTimers.push(window.setTimeout(scheduleFit, delay));
  }
}

function formatTerminalOutput(data: string): string {
  return props.logHighlight ? highlightTerminalChunk(data) : data;
}

function sync(forceFull = false) {
  if (!terminal) return;
  const tab = props.tab;
  if (!tab) {
    terminal.reset();
    renderedTabId = "";
    renderedVersion = -1;
    showScrollToBottom.value = false;
    return;
  }
  const tabChanged = renderedTabId !== tab.id;
  if (forceFull || tabChanged || renderedVersion > tab.version) {
    terminal.reset();
    if (tab.buffer) terminal.write(formatTerminalOutput(tab.buffer));
    renderedTabId = tab.id;
    renderedVersion = tab.version;
    scheduleSettledFit();
    return;
  }
  if (tab.version !== renderedVersion) {
    if (tab.lastChunk) terminal.write(formatTerminalOutput(tab.lastChunk));
    else {
      terminal.reset();
      if (tab.buffer) terminal.write(formatTerminalOutput(tab.buffer));
    }
    renderedTabId = tab.id;
    renderedVersion = tab.version;
  }
}

function collectLines() {
  if (!terminal) return [];
  const buffer = terminal.buffer.active;
  const lines = [];
  for (let y = 0; y < buffer.length; y += 1) {
    const text = buffer.getLine(y)?.translateToString(true) ?? "";
    if (text) lines.push({ y, text });
  }
  return lines;
}

function refreshFindMatches() {
  const matches = findMatchesInLines(collectLines(), findQuery.value);
  findMatches.value = matches;
  if (!matches.length) {
    findIndex.value = -1;
    terminal?.clearSelection();
    return;
  }
  if (findIndex.value < 0 || findIndex.value >= matches.length) findIndex.value = 0;
  reveal(matches[findIndex.value]!);
}

function reveal(match: TerminalSearchMatch) {
  if (!terminal) return;
  terminal.select(match.start, match.y, match.length);
  terminal.scrollToLine(Math.max(0, match.y - 2));
}

function moveFind(direction: 1 | -1) {
  if (!findMatches.value.length) {
    refreshFindMatches();
    return;
  }
  findIndex.value = nextMatchIndex(findIndex.value, findMatches.value.length, direction);
  const match = findMatches.value[findIndex.value];
  if (match) reveal(match);
}

function openFind() {
  findOpen.value = true;
  void nextTick(() => {
    findInputRef.value?.focus();
    findInputRef.value?.select();
    refreshFindMatches();
  });
}

function closeFind() {
  findOpen.value = false;
  findQuery.value = "";
  findIndex.value = -1;
  findMatches.value = [];
  terminal?.clearSelection();
  terminal?.focus();
}

function parseOsc7Path(raw: string): string | null {
  const value = raw.trim();
  if (!value) return null;
  if (value.startsWith("file://")) {
    try {
      const url = new URL(value);
      const decoded = decodeURIComponent(url.pathname);
      return decoded.startsWith("/") ? decoded : null;
    } catch {
      return null;
    }
  }
  return value.startsWith("/") ? value : null;
}

function handleShortcut(event: KeyboardEvent) {
  const mod = event.ctrlKey || event.metaKey;
  const key = event.key.toLowerCase();
  if (isDisconnected.value && !findOpen.value && !mod && !event.altKey && !event.shiftKey && event.key === "Enter") {
    event.preventDefault();
    emit("reconnect");
    return true;
  }
  if (mod && event.shiftKey && !event.altKey && key === "p") {
    event.preventDefault();
    emit("openCommandPalette");
    return true;
  }
  if (mod && !event.altKey && !event.shiftKey && key === "f") {
    event.preventDefault();
    openFind();
    return true;
  }
  if (mod && !event.altKey && !event.shiftKey && key === "c" && terminal?.hasSelection()) {
    event.preventDefault();
    void copySelectionOnly();
    return true;
  }
  if (mod && !event.altKey && !event.shiftKey && key === "v") {
    event.preventDefault();
    void pasteText();
    return true;
  }
  if (mod && event.shiftKey && key === "c") {
    event.preventDefault();
    void copyText();
    return true;
  }
  if (mod && event.shiftKey && key === "v") {
    event.preventDefault();
    void pasteText();
    return true;
  }
  if (mod && event.shiftKey && key === "k") {
    event.preventDefault();
    emit("clear");
    return true;
  }
  if (mod && !event.altKey && (event.key === "=" || event.key === "+")) {
    event.preventDefault();
    emit("zoom", 1);
    return true;
  }
  if (mod && !event.altKey && event.key === "-") {
    event.preventDefault();
    emit("zoom", -1);
    return true;
  }
  if (mod && !event.altKey && event.key === "0") {
    event.preventDefault();
    emit("zoom", 0);
    return true;
  }
  if (findOpen.value && event.key === "F3") {
    event.preventDefault();
    moveFind(event.shiftKey ? -1 : 1);
    return true;
  }
  if (findOpen.value && event.key === "Escape") {
    event.preventDefault();
    closeFind();
    return true;
  }
  return false;
}

async function copySelectionOnly() {
  const selection = terminal?.getSelection();
  if (!selection) return;
  try {
    await copyToClipboard(selection);
    terminal?.clearSelection();
    toast(selection.length > 80 ? "已复制选中内容" : selection.trim() || "已复制", 1400);
  } catch (error) {
    toast(`复制失败: ${error instanceof Error ? error.message : String(error)}`, 2200);
  }
}

async function copyText() {
  const selection = terminal?.getSelection()?.trim() || stripAnsi(props.tab?.buffer || "");
  if (!selection) return;
  try {
    await copyToClipboard(selection);
    toast(selection.length > 80 ? "已复制终端内容" : selection, 1600);
  } catch (error) {
    toast(`复制失败: ${error instanceof Error ? error.message : String(error)}`, 2200);
  }
}

async function pasteText() {
  try {
    const text = await readTextFromClipboard();
    if (!text) return;
    const check = isDangerousMultiLinePaste(text);
    if (check.dangerous) {
      pendingPasteText.value = text;
      pendingPasteLineCount.value = check.lineCount;
      pendingPastePreview.value = check.previewLines;
      pendingPasteOpen.value = true;
      return;
    }
    emit("data", text);
  } catch (error) {
    toast(`粘贴失败: ${error instanceof Error ? error.message : String(error)}`, 2400);
  }
}

function confirmMultiLinePaste() {
  const text = pendingPasteText.value;
  pendingPasteOpen.value = false;
  pendingPasteText.value = "";
  if (text) emit("data", text);
  terminal?.focus();
}

function cancelMultiLinePaste() {
  pendingPasteOpen.value = false;
  pendingPasteText.value = "";
  terminal?.focus();
}

async function handleMouseUp() {
  if (!props.copyOnSelect || !terminal || clipboardBusy) return;
  const selection = terminal.getSelection();
  if (!selection || selection === lastAutoCopiedSelection) {
    if (!selection) lastAutoCopiedSelection = "";
    return;
  }
  clipboardBusy = true;
  try {
    await copyToClipboard(selection);
    lastAutoCopiedSelection = selection;
    toast("已自动复制选中内容", 1200);
  } catch {
    // Ignore transient clipboard failures on passive selection.
  } finally {
    clipboardBusy = false;
  }
}

function handleWheel(event: WheelEvent) {
  if (!(event.ctrlKey || event.metaKey)) return;
  event.preventDefault();
  event.stopPropagation();
  emit("zoom", event.deltaY < 0 ? 1 : -1);
}

function closeContextMenu() {
  contextMenuOpen.value = false;
}

async function handleContextMenu(event: MouseEvent) {
  event.preventDefault();
  event.stopPropagation();
  if (!terminal) return;

  if (props.rightClickMode === "xshell") {
    if (clipboardBusy) return;
    clipboardBusy = true;
    try {
      const selection = terminal.getSelection();
      if (selection) {
        await copyToClipboard(selection);
        terminal.clearSelection();
        toast("已复制选中内容", 1200);
      } else {
        await pasteText();
      }
    } finally {
      clipboardBusy = false;
      terminal.focus();
    }
    return;
  }

  contextMenuHasSelection.value = terminal.hasSelection();
  const menuWidth = 200;
  const menuHeight = 290;
  contextMenuX.value = Math.min(event.clientX, Math.max(8, window.innerWidth - menuWidth - 8));
  contextMenuY.value = Math.min(event.clientY, Math.max(8, window.innerHeight - menuHeight - 8));
  contextMenuOpen.value = true;
}

function runMenuAction(action: () => void | Promise<void>) {
  closeContextMenu();
  void Promise.resolve(action()).finally(() => {
    if (!pendingPasteOpen.value && !findOpen.value) terminal?.focus();
  });
}

function selectAllTerminal() {
  terminal?.selectAll();
}

watch(
  () => [props.tab?.id, props.tab?.version] as const,
  ([tabId, version], [prevTabId, prevVersion]) => {
    const forceFull = tabId !== prevTabId || (version ?? -1) < (prevVersion ?? -1);
    void nextTick(() => sync(forceFull));
  },
);

watch(
  () => [props.fontSize, props.fontFamily, props.isDark, props.themeId, props.cursorStyle, props.cursorBlink] as const,
  () => applyAppearance(),
);

watch(
  () => props.logHighlight,
  () => {
    void nextTick(() => sync(true));
  },
);

watch(findQuery, () => {
  if (findOpen.value) refreshFindMatches();
});

watch(
  () => props.tab?.version,
  () => {
    if (findOpen.value) refreshFindMatches();
  },
);

onMounted(() => {
  ensureTerminal();
  globalClickCloseHandler = () => {
    if (contextMenuOpen.value) contextMenuOpen.value = false;
  };
  window.addEventListener("mousedown", globalClickCloseHandler);
  window.addEventListener("blur", globalClickCloseHandler);
});

onBeforeUnmount(() => {
  if (fitFrame) window.cancelAnimationFrame(fitFrame);
  clearFitTimers();
  if (globalClickCloseHandler) {
    window.removeEventListener("mousedown", globalClickCloseHandler);
    window.removeEventListener("blur", globalClickCloseHandler);
  }
  resizeObserver?.disconnect();
  inputDisposable?.dispose();
  resizeDisposable?.dispose();
  osc7Disposable?.dispose();
  scrollDisposable?.dispose();
  writeParsedDisposable?.dispose();
  linkProviderDisposable?.dispose();
  terminal?.dispose();
  terminal = null;
  fitAddon = null;
});

defineExpose({
  focus: () => terminal?.focus(),
  openFind,
  closeFind,
  copyText,
  pasteText,
  scrollToBottom,
  fit: scheduleSettledFit,
  isFindOpen: () => findOpen.value,
  cols: () => terminal?.cols || 100,
  rows: () => terminal?.rows || 30,
});
</script>

<template>
  <div class="relative flex h-full min-h-0 flex-col" @mousedown="emit('focus')">
    <div v-if="findOpen" class="flex h-8 shrink-0 items-center gap-2 border-b bg-muted/20 px-3">
      <Search class="size-3.5 text-muted-foreground" />
      <input
        ref="findInputRef"
        v-model="findQuery"
        class="h-6 min-w-[160px] flex-1 rounded-md border bg-transparent px-2 font-mono text-xs outline-none"
        placeholder="在终端输出中查找（Enter 下一个，Shift+Enter 上一个）"
        @keydown.enter.exact.prevent="moveFind(1)"
        @keydown.shift.enter.prevent="moveFind(-1)"
        @keydown.esc.prevent="closeFind"
      />
      <span class="shrink-0 text-[11px] tabular-nums text-muted-foreground">{{ findStatusText() }}</span>
      <Button type="button" variant="ghost" size="sm" class="h-6 px-2 text-xs" @click="moveFind(-1)">上一个</Button>
      <Button type="button" variant="ghost" size="sm" class="h-6 px-2 text-xs" @click="moveFind(1)">下一个</Button>
      <Button type="button" variant="ghost" size="icon" class="size-6" title="关闭查找" @click="closeFind">
        <X class="size-3.5" />
      </Button>
    </div>

    <div
      ref="hostEl"
      class="ssh-terminal-viewport min-h-0 flex-1 overflow-hidden"
      @contextmenu="handleContextMenu"
      @mouseup="handleMouseUp"
      @wheel="handleWheel"
    />

    <!-- Floating scroll-to-bottom button -->
    <Button
      v-if="showScrollToBottom && !isDisconnected"
      type="button"
      size="sm"
      variant="secondary"
      class="absolute bottom-3 right-4 z-10 h-7 gap-1 rounded-full border border-border/80 bg-background/90 px-2.5 text-[11px] shadow-md backdrop-blur hover:bg-background"
      @click="scrollToBottom"
    >
      <ArrowDown class="size-3" />
      回到底部
    </Button>

    <!-- Disconnect / auto-reconnect overlay -->
    <div
      v-if="isDisconnected"
      class="pointer-events-auto absolute bottom-3 left-1/2 z-10 flex -translate-x-1/2 items-center gap-2.5 rounded-md border border-border/80 bg-background/95 px-3 py-1.5 text-xs shadow-lg backdrop-blur"
    >
      <span class="text-muted-foreground">
        <template v-if="autoReconnectCountdown != null && autoReconnectCountdown > 0">
          连接中断，{{ autoReconnectCountdown }}s 后自动重连
        </template>
        <template v-else>
          {{ props.tab?.status === "error" ? "终端连接异常" : "终端会话已断开" }}，按
          <kbd class="mx-0.5 rounded border bg-muted px-1 py-0.5 font-mono text-[10px]">Enter</kbd>
          立即重连
        </template>
      </span>
      <Button
        v-if="autoReconnectCountdown != null && autoReconnectCountdown > 0"
        type="button"
        variant="ghost"
        size="sm"
        class="h-6 px-2 text-[11px]"
        @click="emit('cancelAutoReconnect')"
      >
        取消
      </Button>
      <Button type="button" size="sm" class="h-6 gap-1 px-2 text-[11px]" @click="emit('reconnect')">
        <RefreshCw class="size-3" />
        立即重连
      </Button>
    </div>

    <!-- Terminal context menu -->
    <Teleport to="body">
      <div
        v-if="contextMenuOpen"
        class="fixed z-50 min-w-[188px] rounded-md border bg-popover p-1 text-xs text-popover-foreground shadow-lg"
        :style="{ left: `${contextMenuX}px`, top: `${contextMenuY}px` }"
        @mousedown.stop
      >
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent disabled:opacity-40"
          :disabled="!contextMenuHasSelection"
          @click="runMenuAction(copySelectionOnly)"
        >
          <ClipboardCopy class="size-3.5 text-muted-foreground" />
          <span class="flex-1">复制选中</span>
          <span class="text-[10px] text-muted-foreground">Ctrl+C</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(pasteText)"
        >
          <ClipboardPaste class="size-3.5 text-muted-foreground" />
          <span class="flex-1">粘贴</span>
          <span class="text-[10px] text-muted-foreground">Ctrl+V</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(selectAllTerminal)"
        >
          <span class="size-3.5" />
          <span class="flex-1">全选输出</span>
        </button>
        <div class="my-1 h-px bg-border" />
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(openFind)"
        >
          <Search class="size-3.5 text-muted-foreground" />
          <span class="flex-1">查找</span>
          <span class="text-[10px] text-muted-foreground">Ctrl+F</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('openCommandPalette'))"
        >
          <Command class="size-3.5 text-muted-foreground" />
          <span class="flex-1">快捷命令</span>
          <span class="text-[10px] text-muted-foreground">Ctrl+Shift+P</span>
        </button>
        <div class="my-1 h-px bg-border" />
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('syncSftp'))"
        >
          <FolderSync class="size-3.5 text-muted-foreground" />
          <span class="flex-1">同步目录到 SFTP</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('exportLog'))"
        >
          <FileDown class="size-3.5 text-muted-foreground" />
          <span class="flex-1">导出日志 (.log)</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('clear'))"
        >
          <Eraser class="size-3.5 text-muted-foreground" />
          <span class="flex-1">清空终端</span>
          <span class="text-[10px] text-muted-foreground">Ctrl+Shift+K</span>
        </button>
        <div class="my-1 h-px bg-border" />
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('newTab'))"
        >
          <Plus class="size-3.5 text-muted-foreground" />
          <span class="flex-1">新建 Shell 标签</span>
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-accent"
          @click="runMenuAction(() => emit('reconnect'))"
        >
          <RefreshCw class="size-3.5 text-muted-foreground" />
          <span class="flex-1">重新连接</span>
        </button>
      </div>
    </Teleport>

    <!-- Multi-line paste guard dialog -->
    <Dialog v-model:open="pendingPasteOpen">
      <DialogContent class="sm:max-w-[520px]">
        <DialogHeader>
          <DialogTitle class="text-sm">确认粘贴多行内容（共 {{ pendingPasteLineCount }} 行）</DialogTitle>
        </DialogHeader>
        <div class="space-y-2 text-xs">
          <p class="text-muted-foreground">
            剪贴板包含多行换行，粘贴后将在终端中逐行立即执行。请确认后再继续：
          </p>
          <pre class="max-h-48 overflow-auto rounded-md border bg-muted/40 p-2.5 font-mono text-[11px] leading-5">{{
            pendingPastePreview.join("\n")
          }}{{ pendingPasteLineCount > pendingPastePreview.length ? `\n... 还有 ${pendingPasteLineCount - pendingPastePreview.length} 行` : "" }}</pre>
        </div>
        <DialogFooter>
          <Button type="button" variant="outline" size="sm" @click="cancelMultiLinePaste">取消</Button>
          <Button type="button" size="sm" @click="confirmMultiLinePaste">确认粘贴</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>

<style scoped>
.ssh-terminal-viewport {
  background: var(--background);
  box-sizing: border-box;
  padding: 0;
  overflow: hidden;
}

.ssh-terminal-viewport :deep(.xterm) {
  height: 100%;
  width: 100%;
  box-sizing: border-box;
  padding: 8px 10px 10px;
}

.ssh-terminal-viewport :deep(.xterm-viewport) {
  background: transparent;
}
</style>
