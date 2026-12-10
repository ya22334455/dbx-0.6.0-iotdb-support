import { onActivated, onDeactivated, onUnmounted, ref, watch, type Ref } from "vue";

interface AutoRefreshOptions {
  defaultIntervalMs?: number;
  minMs?: number;
  maxMs?: number;
  runImmediately?: boolean;
  canRun?: () => boolean;
  onBlocked?: () => void;
}

interface AutoRefreshController {
  enabled: Ref<boolean>;
  intervalMs: Ref<string>;
  start: () => void;
  stop: () => void;
  toggle: () => void;
  restartIfEnabled: () => void;
}

export function useAutoRefresh(
  action: () => Promise<void> | void,
  options: AutoRefreshOptions = {},
): AutoRefreshController {
  const enabled = ref(false);
  const intervalMs = ref(String(options.defaultIntervalMs ?? 3000));
  const minMs = options.minMs ?? 500;
  const maxMs = options.maxMs ?? 60000;
  const runImmediately = options.runImmediately ?? true;
  let timer: ReturnType<typeof setInterval> | null = null;
  let running = false;

  function parseInterval(): number {
    const parsed = Number(intervalMs.value.trim());
    if (!Number.isFinite(parsed)) return Math.max(minMs, Math.min(options.defaultIntervalMs ?? 3000, maxMs));
    return Math.max(minMs, Math.min(Math.trunc(parsed), maxMs));
  }

  function clearTimer() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function canExecute(): boolean {
    if (!options.canRun || options.canRun()) return true;
    options.onBlocked?.();
    return false;
  }

  async function runAction() {
    if (running) return;
    if (!canExecute()) {
      stop();
      return;
    }
    running = true;
    try {
      await action();
    } finally {
      running = false;
    }
  }

  function start() {
    clearTimer();
    if (!canExecute()) {
      enabled.value = false;
      return;
    }
    enabled.value = true;
    if (runImmediately) void runAction();
    timer = setInterval(() => {
      void runAction();
    }, parseInterval());
  }

  function stop() {
    enabled.value = false;
    clearTimer();
  }

  function toggle() {
    if (enabled.value) {
      stop();
    } else {
      start();
    }
  }

  function restartIfEnabled() {
    if (enabled.value) start();
  }

  let pausedByDeactivation = false;

  watch(intervalMs, restartIfEnabled);

  onDeactivated(() => {
    if (enabled.value) {
      pausedByDeactivation = true;
      clearTimer();
    }
  });

  onActivated(() => {
    if (pausedByDeactivation) {
      pausedByDeactivation = false;
      if (enabled.value) {
        clearTimer();
        timer = setInterval(() => {
          void runAction();
        }, parseInterval());
      }
    }
  });

  onUnmounted(stop);

  return {
    enabled,
    intervalMs,
    start,
    stop,
    toggle,
    restartIfEnabled,
  };
}
