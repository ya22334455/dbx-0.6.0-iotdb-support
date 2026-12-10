const STORAGE_KEY = "dbx-connection-last-used";

export type ConnectionSortMode = "manual" | "name" | "recent";

function readMap(): Record<string, number> {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, number>;
    if (!parsed || typeof parsed !== "object") return {};
    return parsed;
  } catch {
    return {};
  }
}

function writeMap(map: Record<string, number>) {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(map));
}

export function markConnectionUsed(connectionId: string, at = Date.now()) {
  if (!connectionId) return;
  const map = readMap();
  map[connectionId] = at;
  writeMap(map);
}

export function getConnectionLastUsedMap(): Record<string, number> {
  return readMap();
}

export function getConnectionLastUsed(connectionId: string): number | null {
  const value = readMap()[connectionId];
  return typeof value === "number" ? value : null;
}
