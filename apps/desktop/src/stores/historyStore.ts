import { defineStore } from "pinia";
import { uuid } from "@/lib/utils";
import { ref, watch } from "vue";
import * as api from "@/lib/api";
import type { HistoryEntry } from "@/lib/api";
import { clampQueryHistoryLimit } from "@/lib/queryHistoryLimit";
import { useSettingsStore } from "@/stores/settingsStore";

function historyLimit() {
  return clampQueryHistoryLimit(useSettingsStore().editorSettings.queryHistoryLimit);
}

export const useHistoryStore = defineStore("history", () => {
  const entries = ref<HistoryEntry[]>([]);
  const loading = ref(false);

  async function load() {
    loading.value = true;
    try {
      entries.value = await api.loadHistory(historyLimit(), 0);
    } finally {
      loading.value = false;
    }
  }

  async function add(entry: Omit<HistoryEntry, "id" | "executed_at">) {
    const full: HistoryEntry = {
      ...entry,
      id: uuid(),
      executed_at: new Date().toISOString(),
    };
    await api.saveHistory(full);
    entries.value.unshift(full);
    const limit = historyLimit();
    while (entries.value.length > limit) entries.value.pop();
  }

  async function remove(id: string) {
    await api.deleteHistoryEntry(id);
    entries.value = entries.value.filter((e) => e.id !== id);
  }

  async function clear() {
    await api.clearHistory();
    entries.value = [];
  }

  watch(
    () => useSettingsStore().editorSettings.queryHistoryLimit,
    () => {
      void load().catch(() => {});
    },
  );

  return { entries, loading, load, add, remove, clear };
});
