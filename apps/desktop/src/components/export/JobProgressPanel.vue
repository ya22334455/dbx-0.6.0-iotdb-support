<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, CheckCircle2, XCircle, AlertCircle } from "@lucide/vue";
import {
  computeJobProgress,
  computeWindowedRate,
  formatJobBytes,
  formatJobDuration,
  formatJobRate,
  type JobProgressSample,
} from "@/lib/jobProgress";

const { t } = useI18n();

const props = withDefaults(
  defineProps<{
    rowsDone: number;
    totalRows?: number | null;
    bytesRead?: number | null;
    bytesTotal?: number | null;
    elapsedMs?: number | null;
    status: string;
    errorMessage?: string | null;
    runningLabel?: string;
    doneLabel?: string;
    cancelledLabel?: string;
    errorLabel?: string;
    extraLabel?: string;
    compact?: boolean;
    hideRows?: boolean;
  }>(),
  {
    totalRows: null,
    bytesRead: null,
    bytesTotal: null,
    elapsedMs: null,
    errorMessage: null,
    runningLabel: "",
    doneLabel: "",
    cancelledLabel: "",
    errorLabel: "",
    extraLabel: "",
    compact: false,
    hideRows: false,
  },
);

const nowMs = ref(Date.now());
const startedAtMs = ref(Date.now());
const samples = ref<JobProgressSample[]>([]);
let ticker: number | undefined;

function pushSample(atMs: number) {
  samples.value.push({
    atMs,
    rowsDone: props.rowsDone,
    bytesRead: props.bytesRead ?? 0,
  });
  const cutoff = atMs - 5000;
  if (samples.value.length > 24) {
    samples.value = samples.value.filter((sample) => sample.atMs >= cutoff);
  }
}

const normalizedStatus = computed(() => props.status.toLowerCase());
const isActive = computed(
  () => normalizedStatus.value === "running" || normalizedStatus.value === "writing" || normalizedStatus.value === "started",
);
const isDone = computed(() => normalizedStatus.value === "done");
const isError = computed(() => normalizedStatus.value === "error");
const isCancelled = computed(() => normalizedStatus.value === "cancelled");

const liveElapsedMs = computed(() => {
  if (typeof props.elapsedMs === "number" && props.elapsedMs > 0 && !isActive.value) return props.elapsedMs;
  return Math.max(props.elapsedMs ?? 0, nowMs.value - startedAtMs.value);
});

const stats = computed(() => {
  const window = computeWindowedRate([
    ...samples.value,
    { atMs: nowMs.value, rowsDone: props.rowsDone, bytesRead: props.bytesRead ?? 0 },
  ]);
  return computeJobProgress({
    rowsDone: props.rowsDone,
    totalRows: props.totalRows,
    bytesRead: props.bytesRead,
    bytesTotal: props.bytesTotal,
    elapsedMs: liveElapsedMs.value,
    windowRowsPerSecond: window.rowsPerSecond,
    windowBytesPerSecond: window.bytesPerSecond,
  });
});

const barWidth = computed(() => {
  if (isDone.value) return "100%";
  if (stats.value.percent == null) return "46%";
  return `${stats.value.percent}%`;
});

const statusText = computed(() => {
  if (isDone.value) return props.doneLabel || t("jobProgress.done");
  if (isError.value) return props.errorMessage || props.errorLabel || t("jobProgress.error");
  if (isCancelled.value) return props.cancelledLabel || t("jobProgress.cancelled");
  return props.runningLabel || t("jobProgress.running");
});

const rowsText = computed(() => {
  if (props.hideRows) return "";
  const total = props.totalRows;
  if (total && total > 0) {
    return t("jobProgress.rowsCount", {
      done: props.rowsDone.toLocaleString(),
      total: total.toLocaleString(),
    });
  }
  if (props.rowsDone > 0 || (props.bytesRead ?? 0) === 0) {
    return t("jobProgress.rowsDone", { done: props.rowsDone.toLocaleString() });
  }
  return "";
});

const bytesText = computed(() => {
  if (props.bytesRead == null && props.bytesTotal == null) return "";
  if (props.bytesTotal && props.bytesTotal > 0) {
    return t("jobProgress.bytesCount", {
      done: formatJobBytes(props.bytesRead ?? 0),
      total: formatJobBytes(props.bytesTotal),
    });
  }
  if ((props.bytesRead ?? 0) > 0) {
    return t("jobProgress.bytesDone", { done: formatJobBytes(props.bytesRead ?? 0) });
  }
  return "";
});

watch(
  () => props.status,
  (status, previous) => {
    if (!previous || previous.toLowerCase() === status.toLowerCase()) return;
    if (["running", "writing", "started"].includes(status.toLowerCase()) && isActive.value) {
      startedAtMs.value = Date.now() - (props.elapsedMs ?? 0);
      samples.value = [];
      pushSample(Date.now());
    }
  },
);

onMounted(() => {
  startedAtMs.value = Date.now() - (props.elapsedMs ?? 0);
  pushSample(Date.now());
  ticker = window.setInterval(() => {
    if (!isActive.value) return;
    nowMs.value = Date.now();
    pushSample(nowMs.value);
  }, 250);
});

onUnmounted(() => {
  if (ticker) window.clearInterval(ticker);
});
</script>

<template>
  <div :class="compact ? 'space-y-1.5' : 'space-y-3'">
    <div class="w-full overflow-hidden rounded-full bg-muted" :class="compact ? 'h-1.5' : 'h-2'">
      <div
        class="h-full rounded-full transition-all duration-300"
        :class="{
          'bg-primary': isActive,
          'animate-pulse': isActive && stats.indeterminate,
          'bg-green-500': isDone,
          'bg-destructive': isError,
          'bg-yellow-500': isCancelled,
        }"
        :style="{ width: barWidth }"
      />
    </div>

    <div class="flex items-center gap-2" :class="compact ? 'text-xs' : 'text-sm'">
      <Loader2 v-if="isActive" class="animate-spin text-primary shrink-0" :class="compact ? 'h-3.5 w-3.5' : 'h-4 w-4'" />
      <CheckCircle2 v-else-if="isDone" class="text-green-500 shrink-0" :class="compact ? 'h-3.5 w-3.5' : 'h-4 w-4'" />
      <XCircle v-else-if="isError" class="text-destructive shrink-0" :class="compact ? 'h-3.5 w-3.5' : 'h-4 w-4'" />
      <AlertCircle v-else-if="isCancelled" class="text-yellow-500 shrink-0" :class="compact ? 'h-3.5 w-3.5' : 'h-4 w-4'" />
      <span
        class="min-w-0"
        :class="{
          'text-destructive': isError,
          'text-green-700 dark:text-green-400': isDone,
          'text-yellow-700 dark:text-yellow-400': isCancelled,
        }"
      >
        {{ statusText }}
      </span>
    </div>

    <div class="grid gap-1 text-xs text-muted-foreground tabular-nums">
      <div v-if="extraLabel">{{ extraLabel }}</div>
      <div v-if="rowsText">{{ rowsText }}</div>
      <div v-if="bytesText">{{ bytesText }}</div>
      <div class="flex flex-wrap gap-x-3 gap-y-0.5">
        <span>{{ t("jobProgress.elapsed", { time: formatJobDuration(stats.elapsedMs) }) }}</span>
        <span v-if="stats.rowsPerSecond > 0">
          {{ t("jobProgress.rate", { rate: formatJobRate(stats.rowsPerSecond) }) }}
        </span>
        <span v-else-if="stats.bytesPerSecond > 0">
          {{ t("jobProgress.byteRate", { rate: formatJobBytes(stats.bytesPerSecond) }) }}
        </span>
        <span v-if="isActive && stats.remainingMs != null">
          {{ t("jobProgress.remaining", { time: formatJobDuration(stats.remainingMs) }) }}
        </span>
        <span v-else-if="isActive && stats.indeterminate">{{ t("jobProgress.remainingUnknown") }}</span>
      </div>
    </div>
  </div>
</template>
