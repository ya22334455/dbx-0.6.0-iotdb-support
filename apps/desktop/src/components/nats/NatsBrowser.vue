<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ArchiveX, Loader2, Pause, Play, Plus, RefreshCw, Send, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import MqResourceList from "@/components/mq/MqResourceList.vue";
import MqMessageList from "@/components/mq/MqMessageList.vue";
import MqMessageInspector from "@/components/mq/MqMessageInspector.vue";
import * as api from "@/lib/api";
import type { NatsMessage, NatsStreamInfo } from "@/lib/api";
import type { MqResourceListItem } from "@/components/mq/mqResourceList";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import { useToast } from "@/composables/useToast";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useAutoRefresh } from "@/composables/useAutoRefresh";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
  streamName: string;
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const {
  sizes: mainSizes,
  onResized: onMainResized,
  reset: resetMainSizes,
} = useSplitPaneSizes("dbx-split:nats-main", [34, 66]);
const { sizes: msgSizes, onResized: onMsgResized } = useSplitPaneSizes("dbx-split:nats-msg", [55, 45]);
const LIVE_STREAM_VALUE = "__live__";

const streams = ref<NatsStreamInfo[]>([]);
const messages = ref<NatsMessage[]>([]);
const selectedStream = ref(props.streamName || LIVE_STREAM_VALUE);
const subject = ref(">");
const limit = ref("50");
const timeoutMs = ref("3000");
const payload = ref("");
const publishSubject = ref("");
const headersJson = ref("");
const jetstreamAck = ref(false);
const loadingStreams = ref(false);
const loadingMessages = ref(false);
const publishing = ref(false);
const creating = ref(false);
const deleting = ref(false);
const purging = ref(false);
const error = ref("");
const createOpen = ref(false);
const deleteOpen = ref(false);
const purgeOpen = ref(false);
const newStreamName = ref("");
const newSubjects = ref("");
const newStorage = ref("file");
const newRetention = ref("limits");
const newReplicas = ref("1");
const LIVE_BUFFER_LIMIT = 1000;

const activeStream = computed(() => (selectedStream.value === LIVE_STREAM_VALUE ? "" : selectedStream.value));
const messageAutoRefresh = useAutoRefresh(() => refreshMessages({ append: !activeStream.value }), {
  defaultIntervalMs: 5000,
  minMs: 3000,
  canRun: () => !!subject.value.trim() || !!activeStream.value,
  onBlocked: () => {
    error.value = t("natsBrowser.subjectRequired");
  },
});

const streamItems = computed<MqResourceListItem[]>(() =>
  streams.value.map((stream) => ({
    key: stream.name,
    label: stream.name,
    description: stream.subjects.join(", "),
    meta: [
      t("mqUi.messagesWithCount", { count: stream.messages }),
      t("mqUi.consumersWithCount", { count: stream.consumers }),
      `seq ${stream.first_sequence}-${stream.last_sequence}`,
    ],
  })),
);

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `nats:${activeStream.value || "live"}:${message.sequence ?? index}:${message.subject}:${index}`,
    title: message.sequence == null ? message.subject : `${message.subject} #${message.sequence}`,
    subtitle: message.reply ? `${t("mqUi.reply")}: ${message.reply}` : activeStream.value || t("mqUi.live"),
    payload: message.payload,
    encoding: message.payload_encoding,
    timestamp: message.timestamp ?? null,
    meta: [
      { label: t("mqUi.stream"), value: activeStream.value || t("mqUi.live"), monospace: true },
      { label: t("mqUi.subject"), value: message.subject, monospace: true },
      { label: t("mqUi.sequence"), value: message.sequence },
      { label: t("mqUi.reply"), value: message.reply, monospace: true },
    ],
    headers: message.headers.length ? message.headers : null,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);

function parseNumber(value: string, fallback: number, min: number, max: number): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return fallback;
  return Math.max(min, Math.min(Math.trunc(parsed), max));
}

function parseHeaders() {
  const trimmed = headersJson.value.trim();
  if (!trimmed) return [];
  const parsed = JSON.parse(trimmed);
  if (!Array.isArray(parsed)) throw new Error(t("natsBrowser.headersArrayError"));
  return parsed.map((item) => ({ key: String(item.key ?? ""), value: String(item.value ?? "") }));
}

function streamsChanged() {
  window.dispatchEvent(new CustomEvent("dbx-nats-streams-changed", { detail: { connectionId: props.connectionId } }));
}

async function refreshStreams() {
  loadingStreams.value = true;
  error.value = "";
  try {
    streams.value = await api.natsListStreams(props.connectionId);
    if (selectedStream.value === LIVE_STREAM_VALUE && (props.streamName || streams.value[0]?.name)) {
      selectedStream.value = props.streamName || streams.value[0].name;
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingStreams.value = false;
  }
}

async function refreshMessages(options?: { append?: boolean }) {
  loadingMessages.value = true;
  error.value = "";
  try {
    const nextMessages = await api.natsSubscribePreview(props.connectionId, {
      subject: subject.value.trim(),
      stream: activeStream.value || null,
      limit: parseNumber(limit.value, 50, 1, 500),
      timeout_ms: parseNumber(timeoutMs.value, 3000, 100, 60000),
    });
    messages.value = options?.append ? [...nextMessages, ...messages.value].slice(0, LIVE_BUFFER_LIMIT) : nextMessages;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function selectStream(item: MqResourceListItem) {
  selectedStream.value = item.key;
  const stream = streams.value.find((value) => value.name === item.key);
  subject.value = stream?.subjects[0] || ">";
  publishSubject.value = subject.value === ">" ? publishSubject.value : subject.value;
  messages.value = [];
  await refreshMessages();
}

async function selectLiveMode() {
  selectedStream.value = LIVE_STREAM_VALUE;
  subject.value = subject.value || ">";
  messages.value = [];
  await refreshMessages();
}

async function publishMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "NATS 消息发布",
      onUnlocked: () => {
        void publishMessage();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  publishing.value = true;
  error.value = "";
  try {
    await api.natsPublishMessage(props.connectionId, {
      subject: publishSubject.value.trim(),
      payload: payload.value,
      headers: parseHeaders(),
      jetstream_ack: jetstreamAck.value,
    });
    toast(t("natsBrowser.messagePublished", { subject: publishSubject.value.trim() }));
    payload.value = "";
    await Promise.all([refreshStreams(), refreshMessages()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    publishing.value = false;
  }
}

async function createStream() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "NATS 创建 Stream",
      onUnlocked: () => {
        void createStream();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creating.value = true;
  error.value = "";
  try {
    await api.natsCreateStream(props.connectionId, {
      name: newStreamName.value.trim(),
      subjects: newSubjects.value
        .split(",")
        .map((item) => item.trim())
        .filter(Boolean),
      storage: newStorage.value,
      retention: newRetention.value,
      replicas: parseNumber(newReplicas.value, 1, 1, 5),
    });
    selectedStream.value = newStreamName.value.trim();
    createOpen.value = false;
    toast(t("natsBrowser.streamCreated", { name: selectedStream.value }));
    streamsChanged();
    await refreshStreams();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creating.value = false;
  }
}

async function deleteStream() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "NATS 删除 Stream",
      onUnlocked: () => {
        void deleteStream();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  deleting.value = true;
  error.value = "";
  try {
    await api.natsDeleteStream(props.connectionId, activeStream.value);
    toast(t("natsBrowser.streamDeleted", { name: activeStream.value }));
    selectedStream.value = LIVE_STREAM_VALUE;
    deleteOpen.value = false;
    streamsChanged();
    await refreshStreams();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deleting.value = false;
  }
}

async function purgeStream() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "NATS 清空 Stream",
      onUnlocked: () => {
        void purgeStream();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  purging.value = true;
  error.value = "";
  try {
    await api.natsPurgeStream(props.connectionId, activeStream.value);
    toast(t("natsBrowser.streamPurged", { name: activeStream.value }));
    purgeOpen.value = false;
    await refreshStreams();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    purging.value = false;
  }
}

onMounted(async () => {
  selectedStream.value = props.streamName || LIVE_STREAM_VALUE;
  publishSubject.value = props.streamName || "";
  await refreshStreams();
  const stream = streams.value.find((item) => item.name === activeStream.value);
  subject.value = stream?.subjects[0] || ">";
  await refreshMessages();
});

watch(
  () => props.streamName,
  async (stream) => {
    selectedStream.value = stream || LIVE_STREAM_VALUE;
    publishSubject.value = stream || publishSubject.value;
    await refreshStreams();
    const selected = streams.value.find((item) => item.name === activeStream.value);
    if (selected?.subjects[0]) subject.value = selected.subjects[0];
  },
);

watch([selectedStream, subject, limit, timeoutMs], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b flex items-center gap-2 px-3">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ activeStream || "NATS" }}</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{
          t("natsBrowser.streamsCount", { count: streams.length })
        }}</Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ messageAutoRefresh.enabled.value ? t("mqUi.autoRefreshOn") : t("mqUi.autoRefreshOff") }}
        </Badge>
      </div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingStreams" @click="refreshStreams">
        <Loader2 v-if="loadingStreams" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.refresh") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.stream") }}
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onMainResized">
      <Pane :size="mainSizes[0]" :min-size="18" class="min-h-0 min-w-0">
        <div class="flex h-full min-h-0 flex-col border-r">
          <div class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs font-medium">
            <span>{{ t("mqUi.overviewPanelTitle") }}</span>
            <button
              type="button"
              class="text-[11px] font-normal text-muted-foreground hover:text-foreground"
              title="重置分栏"
              @click="resetMainSizes"
            >
              重置
            </button>
          </div>
          <button
            type="button"
            class="m-2 rounded-md border-l-2 px-2.5 py-2 text-left text-xs transition-colors hover:bg-muted/70"
            :class="
              selectedStream === LIVE_STREAM_VALUE
                ? 'border-l-primary bg-primary/10 text-foreground'
                : 'border-l-transparent text-muted-foreground'
            "
            @click="selectLiveMode"
          >
            <div class="font-medium text-foreground">{{ t("mqUi.live") }}</div>
            <div class="mt-1">{{ t("natsBrowser.liveModeDescription") }}</div>
          </button>
          <MqResourceList
            class="min-h-0 flex-1"
            :title="t('mqUi.stream')"
            :items="streamItems"
            :active-key="activeStream"
            :loading="loadingStreams"
            @select="selectStream"
          />
        </div>
      </Pane>

      <Pane :size="mainSizes[1]" :min-size="30" class="min-h-0 min-w-0">
        <div class="flex h-full min-h-0 flex-col">
          <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">
            {{ t("mqUi.browsePanelTitle") }}
          </div>
          <div
            class="shrink-0 border-b px-3 py-2 flex flex-wrap items-center gap-2 bg-muted/20 text-[11px] text-muted-foreground"
          >
            <Badge variant="outline" class="h-5 px-1.5"
              >{{ t("mqUi.stream") }}: {{ activeStream || t("mqUi.live") }}</Badge
            >
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.subject") }}: {{ subject }}</Badge>
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
          </div>
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <Select v-model="selectedStream">
              <SelectTrigger class="h-7 w-44"><SelectValue :placeholder="t('mqUi.stream')" /></SelectTrigger>
              <SelectContent>
                <SelectItem :value="LIVE_STREAM_VALUE">{{ t("mqUi.live") }}</SelectItem>
                <SelectItem v-for="stream in streams" :key="stream.name" :value="stream.name">{{
                  stream.name
                }}</SelectItem>
              </SelectContent>
            </Select>
            <Input v-model="subject" class="h-7 min-w-0 flex-1" :placeholder="t('mqUi.subject')" />
            <Input v-model="limit" class="h-7 w-20" :placeholder="t('mqUi.limit')" />
            <Input v-model="timeoutMs" class="h-7 w-24" :placeholder="t('mqUi.timeout')" />
            <Input
              v-model="messageAutoRefresh.intervalMs.value"
              class="h-7 w-28"
              :placeholder="t('mqUi.refreshIntervalMs')"
            />
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5"
              :disabled="loadingMessages"
              @click="refreshMessages"
            >
              <Loader2 v-if="loadingMessages" class="h-3.5 w-3.5 animate-spin" />
              <RefreshCw v-else class="h-3.5 w-3.5" />
              {{ t("mqUi.messages") }}
            </Button>
            <Button
              size="sm"
              class="h-7 gap-1.5"
              :variant="messageAutoRefresh.enabled.value ? 'destructive' : 'default'"
              @click="messageAutoRefresh.toggle"
            >
              <Pause v-if="messageAutoRefresh.enabled.value" class="h-3.5 w-3.5" />
              <Play v-else class="h-3.5 w-3.5" />
              {{ messageAutoRefresh.enabled.value ? t("mqUi.stopAutoRefresh") : t("mqUi.startAutoRefresh") }}
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="!activeStream"
              @click="purgeOpen = true"
            >
              <ArchiveX class="h-3.5 w-3.5" />
              {{ t("mqUi.purge") }}
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="!activeStream"
              @click="deleteOpen = true"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </Button>
          </div>
          <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onMsgResized">
            <Pane :size="msgSizes[0]" :min-size="25" class="min-h-0">
              <MqMessageList
                :title="t('mqUi.messageListTitle')"
                :messages="messageEntries"
                :active-id="selectedMessageId"
                :loading="loadingMessages"
                @select="selectMessage"
              />
            </Pane>
            <Pane :size="msgSizes[1]" :min-size="22" class="min-h-0">
              <MqMessageInspector
                class="h-full min-h-0 border-l"
                :message="selectedMessage"
                :title="t('mqUi.messageDetailTitle')"
              />
            </Pane>
          </Splitpanes>
          <div class="shrink-0 border-t p-3">
            <div class="mb-2 text-xs font-medium text-muted-foreground">{{ t("mqUi.publishPanelTitle") }}</div>
            <div class="grid grid-cols-[minmax(160px,1fr)_minmax(180px,1fr)_auto] gap-2">
              <Input v-model="publishSubject" class="h-8" :placeholder="t('mqUi.subject')" />
              <Input v-model="headersJson" class="h-8" :placeholder="t('mqUi.headersJsonArray')" />
              <label class="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
                <input v-model="jetstreamAck" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
                {{ t("mqUi.jetstreamAck") }}
              </label>
            </div>
            <div class="mt-2 flex gap-2">
              <textarea
                v-model="payload"
                class="min-h-20 flex-1 resize-y rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                :placeholder="t('mqUi.payload')"
              />
              <Button
                class="h-9 gap-1.5 self-start"
                :disabled="publishing || !publishSubject.trim() || !payload"
                @click="publishMessage"
              >
                <Loader2 v-if="publishing" class="h-4 w-4 animate-spin" />
                <Send v-else class="h-4 w-4" />
                {{ t("mqUi.send") }}
              </Button>
            </div>
          </div>
        </div>
      </Pane>
    </Splitpanes>

    <Dialog v-model:open="createOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} NATS {{ t("mqUi.stream") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newStreamName" :placeholder="t('mqUi.stream')" />
          <Input v-model="newSubjects" :placeholder="t('mqUi.subjectsCommaSeparated')" />
          <div class="grid grid-cols-3 gap-2">
            <Select v-model="newStorage">
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="file">file</SelectItem>
                <SelectItem value="memory">memory</SelectItem>
              </SelectContent>
            </Select>
            <Select v-model="newRetention">
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="limits">limits</SelectItem>
                <SelectItem value="interest">interest</SelectItem>
                <SelectItem value="work_queue">work queue</SelectItem>
              </SelectContent>
            </Select>
            <Input v-model="newReplicas" :placeholder="t('mqUi.replication')" />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creating || !newStreamName.trim() || !newSubjects.trim()" @click="createStream">
            <Loader2 v-if="creating" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <DangerConfirmDialog
      v-model:open="deleteOpen"
      :title="`${t('mqUi.delete')} NATS ${t('mqUi.stream')}`"
      :details="activeStream"
      :confirm-label="deleting ? `${t('mqUi.delete')}...` : t('mqUi.delete')"
      @confirm="deleteStream"
    />
    <DangerConfirmDialog
      v-model:open="purgeOpen"
      :title="`${t('mqUi.purge')} NATS ${t('mqUi.stream')}`"
      :details="activeStream"
      :confirm-label="purging ? `${t('mqUi.purge')}...` : t('mqUi.purge')"
      @confirm="purgeStream"
    />
    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
  </div>
</template>

<style scoped>
.dbx-workspace-splitpanes :deep(.splitpanes__splitter) {
  background: var(--border);
}
.dbx-workspace-splitpanes :deep(.splitpanes__splitter:hover),
.dbx-workspace-splitpanes :deep(.splitpanes__splitter:active) {
  background: var(--primary) !important;
}
.dbx-workspace-splitpanes :deep(.splitpanes--vertical > .splitpanes__splitter) {
  width: 5px !important;
  border-left: 0;
  cursor: col-resize;
}
</style>
