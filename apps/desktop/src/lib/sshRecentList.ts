import { safeLocalStorageGet, safeLocalStorageSet } from "@/lib/safeStorage";

export function rememberRecentItem(items: string[], value: string, limit = 12): string[] {
  const next = value.trim();
  if (!next) return items;
  return [next, ...items.filter((item) => item !== next)].slice(0, Math.max(1, limit));
}

export function stepHistoryIndex(current: number, direction: "up" | "down", length: number): number {
  if (length <= 0) return -1;
  if (direction === "up") {
    if (current < 0) return 0;
    return Math.min(length - 1, current + 1);
  }
  if (current < 0) return -1;
  return current - 1;
}

export function loadRecentList(storageKey: string): string[] {
  const raw = safeLocalStorageGet(storageKey);
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((item): item is string => typeof item === "string" && !!item.trim()).map((item) => item.trim());
  } catch {
    return [];
  }
}

export function saveRecentList(storageKey: string, items: string[]) {
  safeLocalStorageSet(storageKey, JSON.stringify(items));
}
