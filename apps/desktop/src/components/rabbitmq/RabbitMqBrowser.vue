<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ArchiveX, Link, Loader2, Pause, Play, Plus, RefreshCw, Send, Square, Trash2 } from "@lucide/vue";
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
import type { MqResourceListItem } from "@/components/mq/mqResourceList";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import * as api from "@/lib/api";
import type { RabbitMqExchangeInfo, RabbitMqMessage, RabbitMqQueueInfo } from "@/lib/api";
import { useToast } from "@/composables/useToast";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useAutoRefresh } from "@/composables/useAutoRefresh";
import { useBatchJob } from "@/composables/useBatchJob";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
  resourceType: "queue" | "exchange";
  resourceName: string;
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const {
  sizes: mainSizes,
  onResized: onMainResized,
  reset: resetMainSizes,
} = useSplitPaneSizes("dbx-split:rabbit-main", [36, 64]);
const { sizes: msgSizes, onResized: onMsgResized } = useSplitPaneSizes("dbx-split:rabbit-msg", [55, 45]);

const queues = ref<RabbitMqQueueInfo[]>([]);
const exchanges = ref<RabbitMqExchangeInfo[]>([]);
const messages = ref<RabbitMqMessage[]>([]);
const loadingResources = ref(false);
const loadingMessages = ref(false);
const publishing = ref(false);
const creatingQueue = ref(false);
const creatingExchange = ref(false);
const bindingQueue = ref(false);
const deleting = ref(false);
const purging = ref(false);
const error = ref("");
const selectedQueue = ref("");
const selectedExchange = ref("");
const messageCountInput = ref("50");
const requeue = ref(true);
const publishExchange = ref("");
const publishRoutingKey = ref("");
const publishPayload = ref("");
const publishContentType = ref("text/plain");
const publishHeaders = ref("");
const createQueueOpen = ref(false);
const createExchangeOpen = ref(false);
const bindQueueOpen = ref(false);
const deleteOpen = ref(false);
const purgeOpen = ref(false);
const moveOpen = ref(false);
const moveTargetQueue = ref("");
const moveCountInput = ref("20");
const moveAckSource = ref(false);
const movePreview = ref<RabbitMqMessage[]>([]);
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
const newQueueName = ref("");
const newQueueDurable = ref(true);
const newQueueAutoDelete = ref(false);
const newExchangeName = ref("");
const newExchangeType = ref("direct");
const newExchangeDurable = ref(true);
const newExchangeAutoDelete = ref(false);
const bindQueueName = ref("");
const bindExchangeName = ref("");
const bindRoutingKey = ref("");

const activeQueue = computed(() => selectedQueue.value || (props.resourceType === "queue" ? props.resourceName : ""));
const activeExchange = computed(
  () => selectedExchange.value || (props.resourceType === "exchange" ? props.resourceName : ""),
);
const messageAutoRefresh = useAutoRefresh(refreshMessages, {
  defaultIntervalMs: 5000,
  minMs: 3000,
  canRun: () => !!activeQueue.value.trim(),
  onBlocked: () => {
    error.value = t("rabbitmqBrowser.selectQueueError");
  },
});

async function openMoveDialog() {
  if (!activeQueue.value.trim()) {
    error.value = t("rabbitmqBrowser.selectQueueError");
    return;
  }
  moveTargetQueue.value = "";
  moveCountInput.value = "20";
  moveAckSource.value = false;
  movePreview.value = [];
  moveError.value = "";
  moveOpen.value = true;
}

async function previewMoveMessages() {
  const source = activeQueue.value.trim();
  if (!source) {
    moveError.value = t("rabbitmqBrowser.selectQueueError");
    return;
  }
  const count = Math.max(1, Math.min(200, Math.trunc(Number(moveCountInput.value) || 20)));
  moveCountInput.value = String(count);
  moveLoading.value = true;
  moveError.value = "";
  try {
    // 预览默认 requeue=true，不确认源消息
    movePreview.value = await api.rabbitmqPeekMessages(props.connectionId, source, count, true);
  } catch (err) {
    movePreview.value = [];
    moveError.value = err instanceof Error ? err.message : String(err);
  } finally {
    moveLoading.value = false;
  }
}

async function executeMoveMessages() {
  const source = activeQueue.value.trim();
  const target = moveTargetQueue.value.trim();
  if (!source) {
    moveError.value = "源队列不能为空";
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
      actionLabel: "RabbitMQ message move",
      onUnlocked: () => {
        void executeMoveMessages();
      },
    })
  ) {
    return;
  }
  const count = Math.max(1, Math.min(200, Math.trunc(Number(moveCountInput.value) || 20)));
  const details = [
    `源队列: ${source}`,
    `目标队列: ${target}`,
    `数量: ${count}`,
    `源消息处理: ${moveAckSource.value ? "搬运后 ack 删除（不可恢复）" : "默认不确认，源消息保留"}`,
  ].join("\n");
  if (!window.confirm(`确认消息搬运？\n${details}`)) return;
  if (moveAckSource.value && !window.confirm("二次确认：将 ack 并删除源队列中被搬运的消息，是否继续？")) return;

  movePublishing.value = true;
  moveError.value = "";
  try {
    const messages = await api.rabbitmqPeekMessages(props.connectionId, source, count, !moveAckSource.value);
    beginMoveJob(t("jobProgress.moveMessages"), messages.length);
    let sent = 0;
    for (const message of messages) {
      if (moveCancelled.value) break;
      await api.rabbitmqPublishMessage(props.connectionId, {
        exchange: "",
        routing_key: target,
        payload: message.payload,
        content_type: null,
        headers: [],
      });
      sent += 1;
      tickMoveJob(sent);
    }
    finishMoveJob(moveCancelled.value ? "Cancelled" : "Done");
    if (sent > 0) toast(`已搬运 ${sent} 条消息到 ${target}`, 3000);
    if (!moveCancelled.value) moveOpen.value = false;
    await Promise.all([refreshResources(), refreshMessages()]);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    moveError.value = message;
    finishMoveJob("Error", message);
  } finally {
    movePublishing.value = false;
  }
}

const queueItems = computed<MqResourceListItem[]>(() =>
  queues.value.map((queue) => ({
    key: queue.name,
    label: queue.name,
    description: queue.vhost,
    meta: [
      t("mqUi.messagesWithCount", { count: queue.messages }),
      t("mqUi.consumersWithCount", { count: queue.consumers }),
      queue.durable ? t("mqUi.durable") : t("mqUi.transient"),
    ],
  })),
);

const exchangeItems = computed<MqResourceListItem[]>(() =>
  exchanges.value.map((exchange) => ({
    key: exchange.name,
    label: exchange.name || "amq.default",
    description: exchange.vhost,
    meta: [exchange.exchange_type, exchange.durable ? t("mqUi.durable") : t("mqUi.transient")],
  })),
);

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `rabbitmq:${activeQueue.value}:${message.exchange}:${message.routing_key}:${index}`,
    title: message.routing_key || activeQueue.value || t("mqUi.message"),
    subtitle: message.exchange || t("mqUi.exchange"),
    payload: message.payload,
    encoding: message.payload_encoding,
    meta: [
      { label: t("mqUi.queue"), value: activeQueue.value, monospace: true },
      { label: t("mqUi.exchange"), value: message.exchange, monospace: true },
      { label: t("mqUi.routingKey"), value: message.routing_key, monospace: true },
      { label: t("mqUi.redelivered"), value: message.redelivered },
    ],
    properties: message.properties,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);

function parseCount(value: string): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return 50;
  return Math.max(1, Math.min(Math.trunc(parsed), 500));
}

function parseHeaders() {
  const trimmed = publishHeaders.value.trim();
  if (!trimmed) return [];
  const parsed = JSON.parse(trimmed);
  if (!Array.isArray(parsed)) throw new Error(t("rabbitmqBrowser.headersArrayError"));
  return parsed.map((header) => ({
    key: String(header.key ?? ""),
    value: String(header.value ?? ""),
  }));
}

function resourceChanged() {
  window.dispatchEvent(
    new CustomEvent("dbx-rabbitmq-resources-changed", { detail: { connectionId: props.connectionId } }),
  );
}

async function refreshResources() {
  loadingResources.value = true;
  error.value = "";
  try {
    const [queueList, exchangeList] = await Promise.all([
      api.rabbitmqListQueues(props.connectionId),
      api.rabbitmqListExchanges(props.connectionId),
    ]);
    queues.value = queueList;
    exchanges.value = exchangeList;
    if (!selectedQueue.value && props.resourceType === "queue") selectedQueue.value = props.resourceName;
    if (!selectedExchange.value && props.resourceType === "exchange") selectedExchange.value = props.resourceName;
    if (!publishExchange.value) publishExchange.value = activeExchange.value;
    if (!publishRoutingKey.value && activeQueue.value) publishRoutingKey.value = activeQueue.value;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingResources.value = false;
  }
}

async function refreshMessages() {
  const queue = activeQueue.value.trim();
  if (!queue) {
    error.value = t("rabbitmqBrowser.selectQueueError");
    return;
  }
  loadingMessages.value = true;
  error.value = "";
  try {
    messages.value = await api.rabbitmqPeekMessages(
      props.connectionId,
      queue,
      parseCount(messageCountInput.value),
      requeue.value,
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function selectQueue(item: MqResourceListItem) {
  selectedQueue.value = item.key;
  publishRoutingKey.value = item.key;
  messages.value = [];
  await refreshMessages();
}

function selectExchange(item: MqResourceListItem) {
  selectedExchange.value = item.key;
  publishExchange.value = item.key;
}

async function publishMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 消息发布",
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
    await api.rabbitmqPublishMessage(props.connectionId, {
      exchange: publishExchange.value,
      routing_key: publishRoutingKey.value,
      payload: publishPayload.value,
      content_type: publishContentType.value.trim() || null,
      headers: parseHeaders(),
    });
    toast(t("rabbitmqBrowser.messagePublished"));
    publishPayload.value = "";
    await Promise.all([refreshResources(), activeQueue.value ? refreshMessages() : Promise.resolve()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    publishing.value = false;
  }
}

async function createQueue() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 创建队列",
      onUnlocked: () => {
        void createQueue();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creatingQueue.value = true;
  error.value = "";
  try {
    await api.rabbitmqCreateQueue(props.connectionId, {
      queue: newQueueName.value.trim(),
      durable: newQueueDurable.value,
      auto_delete: newQueueAutoDelete.value,
    });
    selectedQueue.value = newQueueName.value.trim();
    createQueueOpen.value = false;
    toast(t("rabbitmqBrowser.queueCreated", { name: selectedQueue.value }));
    resourceChanged();
    await refreshResources();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creatingQueue.value = false;
  }
}

async function createExchange() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 创建交换机",
      onUnlocked: () => {
        void createExchange();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creatingExchange.value = true;
  error.value = "";
  try {
    await api.rabbitmqCreateExchange(props.connectionId, {
      exchange: newExchangeName.value.trim(),
      exchange_type: newExchangeType.value,
      durable: newExchangeDurable.value,
      auto_delete: newExchangeAutoDelete.value,
    });
    selectedExchange.value = newExchangeName.value.trim();
    publishExchange.value = selectedExchange.value;
    createExchangeOpen.value = false;
    toast(t("rabbitmqBrowser.exchangeCreated", { name: selectedExchange.value }));
    resourceChanged();
    await refreshResources();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creatingExchange.value = false;
  }
}

async function bindQueue() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 绑定",
      onUnlocked: () => {
        void bindQueue();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  bindingQueue.value = true;
  error.value = "";
  try {
    await api.rabbitmqBindQueue(
      props.connectionId,
      bindQueueName.value.trim(),
      bindExchangeName.value.trim(),
      bindRoutingKey.value,
    );
    bindQueueOpen.value = false;
    toast(t("rabbitmqBrowser.bindingCreated"));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    bindingQueue.value = false;
  }
}

async function deleteResource() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 删除资源",
      onUnlocked: () => {
        void deleteResource();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  deleting.value = true;
  error.value = "";
  try {
    if (props.resourceType === "queue") {
      await api.rabbitmqDeleteQueue(props.connectionId, activeQueue.value);
      toast(t("rabbitmqBrowser.queueDeleted", { name: activeQueue.value }));
      selectedQueue.value = "";
    } else {
      await api.rabbitmqDeleteExchange(props.connectionId, activeExchange.value);
      toast(t("rabbitmqBrowser.exchangeDeleted", { name: activeExchange.value || "amq.default" }));
      selectedExchange.value = "";
    }
    deleteOpen.value = false;
    resourceChanged();
    await refreshResources();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deleting.value = false;
  }
}

async function purgeQueue() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RabbitMQ 清空队列",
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
    const count = await api.rabbitmqPurgeQueue(props.connectionId, activeQueue.value);
    toast(t("rabbitmqBrowser.queuePurged", { count }));
    purgeOpen.value = false;
    await Promise.all([refreshResources(), refreshMessages()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    purging.value = false;
  }
}

onMounted(async () => {
  selectedQueue.value = props.resourceType === "queue" ? props.resourceName : "";
  selectedExchange.value = props.resourceType === "exchange" ? props.resourceName : "";
  await refreshResources();
  if (activeQueue.value) await refreshMessages();
});

watch(
  () => [props.resourceType, props.resourceName] as const,
  async ([resourceType, resourceName]) => {
    messages.value = [];
    selectedQueue.value = resourceType === "queue" ? resourceName : "";
    selectedExchange.value = resourceType === "exchange" ? resourceName : "";
    publishExchange.value = activeExchange.value;
    publishRoutingKey.value = activeQueue.value;
    await refreshResources();
    if (activeQueue.value) await refreshMessages();
  },
);

watch([activeQueue, messageCountInput, requeue], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b flex items-center gap-2 px-3">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ resourceName || "RabbitMQ" }}</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ t("rabbitmqBrowser.queuesCount", { count: queues.length }) }}
        </Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ t("rabbitmqBrowser.exchangesCount", { count: exchanges.length }) }}
        </Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ messageAutoRefresh.enabled.value ? t("mqUi.autoRefreshOn") : t("mqUi.autoRefreshOff") }}
        </Badge>
      </div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingResources" @click="refreshResources">
        <Loader2 v-if="loadingResources" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.refresh") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createQueueOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.queue") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createExchangeOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.exchange") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="bindQueueOpen = true">
        <Link class="h-3.5 w-3.5" />
        {{ t("mqUi.bind") }}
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
          <div class="grid min-h-0 flex-1 grid-rows-2">
            <div class="flex min-h-0 flex-col border-b">
              <MqResourceList
                :title="t('mqUi.queue')"
                :items="queueItems"
                :active-key="activeQueue"
                :loading="loadingResources"
                :empty-text="t('mqUi.none')"
                @select="selectQueue"
              />
            </div>
            <div class="flex min-h-0 flex-col">
              <MqResourceList
                :title="t('mqUi.exchange')"
                :items="exchangeItems"
                :active-key="activeExchange"
                :loading="loadingResources"
                :empty-text="t('mqUi.none')"
                @select="selectExchange"
              />
            </div>
          </div>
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
              >{{ t("rabbitmqBrowser.selectedQueue") }}: {{ activeQueue || t("mqUi.none") }}</Badge
            >
            <Badge variant="outline" class="h-5 px-1.5"
              >{{ t("rabbitmqBrowser.selectedExchange") }}: {{ activeExchange || t("mqUi.none") }}</Badge
            >
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
          </div>
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <Select v-model="selectedQueue">
              <SelectTrigger class="h-7 w-48">
                <SelectValue :placeholder="t('mqUi.queue')" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem v-for="queue in queues" :key="queue.name" :value="queue.name">
                  {{ queue.name }}
                </SelectItem>
              </SelectContent>
            </Select>
            <Input v-model="messageCountInput" class="h-7 w-20" :placeholder="t('mqUi.count')" />
            <Input
              v-model="messageAutoRefresh.intervalMs.value"
              class="h-7 w-28"
              :placeholder="t('mqUi.refreshIntervalMs')"
            />
            <label class="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
              <input v-model="requeue" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
              {{ t("mqUi.requeue") }}
            </label>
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
              :disabled="!activeQueue"
              @click="purgeOpen = true"
            >
              <ArchiveX class="h-3.5 w-3.5" />
              {{ t("mqUi.purge") }}
            </Button>
            <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="!activeQueue" @click="openMoveDialog">
              消息搬运
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="!activeQueue && !activeExchange"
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
            <div
              class="grid grid-cols-[minmax(120px,0.8fr)_minmax(120px,0.8fr)_minmax(140px,0.7fr)_minmax(160px,1fr)] gap-2"
            >
              <Input v-model="publishExchange" class="h-8" :placeholder="t('mqUi.exchange')" />
              <Input v-model="publishRoutingKey" class="h-8" :placeholder="t('mqUi.routingKey')" />
              <Input v-model="publishContentType" class="h-8" :placeholder="t('mqUi.contentType')" />
              <Input v-model="publishHeaders" class="h-8" :placeholder="t('mqUi.headersJsonArray')" />
            </div>
            <div class="mt-2 flex gap-2">
              <textarea
                v-model="publishPayload"
                class="min-h-20 flex-1 resize-y rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                :placeholder="t('mqUi.payload')"
              />
              <Button class="h-9 gap-1.5 self-start" :disabled="publishing || !publishPayload" @click="publishMessage">
                <Loader2 v-if="publishing" class="h-4 w-4 animate-spin" />
                <Send v-else class="h-4 w-4" />
                {{ t("mqUi.send") }}
              </Button>
            </div>
          </div>
        </div>
      </Pane>
    </Splitpanes>

    <Dialog v-model:open="createQueueOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} RabbitMQ {{ t("mqUi.queue") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newQueueName" :placeholder="t('mqUi.queue')" />
          <label class="flex items-center gap-2 text-sm">
            <input v-model="newQueueDurable" type="checkbox" class="h-4 w-4 accent-primary" />
            {{ t("mqUi.durable") }}
          </label>
          <label class="flex items-center gap-2 text-sm">
            <input v-model="newQueueAutoDelete" type="checkbox" class="h-4 w-4 accent-primary" />
            {{ t("mqUi.autoDelete") }}
          </label>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createQueueOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creatingQueue || !newQueueName.trim()" @click="createQueue">
            <Loader2 v-if="creatingQueue" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="createExchangeOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} RabbitMQ {{ t("mqUi.exchange") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newExchangeName" :placeholder="t('mqUi.exchange')" />
          <Select v-model="newExchangeType">
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="direct">direct</SelectItem>
              <SelectItem value="topic">topic</SelectItem>
              <SelectItem value="fanout">fanout</SelectItem>
              <SelectItem value="headers">headers</SelectItem>
            </SelectContent>
          </Select>
          <label class="flex items-center gap-2 text-sm">
            <input v-model="newExchangeDurable" type="checkbox" class="h-4 w-4 accent-primary" />
            {{ t("mqUi.durable") }}
          </label>
          <label class="flex items-center gap-2 text-sm">
            <input v-model="newExchangeAutoDelete" type="checkbox" class="h-4 w-4 accent-primary" />
            {{ t("mqUi.autoDelete") }}
          </label>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createExchangeOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creatingExchange || !newExchangeName.trim()" @click="createExchange">
            <Loader2 v-if="creatingExchange" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="bindQueueOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.bind") }} RabbitMQ {{ t("mqUi.queue") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="bindQueueName" :placeholder="t('mqUi.queue')" />
          <Input v-model="bindExchangeName" :placeholder="t('mqUi.exchange')" />
          <Input v-model="bindRoutingKey" :placeholder="t('mqUi.routingKey')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="bindQueueOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="bindingQueue || !bindQueueName.trim() || !bindExchangeName.trim()" @click="bindQueue">
            <Loader2 v-if="bindingQueue" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.bind") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <DangerConfirmDialog
      v-model:open="purgeOpen"
      :title="`${t('mqUi.purge')} RabbitMQ ${t('mqUi.queue')}`"
      :details="activeQueue"
      :confirm-label="purging ? `${t('mqUi.purge')}...` : t('mqUi.purge')"
      @confirm="purgeQueue"
    />

    <DangerConfirmDialog
      v-model:open="deleteOpen"
      :title="`${t('mqUi.delete')} RabbitMQ ${props.resourceType === 'queue' ? t('mqUi.queue') : t('mqUi.exchange')}`"
      :details="activeQueue || activeExchange || resourceName"
      :confirm-label="deleting ? `${t('mqUi.delete')}...` : t('mqUi.delete')"
      @confirm="deleteResource"
    />

    <Dialog v-model:open="moveOpen">
      <DialogContent class="sm:max-w-[640px]">
        <DialogHeader><DialogTitle>RabbitMQ 消息搬运</DialogTitle></DialogHeader>
        <div class="space-y-3 text-sm">
          <div class="text-xs text-muted-foreground">源队列: {{ activeQueue || "-" }}</div>
          <div class="grid grid-cols-[1fr_120px] gap-2">
            <Input v-model="moveTargetQueue" class="h-8" placeholder="目标队列名" />
            <Input v-model="moveCountInput" class="h-8" placeholder="数量" />
          </div>
          <label class="flex items-center gap-2 text-xs">
            <input v-model="moveAckSource" type="checkbox" class="h-3.5 w-3.5" />
            搬运后确认并删除源消息（默认关闭，仅预览/复制发布）
          </label>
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
              <div class="text-muted-foreground">
                rk={{ msg.routing_key || "-" }} exchange={{ msg.exchange || "-" }}
              </div>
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
</style>
