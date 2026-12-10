export const QUERY_HISTORY_LIMIT_DEFAULT = 1000;
export const QUERY_HISTORY_LIMIT_MIN = 50;
export const QUERY_HISTORY_LIMIT_MAX = 1000;

export function clampQueryHistoryLimit(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) return QUERY_HISTORY_LIMIT_DEFAULT;
  return Math.min(QUERY_HISTORY_LIMIT_MAX, Math.max(QUERY_HISTORY_LIMIT_MIN, Math.round(parsed)));
}
