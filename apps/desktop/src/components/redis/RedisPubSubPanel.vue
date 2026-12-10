<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, Send, Square } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import * as api from "@/lib/api";
import { beginRedisLiveSession } from "@/lib/redisLiveSession";
import type { RedisPubsubEvent } from "@/lib/tauri";

const props = defineProps<{ connectionId: string }>();
const { t } = useI18n();
const { unlockOpen, unlockDetails, ensureOpsWriteAllowed, confirmProductionUnlock } = useProductionOpsWriteGate();

interface PubsubRow {
  id: number;
  channel: string;
  pattern: string;
  payload: string;
}

const channels = ref("");
const patterns = ref("");
const publishChannel = ref("");
const publishMessage = ref("");
const rows = ref<PubsubRow[]>([]);
const running = ref(false);
const starting = ref(false);
const publishing = ref(false);
const error = ref("");
const endpoint = ref("");
const entryOnly = ref(false);
const logRef = ref<HTMLElement | null>(null);
let nextRowId = 1;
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

function onEvent(event: RedisPubsubEvent) {
  if (event.status === "message") {
    rows.value.push({
      id: nextRowId++,
      channel: event.channel || "",
      pattern: event.pattern || "",
      payload: event.payload || "",
    });
    if (rows.value.length > 300) rows.value.splice(0, rows.value.length - 300);
    void scrollToEnd();
    return;
  }
  if (event.status === "error") error.value = event.error || t("redis.pubsubFailed");
  if (event.status === "stopped" || event.status === "error") running.value = false;
}

async function start() {
  if (running.value || starting.value) return;
  if (!channels.value.trim() && !patterns.value.trim()) {
    error.value = t("redis.pubsubRequired");
    return;
  }
  starting.value = true;
  error.value = "";
  try {
    const session = await beginRedisLiveSession({
      start: (id) => api.redisPubsubStart(props.connectionId, id, channels.value, patterns.value),
      listen: (id, handler) => api.listenRedisPubsubEvents(id, handler),
      onEvent,
    });
    if (disposed) {
      session.unlisten();
      await api.redisPubsubStop(session.sessionId);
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
    await api.redisPubsubStop(id);
  } catch (stopError) {
    error.value = errorText(stopError);
  }
}

async function publish() {
  const channel = publishChannel.value.trim();
  if (!channel || !publishMessage.value) {
    error.value = t("redis.pubsubMessageRequired");
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: t("redis.pubsubPublish"),
      onUnlocked: () => {
        void publish();
      },
    })
  ) {
    return;
  }
  publishing.value = true;
  error.value = "";
  try {
    const subscribers = await api.redisPublish(props.connectionId, channel, publishMessage.value);
    error.value = "";
    rows.value.push({
      id: nextRowId++,
      channel,
      pattern: "",
      payload: t("redis.pubsubPublished", { count: subscribers }),
    });
    publishMessage.value = "";
    void scrollToEnd();
  } catch (publishError) {
    error.value = errorText(publishError);
  } finally {
    publishing.value = false;
  }
}

onBeforeUnmount(() => {
  disposed = true;
  void stop();
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex shrink-0 flex-wrap items-end gap-2 border-b px-3 py-2">
      <label class="grid min-w-40 flex-1 gap-1 text-xs">
        <span class="text-muted-foreground">{{ t("redis.pubsubChannels") }}</span>
        <Input
          v-model="channels"
          class="h-7 text-xs"
          :disabled="running"
          :placeholder="t('redis.pubsubChannelsPlaceholder')"
        />
      </label>
      <label class="grid min-w-40 flex-1 gap-1 text-xs">
        <span class="text-muted-foreground">{{ t("redis.pubsubPatterns") }}</span>
        <Input
          v-model="patterns"
          class="h-7 text-xs"
          :disabled="running"
          :placeholder="t('redis.pubsubPatternsPlaceholder')"
        />
      </label>
      <Button size="sm" class="h-7 text-xs" :disabled="running || starting" @click="start">
        <Loader2 v-if="starting" class="h-3.5 w-3.5 animate-spin" />
        {{ t("redis.pubsubStart") }}
      </Button>
      <Button size="sm" variant="outline" class="h-7 text-xs" :disabled="!running && !starting" @click="stop">
        <Square class="h-3 w-3" />
        {{ t("redis.pubsubStop") }}
      </Button>
    </div>
    <p class="shrink-0 px-3 py-1 text-xs text-muted-foreground">
      {{
        running
          ? entryOnly
            ? t("redis.pubsubEntryOnly", { endpoint })
            : t("redis.pubsubListening", { endpoint })
          : t("redis.pubsubHint")
      }}
    </p>
    <p v-if="error" class="shrink-0 px-3 pb-1 text-xs text-destructive">{{ error }}</p>
    <div ref="logRef" class="min-h-0 flex-1 overflow-auto px-3 py-2">
      <div v-if="rows.length === 0" class="py-6 text-center text-xs text-muted-foreground">
        {{ t("redis.pubsubIdle") }}
      </div>
      <div v-for="row in rows" :key="row.id" class="border-b py-1.5 text-xs">
        <div class="mb-0.5 flex gap-2 text-muted-foreground">
          <span class="dbx-editor-font-family text-foreground">{{ row.channel }}</span>
          <span v-if="row.pattern">{{ row.pattern }}</span>
        </div>
        <pre class="dbx-editor-font-family whitespace-pre-wrap break-words">{{ row.payload }}</pre>
      </div>
    </div>
    <form class="flex shrink-0 items-center gap-2 border-t px-3 py-2" @submit.prevent="publish">
      <Input v-model="publishChannel" class="h-7 w-40 text-xs" :placeholder="t('redis.pubsubPublishChannel')" />
      <Input
        v-model="publishMessage"
        class="h-7 min-w-0 flex-1 text-xs"
        :placeholder="t('redis.pubsubPublishMessage')"
      />
      <Button size="sm" class="h-7 text-xs" :disabled="publishing" type="submit">
        <Loader2 v-if="publishing" class="h-3.5 w-3.5 animate-spin" />
        <Send v-else class="h-3.5 w-3.5" />
        {{ t("redis.pubsubPublish") }}
      </Button>
    </form>
    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
  </div>
</template>
