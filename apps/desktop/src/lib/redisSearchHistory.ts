export const REDIS_SEARCH_HISTORY_KEY = "dbx.redis.searchHistory";
export const REDIS_SEARCH_HISTORY_LIMIT = 8;

export function loadRedisSearchHistory(storage: Pick<Storage, "getItem"> = localStorage): string[] {
  try {
    const raw = storage.getItem(REDIS_SEARCH_HISTORY_KEY);
    const parsed = raw ? JSON.parse(raw) : [];
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((item): item is string => typeof item === "string" && item.trim().length > 0)
      .slice(0, REDIS_SEARCH_HISTORY_LIMIT);
  } catch {
    return [];
  }
}

export function rememberRedisSearchPattern(pattern: string, current: readonly string[] = []): string[] {
  const next = pattern.trim();
  if (next.length < 2 || next === "*") return [...current];
  return [next, ...current.filter((item) => item !== next)].slice(0, REDIS_SEARCH_HISTORY_LIMIT);
}

export function saveRedisSearchHistory(history: readonly string[], storage: Pick<Storage, "setItem"> = localStorage) {
  storage.setItem(REDIS_SEARCH_HISTORY_KEY, JSON.stringify(history.slice(0, REDIS_SEARCH_HISTORY_LIMIT)));
}
