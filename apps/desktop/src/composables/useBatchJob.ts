import { ref } from "vue";
import { useExportTracker } from "@/composables/useExportTracker";

const DEFAULT_BUBBLE_MIN = 20;

export function useBatchJob() {
  const { attachTask, updateTask } = useExportTracker();
  const running = ref(false);
  const cancelled = ref(false);
  const done = ref(0);
  const total = ref(0);
  const label = ref("");
  let jobId = "";
  let startedAt = 0;
  let bubbled = false;

  function begin(nextLabel: string, nextTotal: number, options?: { bubbleMin?: number }) {
    running.value = nextTotal > 1;
    cancelled.value = false;
    done.value = 0;
    total.value = nextTotal;
    label.value = nextLabel;
    jobId = crypto.randomUUID();
    startedAt = Date.now();
    bubbled = nextTotal >= (options?.bubbleMin ?? DEFAULT_BUBBLE_MIN);
    if (!bubbled) return;
    attachTask(
      {
        exportId: jobId,
        tableName: nextLabel,
        format: "",
        filePath: "",
        rowsExported: 0,
        totalRows: nextTotal,
        elapsedMs: 0,
        status: "Running",
        kind: "job",
        notifyOnComplete: true,
      },
      {
        onCancel: () => {
          cancelled.value = true;
          updateTask(jobId, { status: "Cancelled", elapsedMs: Date.now() - startedAt });
        },
      },
    );
  }

  function tick(nextDone: number) {
    done.value = nextDone;
    if (!bubbled) return;
    updateTask(jobId, {
      rowsExported: nextDone,
      elapsedMs: Date.now() - startedAt,
      status: "Running",
    });
  }

  function stop() {
    cancelled.value = true;
  }

  function finish(status: "Done" | "Cancelled" | "Error" = "Done", errorMessage?: string) {
    const finalStatus = cancelled.value && status === "Done" ? "Cancelled" : status;
    if (bubbled) {
      updateTask(jobId, {
        rowsExported: done.value,
        elapsedMs: Date.now() - startedAt,
        status: finalStatus,
        errorMessage: errorMessage ?? null,
      });
    }
    running.value = false;
  }

  return { running, cancelled, done, total, label, begin, tick, stop, finish };
}
