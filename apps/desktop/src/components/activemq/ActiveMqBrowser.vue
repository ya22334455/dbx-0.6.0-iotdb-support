<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ArchiveX, Loader2, Pause, Play, Plus, RefreshCw, Send, Square, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import MqResourceList from "@/components/mq/MqResourceList.vue";
import MqMessageList from "@/components/mq/MqMessageList.vue";
import MqMessageInspector from "@/components/mq/MqMessageInspector.vue";
import * as api from "@/lib/api";
import type { ActiveMqDestinationInfo, ActiveMqMessage } from "@/lib/api";
import type { MqResourceListItem } from "@/components/mq/mqResourceList";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import { useToast } from "@/composables/useToast";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useAutoRefresh } from "@/composables/useAutoRefresh";
import { useBatchJob } from "@/composables/useBatchJob";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
  destinationType: "queue" | "topic";
  destinationName: string;
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const {
  sizes: amqMainSizes,
  onResized: onAmqMainResized,
  reset: resetAmqMainSizes,
} = useSplitPaneSizes("dbx-split:amq-main", [34, 66]);
const { sizes: amqDestSizes, onResized: onAmqDestResized } = useSplitPaneSizes("dbx-split:amq-dest", [50, 50]);
const { sizes: amqMsgSizes, onResized: onAmqMsgResized } = useSplitPaneSizes("dbx-split:amq-msg", [55, 45]);

const queues = ref<ActiveMqDestinationInfo[]>([]);
const topics = ref<ActiveMqDestinationInfo[]>([]);
const messages = ref<ActiveMqMessage[]>([]);
const loadingDestinations = ref(false);
const loadingMessages = ref(false);
const publishing = ref(false);
const creating = ref(false);
const deleting = ref(false);
const purging = ref(false);
const error = ref("");
const selectedType = ref<"queue" | "topic">(props.destinationType);
const selectedDestination = ref(props.destinationName);
const browseLimit = ref("50");
const receiveTimeoutMs = ref("3000");
const publishPayload = ref("");
const createOpen = ref(false);
const deleteOpen = ref(false);
const purgeOpen = ref(false);
const moveOpen = ref(false);
const moveTargetQueue = ref("");
const moveCountInput = ref("20");
const movePreview = ref<ActiveMqMessage[]>([]);
const moveLoading = ref(false);
const movePublishing = ref(false);
const moveError = ref("");
const {
  running: moveJobRunning,
  cancelled: moveCancelled,
  done: moveDone,
  total: moveTotal,
  begin: beginMoveJob,
  tick: tickMoveJob,
  stop: stopMoveJob,
  finish: finishMoveJob,
} = useBatchJob();
const newDestinationType = ref<"queue" | "topic">("queue");
const newDestinationName = ref("");
const LIVE_BUFFER_LIMIT = 1000;
const messageAutoRefresh = useAutoRefresh(
  async () => {
    await Promise.all([refreshDestinations(), refreshMessages({ append: selectedType.value === "topic" })]);
  },
  {
    defaultIntervalMs: 5000,
    minMs: 3000,
    canRun: () => canRefreshMessages.value,
    onBlocked: () => {
      error.value = t("activemqBrowser.selectDestinationError");
    },
  },
);

const activeDestinations = computed(() => (selectedType.value === "queue" ? queues.value : topics.value));
const canBrowseMessages = computed(() => selectedType.value === "queue" && !!selectedDestination.value.trim());
const canRefreshMessages = computed(() => !!selectedDestination.value.trim());
const messageEmptyText = computed(() =>
  selectedType.value === "topic" ? t("activemqBrowser.noLiveMessages") : t("mqUi.emptyMessages"),
);
const messageActionLabel = computed(() =>
  selectedType.value === "topic" ? t("activemqBrowser.receiveLive") : t("mqUi.browse"),
);

const queueItems = computed<MqResourceListItem[]>(() =>
  [...queues.value].sort((left, right) => right.queue_size - left.queue_size).map(destinationItem),
);
const topicItems = computed<MqResourceListItem[]>(() => topics.value.map(destinationItem));

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `activemq:${message.message_id}:${index}`,
    title: message.message_id || `${t("mqUi.message")} ${index + 1}`,
    subtitle: message.destination,
    payload: message.payload,
    meta: [
      { label: t("mqUi.messageId"), value: message.message_id, monospace: true },
      { label: t("mqUi.destination"), value: message.destination, monospace: true },
      { label: t("mqUi.type"), value: selectedType.value },
    ],
    properties: message.properties,
    raw: message,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);

function useMessageInPublisher(entry: MqMessageEntry) {
  const message = entry.raw as ActiveMqMessage;
  publishPayload.value = message.payload;
}

function parseLimit(value: string): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return 50;
  return Math.max(1, Math.min(Math.trunc(parsed), 500));
}

function parseNumber(value: string, fallback: number, min: number, max: number): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return fallback;
  return Math.max(min, Math.min(Math.trunc(parsed), max));
}

function destinationsChanged() {
  window.dispatchEvent(
    new CustomEvent("dbx-activemq-destinations-changed", { detail: { connectionId: props.connectionId } }),
  );
}

function destinationItem(item: ActiveMqDestinationInfo): MqResourceListItem {
  return {
    key: item.name,
    label: item.name,
    description: item.destination_type,
    meta: [
      t("mqUi.sizeWithCount", { count: item.queue_size }),
      t("mqUi.consumersWithCount", { count: item.consumer_count }),
      t("mqUi.enqueueWithCount", { count: item.enqueue_count }),
      t("mqUi.dequeueWithCount", { count: item.dequeue_count }),
    ],
  };
}

async function refreshDestinations() {
  loadingDestinations.value = true;
  error.value = "";
  try {
    const [queueList, topicList] = await Promise.all([
      api.activemqListDestinations(props.connectionId, "queue"),
      api.activemqListDestinations(props.connectionId, "topic"),
    ]);
    queues.value = queueList;
    topics.value = topicList;
    if (!selectedDestination.value) {
      selectedDestination.value = activeDestinations.value[0]?.name ?? "";
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingDestinations.value = false;
  }
}

async function browseMessages() {
  const destination = selectedDestination.value.trim();
  if (!canBrowseMessages.value) {
    messages.value = [];
    error.value = t("activemqBrowser.selectDestinationError");
    return;
  }
  loadingMessages.value = true;
  error.value = "";
  try {
    messages.value = await api.activemqBrowseMessages(
      props.connectionId,
      selectedType.value,
      destination,
      parseLimit(browseLimit.value),
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function receiveLiveMessages(options?: { append?: boolean }) {
  const destination = selectedDestination.value.trim();
  if (!destination) {
    error.value = t("activemqBrowser.selectDestinationError");
    return;
  }
  loadingMessages.value = true;
  error.value = "";
  try {
    const nextMessages = await api.activemqSubscribePreview(props.connectionId, {
      destination_type: selectedType.value,
      destination,
      limit: parseLimit(browseLimit.value),
      timeout_ms: parseNumber(receiveTimeoutMs.value, 3000, 100, 60000),
    });
    messages.value = options?.append ? [...nextMessages, ...messages.value].slice(0, LIVE_BUFFER_LIMIT) : nextMessages;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function refreshMessages(options?: { append?: boolean }) {
  if (selectedType.value === "queue") {
    await browseMessages();
  } else {
    await receiveLiveMessages(options);
  }
}

async function selectDestination(type: "queue" | "topic", item: MqResourceListItem) {
  selectedType.value = type;
  selectedDestination.value = item.key;
  messages.value = [];
  await refreshMessages();
}

async function publishMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "ActiveMQ 消息发布",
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
    await api.activemqPublishMessage(props.connectionId, {
      destination_type: selectedType.value,
      destination: selectedDestination.value.trim(),
      payload: publishPayload.value,
    });
    toast(t("activemqBrowser.messageSent", { name: selectedDestination.value.trim() }));
    publishPayload.value = "";
    await Promise.all([refreshDestinations(), canRefreshMessages.value ? refreshMessages() : Promise.resolve()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    publishing.value = false;
  }
}

async function createDestination() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "ActiveMQ 创建目标",
      onUnlocked: () => {
        void createDestination();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creating.value = true;
  error.value = "";
  try {
    await api.activemqCreateDestination(props.connectionId, {
      destination_type: newDestinationType.value,
      destination: newDestinationName.value.trim(),
    });
    selectedType.value = newDestinationType.value;
    selectedDestination.value = newDestinationName.value.trim();
    createOpen.value = false;
    toast(t("activemqBrowser.destinationCreated", { type: selectedType.value, name: selectedDestination.value }));
    destinationsChanged();
    await refreshDestinations();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creating.value = false;
  }
}

async function deleteDestination() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "ActiveMQ 删除目标",
      onUnlocked: () => {
        void deleteDestination();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  deleting.value = true;
  error.value = "";
  try {
    await api.activemqDeleteDestination(props.connectionId, selectedType.value, selectedDestination.value.trim());
    toast(
      t("activemqBrowser.destinationDeleted", { type: selectedType.value, name: selectedDestination.value.trim() }),
    );
    selectedDestination.value = "";
    deleteOpen.value = false;
    destinationsChanged();
    await refreshDestinations();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deleting.value = false;
  }
}

async function purgeQueue() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "ActiveMQ 清空队列",
      onUnlocked: () => {
        void purgeQueue();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  purging.value = true;
  error.value = "";
  try {
    await api.activemqPurgeQueue(props.connectionId, selectedDestination.value.trim());
    toast(t("activemqBrowser.queuePurged", { name: selectedDestination.value.trim() }));
    purgeOpen.value = false;
    await Promise.all([refreshDestinations(), browseMessages()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    purging.value = false;
  }
}

async function openMoveDialog() {
  if (selectedType.value !== "queue" || !selectedDestination.value.trim()) {
    error.value = "请先选择 Queue";
    return;
  }
  moveTargetQueue.value = "";
  moveCountInput.value = "20";
  movePreview.value = [];
  moveError.value = "";
  moveOpen.value = true;
}

async function previewMoveMessages() {
  const source = selectedDestination.value.trim();
  if (!source) {
    moveError.value = "源队列不能为空";
    return;
  }
  const count = Math.max(1, Math.min(200, Math.trunc(Number(moveCountInput.value) || 20)));
  moveCountInput.value = String(count);
  moveLoading.value = true;
  moveError.value = "";
  try {
    // browse 为只读浏览，不会 ack/删除源消息
    movePreview.value = await api.activemqBrowseMessages(props.connectionId, "queue", source, count);
  } catch (err) {
    movePreview.value = [];
    moveError.value = err instanceof Error ? err.message : String(err);
  } finally {
    moveLoading.value = false;
  }
}

async function executeMoveMessages() {
  const source = selectedDestination.value.trim();
  const target = moveTargetQueue.value.trim();
  if (!source || selectedType.value !== "queue") {
    moveError.value = "源必须是 Queue";
    return;
  }
  if (!target) {
    moveError.value = "目标队列不能为空";
    return;
  }
  if (source === target) {
    moveError.value = "源队列与目标队列不能相同";
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "ActiveMQ message move",
      onUnlocked: () => {
        void executeMoveMessages();
      },
    })
  ) {
    return;
  }
  const count = Math.max(1, Math.min(200, Math.trunc(Number(moveCountInput.value) || 20)));
  if (!window.confirm(`确认将 Queue ${source} 的最多 ${count} 条消息复制发布到 ${target}？\n默认不删除源消息。`))
    return;
  movePublishing.value = true;
  moveError.value = "";
  try {
    const messages = await api.activemqBrowseMessages(props.connectionId, "queue", source, count);
    beginMoveJob(t("jobProgress.moveMessages"), messages.length);
    let sent = 0;
    for (const message of messages) {
      if (moveCancelled.value) break;
      await api.activemqPublishMessage(props.connectionId, {
        destination_type: "queue",
        destination: target,
        payload: message.payload,
      });
      sent += 1;
      tickMoveJob(sent);
    }
    finishMoveJob(moveCancelled.value ? "Cancelled" : "Done");
    if (sent > 0) toast(`已搬运 ${sent} 条消息到 ${target}`, 3000);
    if (!moveCancelled.value) moveOpen.value = false;
    await Promise.all([refreshDestinations(), refreshMessages()]);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    moveError.value = message;
    finishMoveJob("Error", message);
  } finally {
    movePublishing.value = false;
  }
}

onMounted(async () => {
  selectedType.value = props.destinationType;
  selectedDestination.value = props.destinationName;
  await refreshDestinations();
  if (canRefreshMessages.value) await refreshMessages();
});

watch(
  () => [props.destinationType, props.destinationName] as const,
  async ([type, name]) => {
    messages.value = [];
    selectedType.value = type;
    selectedDestination.value = name;
    await refreshDestinations();
    if (canRefreshMessages.value) await refreshMessages();
  },
);

watch(selectedType, () => {
  if (!activeDestinations.value.some((item) => item.name === selectedDestination.value)) {
    selectedDestination.value = activeDestinations.value[0]?.name ?? "";
  }
  messages.value = [];
});

watch([selectedType, selectedDestination, browseLimit, receiveTimeoutMs], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b flex items-center gap-2 px-3">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ selectedDestination || "ActiveMQ" }}</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{
          t("activemqBrowser.queuesCount", { count: queues.length })
        }}</Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{
          t("activemqBrowser.topicsCount", { count: topics.length })
        }}</Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ messageAutoRefresh.enabled.value ? t("mqUi.autoRefreshOn") : t("mqUi.autoRefreshOff") }}
        </Badge>
      </div>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="loadingDestinations"
        @click="refreshDestinations"
      >
        <Loader2 v-if="loadingDestinations" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.refresh") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.destination") }}
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onAmqMainResized">
      <Pane :size="amqMainSizes[0]" :min-size="18" class="min-h-0">
        <div class="h-full min-h-0 border-r flex flex-col">
          <div class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs font-medium">
            <span>{{ t("mqUi.overviewPanelTitle") }}</span>
            <button
              type="button"
              class="text-[11px] font-normal text-muted-foreground hover:text-foreground"
              title="重置分栏"
              @click="resetAmqMainSizes"
            >
              重置
            </button>
          </div>
          <Splitpanes horizontal class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onAmqDestResized">
            <Pane :size="amqDestSizes[0]" :min-size="20" class="min-h-0">
              <div class="h-full min-h-0 flex flex-col overflow-hidden">
                <MqResourceList
                  :title="t('mqUi.queue')"
                  :items="queueItems"
                  :active-key="selectedType === 'queue' ? selectedDestination : ''"
                  :loading="loadingDestinations"
                  @select="(item) => selectDestination('queue', item)"
                />
              </div>
            </Pane>
            <Pane :size="amqDestSizes[1]" :min-size="20" class="min-h-0">
              <div class="h-full min-h-0 flex flex-col overflow-hidden">
                <MqResourceList
                  :title="t('mqUi.topic')"
                  :items="topicItems"
                  :active-key="selectedType === 'topic' ? selectedDestination : ''"
                  :loading="loadingDestinations"
                  @select="(item) => selectDestination('topic', item)"
                />
              </div>
            </Pane>
          </Splitpanes>
        </div>
      </Pane>
      <Pane :size="amqMainSizes[1]" :min-size="35" class="min-h-0">
        <div class="h-full min-h-0 flex flex-col">
          <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">
            {{ t("mqUi.browsePanelTitle") }}
          </div>
          <div
            class="shrink-0 border-b px-3 py-2 flex flex-wrap items-center gap-2 bg-muted/20 text-[11px] text-muted-foreground"
          >
            <Badge variant="outline" class="h-5 px-1.5"
              >{{ t("activemqBrowser.selectedDestination") }}: {{ selectedDestination || t("mqUi.none") }}</Badge
            >
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
            <span v-if="selectedType === 'topic'" class="text-xs text-muted-foreground">
              {{ t("activemqBrowser.topicRealtimeHint") }}
            </span>
          </div>
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <Select v-model="selectedType">
              <SelectTrigger class="h-7 w-28">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="queue">{{ t("mqUi.queue") }}</SelectItem>
                <SelectItem value="topic">{{ t("mqUi.topic") }}</SelectItem>
              </SelectContent>
            </Select>
            <Select v-model="selectedDestination">
              <SelectTrigger class="h-7 min-w-48">
                <SelectValue :placeholder="t('mqUi.destination')" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem v-for="item in activeDestinations" :key="item.name" :value="item.name">
                  {{ item.name }}
                </SelectItem>
              </SelectContent>
            </Select>
            <Input v-model="browseLimit" class="h-7 w-20" :placeholder="t('mqUi.limit')" />
            <Input
              v-if="selectedType === 'topic'"
              v-model="receiveTimeoutMs"
              class="h-7 w-24"
              :placeholder="t('mqUi.timeout')"
            />
            <Input
              v-model="messageAutoRefresh.intervalMs.value"
              class="h-7 w-28"
              :placeholder="t('mqUi.refreshIntervalMs')"
            />
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5"
              :disabled="loadingMessages || !canRefreshMessages"
              @click="refreshMessages()"
            >
              <Loader2 v-if="loadingMessages" class="h-3.5 w-3.5 animate-spin" />
              <RefreshCw v-else class="h-3.5 w-3.5" />
              {{ messageActionLabel }}
            </Button>
            <Button
              size="sm"
              class="h-7 gap-1.5"
              :variant="messageAutoRefresh.enabled.value ? 'destructive' : 'default'"
              :disabled="!canRefreshMessages"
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
              :disabled="selectedType !== 'queue' || !selectedDestination"
              @click="purgeOpen = true"
            >
              <ArchiveX class="h-3.5 w-3.5" />
              {{ t("mqUi.purge") }}
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5"
              :disabled="selectedType !== 'queue' || !selectedDestination"
              @click="openMoveDialog"
            >
              消息搬运
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="!selectedDestination"
              @click="deleteOpen = true"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </Button>
          </div>
          <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onAmqMsgResized">
            <Pane :size="amqMsgSizes[0]" :min-size="25" class="min-h-0">
              <MqMessageList
                :title="t('mqUi.messageListTitle')"
                :messages="messageEntries"
                :active-id="selectedMessageId"
                :loading="loadingMessages"
                :empty-text="messageEmptyText"
                @select="selectMessage"
              />
            </Pane>
            <Pane :size="amqMsgSizes[1]" :min-size="22" class="min-h-0">
              <MqMessageInspector
                class="h-full min-h-0 border-l"
                :message="selectedMessage"
                :title="t('mqUi.messageDetailTitle')"
                show-publisher-action
                @use-in-publisher="useMessageInPublisher"
              />
            </Pane>
          </Splitpanes>
          <div class="shrink-0 border-t p-3">
            <div class="mb-2 text-xs font-medium text-muted-foreground">{{ t("mqUi.publishPanelTitle") }}</div>
            <div class="mt-2 flex gap-2">
              <textarea
                v-model="publishPayload"
                class="min-h-20 flex-1 resize-y rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                :placeholder="t('mqUi.payload')"
              />
              <Button
                class="h-9 gap-1.5 self-start"
                :disabled="publishing || !selectedDestination || !publishPayload"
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
          <DialogTitle>{{ t("mqUi.create") }} ActiveMQ {{ t("mqUi.destination") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Select v-model="newDestinationType">
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="queue">{{ t("mqUi.queue") }}</SelectItem>
              <SelectItem value="topic">{{ t("mqUi.topic") }}</SelectItem>
            </SelectContent>
          </Select>
          <Input v-model="newDestinationName" :placeholder="t('mqUi.destinationName')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creating || !newDestinationName.trim()" @click="createDestination">
            <Loader2 v-if="creating" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <DangerConfirmDialog
      v-model:open="deleteOpen"
      :title="`${t('mqUi.delete')} ActiveMQ ${t('mqUi.destination')}`"
      :details="`${selectedType}:${selectedDestination}`"
      :confirm-label="deleting ? `${t('mqUi.delete')}...` : t('mqUi.delete')"
      @confirm="deleteDestination"
    />

    <DangerConfirmDialog
      v-model:open="purgeOpen"
      :title="`${t('mqUi.purge')} ActiveMQ ${t('mqUi.queue')}`"
      :details="selectedDestination"
      :confirm-label="purging ? `${t('mqUi.purge')}...` : t('mqUi.purge')"
      @confirm="purgeQueue"
    />

    <Dialog v-model:open="moveOpen">
      <DialogContent class="sm:max-w-[640px]">
        <DialogHeader><DialogTitle>ActiveMQ 消息搬运</DialogTitle></DialogHeader>
        <div class="space-y-3 text-sm">
          <div class="text-xs text-muted-foreground">
            源队列: {{ selectedDestination || "-" }}（browse 只读，默认不删源消息）
          </div>
          <div class="grid grid-cols-[1fr_120px] gap-2">
            <Input v-model="moveTargetQueue" class="h-8" placeholder="目标 Queue" />
            <Input v-model="moveCountInput" class="h-8" placeholder="数量" />
          </div>
          <div class="flex gap-2">
            <Button size="sm" class="h-7" variant="outline" :disabled="moveLoading" @click="previewMoveMessages">
              <Loader2 v-if="moveLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
              预览源消息
            </Button>
            <Button size="sm" class="h-7" :disabled="movePublishing || moveLoading" @click="executeMoveMessages">
              <Loader2 v-if="movePublishing" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
              确认搬运
            </Button>
            <Button
              v-if="moveJobRunning"
              size="sm"
              variant="outline"
              class="h-7"
              @click="stopMoveJob"
            >
              <Square class="mr-1.5 h-3.5 w-3.5" />
              {{ t("jobProgress.stop") }}
            </Button>
          </div>
          <JobProgressPanel
            v-if="moveJobRunning"
            compact
            :rows-done="moveDone"
            :total-rows="moveTotal"
            status="Running"
            :running-label="t('jobProgress.moveMessages')"
          />
          <div v-if="moveError" class="text-xs text-destructive">{{ moveError }}</div>
          <div class="max-h-56 overflow-auto rounded border">
            <div v-if="movePreview.length === 0" class="p-4 text-center text-xs text-muted-foreground">暂无预览</div>
            <div v-for="(msg, index) in movePreview" :key="index" class="border-b px-2 py-1 font-mono text-[11px]">
              <div class="text-muted-foreground">{{ msg.message_id || "-" }}</div>
              <div class="truncate">{{ msg.payload }}</div>
            </div>
          </div>
        </div>
      </DialogContent>
    </Dialog>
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
.dbx-workspace-splitpanes :deep(.splitpanes--horizontal > .splitpanes__splitter) {
  height: 5px !important;
  border-top: 0;
  cursor: row-resize;
}
</style>
