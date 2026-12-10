import { isTauriRuntime } from "./tauriRuntime";
import type { RedisLiveSessionInfo } from "./tauri";

export function newRedisLiveSessionId(): string {
  const randomUuid = globalThis.crypto?.randomUUID?.();
  if (randomUuid) return randomUuid.replace(/-/g, "");
  return `redis${Date.now().toString(16)}${Math.random().toString(16).slice(2, 10)}`;
}

export async function beginRedisLiveSession<T>(options: {
  start: (sessionId: string) => Promise<RedisLiveSessionInfo>;
  listen: (sessionId: string, handler: (event: T) => void) => Promise<() => void>;
  onEvent: (event: T) => void;
}): Promise<{ info: RedisLiveSessionInfo; sessionId: string; unlisten: () => void }> {
  const sessionId = newRedisLiveSessionId();
  if (isTauriRuntime(globalThis as Record<string, unknown>)) {
    const unlisten = await options.listen(sessionId, options.onEvent);
    try {
      const info = await options.start(sessionId);
      return { info, sessionId, unlisten };
    } catch (error) {
      unlisten();
      throw error;
    }
  }
  const info = await options.start(sessionId);
  const unlisten = await options.listen(sessionId, options.onEvent);
  return { info, sessionId, unlisten };
}
