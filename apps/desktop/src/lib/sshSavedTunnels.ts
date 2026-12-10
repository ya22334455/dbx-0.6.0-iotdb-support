import { safeLocalStorageGet, safeLocalStorageSet } from "@/lib/safeStorage";

export interface SavedSshTunnel {
  id: string;
  label: string;
  localHost: string;
  localPort: string;
  remoteHost: string;
  remotePort: string;
}

const STORAGE_PREFIX = "dbx-ssh-saved-tunnels:";

function storageKey(connectionId: string): string {
  return `${STORAGE_PREFIX}${connectionId}`;
}

export function loadSavedSshTunnels(connectionId: string): SavedSshTunnel[] {
  if (!connectionId) return [];
  const raw = safeLocalStorageGet(storageKey(connectionId));
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map((item): SavedSshTunnel | null => {
        if (!item || typeof item !== "object") return null;
        const row = item as Record<string, unknown>;
        const remoteHost = String(row.remoteHost ?? "").trim();
        const remotePort = String(row.remotePort ?? "").trim();
        if (!remoteHost || !remotePort) return null;
        const localHost = String(row.localHost ?? "127.0.0.1").trim() || "127.0.0.1";
        const localPort = String(row.localPort ?? "").trim();
        const label = String(row.label ?? "").trim() || `${remoteHost}:${remotePort}`;
        const id = String(row.id ?? "").trim() || `${localHost}:${localPort}->${remoteHost}:${remotePort}`;
        return { id, label, localHost, localPort, remoteHost, remotePort };
      })
      .filter((item): item is SavedSshTunnel => Boolean(item));
  } catch {
    return [];
  }
}

export function saveSshTunnelList(connectionId: string, list: SavedSshTunnel[]): void {
  if (!connectionId) return;
  safeLocalStorageSet(storageKey(connectionId), JSON.stringify(list));
}

export function upsertSavedSshTunnel(
  list: SavedSshTunnel[],
  draft: Omit<SavedSshTunnel, "id">,
): SavedSshTunnel[] {
  const remoteHost = draft.remoteHost.trim();
  const remotePort = draft.remotePort.trim();
  const localHost = draft.localHost.trim() || "127.0.0.1";
  const localPort = draft.localPort.trim();
  if (!remoteHost || !remotePort) return list;
  const label = draft.label.trim() || `${remoteHost}:${remotePort}`;
  const dedupKey = `${localHost}:${localPort}->${remoteHost}:${remotePort}`;
  const nextItem: SavedSshTunnel = {
    id: dedupKey,
    label,
    localHost,
    localPort,
    remoteHost,
    remotePort,
  };
  const rest = list.filter((item) => item.id !== dedupKey);
  return [nextItem, ...rest].slice(0, 30);
}

export function removeSavedSshTunnel(list: SavedSshTunnel[], id: string): SavedSshTunnel[] {
  return list.filter((item) => item.id !== id);
}
