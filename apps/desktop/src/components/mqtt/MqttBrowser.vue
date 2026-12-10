<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Bookmark, Loader2, RefreshCw, Send, Square, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import MqMessageList from "@/components/mq/MqMessageList.vue";
import MqMessageInspector from "@/components/mq/MqMessageInspector.vue";
import * as api from "@/lib/api";
import type { MqttBrokerStatus, MqttMessage } from "@/lib/api";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import { useToast } from "@/composables/useToast";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useFavoriteStore } from "@/stores/favoriteStore";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";
import type { QueryTab } from "@/types/database";

const props = defineProps<{
  connectionId: string;
  topicTarget?: QueryTab["mqttTopicTarget"];
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const favoriteStore = useFavoriteStore();
const {
  sizes: bodySizes,
  onResized: onBodyResized,
  reset: resetBodySizes,
} = useSplitPaneSizes("dbx-split:mqtt-body", [72, 28]);
const { sizes: msgSizes, onResized: onMsgResized } = useSplitPaneSizes("dbx-split:mqtt-msg", [55, 45]);

const messages = ref<MqttMessage[]>([]);
const subscribing = ref(false);
const publishing = ref(false);
const autoReceive = ref(false);
const error = ref("");
const topicFilter = ref(props.topicTarget?.topicFilter || "#");
const subscribeQos = ref("0");
const subscribeLimit = ref("50");
const subscribeTimeoutMs = ref("3000");
const autoRefreshMs = ref("1500");
const publishTopic = ref("");
const publishPayload = ref("");
const publishQos = ref("0");
const retain = ref(false);
const localFilter = ref("");
const publishCount = ref("1");
const publishIntervalMs = ref("0");
const publishSuccess = ref(0);
const publishFailed = ref(0);
const publishBurstRunning = ref(false);
let publishBurstStopRequested = false;
const brokerStatus = ref<MqttBrokerStatus | null>(null);
const brokerStatusLoading = ref(false);
const brokerStatusError = ref("");
const clearRetainedTopics = ref("");
const clearRetainedQos = ref("0");
const clearRetainedLoading = ref(false);
const AUTO_BUFFER_LIMIT = 1000;
let autoReceiveTimer: ReturnType<typeof setInterval> | null = null;

const filteredMessages = computed(() => {
  const query = localFilter.value.trim().toLowerCase();
  if (!query) return messages.value;
  return messages.value.filter((message) => {
    return (
      message.topic.toLowerCase().includes(query) ||
      message.payload.toLowerCase().includes(query) ||
      message.payload_encoding.toLowerCase().includes(query)
    );
  });
});

const messageEntries = computed<MqMessageEntry[]>(() =>
  filteredMessages.value.map((message, index) => ({
    id: `mqtt:${message.topic}:${index}`,
    title: message.topic,
    subtitle: `QoS ${message.qos}${message.retain ? ` / ${t("mqUi.retain")}` : ""}`,
    payload: message.payload,
    encoding: message.payload_encoding,
    meta: [
      { label: t("mqUi.topic"), value: message.topic, monospace: true },
      { label: "QoS", value: message.qos },
      { label: t("mqUi.retain"), value: message.retain },
      { label: t("mqttBrowser.payloadEncoding"), value: message.payload_encoding },
    ],
  })),
);

const topicGroupSummary = computed(() => {
  const counts = new Map<string, number>();
  for (const message of filteredMessages.value) {
    counts.set(message.topic, (counts.get(message.topic) ?? 0) + 1);
  }
  return Array.from(counts.entries())
    .sort((left, right) => right[1] - left[1] || left[0].localeCompare(right[0]))
    .slice(0, 8);
});
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);
const topicFilterIsFavorite = computed(() =>
  favoriteStore.isResourceFavorite("mqtt-topic", props.connectionId, topicFilter.value.trim()),
);

const activeTopicFilters = computed(() => {
  const filters: string[] = [];
  for (const line of topicFilter.value.split(/\r?\n/)) {
    for (const part of line.split(",")) {
      const filter = part.trim();
      if (!filter) continue;
      if (!filters.includes(filter)) filters.push(filter);
    }
  }
  return filters;
});

function toggleTopicFavorite() {
  const value = topicFilter.value.trim();
  if (!value) {
    toast("请先填写 Topic Filter", 2000);
    return;
  }
  const added = favoriteStore.toggleResource({
    kind: "mqtt-topic",
    connectionId: props.connectionId,
    value,
  });
  toast(added ? "已收藏 MQTT Topic" : "已取消收藏 MQTT Topic", 2000);
}

function parseNumber(value: string, fallback: number, min: number, max: number): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return fallback;
  return Math.max(min, Math.min(Math.trunc(parsed), max));
}

async function subscribePreview(options?: { append?: boolean; showToast?: boolean }) {
  const append = options?.append ?? false;
  const showToast = options?.showToast ?? true;
  if (activeTopicFilters.value.length === 0) {
    error.value = "请填写至少一个 Topic Filter";
    if (showToast) toast("请填写至少一个 Topic Filter", 2000);
    return;
  }
  if (activeTopicFilters.value.length > 20) {
    error.value = `Topic Filter 最多 20 个，当前 ${activeTopicFilters.value.length} 个`;
    if (showToast) toast(error.value, 2500);
    return;
  }
  subscribing.value = true;
  error.value = "";
  try {
    const nextMessages = await api.mqttSubscribePreview(props.connectionId, {
      topic_filter: activeTopicFilters.value.join("\n"),
      qos: Number(subscribeQos.value),
      limit: parseNumber(subscribeLimit.value, 50, 1, 500),
      timeout_ms: parseNumber(subscribeTimeoutMs.value, 3000, 100, 60000),
    });
    messages.value = append ? [...nextMessages, ...messages.value].slice(0, AUTO_BUFFER_LIMIT) : nextMessages;
    if (showToast) {
      toast(t("mqttBrowser.previewReceived", { count: nextMessages.length }));
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    subscribing.value = false;
  }
}

function stopAutoReceive() {
  autoReceive.value = false;
  if (autoReceiveTimer) {
    clearInterval(autoReceiveTimer);
    autoReceiveTimer = null;
  }
}

function startAutoReceive() {
  stopAutoReceive();
  autoReceive.value = true;
  void subscribePreview({ append: true, showToast: false });
  autoReceiveTimer = setInterval(
    () => {
      if (!subscribing.value) {
        void subscribePreview({ append: true, showToast: false });
      }
    },
    parseNumber(autoRefreshMs.value, 1500, 1000, 60000),
  );
}

function toggleAutoReceive() {
  if (autoReceive.value) {
    stopAutoReceive();
  } else {
    startAutoReceive();
  }
}

function clearMessages() {
  messages.value = [];
}

watch(
  () => props.topicTarget?.topicFilter,
  (next) => {
    if (next && next.trim()) topicFilter.value = next.trim();
  },
);

function sleep(ms: number) {
  return new Promise<void>((resolve) => {
    window.setTimeout(resolve, ms);
  });
}

function fillClearTopicsFromSelection() {
  const topic = selectedMessage.value?.meta.find((item) => item.label === t("mqUi.topic"))?.value;
  if (typeof topic === "string" && topic.trim()) {
    clearRetainedTopics.value = topic.trim();
    return;
  }
  if (publishTopic.value.trim()) {
    clearRetainedTopics.value = publishTopic.value.trim();
  }
}

async function loadBrokerStatus() {
  brokerStatusLoading.value = true;
  brokerStatusError.value = "";
  try {
    brokerStatus.value = await api.mqttBrokerStatus(props.connectionId);
  } catch (err) {
    brokerStatus.value = null;
    brokerStatusError.value = err instanceof Error ? err.message : String(err);
    error.value = brokerStatusError.value;
  } finally {
    brokerStatusLoading.value = false;
  }
}

async function clearRetainedMessages() {
  const topics = clearRetainedTopics.value
    .split(/[\r\n,]+/)
    .map((item) => item.trim())
    .filter(Boolean);
  if (topics.length === 0) {
    toast(t("mqttBrowser.clearRetainedNeedTopic"), 2000);
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: t("mqttBrowser.clearRetainedAction"),
      onUnlocked: () => {
        void clearRetainedMessages();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  clearRetainedLoading.value = true;
  error.value = "";
  try {
    const result = await api.mqttClearRetained(props.connectionId, {
      topics,
      qos: Number(clearRetainedQos.value),
    });
    toast(
      t("mqttBrowser.clearRetainedDone", {
        count: result.cleared_count,
        topics: result.cleared_topics.join(", "),
      }),
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    clearRetainedLoading.value = false;
  }
}

function stopPublishBurst() {
  publishBurstStopRequested = true;
}

async function publishMessage() {
  const topic = publishTopic.value.trim();
  if (!topic || !publishPayload.value) return;
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "MQTT 消息发布",
      onUnlocked: () => {
        void publishMessage();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }

  const count = parseNumber(publishCount.value, 1, 1, 100);
  const intervalMs = parseNumber(publishIntervalMs.value, 0, 0, 60_000);
  publishBurstStopRequested = false;
  publishBurstRunning.value = count > 1 || intervalMs > 0;
  publishing.value = true;
  error.value = "";
  publishSuccess.value = 0;
  publishFailed.value = 0;
  const startedAt = performance.now();

  try {
    for (let index = 0; index < count; index += 1) {
      if (publishBurstStopRequested) break;
      try {
        await api.mqttPublishMessage(props.connectionId, {
          topic,
          payload: publishPayload.value,
          qos: Number(publishQos.value),
          retain: retain.value,
        });
        publishSuccess.value += 1;
      } catch (err) {
        publishFailed.value += 1;
        error.value = err instanceof Error ? err.message : String(err);
        // stop on first hard failure so the real error remains visible
        break;
      }
      if (index < count - 1 && intervalMs > 0 && !publishBurstStopRequested) {
        await sleep(intervalMs);
      }
    }
    const elapsedMs = Math.round(performance.now() - startedAt);
    if (publishSuccess.value > 0) {
      toast(
        t("mqttBrowser.publishBurstDone", {
          success: publishSuccess.value,
          failed: publishFailed.value,
          ms: elapsedMs,
          topic,
        }),
      );
    }
    if (count === 1 && publishSuccess.value === 1) {
      publishPayload.value = "";
    }
  } finally {
    publishing.value = false;
    publishBurstRunning.value = false;
    publishBurstStopRequested = false;
  }
}

watch(
  () => [topicFilter.value, subscribeQos.value, subscribeLimit.value, subscribeTimeoutMs.value, autoRefreshMs.value],
  () => {
    if (autoReceive.value) {
      startAutoReceive();
    }
  },
);

onUnmounted(() => {
  stopAutoReceive();
  stopPublishBurst();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="min-h-10 shrink-0 border-b flex flex-wrap items-center gap-2 px-3 py-1.5">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">MQTT</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ autoReceive ? t("mqttBrowser.statusReceiving") : t("mqttBrowser.statusStopped") }}
        </Badge>
      </div>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="subscribing"
        @click="subscribePreview({ showToast: true })"
      >
        <Loader2 v-if="subscribing" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqttBrowser.singleReceive") }}
      </Button>
      <Button
        size="sm"
        class="h-7 gap-1.5"
        :variant="autoReceive ? 'destructive' : 'default'"
        @click="toggleAutoReceive"
      >
        {{ autoReceive ? t("mqttBrowser.stopContinuous") : t("mqttBrowser.startContinuous") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="brokerStatusLoading" @click="loadBrokerStatus">
        <Loader2 v-if="brokerStatusLoading" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqttBrowser.probeBrokerStatus") }}
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="shrink-0 border-b px-3 py-2 space-y-2 bg-muted/10">
      <div v-if="brokerStatus" class="flex flex-wrap gap-x-4 gap-y-1 text-[11px] text-muted-foreground">
        <span class="font-medium text-foreground">{{ t("mqttBrowser.brokerStatusTitle") }}</span>
        <span
          >{{ t("mqttBrowser.brokerHost") }}:
          <span class="font-mono text-foreground">{{ brokerStatus.host }}:{{ brokerStatus.port }}</span></span
        >
        <span
          >TLS: <span class="text-foreground">{{ brokerStatus.ssl ? "on" : "off" }}</span></span
        >
        <span
          >{{ t("mqttBrowser.brokerClientId") }}:
          <span class="font-mono text-foreground">{{ brokerStatus.client_id }}</span></span
        >
        <span
          >{{ t("mqttBrowser.brokerKeepAlive") }}:
          <span class="text-foreground">{{ brokerStatus.keep_alive_secs }}s</span></span
        >
        <span
          >{{ t("mqttBrowser.brokerSession") }}:
          <span class="text-foreground">{{
            brokerStatus.session_present ? t("mqttBrowser.sessionPresent") : t("mqttBrowser.sessionNew")
          }}</span></span
        >
        <span
          >CONNACK: <span class="font-mono text-foreground">{{ brokerStatus.connect_return_code }}</span></span
        >
        <span v-if="brokerStatus.username"
          >{{ t("mqttBrowser.brokerUser") }}:
          <span class="font-mono text-foreground">{{ brokerStatus.username }}</span></span
        >
        <span v-if="brokerStatus.will"
          >{{ t("mqttBrowser.willConfigured") }}:
          <span class="font-mono text-foreground"
            >{{ brokerStatus.will.topic }} (QoS {{ brokerStatus.will.qos
            }}{{ brokerStatus.will.retain ? " / retain" : "" }})</span
          ></span
        >
        <span v-else class="text-muted-foreground">{{ t("mqttBrowser.willNotConfigured") }}</span>
      </div>
      <div v-else-if="brokerStatusError" class="text-[11px] text-destructive">{{ brokerStatusError }}</div>
      <div class="flex flex-wrap items-end gap-2">
        <div class="flex min-w-[220px] flex-1 flex-col gap-1">
          <span class="text-[11px] font-medium text-muted-foreground">{{
            t("mqttBrowser.clearRetainedTopicsLabel")
          }}</span>
          <textarea
            v-model="clearRetainedTopics"
            rows="2"
            class="min-h-7 min-w-0 flex-1 resize-y rounded-md border border-input bg-background px-2 py-1 font-mono text-xs"
            :placeholder="t('mqttBrowser.clearRetainedTopicsPlaceholder')"
          />
        </div>
        <div class="flex w-24 flex-col gap-1">
          <span class="text-[11px] font-medium text-muted-foreground">QoS</span>
          <Select v-model="clearRetainedQos">
            <SelectTrigger class="h-7">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="0">0</SelectItem>
              <SelectItem value="1">1</SelectItem>
              <SelectItem value="2">2</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <Button variant="outline" size="sm" class="h-7" @click="fillClearTopicsFromSelection">
          {{ t("mqttBrowser.useSelectedTopic") }}
        </Button>
        <Button
          variant="destructive"
          size="sm"
          class="h-7 gap-1.5"
          :disabled="clearRetainedLoading"
          @click="clearRetainedMessages"
        >
          <Loader2 v-if="clearRetainedLoading" class="h-3.5 w-3.5 animate-spin" />
          <Trash2 v-else class="h-3.5 w-3.5" />
          {{ t("mqttBrowser.clearRetained") }}
        </Button>
      </div>
      <div class="text-[10px] text-muted-foreground">{{ t("mqttBrowser.clearRetainedHint") }}</div>
    </div>

    <Splitpanes horizontal class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onBodyResized">
      <Pane :size="bodySizes[0]" :min-size="40" class="min-h-0">
        <div class="flex h-full min-h-0 flex-col">
          <div class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs font-medium">
            <span>{{ t("mqttBrowser.receivePanelTitle") }}</span>
            <button
              type="button"
              class="text-[11px] font-normal text-muted-foreground hover:text-foreground"
              title="重置分栏"
              @click="resetBodySizes"
            >
              重置
            </button>
          </div>
          <div
            class="shrink-0 border-b px-3 py-2 flex flex-wrap items-center gap-2 bg-muted/20 text-[11px] text-muted-foreground"
          >
            <span
              >{{ t("mqttBrowser.currentFilter") }}:
              <span class="font-mono text-foreground">{{ activeTopicFilters.join(", ") || topicFilter }}</span>
              <span v-if="activeTopicFilters.length > 1">（{{ activeTopicFilters.length }} 个）</span></span
            >
            <span
              >{{ t("mqttBrowser.currentStatus") }}:
              <span class="text-foreground">{{
                autoReceive ? t("mqttBrowser.statusReceiving") : t("mqttBrowser.statusStopped")
              }}</span></span
            >
            <span
              >{{ t("mqttBrowser.currentCount") }}: <span class="text-foreground">{{ messages.length }}</span></span
            >
          </div>
          <div class="min-h-14 shrink-0 border-b px-3 py-1.5 flex flex-wrap items-end gap-2">
            <div class="flex min-w-[260px] flex-1 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("mqttBrowser.topicFilterLabel") }}</span>
              <div class="flex min-w-0 items-start gap-1">
                <textarea
                  v-model="topicFilter"
                  rows="2"
                  class="min-h-7 min-w-0 flex-1 resize-y rounded-md border border-input bg-background px-2 py-1 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  :aria-label="t('mqttBrowser.topicFilterLabel')"
                  :placeholder="t('mqttBrowser.topicFilterPlaceholder')"
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-7 shrink-0"
                  :title="topicFilterIsFavorite ? '取消收藏 Topic' : '收藏当前 Topic Filter'"
                  :aria-label="topicFilterIsFavorite ? '取消收藏 Topic' : '收藏当前 Topic Filter'"
                  @click="toggleTopicFavorite"
                >
                  <Bookmark class="size-3.5" :class="topicFilterIsFavorite ? 'fill-current text-primary' : ''" />
                </Button>
              </div>
              <div v-if="activeTopicFilters.length > 1" class="mt-1 flex flex-wrap gap-1">
                <Badge
                  v-for="filter in activeTopicFilters"
                  :key="filter"
                  variant="outline"
                  class="h-5 max-w-full truncate px-1.5 font-mono text-[10px]"
                  :title="filter"
                >
                  {{ filter }}
                </Badge>
              </div>
            </div>
            <div class="flex w-24 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("mqttBrowser.subscribeQosLabel")
              }}</span>
              <Select v-model="subscribeQos">
                <SelectTrigger class="h-7" :aria-label="t('mqttBrowser.subscribeQosLabel')">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="0">QoS 0</SelectItem>
                  <SelectItem value="1">QoS 1</SelectItem>
                  <SelectItem value="2">QoS 2</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="flex w-20 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("mqttBrowser.receiveLimitLabel")
              }}</span>
              <Input v-model="subscribeLimit" class="h-7" :aria-label="t('mqttBrowser.receiveLimitLabel')" />
            </div>
            <div class="flex w-24 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("mqttBrowser.waitMsLabel") }}</span>
              <Input v-model="subscribeTimeoutMs" class="h-7" :aria-label="t('mqttBrowser.waitMsLabel')" />
            </div>
            <div class="flex w-28 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("mqttBrowser.intervalMsLabel") }}</span>
              <Input v-model="autoRefreshMs" class="h-7" :aria-label="t('mqttBrowser.intervalMsLabel')" />
            </div>
            <div class="flex min-w-[160px] flex-1 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("mqttBrowser.localFilterLabel") }}</span>
              <Input
                v-model="localFilter"
                class="h-7"
                :aria-label="t('mqttBrowser.localFilterLabel')"
                :placeholder="t('mqttBrowser.localFilterPlaceholder')"
              />
            </div>
            <Button
              variant="ghost"
              size="sm"
              class="h-7 gap-1.5 text-destructive"
              :disabled="messages.length === 0"
              @click="clearMessages"
            >
              <Trash2 class="h-3.5 w-3.5" />
              {{ t("mqttBrowser.clearMessages") }}
            </Button>
          </div>
          <div
            v-if="topicGroupSummary.length"
            class="shrink-0 border-b px-3 py-1.5 flex flex-wrap gap-1.5 text-[11px] text-muted-foreground"
          >
            <span>{{ t("mqttBrowser.topicGroups") }}:</span>
            <Badge
              v-for="[topic, count] in topicGroupSummary"
              :key="topic"
              variant="outline"
              class="h-5 max-w-full px-1.5 font-mono text-[10px]"
            >
              <span class="truncate">{{ topic }}</span>
              <span class="ml-1">{{ count }}</span>
            </Badge>
          </div>
          <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onMsgResized">
            <Pane :size="msgSizes[0]" :min-size="25" class="min-h-0">
              <MqMessageList
                :title="t('mqUi.messageListTitle')"
                :messages="messageEntries"
                :active-id="selectedMessageId"
                :loading="subscribing"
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
        </div>
      </Pane>
      <Pane :size="bodySizes[1]" :min-size="16" class="min-h-0">
        <div class="flex h-full min-h-0 flex-col border-t bg-muted/10 p-2">
          <div class="mb-2 flex items-center gap-2">
            <span class="text-xs font-medium">{{ t("mqttBrowser.publishPanelTitle") }}</span>
          </div>
          <div
            class="grid grid-cols-1 items-end gap-2 lg:grid-cols-[minmax(160px,1fr)_100px_90px_100px_auto_auto_auto]"
          >
            <div class="flex min-w-0 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("mqttBrowser.publishTopicLabel")
              }}</span>
              <Input
                v-model="publishTopic"
                class="h-8"
                :aria-label="t('mqttBrowser.publishTopicLabel')"
                :placeholder="t('mqttBrowser.publishTopicPlaceholder')"
              />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("mqttBrowser.publishQosLabel") }}</span>
              <Select v-model="publishQos">
                <SelectTrigger class="h-8" :aria-label="t('mqttBrowser.publishQosLabel')">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="0">QoS 0</SelectItem>
                  <SelectItem value="1">QoS 1</SelectItem>
                  <SelectItem value="2">QoS 2</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("mqttBrowser.publishCountLabel")
              }}</span>
              <Input v-model="publishCount" class="h-8" :aria-label="t('mqttBrowser.publishCountLabel')" />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("mqttBrowser.publishIntervalLabel")
              }}</span>
              <Input
                v-model="publishIntervalMs"
                class="h-8"
                :aria-label="t('mqttBrowser.publishIntervalLabel')"
                :placeholder="t('mqttBrowser.publishIntervalPlaceholder')"
              />
            </div>
            <label class="inline-flex h-8 items-center gap-1.5 text-xs text-muted-foreground">
              <input v-model="retain" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
              {{ t("mqUi.retain") }}
            </label>
            <Button
              class="h-8 gap-1.5"
              :disabled="publishing || !publishTopic.trim() || !publishPayload"
              @click="publishMessage"
            >
              <Loader2 v-if="publishing && !publishBurstRunning" class="h-4 w-4 animate-spin" />
              <Send v-else class="h-4 w-4" />
              {{ t("mqUi.send") }}
            </Button>
            <Button variant="outline" class="h-8 gap-1.5" :disabled="!publishBurstRunning" @click="stopPublishBurst">
              <Square class="h-3.5 w-3.5" />
              {{ t("mqttBrowser.stopPublish") }}
            </Button>
          </div>
          <div class="mt-1 text-[11px] text-muted-foreground">
            {{
              t("mqttBrowser.publishStats", {
                success: publishSuccess,
                failed: publishFailed,
              })
            }}
            <span v-if="localFilter.trim()">
              · {{ t("mqttBrowser.filteredCount", { shown: filteredMessages.length, total: messages.length }) }}
            </span>
          </div>
          <div class="mt-2 flex min-h-0 flex-1 flex-col gap-1">
            <span class="text-[11px] font-medium text-muted-foreground">{{
              t("mqttBrowser.publishPayloadLabel")
            }}</span>
            <textarea
              v-model="publishPayload"
              class="min-h-16 w-full flex-1 resize-none rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
              :aria-label="t('mqttBrowser.publishPayloadLabel')"
              :placeholder="t('mqttBrowser.publishPayloadPlaceholder')"
            />
          </div>
        </div>
      </Pane>
    </Splitpanes>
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
