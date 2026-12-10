export interface JobProgressInput {
  rowsDone: number;
  totalRows?: number | null;
  bytesRead?: number | null;
  bytesTotal?: number | null;
  elapsedMs: number;
  windowRowsPerSecond?: number | null;
  windowBytesPerSecond?: number | null;
}

export interface JobProgressStats {
  percent: number | null;
  indeterminate: boolean;
  rowsPerSecond: number;
  bytesPerSecond: number;
  remainingMs: number | null;
  elapsedMs: number;
}

export interface JobProgressSample {
  atMs: number;
  rowsDone: number;
  bytesRead: number;
}

export const JOB_RATE_WINDOW_MS = 4000;
const MIN_ELAPSED_FOR_RATE_MS = 800;
const MIN_UNITS_FOR_ETA = 1;

export function formatJobDuration(ms: number): string {
  const clamped = Math.max(0, Math.round(ms));
  if (clamped < 1000) return `${clamped} ms`;
  const seconds = clamped / 1000;
  if (seconds < 60) return `${seconds < 10 ? seconds.toFixed(1) : Math.round(seconds)} s`;
  const totalSeconds = Math.round(seconds);
  const minutes = Math.floor(totalSeconds / 60);
  const rest = totalSeconds % 60;
  if (minutes < 60) return `${minutes}m ${String(rest).padStart(2, "0")}s`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${String(minutes % 60).padStart(2, "0")}m`;
}

export function formatJobRate(rowsPerSecond: number): string {
  if (!Number.isFinite(rowsPerSecond) || rowsPerSecond <= 0) return "0";
  if (rowsPerSecond >= 100) return String(Math.round(rowsPerSecond));
  if (rowsPerSecond >= 10) return rowsPerSecond.toFixed(1);
  return rowsPerSecond.toFixed(2);
}

export function formatJobBytes(bytes: number): string {
  const clamped = Math.max(0, bytes);
  if (clamped < 1024) return `${Math.round(clamped)} B`;
  if (clamped < 1024 * 1024) return `${(clamped / 1024).toFixed(1)} KB`;
  if (clamped < 1024 * 1024 * 1024) return `${(clamped / (1024 * 1024)).toFixed(1)} MB`;
  return `${(clamped / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function ratio(done: number, total: number): number | null {
  if (!Number.isFinite(done) || !Number.isFinite(total) || total <= 0) return null;
  return Math.min(1, Math.max(0, done / total));
}

export function computeWindowedRate(
  samples: JobProgressSample[],
  windowMs = JOB_RATE_WINDOW_MS,
): { rowsPerSecond: number; bytesPerSecond: number } {
  if (samples.length < 2) return { rowsPerSecond: 0, bytesPerSecond: 0 };
  const latest = samples[samples.length - 1];
  const cutoff = latest.atMs - windowMs;
  let oldest = samples[0];
  for (const sample of samples) {
    if (sample.atMs >= cutoff) {
      oldest = sample;
      break;
    }
  }
  const dt = latest.atMs - oldest.atMs;
  if (dt < MIN_ELAPSED_FOR_RATE_MS) return { rowsPerSecond: 0, bytesPerSecond: 0 };
  return {
    rowsPerSecond: Math.max(0, ((latest.rowsDone - oldest.rowsDone) * 1000) / dt),
    bytesPerSecond: Math.max(0, ((latest.bytesRead - oldest.bytesRead) * 1000) / dt),
  };
}

export function computeJobProgress(input: JobProgressInput): JobProgressStats {
  const elapsedMs = Math.max(0, input.elapsedMs);
  const rowRatio = ratio(input.rowsDone, input.totalRows ?? 0);
  const byteRatio = ratio(input.bytesRead ?? 0, input.bytesTotal ?? 0);
  const progressRatio = rowRatio ?? byteRatio;
  const overallRowsPerSecond = elapsedMs >= MIN_ELAPSED_FOR_RATE_MS ? (input.rowsDone * 1000) / elapsedMs : 0;
  const overallBytesPerSecond =
    elapsedMs >= MIN_ELAPSED_FOR_RATE_MS && (input.bytesRead ?? 0) > 0
      ? ((input.bytesRead ?? 0) * 1000) / elapsedMs
      : 0;
  const rowsPerSecond =
    (input.windowRowsPerSecond ?? 0) > 0 ? (input.windowRowsPerSecond ?? 0) : overallRowsPerSecond;
  const bytesPerSecond =
    (input.windowBytesPerSecond ?? 0) > 0 ? (input.windowBytesPerSecond ?? 0) : overallBytesPerSecond;

  let remainingMs: number | null = null;
  const remainingRows = (input.totalRows ?? 0) - input.rowsDone;
  const remainingBytes = (input.bytesTotal ?? 0) - (input.bytesRead ?? 0);
  if (elapsedMs >= MIN_ELAPSED_FOR_RATE_MS && rowsPerSecond > 0 && remainingRows > 0 && input.rowsDone >= MIN_UNITS_FOR_ETA) {
    remainingMs = Math.round((remainingRows * 1000) / rowsPerSecond);
  } else if (
    elapsedMs >= MIN_ELAPSED_FOR_RATE_MS &&
    bytesPerSecond > 0 &&
    remainingBytes > 0 &&
    (input.bytesRead ?? 0) >= MIN_UNITS_FOR_ETA
  ) {
    remainingMs = Math.round((remainingBytes * 1000) / bytesPerSecond);
  } else if (elapsedMs >= MIN_ELAPSED_FOR_RATE_MS && progressRatio != null && progressRatio > 0 && progressRatio < 1) {
    const remainingRatio = 1 - progressRatio;
    remainingMs = Math.round((elapsedMs * remainingRatio) / progressRatio);
  }

  return {
    percent: progressRatio == null ? null : Math.min(100, Math.round(progressRatio * 100)),
    indeterminate: progressRatio == null,
    rowsPerSecond,
    bytesPerSecond,
    remainingMs,
    elapsedMs,
  };
}
