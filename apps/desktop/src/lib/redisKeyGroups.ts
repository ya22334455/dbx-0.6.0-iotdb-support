export interface RedisKeyGroup {
  name: string;
  pattern: string;
}

const STORAGE_KEY = "dbx.redis.keyGroups";
const MAX_GROUPS = 12;

export function loadRedisKeyGroups(): RedisKeyGroup[] {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) || "[]") as unknown;
    if (!Array.isArray(raw)) return [];
    return raw
      .filter(
        (item): item is RedisKeyGroup =>
          !!item &&
          typeof item === "object" &&
          typeof (item as RedisKeyGroup).name === "string" &&
          typeof (item as RedisKeyGroup).pattern === "string" &&
          (item as RedisKeyGroup).name.trim().length > 0 &&
          (item as RedisKeyGroup).pattern.trim().length > 0,
      )
      .slice(0, MAX_GROUPS)
      .map((item) => ({ name: item.name.trim(), pattern: item.pattern.trim() }));
  } catch {
    return [];
  }
}

export function saveRedisKeyGroups(groups: RedisKeyGroup[]): RedisKeyGroup[] {
  const next = groups
    .map((item) => ({ name: item.name.trim(), pattern: item.pattern.trim() }))
    .filter((item) => item.name && item.pattern)
    .slice(0, MAX_GROUPS);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  return next;
}
