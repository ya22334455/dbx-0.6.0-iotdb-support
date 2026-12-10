import { ref } from "vue";
import { safeLocalStorageGet, safeLocalStorageSet, safeLocalStorageRemove } from "@/lib/safeStorage";

export type SplitPaneLike = { size: number };

/** splitpanes v4 emits `{ panes }`; older code paths may still pass the array. */
export type SplitPaneResizePayload = SplitPaneLike[] | { panes?: SplitPaneLike[] | null };

function readSizes(key: string, defaults: number[]): number[] {
  const raw = safeLocalStorageGet(key);
  if (!raw) return [...defaults];
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed) || parsed.length !== defaults.length) return [...defaults];
    if (!parsed.every((n) => typeof n === "number" && Number.isFinite(n) && n > 0)) return [...defaults];
    const sum = parsed.reduce((a: number, b: number) => a + b, 0);
    if (sum < 90 || sum > 110) return [...defaults];
    return parsed as number[];
  } catch {
    return [...defaults];
  }
}

function extractPanes(payload: SplitPaneResizePayload): SplitPaneLike[] | null {
  if (Array.isArray(payload)) return payload;
  if (payload && Array.isArray(payload.panes)) return payload.panes;
  return null;
}

/** Persist splitpanes pane sizes under one localStorage key. */
export function useSplitPaneSizes(storageKey: string, defaults: number[]) {
  const defaultSizes = [...defaults];
  const sizes = ref<number[]>(readSizes(storageKey, defaultSizes));

  function onResized(payload: SplitPaneResizePayload) {
    const panes = extractPanes(payload);
    if (!panes || panes.length !== defaults.length) return;
    const next = panes.map((pane) => pane.size);
    if (!next.every((n) => typeof n === "number" && Number.isFinite(n) && n > 0)) return;
    sizes.value = next;
    safeLocalStorageSet(storageKey, JSON.stringify(next));
  }

  /** Restore factory defaults and clear persisted sizes. */
  function reset() {
    sizes.value = [...defaultSizes];
    safeLocalStorageRemove(storageKey);
  }

  return { sizes, onResized, reset, defaults: defaultSizes };
}
