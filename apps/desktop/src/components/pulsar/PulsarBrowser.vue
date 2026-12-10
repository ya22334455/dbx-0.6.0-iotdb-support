<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, Pause, Play, Plus, RefreshCw, Send, Trash2 } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import MqMessageList from "@/components/mq/MqMessageList.vue";
import MqMessageInspector from "@/components/mq/MqMessageInspector.vue";
import * as api from "@/lib/api";
import type { PulsarMessage } from "@/lib/api";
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
  topic: string;
}>();

const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();
const { t } = useI18n();
const { sizes: msgSizes, onResized: onMsgResized } = useSplitPaneSizes("dbx-split:pulsar-msg", [55, 45]);

const messages = ref<PulsarMessage[]>([]);
const loadingMessages = ref(false);
const publishing = ref(false);
const creating = ref(false);
const deleting = ref(false);
const error = ref("");
const activeTopic = ref(props.topic);
const startMode = ref<"earliest" | "latest" | "custom">("earliest");
const startMessageId = ref("");
const limit = ref("50");
const timeoutMs = ref("3000");
const payload = ref("");
const messageKey = ref("");
const propertiesJson = ref("");
const createOpen = ref(false);
const deleteOpen = ref(false);
const newTopic = ref("");
const newPartitions = ref("");
const messageAutoRefresh = useAutoRefresh(refreshMessages, {
  defaultIntervalMs: 5000,
  minMs: 3000,
  canRun: () => !!activeTopic.value.trim(),
  onBlocked: () => {
    error.value = t("pulsarBrowser.topicRequired");
  },
});

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `pulsar:${message.message_id}:${index}`,
    title: message.message_id || `${t("mqUi.message")} ${index + 1}`,
    subtitle: message.key ? `${t("mqUi.key")}: ${message.key}` : message.topic,
    payload: message.payload,
    encoding: message.payload_encoding,
    timestamp: message.publish_time ?? null,
    meta: [
      { label: t("mqUi.topic"), value: message.topic, monospace: true },
      { label: t("mqUi.messageId"), value: message.message_id, monospace: true },
      { label: t("mqUi.key"), value: message.key, monospace: true },
      { label: t("mqUi.redelivery"), value: message.redelivery_count },
    ],
    properties: message.properties,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);

function parseNumber(value: string, fallback: number, min: number, max: number): number {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) return fallback;
  return Math.max(min, Math.min(Math.trunc(parsed), max));
}

function parseOptionalNumber(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? Math.trunc(parsed) : null;
}

function parseProperties(): Record<string, string> {
  const trimmed = propertiesJson.value.trim();
  if (!trimmed) return {};
  const parsed = JSON.parse(trimmed);
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed))
    throw new Error(t("pulsarBrowser.propertiesObjectError"));
  return Object.fromEntries(Object.entries(parsed).map(([key, value]) => [key, String(value)]));
}

function topicsChanged() {
  window.dispatchEvent(new CustomEvent("dbx-pulsar-topics-changed", { detail: { connectionId: props.connectionId } }));
}

async function refreshMessages() {
  if (!activeTopic.value.trim()) {
    error.value = t("pulsarBrowser.topicRequired");
    return;
  }
  loadingMessages.value = true;
  error.value = "";
  try {
    messages.value = await api.pulsarPreviewMessages(props.connectionId, {
      topic: activeTopic.value.trim(),
      start_message_id: startMode.value === "custom" ? startMessageId.value.trim() || "earliest" : startMode.value,
      limit: parseNumber(limit.value, 50, 1, 500),
      timeout_ms: parseNumber(timeoutMs.value, 3000, 100, 60000),
    });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

async function useStartMode(mode: "earliest" | "latest" | "custom") {
  startMode.value = mode;
  messages.value = [];
  await refreshMessages();
}

async function publishMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Pulsar 消息发布",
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
    const result = await api.pulsarPublishMessage(props.connectionId, {
      topic: activeTopic.value.trim(),
      payload: payload.value,
      key: messageKey.value.trim() || null,
      properties: parseProperties(),
    });
    toast(t("pulsarBrowser.messagePublished", { id: result.message_id }));
    payload.value = "";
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
      actionLabel: "Pulsar 创建 Topic",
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
    await api.pulsarCreateTopic(props.connectionId, {
      topic: newTopic.value.trim(),
      partitions: parseOptionalNumber(newPartitions.value),
    });
    activeTopic.value = newTopic.value.trim();
    createOpen.value = false;
    toast(t("pulsarBrowser.topicCreated", { name: activeTopic.value }));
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
      actionLabel: "Pulsar 删除 Topic",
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
    await api.pulsarDeleteTopic(props.connectionId, activeTopic.value.trim());
    toast(t("pulsarBrowser.topicDeleted", { name: activeTopic.value }));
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
    startMode.value = "earliest";
    startMessageId.value = "";
    await refreshMessages();
  },
);

watch([activeTopic, startMode, startMessageId, limit, timeoutMs], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b flex items-center gap-2 px-3">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ activeTopic || "Pulsar" }}</span>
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

    <div class="min-h-0 flex-1 flex flex-col">
      <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">
        {{ t("mqUi.browsePanelTitle") }}
      </div>
      <div
        class="shrink-0 border-b px-3 py-2 flex flex-wrap items-center gap-2 bg-muted/20 text-[11px] text-muted-foreground"
      >
        <Badge variant="outline" class="h-5 px-1.5"
          >{{ t("mqUi.selected") }} {{ t("mqUi.topic") }}: {{ activeTopic || t("mqUi.none") }}</Badge
        >
        <Badge variant="outline" class="h-5 px-1.5">
          {{ t("pulsarBrowser.selectedStartMode") }}:
          {{
            startMode === "latest"
              ? t("pulsarBrowser.startModeLatest")
              : startMode === "custom"
                ? t("pulsarBrowser.startModeCustom")
                : t("pulsarBrowser.startModeEarliest")
          }}
        </Badge>
        <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
      </div>
      <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
        <Input v-model="activeTopic" class="h-7 min-w-0 flex-1" placeholder="persistent://tenant/namespace/topic" />
        <div class="flex items-center gap-1 rounded-md border border-input bg-background p-0.5">
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="startMode === 'earliest' ? 'default' : 'ghost'"
            @click="useStartMode('earliest')"
          >
            {{ t("pulsarBrowser.startModeEarliest") }}
          </Button>
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="startMode === 'latest' ? 'default' : 'ghost'"
            @click="useStartMode('latest')"
          >
            {{ t("pulsarBrowser.startModeLatest") }}
          </Button>
          <Button
            size="sm"
            class="h-6 px-2 text-xs"
            :variant="startMode === 'custom' ? 'default' : 'ghost'"
            @click="useStartMode('custom')"
          >
            {{ t("pulsarBrowser.startModeCustom") }}
          </Button>
        </div>
        <Input
          v-if="startMode === 'custom'"
          v-model="startMessageId"
          class="h-7 w-32"
          :placeholder="t('mqUi.messageId')"
        />
        <Input v-model="limit" class="h-7 w-20" :placeholder="t('mqUi.limit')" />
        <Input v-model="timeoutMs" class="h-7 w-24" :placeholder="t('mqUi.timeout')" />
        <Input
          v-model="messageAutoRefresh.intervalMs.value"
          class="h-7 w-28"
          :placeholder="t('mqUi.refreshIntervalMs')"
        />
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
      <div class="shrink-0 border-t p-3">
        <div class="mb-2 text-xs font-medium text-muted-foreground">{{ t("mqUi.publishPanelTitle") }}</div>
        <div class="grid grid-cols-[minmax(120px,0.7fr)_minmax(180px,1fr)] gap-2">
          <Input v-model="messageKey" class="h-8" :placeholder="t('mqUi.key')" />
          <Input v-model="propertiesJson" class="h-8" :placeholder="t('mqUi.propertiesJsonObject')" />
        </div>
        <div class="mt-2 flex gap-2">
          <textarea
            v-model="payload"
            class="min-h-20 flex-1 resize-y rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
            :placeholder="t('mqUi.payload')"
          />
          <Button
            class="h-9 gap-1.5 self-start"
            :disabled="publishing || !activeTopic.trim() || !payload"
            @click="publishMessage"
          >
            <Loader2 v-if="publishing" class="h-4 w-4 animate-spin" />
            <Send v-else class="h-4 w-4" />
            {{ t("mqUi.send") }}
          </Button>
        </div>
      </div>
    </div>

    <Dialog v-model:open="createOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} Pulsar {{ t("mqUi.topic") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newTopic" placeholder="persistent://tenant/namespace/topic" />
          <Input v-model="newPartitions" :placeholder="t('mqUi.partitions')" />
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creating || !newTopic.trim()" @click="createTopic">
            <Loader2 v-if="creating" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <DangerConfirmDialog
      v-model:open="deleteOpen"
      :title="`${t('mqUi.delete')} Pulsar ${t('mqUi.topic')}`"
      :details="activeTopic"
      :confirm-label="deleting ? `${t('mqUi.delete')}...` : t('mqUi.delete')"
      @confirm="deleteTopic"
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
