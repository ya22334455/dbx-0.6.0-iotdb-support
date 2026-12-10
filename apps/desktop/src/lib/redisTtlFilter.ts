import type { RedisKeyInfo } from "@/lib/tauri";

export type RedisTtlFilter = "all" | "persistent" | "expiring";

export function matchesRedisTtlFilter(ttl: number | null | undefined, filter: RedisTtlFilter): boolean {
  if (filter === "all") return true;
  if (ttl == null) return false;
  if (filter === "persistent") return ttl === -1;
  return ttl > 0;
}

export function filterRedisKeysByTtl(keys: RedisKeyInfo[], filter: RedisTtlFilter): RedisKeyInfo[] {
  if (filter === "all") return keys;
  return keys.filter((key) => matchesRedisTtlFilter(key.ttl, filter));
}

export function parseBatchTtlInput(raw: string): { ok: true; ttlSeconds: number } | { ok: false; error: string } {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { ok: false, error: "请输入 TTL 秒数（-1 表示永不过期）" };
  }
  const value = Number(trimmed);
  if (!Number.isInteger(value) || value < -1 || value === 0) {
    return { ok: false, error: "TTL 必须是正整数秒数，或输入 -1 设为永不过期" };
  }
  return { ok: true, ttlSeconds: value };
}
