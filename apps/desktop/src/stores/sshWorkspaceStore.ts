import { computed, ref } from "vue";
import { defineStore } from "pinia";
import * as api from "@/lib/api";
import type { ConnectionConfig } from "@/types/database";
import type { SshTerminalEvent } from "@/lib/tauri";

export type SshTerminalTabStatus = "connecting" | "connected" | "disconnected" | "error";

export interface SshTerminalTabState {
  id: string;
  title: string;
  endpoint: string;
  sessionId: string | null;
  status: SshTerminalTabStatus;
  error: string;
  buffer: string;
  lastChunk: string;
  version: number;
  createdAtMs: number;
  connectedAtMs: number | null;
  manualDisconnect: boolean;
}

interface SshWorkspaceState {
  tabs: SshTerminalTabState[];
  activeTabId: string | null;
  nextTabNumber: number;
}

const MAX_TERMINAL_BUFFER_CHARS = 256_000;

function createWorkspace(): SshWorkspaceState {
  return {
    tabs: [],
    activeTabId: null,
    nextTabNumber: 1,
  };
}

function trimTerminalBuffer(buffer: string): string {
  if (buffer.length <= MAX_TERMINAL_BUFFER_CHARS) return buffer;
  return buffer.slice(buffer.length - MAX_TERMINAL_BUFFER_CHARS);
}

function nextTabTitle(workspace: SshWorkspaceState): string {
  const title = workspace.nextTabNumber <= 1 ? "Shell" : `Shell ${workspace.nextTabNumber}`;
  workspace.nextTabNumber += 1;
  return title;
}

function createTab(workspace: SshWorkspaceState): SshTerminalTabState {
  return {
    id: `ssh-tab-${crypto.randomUUID()}`,
    title: nextTabTitle(workspace),
    endpoint: "",
    sessionId: null,
    status: "disconnected",
    error: "",
    buffer: "",
    lastChunk: "",
    version: 0,
    createdAtMs: Date.now(),
    connectedAtMs: null,
    manualDisconnect: false,
  };
}

export const useSshWorkspaceStore = defineStore("sshWorkspace", () => {
  const workspaces = ref<Record<string, SshWorkspaceState>>({});
  const listenerReady = ref(false);

  let unlisten: (() => void) | null = null;

  function ensureWorkspace(connectionId: string): SshWorkspaceState {
    const existing = workspaces.value[connectionId];
    if (existing) return existing;
    const workspace = createWorkspace();
    workspaces.value = { ...workspaces.value, [connectionId]: workspace };
    return workspace;
  }

  function workspaceFor(connectionId: string) {
    return computed(() => workspaces.value[connectionId] ?? createWorkspace());
  }

  function activeTabFor(connectionId: string) {
    return computed(() => {
      const workspace = workspaces.value[connectionId];
      if (!workspace?.activeTabId) return null;
      return workspace.tabs.find((tab) => tab.id === workspace.activeTabId) ?? null;
    });
  }

  function findTabBySessionId(sessionId: string) {
    for (const workspace of Object.values(workspaces.value)) {
      const tab = workspace.tabs.find((item) => item.sessionId === sessionId);
      if (tab) return tab;
    }
    return null;
  }

  function appendToTab(tab: SshTerminalTabState, chunk: string) {
    if (!chunk) {
      tab.lastChunk = "";
      return;
    }
    tab.buffer = trimTerminalBuffer(`${tab.buffer}${chunk}`);
    tab.lastChunk = chunk;
    tab.version += 1;
  }

  function handleTerminalEvent(event: SshTerminalEvent) {
    const tab = findTabBySessionId(event.session_id);
    if (!tab) return;

    let chunk = event.data || "";
    if (event.error) {
      tab.error = event.error;
      tab.status = "error";
      tab.connectedAtMs = null;
      chunk += `${chunk ? "" : "\r\n"}${event.error}`;
    }
    if (event.done) {
      if (event.exit_status != null) {
        chunk += `${chunk ? "" : "\r\n"}[exit ${event.exit_status}]`;
      }
      tab.sessionId = null;
      tab.connectedAtMs = null;
      if (tab.status !== "error") {
        tab.status = "disconnected";
        tab.error = "";
      }
    } else if (event.stream === "stdout" || event.stream === "stderr") {
      tab.status = "connected";
      tab.error = "";
      if (!tab.connectedAtMs) {
        tab.connectedAtMs = Date.now();
      }
    }

    appendToTab(tab, chunk);
  }

  async function init() {
    if (listenerReady.value || unlisten) return;
    unlisten = await api.listenSshTerminalEvents(handleTerminalEvent);
    listenerReady.value = true;
  }

  function setActiveTab(connectionId: string, tabId: string) {
    const workspace = ensureWorkspace(connectionId);
    if (workspace.tabs.some((tab) => tab.id === tabId)) {
      workspace.activeTabId = tabId;
    }
  }

  async function openTab(
    connectionId: string,
    config: ConnectionConfig,
    cols: number,
    rows: number,
    term = "xterm-256color",
  ) {
    await init();
    const workspace = ensureWorkspace(connectionId);
    const tab = createTab(workspace);
    workspace.tabs.push(tab);
    workspace.activeTabId = tab.id;
    await connectTab(connectionId, tab.id, config, cols, rows, term);
    return tab.id;
  }

  async function ensureInitialTab(
    connectionId: string,
    config: ConnectionConfig | null | undefined,
    cols: number,
    rows: number,
    term = "xterm-256color",
  ) {
    const workspace = ensureWorkspace(connectionId);
    if (workspace.tabs.length > 0 || !config) return;
    await openTab(connectionId, config, cols, rows, term);
  }

  async function connectTab(
    connectionId: string,
    tabId: string,
    config: ConnectionConfig,
    cols: number,
    rows: number,
    term = "xterm-256color",
  ) {
    await init();
    const workspace = ensureWorkspace(connectionId);
    const tab = workspace.tabs.find((item) => item.id === tabId);
    if (!tab) {
      throw new Error("SSH tab not found");
    }

    if (tab.sessionId) {
      await disconnectTab(tabId);
    }

    tab.manualDisconnect = false;
    tab.connectedAtMs = null;
    tab.status = "connecting";
    tab.error = "";
    appendToTab(tab, `\r\nConnecting to ${config.username}@${config.host}:${config.port}...\r\n`);

    try {
      const result = await api.sshTerminalOpen(config, Math.max(1, cols), Math.max(1, rows), term);
      tab.sessionId = result.session_id;
      tab.endpoint = `${result.user}@${result.host}:${result.port}`;
      tab.status = "connected";
      tab.connectedAtMs = Date.now();
      tab.manualDisconnect = false;
      tab.error = "";
      if (!tab.title || tab.title === "Shell") {
        tab.title = workspace.tabs.length > 1 ? `${result.host}` : "Shell";
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      tab.status = "error";
      tab.connectedAtMs = null;
      tab.error = message;
      appendToTab(tab, message);
      throw error;
    }
  }

  async function writeToTab(tabId: string, data: string) {
    const tab = findTabById(tabId);
    if (!tab?.sessionId) {
      throw new Error("SSH terminal is not connected");
    }
    await api.sshTerminalWrite(tab.sessionId, data);
  }

  async function writeToConnectedTabs(connectionId: string, data: string) {
    const workspace = workspaces.value[connectionId];
    if (!workspace) throw new Error("SSH terminal is not connected");
    const connected = workspace.tabs.filter((tab) => tab.sessionId && tab.status === "connected");
    if (!connected.length) throw new Error("SSH terminal is not connected");
    const results = await Promise.allSettled(
      connected.map((tab) => api.sshTerminalWrite(tab.sessionId as string, data)),
    );
    const firstError = results.find((result) => result.status === "rejected");
    if (firstError && firstError.status === "rejected") {
      throw firstError.reason instanceof Error ? firstError.reason : new Error(String(firstError.reason));
    }
  }

  async function resizeTab(tabId: string, cols: number, rows: number) {
    const tab = findTabById(tabId);
    if (!tab?.sessionId) return;
    await api.sshTerminalResize(tab.sessionId, Math.max(1, cols), Math.max(1, rows));
  }

  async function disconnectTab(tabId: string) {
    const tab = findTabById(tabId);
    if (!tab?.sessionId) return false;
    const sessionId = tab.sessionId;
    tab.manualDisconnect = true;
    tab.connectedAtMs = null;
    tab.sessionId = null;
    tab.status = "disconnected";
    tab.error = "";
    await api.sshTerminalClose(sessionId);
    appendToTab(tab, "\r\nDisconnected");
    return true;
  }

  function renameTab(tabId: string, title: string) {
    const tab = findTabById(tabId);
    const trimmed = title.trim();
    if (!tab || !trimmed) return false;
    tab.title = trimmed.slice(0, 48);
    return true;
  }

  async function closeOtherTabs(connectionId: string, keepTabId: string) {
    const workspace = ensureWorkspace(connectionId);
    const toClose = workspace.tabs.filter((tab) => tab.id !== keepTabId);
    if (!toClose.length) return false;
    workspace.tabs = workspace.tabs.filter((tab) => tab.id === keepTabId);
    workspace.activeTabId = workspace.tabs[0]?.id ?? null;
    await Promise.allSettled(
      toClose
        .filter((tab) => Boolean(tab.sessionId))
        .map((tab) => api.sshTerminalClose(tab.sessionId as string)),
    );
    return true;
  }

  async function closeTab(connectionId: string, tabId: string) {
    const workspace = ensureWorkspace(connectionId);
    const index = workspace.tabs.findIndex((tab) => tab.id === tabId);
    if (index < 0) return false;
    const [tab] = workspace.tabs.splice(index, 1);
    if (tab.sessionId) {
      await api.sshTerminalClose(tab.sessionId).catch(() => {});
    }
    if (workspace.activeTabId === tabId) {
      workspace.activeTabId = workspace.tabs[Math.max(0, index - 1)]?.id ?? workspace.tabs[0]?.id ?? null;
    }
    return true;
  }

  function findTabById(tabId: string) {
    for (const workspace of Object.values(workspaces.value)) {
      const tab = workspace.tabs.find((item) => item.id === tabId);
      if (tab) return tab;
    }
    return null;
  }

  function clearTabBuffer(tabId: string) {
    const tab = findTabById(tabId);
    if (!tab) return false;
    tab.buffer = "";
    tab.lastChunk = "";
    tab.error = "";
    tab.version += 1;
    return true;
  }

  function clearWorkspace(connectionId: string) {
    delete workspaces.value[connectionId];
    workspaces.value = { ...workspaces.value };
  }

  return {
    workspaces,
    listenerReady,
    workspaceFor,
    activeTabFor,
    init,
    setActiveTab,
    openTab,
    ensureInitialTab,
    connectTab,
    writeToTab,
    writeToConnectedTabs,
    resizeTab,
    disconnectTab,
    renameTab,
    closeOtherTabs,
    closeTab,
    clearTabBuffer,
    clearWorkspace,
  };
});
