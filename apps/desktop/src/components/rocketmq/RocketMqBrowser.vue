<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, Pause, Play, Plus, RefreshCw, Send, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import MqMessageList from "@/components/mq/MqMessageList.vue";
import MqMessageInspector from "@/components/mq/MqMessageInspector.vue";
import * as api from "@/lib/api";
import type { RocketMqMessage } from "@/lib/api";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import { useToast } from "@/composables/useToast";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useAutoRefresh } from "@/composables/useAutoRefresh";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
  topic: string;
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const {
  sizes: bodySizes,
  onResized: onBodyResized,
  reset: resetBodySizes,
} = useSplitPaneSizes("dbx-split:rocket-body", [72, 28]);
const { sizes: msgSizes, onResized: onMsgResized } = useSplitPaneSizes("dbx-split:rocket-msg", [55, 45]);

const activeTopic = ref(props.topic);
const messages = ref<RocketMqMessage[]>([]);
const loadingMessages = ref(false);
const publishing = ref(false);
const creating = ref(false);
const deleting = ref(false);
const error = ref("");
const beginMs = ref("");
const endMs = ref("");
const pageSize = ref("50");
const key = ref("");
const tag = ref("");
const body = ref("");
const traceEnabled = ref(false);
const createOpen = ref(false);
const deleteOpen = ref(false);
const newTopic = ref("");
const clusterNames = ref("");
const brokerNames = ref("");
const queueNums = ref("8");
const deleteClusterName = ref("");
const messageAutoRefresh = useAutoRefresh(refreshMessages, {
  defaultIntervalMs: 5000,
  minMs: 3000,
  canRun: () => !!activeTopic.value.trim(),
  onBlocked: () => {
    error.value = t("rocketmqBrowser.topicRequired");
  },
});

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `rocketmq:${message.msg_id}:${index}`,
    title: message.msg_id || `${t("mqUi.message")} ${index + 1}`,
    subtitle: [message.keys, message.tags].filter(Boolean).join(" / ") || message.topic,
    payload: message.body,
    timestamp: message.store_time ?? null,
    meta: [
      { label: t("mqUi.topic"), value: message.topic, monospace: true },
      { label: t("mqUi.messageId"), value: message.msg_id, monospace: true },
      { label: t("mqUi.key"), value: message.keys, monospace: true },
      { label: t("mqUi.tag"), value: message.tags, monospace: true },
    ],
    raw: message.raw,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);

function parseOptionalNumber(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? Math.trunc(parsed) : null;
}

function parseList(value: string): string[] {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function setTimeRange(minutes: number) {
  const end = Date.now();
  beginMs.value = String(end - minutes * 60 * 1000);
  endMs.value = String(end);
  void refreshMessages();
}

function setTodayRange() {
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  beginMs.value = String(start);
  endMs.value = String(now.getTime());
  void refreshMessages();
}

function topicsChanged() {
  window.dispatchEvent(
    new CustomEvent("dbx-rocketmq-topics-changed", { detail: { connectionId: props.connectionId } }),
  );
}

async function refreshMessages() {
  if (!activeTopic.value.trim()) {
    error.value = t("rocketmqBrowser.topicRequired");
    return;
  }
  loadingMessages.value = true;
  error.value = "";
  try {
    messages.value = await api.rocketmqPreviewMessages(props.connectionId, {
      topic: activeTopic.value.trim(),
      begin: parseOptionalNumber(beginMs.value),
      end: parseOptionalNumber(endMs.value),
      page_size: parseOptionalNumber(pageSize.value) ?? 50,
    });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function publishMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RocketMQ 消息发布",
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
    await api.rocketmqPublishMessage(props.connectionId, {
      topic: activeTopic.value.trim(),
      key: key.value.trim() || null,
      tag: tag.value.trim() || null,
      message_body: body.value,
      trace_enabled: traceEnabled.value,
    });
    toast(t("rocketmqBrowser.messageSent", { topic: activeTopic.value.trim() }));
    body.value = "";
    await refreshMessages();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    publishing.value = false;
  }
}

async function createTopic() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RocketMQ 创建 Topic",
      onUnlocked: () => {
        void createTopic();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creating.value = true;
  error.value = "";
  try {
    await api.rocketmqCreateTopic(props.connectionId, {
      topic: newTopic.value.trim(),
      cluster_names: parseList(clusterNames.value),
      broker_names: parseList(brokerNames.value),
      queue_nums: parseOptionalNumber(queueNums.value),
      perm: 6,
    });
    activeTopic.value = newTopic.value.trim();
    createOpen.value = false;
    toast(t("rocketmqBrowser.topicCreated", { name: activeTopic.value }));
    topicsChanged();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creating.value = false;
  }
}

async function deleteTopic() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "RocketMQ 删除 Topic",
      onUnlocked: () => {
        void deleteTopic();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  deleting.value = true;
  error.value = "";
  try {
    await api.rocketmqDeleteTopic(props.connectionId, activeTopic.value.trim(), deleteClusterName.value.trim() || null);
    toast(t("rocketmqBrowser.topicDeleted", { name: activeTopic.value }));
    deleteOpen.value = false;
    topicsChanged();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deleting.value = false;
  }
}

onMounted(async () => {
  activeTopic.value = props.topic;
  await refreshMessages();
});

watch(
  () => props.topic,
  async (topic) => {
    activeTopic.value = topic;
    messages.value = [];
    await refreshMessages();
  },
);

watch([activeTopic, beginMs, endMs, pageSize], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b flex items-center gap-2 px-3">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ activeTopic || "RocketMQ" }}</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ t("mqUi.topic") }}</Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ messageAutoRefresh.enabled.value ? t("mqUi.autoRefreshOn") : t("mqUi.autoRefreshOff") }}
        </Badge>
      </div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingMessages" @click="refreshMessages">
        <Loader2 v-if="loadingMessages" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.messages") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.topic") }}
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5 text-destructive"
        :disabled="!activeTopic"
        @click="deleteOpen = true"
      >
        <Trash2 class="h-3.5 w-3.5" />
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <Splitpanes horizontal class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onBodyResized">
      <Pane :size="bodySizes[0]" :min-size="40" class="min-h-0">
        <div class="flex h-full min-h-0 flex-col">
          <div class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs font-medium">
            <span>{{ t("mqUi.browsePanelTitle") }}</span>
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
            <Badge variant="outline" class="h-5 px-1.5"
              >{{ t("mqUi.selected") }} {{ t("mqUi.topic") }}: {{ activeTopic || t("mqUi.none") }}</Badge
            >
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
          </div>
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <Input v-model="activeTopic" class="h-7 min-w-0 flex-1" :placeholder="t('mqUi.topic')" />
            <Input v-model="beginMs" class="h-7 w-36" :placeholder="t('mqUi.beginMs')" />
            <Input v-model="endMs" class="h-7 w-36" :placeholder="t('mqUi.endMs')" />
            <Input v-model="pageSize" class="h-7 w-20" :placeholder="t('mqUi.size')" />
            <Input
              v-model="messageAutoRefresh.intervalMs.value"
              class="h-7 w-28"
              :placeholder="t('mqUi.refreshIntervalMs')"
            />
            <div class="flex items-center gap-1 rounded-md border border-input bg-background p-0.5">
              <Button size="sm" variant="ghost" class="h-6 px-2 text-xs" @click="setTimeRange(15)">
                {{ t("mqUi.last15Minutes") }}
              </Button>
              <Button size="sm" variant="ghost" class="h-6 px-2 text-xs" @click="setTimeRange(60)">
                {{ t("mqUi.last1Hour") }}
              </Button>
              <Button size="sm" variant="ghost" class="h-6 px-2 text-xs" @click="setTodayRange">
                {{ t("mqUi.today") }}
              </Button>
            </div>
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
        </div>
      </Pane>
      <Pane :size="bodySizes[1]" :min-size="16" class="min-h-0">
        <div class="flex h-full min-h-0 flex-col border-t p-3">
          <div class="mb-2 text-xs font-medium text-muted-foreground">{{ t("mqUi.publishPanelTitle") }}</div>
          <div class="grid grid-cols-[minmax(120px,0.8fr)_minmax(120px,0.8fr)_auto] gap-2">
            <Input v-model="key" class="h-8" :placeholder="t('mqUi.key')" />
            <Input v-model="tag" class="h-8" :placeholder="t('mqUi.tag')" />
            <label class="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
              <input v-model="traceEnabled" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
              {{ t("mqUi.trace") }}
            </label>
          </div>
          <div class="mt-2 flex min-h-0 flex-1 gap-2">
            <textarea
              v-model="body"
              class="min-h-16 flex-1 resize-none rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
              :placeholder="t('mqUi.payload')"
            />
            <Button
              class="h-9 gap-1.5 self-start"
              :disabled="publishing || !activeTopic.trim() || !body"
              @click="publishMessage"
            >
              <Loader2 v-if="publishing" class="h-4 w-4 animate-spin" />
              <Send v-else class="h-4 w-4" />
              {{ t("mqUi.send") }}
            </Button>
          </div>
        </div>
      </Pane>
    </Splitpanes>

    <Dialog v-model:open="createOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} RocketMQ {{ t("mqUi.topic") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newTopic" :placeholder="t('mqUi.topic')" />
          <Input v-model="clusterNames" :placeholder="t('mqUi.clustersCommaSeparated')" />
          <Input v-model="brokerNames" :placeholder="t('mqUi.brokersCommaSeparated')" />
          <Input v-model="queueNums" :placeholder="t('mqUi.queueCount')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button
            :disabled="creating || !newTopic.trim() || (!clusterNames.trim() && !brokerNames.trim())"
            @click="createTopic"
          >
            <Loader2 v-if="creating" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="deleteOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.delete") }} RocketMQ {{ t("mqUi.topic") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="deleteClusterName" :placeholder="t('mqUi.clusterName')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="deleteOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button variant="destructive" :disabled="deleting || !activeTopic.trim()" @click="deleteTopic">
            <Loader2 v-if="deleting" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.delete") }}
          </Button>
        </DialogFooter>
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
