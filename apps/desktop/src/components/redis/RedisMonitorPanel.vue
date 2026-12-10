<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, Square, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import * as api from "@/lib/api";
import { beginRedisLiveSession } from "@/lib/redisLiveSession";
import type { RedisMonitorEvent } from "@/lib/tauri";

const props = defineProps<{ connectionId: string }>();
const { t } = useI18n();

const lines = ref<string[]>([]);
const running = ref(false);
const starting = ref(false);
const error = ref("");
const endpoint = ref("");
const entryOnly = ref(false);
const logRef = ref<HTMLElement | null>(null);
let sessionId = "";
let unlisten: (() => void) | null = null;
let disposed = false;

function errorText(value: unknown): string {
  return value instanceof Error ? value.message : String(value);
}

async function scrollToEnd() {
  await nextTick();
  const element = logRef.value;
  if (element) element.scrollTop = element.scrollHeight;
}

function onEvent(event: RedisMonitorEvent) {
  if (event.status === "line" && event.line) {
    lines.value.push(event.line);
    if (lines.value.length > 500) lines.value.splice(0, lines.value.length - 500);
    void scrollToEnd();
    return;
  }
  if (event.status === "error") error.value = event.error || t("redis.monitorFailed");
  if (event.status === "stopped" || event.status === "error") running.value = false;
}

async function start() {
  if (running.value || starting.value) return;
  starting.value = true;
  error.value = "";
  try {
    const session = await beginRedisLiveSession({
      start: (id) => api.redisMonitorStart(props.connectionId, id),
      listen: (id, handler) => api.listenRedisMonitorEvents(id, handler),
      onEvent,
    });
    if (disposed) {
      session.unlisten();
      await api.redisMonitorStop(session.sessionId);
      return;
    }
    sessionId = session.sessionId;
    unlisten = session.unlisten;
    endpoint.value = session.info.endpoint;
    entryOnly.value = session.info.entry_only;
    running.value = true;
  } catch (startError) {
    error.value = errorText(startError);
    running.value = false;
  } finally {
    starting.value = false;
  }
}

async function stop() {
  const id = sessionId;
  running.value = false;
  sessionId = "";
  if (unlisten) {
    unlisten();
    unlisten = null;
  }
  if (!id) return;
  try {
    await api.redisMonitorStop(id);
  } catch (stopError) {
    error.value = errorText(stopError);
  }
}

onBeforeUnmount(() => {
  disposed = true;
  void stop();
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-[#171b21] text-[13px] text-slate-200">
    <div class="flex shrink-0 items-center gap-2 border-b border-white/10 px-3 py-2">
      <Button size="sm" class="h-7 text-xs" :disabled="running || starting" @click="start">
        <Loader2 v-if="starting" class="h-3.5 w-3.5 animate-spin" />
        {{ t("redis.monitorStart") }}
      </Button>
      <Button
        size="sm"
        variant="outline"
        class="h-7 border-white/15 bg-transparent text-xs text-slate-200"
        :disabled="!running && !starting"
        @click="stop"
      >
        <Square class="h-3 w-3" />
        {{ t("redis.monitorStop") }}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        class="h-7 text-xs text-slate-300"
        :disabled="lines.length === 0"
        @click="lines = []"
      >
        <Trash2 class="h-3 w-3" />
        {{ t("redis.monitorClear") }}
      </Button>
      <span class="min-w-0 flex-1 truncate text-xs text-slate-400">
        {{
          running
            ? entryOnly
              ? t("redis.monitorEntryOnly", { endpoint })
              : t("redis.monitorListening", { endpoint })
            : t("redis.monitorHint")
        }}
      </span>
    </div>
    <p v-if="error" class="shrink-0 border-b border-white/10 px-3 py-1.5 text-xs text-[#ff6b6b]">{{ error }}</p>
    <div ref="logRef" class="dbx-editor-font-family min-h-0 flex-1 overflow-auto px-4 py-3 leading-5">
      <div v-if="lines.length === 0" class="text-slate-500">{{ t("redis.monitorIdle") }}</div>
      <pre v-for="(line, index) in lines" :key="index" class="whitespace-pre-wrap break-words text-slate-300">{{
        line
      }}</pre>
    </div>
  </div>
</template>
