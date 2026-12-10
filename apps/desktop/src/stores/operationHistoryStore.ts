import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { useConnectionStore } from "@/stores/connectionStore";

export type OperationHistoryStatus = "success" | "error" | "cancelled";

export interface OperationHistoryEntry {
  id: string;
  atMs: number;
  source: string;
  connectionId?: string;
  connectionName?: string;
  operation: string;
  target: string;
  durationMs: number;
  status: OperationHistoryStatus;
  error?: string;
}

export type OperationHistoryInput = Omit<OperationHistoryEntry, "id" | "atMs" | "connectionName"> & {
  atMs?: number;
};

export const useOperationHistoryStore = defineStore("operationHistory", () => {
  const connectionStore = useConnectionStore();
  const entries = ref<OperationHistoryEntry[]>([]);

  const latestError = computed(() => entries.value.find((entry) => entry.status === "error"));
  const failureCount = computed(() => entries.value.filter((entry) => entry.status === "error").length);

  function add(input: OperationHistoryInput) {
    const connectionName = input.connectionId ? connectionStore.getConfig(input.connectionId)?.name : undefined;
    entries.value = [
      {
        ...input,
        id: `${Date.now()}-${Math.random().toString(36).slice(2)}`,
        atMs: input.atMs ?? Date.now(),
        connectionName,
        error: input.error || undefined,
      },
      ...entries.value,
    ].slice(0, 100);
  }

  function clear() {
    entries.value = [];
  }

  return {
    entries,
    latestError,
    failureCount,
    add,
    clear,
  };
});
