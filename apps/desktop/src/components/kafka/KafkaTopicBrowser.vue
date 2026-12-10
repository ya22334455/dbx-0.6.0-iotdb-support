<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Activity, Copy, Loader2, Pause, Play, Plus, RefreshCw, Send, StopCircle, Trash2 } from "@lucide/vue";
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
import { copyToClipboard } from "@/lib/clipboard";
import { buildOpsDangerDetails, describeConnectionRisk } from "@/lib/opsDanger";
import { connectionOpsLinkLabel } from "@/lib/connectionPresentation";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useConnectionStore } from "@/stores/connectionStore";
import type {
  KafkaAclBinding,
  KafkaClusterHealth,
  KafkaConsumerGroupLag,
  KafkaMessage,
  KafkaTopicConfigEntry,
  KafkaTopicMetadata,
} from "@/lib/tauri";
import type { MqResourceListItem } from "@/components/mq/mqResourceList";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { useMqMessageSelection } from "@/components/mq/useMqMessageSelection";
import { useToast } from "@/composables/useToast";
import { useAutoRefresh } from "@/composables/useAutoRefresh";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const connectionStore = useConnectionStore();
const {
  unlockOpen,
  unlockDetails,
  lastGateMessage,
  productionProtectionEnabled,
  writeStatus,
  ensureOpsWriteAllowed,
  confirmProductionUnlock,
} = useProductionOpsWriteGate();
const props = defineProps<{
  connectionId: string;
  topic: string;
}>();

const { toast } = useToast();
const { t } = useI18n();
const { sizes: kafkaMainSizes, onResized: onKafkaMainResized } = useSplitPaneSizes("dbx-split:kafka-main", [32, 68]);
const { sizes: kafkaMsgSizes, onResized: onKafkaMsgResized } = useSplitPaneSizes("dbx-split:kafka-msg", [55, 45]);

const metadata = ref<KafkaTopicMetadata | null>(null);
const topicConfigs = ref<KafkaTopicConfigEntry[]>([]);
const loadingTopicConfigs = ref(false);
const topicConfigError = ref("");
const topicConfigFilter = ref("");
const showDefaultConfigs = ref(false);
const clusterHealthOpen = ref(false);
const clusterHealth = ref<KafkaClusterHealth | null>(null);
const loadingClusterHealth = ref(false);
const clusterHealthError = ref("");
const includeInternalTopics = ref(false);
const selectedBrokerId = ref<number | null>(null);
const brokerConfigs = ref<KafkaTopicConfigEntry[]>([]);
const loadingBrokerConfigs = ref(false);
const brokerConfigError = ref("");
const acls = ref<KafkaAclBinding[]>([]);
const loadingAcls = ref(false);
const aclError = ref("");
const aclResourceType = ref("any");
const aclResourceName = ref("");

const messages = ref<KafkaMessage[]>([]);
const loadingMetadata = ref(false);
const loadingMessages = ref(false);
const consumeCancelled = ref(false);
const consumePulled = ref(0);
const consumeLimit = ref(0);
const producing = ref(false);
const createTopicOpen = ref(false);
const creatingTopic = ref(false);
const deleteTopicOpen = ref(false);
const deletingTopic = ref(false);
const error = ref("");
const selectedPartition = ref("all");
const consumeStartMode = ref<"earliest" | "latest" | "custom">("earliest");
const offsetInput = ref("");
const limitInput = ref("50");
const produceKey = ref("");
const producePayload = ref("");
const producePartition = ref("");
const produceHeaders = ref("");
const replayOpen = ref(false);

const replaying = ref(false);
const replayTargetTopic = ref("");
const replayLimit = ref("20");
const replayPreservePartition = ref(false);
const replayTargetPartition = ref("");
const newTopicName = ref("");
const newTopicPartitions = ref("1");
const newTopicReplication = ref("1");
const messageAutoRefresh = useAutoRefresh(refreshMessages, {
  defaultIntervalMs: 5000,
  minMs: 3000,
  canRun: () => !!props.topic.trim(),
});

const partitionOptions = computed(() => metadata.value?.partitions.map((partition) => partition.partition) ?? []);
const filteredTopicConfigs = computed(() => {
  const query = topicConfigFilter.value.trim().toLowerCase();
  return topicConfigs.value.filter((entry) => {
    if (!showDefaultConfigs.value && entry.is_default) return false;
    if (!query) return true;
    return (
      entry.name.toLowerCase().includes(query) ||
      (entry.value || "").toLowerCase().includes(query) ||
      entry.source.toLowerCase().includes(query)
    );
  });
});

const partitionItems = computed<MqResourceListItem[]>(() => [
  {
    key: "all",
    label: t("kafkaBrowser.allPartitions"),
    description: props.topic,
    meta: [t("mqUi.partitionsWithCount", { count: metadata.value?.partitions.length ?? 0 })],
  },
  ...(metadata.value?.partitions.map((partition) => {
    const under = partition.isr.length < partition.replicas.length || partition.leader < 0;
    return {
      key: String(partition.partition),
      label: `${t("mqUi.partition")} ${partition.partition}`,
      description: `leader ${partition.leader}${under ? " · under-replicated" : ""}`,
      meta: [
        `replicas ${partition.replicas.join(",") || "-"}`,
        `isr ${partition.isr.join(",") || "-"}`,
        `low ${partition.low_watermark}`,
        `high ${partition.high_watermark}`,
        `msgs ${Math.max(0, partition.high_watermark - partition.low_watermark)}`,
      ],
    };
  }) ?? []),
]);

const consumerGroupLags = ref<KafkaConsumerGroupLag[]>([]);
const loadingConsumerGroups = ref(false);
const selectedConsumerGroupId = ref("");
const consumerGroupFilter = ref("");
const minLagFilter = ref("");
const consumerGroupError = ref("");

const offsetResetOpen = ref(false);
const offsetResetMode = ref<"earliest" | "latest" | "offset">("earliest");
const offsetResetOffset = ref("");
const offsetResetLoading = ref(false);
const offsetResetError = ref("");

const filteredConsumerGroupLags = computed(() => {
  const groupQuery = consumerGroupFilter.value.trim().toLowerCase();
  const minLagRaw = minLagFilter.value.trim();
  const minLag = minLagRaw ? Number(minLagRaw) : null;
  return consumerGroupLags.value.filter((group) => {
    if (groupQuery && !group.group_id.toLowerCase().includes(groupQuery)) return false;
    if (minLag != null && Number.isFinite(minLag) && group.total_lag < minLag) return false;
    return true;
  });
});

const selectedConsumerGroup = computed(
  () => filteredConsumerGroupLags.value.find((group) => group.group_id === selectedConsumerGroupId.value) ?? null,
);

const messageEntries = computed<MqMessageEntry[]>(() =>
  messages.value.map((message, index) => ({
    id: `kafka:${message.topic}:${message.partition}:${message.offset}:${index}`,
    title: `${t("mqUi.partition")} ${message.partition} @ ${message.offset}`,
    subtitle: message.key ? `${t("mqUi.key")}: ${message.key}` : message.topic,
    payload: message.payload ?? "",
    encoding: message.payload_encoding,
    timestamp: message.timestamp ?? null,
    meta: [
      { label: t("mqUi.topic"), value: message.topic, monospace: true },
      { label: t("mqUi.partition"), value: message.partition },
      { label: t("mqUi.offset"), value: message.offset },
      { label: t("mqUi.key"), value: message.key, monospace: true },
    ],
    headers: message.headers.length ? message.headers : null,
    raw: message,
  })),
);
const { selectedMessageId, selectedMessage, selectMessage } = useMqMessageSelection(messageEntries);
const canUseSelectedMessageInPublisher = computed(() => {
  const message = selectedMessage.value?.raw as KafkaMessage | undefined;
  return (
    message?.payload_encoding === "utf8" &&
    (message.key == null || message.key_encoding === "utf8") &&
    message.headers.every((header) => header.value == null || header.value_encoding === "utf8")
  );
});

function parseOptionalNumber(value: string): number | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function parseHeaders() {
  const trimmed = produceHeaders.value.trim();
  if (!trimmed) return [];
  const parsed = JSON.parse(trimmed);
  if (!Array.isArray(parsed)) throw new Error(t("kafkaBrowser.headersArrayError"));
  return parsed.map((header) => ({
    key: String(header.key ?? ""),
    value: header.value == null ? null : String(header.value),
  }));
}

async function refreshMetadata() {
  loadingMetadata.value = true;
  error.value = "";
  try {
    metadata.value = await api.kafkaTopicMetadata(props.connectionId, props.topic);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMetadata.value = false;
  }
}

async function refreshTopicConfigs() {
  loadingTopicConfigs.value = true;
  topicConfigError.value = "";
  try {
    topicConfigs.value = await api.kafkaTopicConfigs(props.connectionId, props.topic);
  } catch (err) {
    topicConfigs.value = [];
    topicConfigError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingTopicConfigs.value = false;
  }
}

async function copyTopicConfigsMarkdown() {
  const lines = [
    `# Kafka Topic Config | ${props.topic}`,
    "",
    "| Name | Value | Source | ReadOnly | Default | Sensitive |",
    "| --- | --- | --- | --- | --- | --- |",
  ];
  for (const entry of filteredTopicConfigs.value) {
    const value = entry.is_sensitive ? "(sensitive)" : (entry.value ?? "-");
    lines.push(
      `| ${entry.name} | ${value} | ${entry.source || "-"} | ${entry.is_read_only} | ${entry.is_default} | ${entry.is_sensitive} |`,
    );
  }
  await copyToClipboard(lines.join("\n"));
  toast("已复制 Topic 配置 Markdown", 2000);
}

const kafkaConnectionRisk = computed(() => describeConnectionRisk(connectionStore.getConfig(props.connectionId)));
const kafkaWriteStatus = computed(() => writeStatus(props.connectionId));

async function openOffsetResetDialog() {
  if (!selectedConsumerGroupId.value.trim()) {
    toast("请先选择消费组", 2000);
    return;
  }
  offsetResetError.value = "";
  offsetResetOpen.value = true;
}

async function resetConsumerOffsets() {
  const groupId = selectedConsumerGroupId.value.trim();
  if (!groupId) {
    offsetResetError.value = "消费组不能为空";
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka Offset Reset",
      onUnlocked: () => {
        void resetConsumerOffsets();
      },
    })
  ) {
    return;
  }
  const mode = offsetResetMode.value;
  let offset: number | null = null;
  if (mode === "offset") {
    const parsed = Number(offsetResetOffset.value);
    if (!Number.isInteger(parsed) || parsed < 0) {
      offsetResetError.value = "自定义 Offset 必须是 >= 0 的整数";
      return;
    }
    offset = parsed;
  }
  const members = selectedConsumerGroup.value?.member_count ?? 0;
  const details = [
    `连接: ${connectionOpsLinkLabel(connectionStore.getConfig(props.connectionId), props.connectionId)}`,
    `Topic: ${props.topic}`,
    `Group: ${groupId}`,
    `模式: ${mode}`,
    offset == null ? null : `Offset: ${offset}`,
    `当前 members: ${members}`,
    members > 0 ? "该消费组当前仍有活跃成员，重置通常会失败。" : null,
  ]
    .filter(Boolean)
    .join("\n");
  if (!window.confirm(`确认重置消费组 Offset？\n${details}`)) return;

  offsetResetLoading.value = true;
  offsetResetError.value = "";
  try {
    const result = await api.kafkaResetConsumerOffsets(props.connectionId, {
      group_id: groupId,
      topic: props.topic,
      partitions: null,
      mode,
      offset,
    });
    toast(`已重置 ${result.partitions.length} 个分区 Offset`, 3000);
    offsetResetOpen.value = false;
    await refreshSelectedConsumerGroup();
  } catch (err) {
    offsetResetError.value = err instanceof Error ? err.message : String(err);
  } finally {
    offsetResetLoading.value = false;
  }
}

function buildLagMarkdown(): string {
  const lines = [
    `# Kafka 消费组 Lag`,
    "",
    `连接: ${connectionOpsLinkLabel(connectionStore.getConfig(props.connectionId), props.connectionId)}`,
    `Topic: ${props.topic}`,
    `环境: ${kafkaConnectionRisk.value.label}`,
    "",
    "| Group | State | Members | Total Lag | Partitions |",
    "| --- | --- | ---: | ---: | ---: |",
  ];
  for (const group of filteredConsumerGroupLags.value) {
    lines.push(
      `| ${group.group_id} | ${group.state || "-"} | ${group.member_count ?? "-"} | ${group.total_lag} | ${group.partitions?.length ?? 0} |`,
    );
  }
  if (selectedConsumerGroup.value) {
    lines.push("", `## Group ${selectedConsumerGroup.value.group_id}`, "");
    lines.push("| Topic | Partition | Committed | High | Lag |", "| --- | ---: | ---: | ---: | ---: |");
    for (const part of selectedConsumerGroup.value.partitions || []) {
      lines.push(
        `| ${part.topic} | ${part.partition} | ${part.committed_offset ?? "-"} | ${part.high_watermark ?? "-"} | ${part.lag ?? "-"} |`,
      );
    }
  }
  return lines.join("\n");
}

async function copyLagMarkdown() {
  await copyToClipboard(buildLagMarkdown());
  toast("已复制 Lag Markdown", 2000);
}

async function refreshConsumerGroupLags(options?: { groupId?: string | null }) {
  loadingConsumerGroups.value = true;
  consumerGroupError.value = "";
  try {
    const groupId = options?.groupId?.trim() || null;
    const lags = await api.kafkaConsumerGroupLags(props.connectionId, {
      topic: props.topic,
      group_id: groupId,
    });
    consumerGroupLags.value = lags;
    if (selectedConsumerGroupId.value && !lags.some((group) => group.group_id === selectedConsumerGroupId.value)) {
      selectedConsumerGroupId.value = lags[0]?.group_id ?? "";
    } else if (!selectedConsumerGroupId.value && lags.length) {
      selectedConsumerGroupId.value = lags[0].group_id;
    }
  } catch (err) {
    consumerGroupLags.value = [];
    consumerGroupError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingConsumerGroups.value = false;
  }
}

function selectConsumerGroup(groupId: string) {
  selectedConsumerGroupId.value = groupId;
}

async function refreshSelectedConsumerGroup() {
  const groupId = selectedConsumerGroupId.value.trim();
  if (!groupId) {
    await refreshConsumerGroupLags();
    return;
  }
  loadingConsumerGroups.value = true;
  consumerGroupError.value = "";
  try {
    const lags = await api.kafkaConsumerGroupLags(props.connectionId, {
      topic: props.topic,
      group_id: groupId,
    });
    if (!lags.length) {
      consumerGroupError.value = t("kafkaBrowser.consumerGroupNotFound", { group: groupId });
      return;
    }
    const next = lags[0];
    const index = consumerGroupLags.value.findIndex((group) => group.group_id === groupId);
    if (index >= 0) {
      consumerGroupLags.value.splice(index, 1, next);
    } else {
      consumerGroupLags.value = [next, ...consumerGroupLags.value];
    }
    selectedConsumerGroupId.value = next.group_id;
  } catch (err) {
    consumerGroupError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingConsumerGroups.value = false;
  }
}

function formatLag(value: number | null | undefined) {
  if (value == null) return t("kafkaBrowser.lagUnknown");
  return String(value);
}

async function refreshMessages() {
  if (loadingMessages.value) return;
  loadingMessages.value = true;
  consumeCancelled.value = false;
  consumePulled.value = 0;
  error.value = "";
  const limit = parseOptionalNumber(limitInput.value) ?? 50;
  consumeLimit.value = limit;
  const partition = selectedPartition.value === "all" ? null : Number(selectedPartition.value);
  const batchSize = 50;
  try {
    const collected: KafkaMessage[] = [];
    if (partition == null) {
      const next = await api.kafkaConsumePreview(props.connectionId, {
        topic: props.topic,
        partition: null,
        offset: consumeStartMode.value === "custom" ? parseOptionalNumber(offsetInput.value) : null,
        start_mode: consumeStartMode.value,
        limit,
        timeout_ms: Math.min(30_000, Math.max(1500, limit * 40)),
      });
      if (!consumeCancelled.value) {
        collected.push(...next);
        consumePulled.value = collected.length;
        messages.value = collected;
      }
    } else {
      let remaining = limit;
      let mode: "earliest" | "latest" | "custom" = consumeStartMode.value;
      let offset = consumeStartMode.value === "custom" ? parseOptionalNumber(offsetInput.value) : null;
      while (remaining > 0 && !consumeCancelled.value) {
        const next = await api.kafkaConsumePreview(props.connectionId, {
          topic: props.topic,
          partition,
          offset,
          start_mode: mode,
          limit: Math.min(batchSize, remaining),
          timeout_ms: 1500,
        });
        if (consumeCancelled.value) break;
        if (next.length === 0) break;
        collected.push(...next);
        consumePulled.value = collected.length;
        messages.value = [...collected];
        remaining -= next.length;
        const last = next[next.length - 1];
        mode = "custom";
        offset = last.offset + 1;
      }
    }
  } catch (err) {
    if (!consumeCancelled.value) error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingMessages.value = false;
  }
}

function stopConsume() {
  consumeCancelled.value = true;
}

function selectPartition(item: MqResourceListItem) {
  if (selectedPartition.value === item.key) {
    void refreshMessages();
    return;
  }
  selectedPartition.value = item.key;
}

async function useStartMode(mode: "earliest" | "latest" | "custom") {
  consumeStartMode.value = mode;
  messages.value = [];
  await refreshMessages();
}

function useMessageInPublisher(entry: MqMessageEntry) {
  const message = entry.raw as KafkaMessage;
  produceKey.value = message.key ?? "";
  producePartition.value = String(message.partition);
  produceHeaders.value = JSON.stringify(message.headers);
  producePayload.value = message.payload ?? "";
}

const replayDangerDetails = computed(() =>
  buildOpsDangerDetails([
    `Topic: ${props.topic} -> ${replayTargetTopic.value || props.topic}`,
    `环境: ${kafkaConnectionRisk.value.label}`,
    `写状态: ${kafkaWriteStatus.value}`,
    `Limit: ${replayLimit.value}`,
    kafkaConnectionRisk.value.isProductionLike ? "注意：生产或环境未知连接的消息写入" : null,
    productionProtectionEnabled.value ? "生产写保护: 开启" : "生产写保护: 关闭",
  ]),
);

function openReplayDialogInternal() {
  replayTargetTopic.value = props.topic;
  replayLimit.value = limitInput.value || "20";
  replayPreservePartition.value = false;
  replayTargetPartition.value = selectedPartition.value === "all" ? "" : selectedPartition.value;
  replayOpen.value = true;
}

function openReplayDialog() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka 消息重放",
      onUnlocked: () => {
        openReplayDialogInternal();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  openReplayDialogInternal();
}

async function confirmReplay() {
  const targetTopic = replayTargetTopic.value.trim();
  if (!targetTopic) {
    error.value = t("kafkaBrowser.replayTargetRequired");
    return;
  }
  const limit = parseOptionalNumber(replayLimit.value) ?? 20;
  if (limit <= 0) {
    error.value = t("kafkaBrowser.replayLimitRequired");
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka 消息重放",
      onUnlocked: () => {
        void confirmReplay();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  replaying.value = true;
  error.value = "";
  try {
    const result = await api.kafkaReplayMessages(props.connectionId, {
      source_topic: props.topic,
      target_topic: targetTopic,
      partition: selectedPartition.value === "all" ? null : Number(selectedPartition.value),
      offset: consumeStartMode.value === "custom" ? parseOptionalNumber(offsetInput.value) : null,
      start_mode: consumeStartMode.value,
      limit,
      timeout_ms: 3000,
      preserve_partition: replayPreservePartition.value,
      target_partition: replayPreservePartition.value ? null : parseOptionalNumber(replayTargetPartition.value),
    });
    replayOpen.value = false;
    toast(
      t("kafkaBrowser.replayDone", {
        sent: result.sent,
        target: result.target_topic,
        source: result.source_topic,
      }),
    );
    await Promise.all([refreshMetadata(), refreshTopicConfigs(), refreshMessages(), refreshConsumerGroupLags()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    replaying.value = false;
  }
}

async function produceMessage() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka 消息发送",
      onUnlocked: () => {
        void produceMessage();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  producing.value = true;
  error.value = "";
  try {
    const result = await api.kafkaProduceMessage(props.connectionId, {
      topic: props.topic,
      key: produceKey.value.trim() || null,
      payload: producePayload.value,
      partition: parseOptionalNumber(producePartition.value),
      headers: parseHeaders(),
    });
    toast(t("kafkaBrowser.sentTo", { topic: result.topic, partition: result.partition, offset: result.offset }));
    producePayload.value = "";
    await Promise.all([refreshMetadata(), refreshTopicConfigs(), refreshMessages()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    producing.value = false;
  }
}

async function createTopic() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka 创建 Topic",
      onUnlocked: () => {
        void createTopic();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  creatingTopic.value = true;
  error.value = "";
  try {
    await api.kafkaCreateTopic(props.connectionId, {
      topic: newTopicName.value.trim(),
      partitions: parseOptionalNumber(newTopicPartitions.value) ?? 1,
      replication_factor: parseOptionalNumber(newTopicReplication.value) ?? 1,
    });
    createTopicOpen.value = false;
    toast(t("kafkaBrowser.topicCreated", { topic: newTopicName.value.trim() }));
    window.dispatchEvent(new CustomEvent("dbx-kafka-topics-changed", { detail: { connectionId: props.connectionId } }));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    creatingTopic.value = false;
  }
}

async function deleteTopic() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "Kafka 删除 Topic",
      onUnlocked: () => {
        void deleteTopic();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  deletingTopic.value = true;
  error.value = "";
  try {
    await api.kafkaDeleteTopic(props.connectionId, props.topic);
    deleteTopicOpen.value = false;
    toast(t("kafkaBrowser.topicDeleted", { topic: props.topic }));
    window.dispatchEvent(new CustomEvent("dbx-kafka-topics-changed", { detail: { connectionId: props.connectionId } }));
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deletingTopic.value = false;
  }
}

async function refreshClusterHealth() {
  loadingClusterHealth.value = true;
  clusterHealthError.value = "";
  try {
    clusterHealth.value = await api.kafkaClusterHealth(props.connectionId, {
      max_entries: 200,
      include_internal: includeInternalTopics.value,
    });
    if (selectedBrokerId.value == null && clusterHealth.value.brokers.length > 0) {
      selectedBrokerId.value = clusterHealth.value.brokers[0].id;
      await refreshBrokerConfigs();
    }
  } catch (err) {
    clusterHealth.value = null;
    clusterHealthError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingClusterHealth.value = false;
  }
}

async function openClusterHealth() {
  clusterHealthOpen.value = true;
  await Promise.all([refreshClusterHealth(), refreshAcls()]);
}

async function refreshBrokerConfigs() {
  if (selectedBrokerId.value == null) {
    brokerConfigs.value = [];
    return;
  }
  loadingBrokerConfigs.value = true;
  brokerConfigError.value = "";
  try {
    brokerConfigs.value = await api.kafkaBrokerConfigs(props.connectionId, selectedBrokerId.value);
  } catch (err) {
    brokerConfigs.value = [];
    brokerConfigError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingBrokerConfigs.value = false;
  }
}

async function refreshAcls() {
  loadingAcls.value = true;
  aclError.value = "";
  try {
    acls.value = await api.kafkaDescribeAcls(props.connectionId, {
      resource_type: aclResourceType.value || "any",
      resource_name: aclResourceName.value.trim() || null,
    });
  } catch (err) {
    acls.value = [];
    aclError.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingAcls.value = false;
  }
}

async function copyClusterHealthMarkdown() {
  const health = clusterHealth.value;
  if (!health) return;
  const lines = [
    "# Kafka 集群健康",
    "",
    `连接: ${connectionOpsLinkLabel(connectionStore.getConfig(props.connectionId), props.connectionId)}`,
    `Brokers: ${health.brokers.length}`,
    `Topics: ${health.topic_count} (internal ${health.internal_topic_count})`,
    `Partitions: ${health.partition_count}`,
    `Under-replicated: ${health.under_replicated_count}`,
    `Offline partitions: ${health.offline_partition_count}`,
    health.truncated ? "注意: under-replicated 列表已截断" : null,
    "",
    "## Brokers",
    ...health.brokers.map((b) => `- ${b.id} ${b.host}:${b.port}`),
    "",
    "## Under-replicated / Offline",
    ...health.under_replicated.map(
      (p) =>
        `- ${p.topic}[${p.partition}] leader=${p.leader} replicas=${p.replicas.join("/")} isr=${p.isr.join("/")}${p.offline ? " OFFLINE" : ""}`,
    ),
  ].filter((line) => line != null) as string[];
  await copyToClipboard(lines.join("\n"));
  toast("集群健康摘要已复制", 2000);
}

onMounted(async () => {
  await Promise.all([refreshMetadata(), refreshTopicConfigs()]);
  await Promise.all([refreshMessages(), refreshConsumerGroupLags()]);
});

watch(
  () => props.topic,
  async () => {
    messages.value = [];
    metadata.value = null;
    selectedPartition.value = "all";
    consumeStartMode.value = "earliest";
    offsetInput.value = "";
    newTopicName.value = "";
    consumerGroupLags.value = [];
    selectedConsumerGroupId.value = "";
    consumerGroupFilter.value = "";
    minLagFilter.value = "";
    consumerGroupError.value = "";
    await Promise.all([refreshMetadata(), refreshTopicConfigs()]);
    await Promise.all([refreshMessages(), refreshConsumerGroupLags()]);
  },
);

watch(selectedPartition, () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
  void refreshMessages();
});

watch([consumeStartMode, offsetInput, limitInput], () => {
  messages.value = [];
  messageAutoRefresh.restartIfEnabled();
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="min-h-10 shrink-0 border-b flex flex-wrap items-center gap-2 px-3 py-1.5">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">{{ topic }}</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ t("kafkaBrowser.partitionsCount", { count: metadata?.partitions.length ?? 0 }) }}
        </Badge>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
          {{ messageAutoRefresh.enabled.value ? t("mqUi.autoRefreshOn") : t("mqUi.autoRefreshOff") }}
        </Badge>
      </div>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loadingMetadata" @click="refreshMetadata">
        <Loader2 v-if="loadingMetadata" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        {{ t("mqUi.refresh") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="openClusterHealth">
        <Activity class="h-3.5 w-3.5" />
        集群健康
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="openReplayDialog">
        <Send class="h-3.5 w-3.5" />
        {{ t("kafkaBrowser.replayAction") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="createTopicOpen = true">
        <Plus class="h-3.5 w-3.5" />
        {{ t("mqUi.topic") }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5 text-destructive" @click="deleteTopicOpen = true">
        <Trash2 class="h-3.5 w-3.5" />
      </Button>
    </div>

    <div
      v-if="error"
      class="flex max-h-24 shrink-0 items-start gap-2 overflow-auto border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <span class="min-w-0 flex-1 break-all">{{ error }}</span>
      <button
        type="button"
        class="shrink-0 rounded px-1.5 text-xs leading-none hover:bg-destructive/15"
        title="关闭报错提示"
        @click="error = ''"
      >
        ×
      </button>
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onKafkaMainResized">
      <Pane :size="kafkaMainSizes[0]" :min-size="18" class="min-h-0">
        <div class="h-full min-h-0 border-r flex flex-col">
          <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">
            {{ t("mqUi.overviewPanelTitle") }}
          </div>
          <MqResourceList
            class="min-h-0 max-h-[30%] shrink-0"
            :title="t('mqUi.partition')"
            :items="partitionItems"
            :active-key="selectedPartition"
            :loading="loadingMetadata"
            @select="selectPartition"
          />
          <div class="min-h-0 max-h-[28%] shrink-0 flex flex-col border-t">
            <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center justify-between gap-2">
              <span>Topic 配置（只读）</span>
              <div class="flex items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  :disabled="filteredTopicConfigs.length === 0"
                  title="复制配置 Markdown"
                  @click="copyTopicConfigsMarkdown"
                >
                  <Copy class="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  :disabled="loadingTopicConfigs"
                  @click="refreshTopicConfigs"
                >
                  <Loader2 v-if="loadingTopicConfigs" class="h-3.5 w-3.5 animate-spin" />
                  <RefreshCw v-else class="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>
            <div class="shrink-0 border-b px-2 py-1.5 flex flex-wrap items-center gap-2">
              <Input v-model="topicConfigFilter" class="h-6 w-36 text-[11px]" placeholder="筛选配置名" />
              <label class="inline-flex items-center gap-1 text-[11px] text-muted-foreground">
                <input v-model="showDefaultConfigs" type="checkbox" class="h-3 w-3 accent-primary" />
                显示默认值
              </label>
              <span class="text-[11px] text-muted-foreground">
                {{ filteredTopicConfigs.length }}/{{ topicConfigs.length }}
              </span>
            </div>
            <div
              v-if="topicConfigError"
              class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-2 py-1 text-[11px] text-destructive"
            >
              {{ topicConfigError }}
            </div>
            <div class="min-h-0 flex-1 overflow-auto">
              <table class="w-full border-collapse text-[11px]">
                <thead class="sticky top-0 bg-muted/80 backdrop-blur">
                  <tr class="border-b text-left text-muted-foreground">
                    <th class="px-2 py-1 font-medium">Name</th>
                    <th class="px-2 py-1 font-medium">Value</th>
                    <th class="px-2 py-1 font-medium">Source</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-if="!loadingTopicConfigs && filteredTopicConfigs.length === 0">
                    <td colspan="3" class="px-2 py-4 text-center text-muted-foreground">
                      {{ showDefaultConfigs ? "无配置" : "无非默认配置（可勾选显示默认值）" }}
                    </td>
                  </tr>
                  <tr v-for="entry in filteredTopicConfigs" :key="entry.name" class="border-b hover:bg-muted/30">
                    <td class="px-2 py-1 font-mono align-top">
                      {{ entry.name }}
                      <span v-if="entry.is_read_only" class="ml-1 text-[10px] text-muted-foreground">RO</span>
                    </td>
                    <td class="px-2 py-1 font-mono align-top break-all">
                      {{ entry.is_sensitive ? "(sensitive)" : (entry.value ?? "-") }}
                    </td>
                    <td class="px-2 py-1 font-mono align-top text-muted-foreground">{{ entry.source || "-" }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>
          <div class="min-h-0 flex-1 flex flex-col border-t">
            <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center justify-between gap-2">
              <span>{{ t("kafkaBrowser.consumerGroupLagTitle") }}</span>
              <div class="flex items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  :disabled="filteredConsumerGroupLags.length === 0"
                  title="复制 Lag Markdown"
                  @click="copyLagMarkdown"
                >
                  <Copy class="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5"
                  :disabled="loadingConsumerGroups"
                  @click="refreshConsumerGroupLags()"
                >
                  <Loader2 v-if="loadingConsumerGroups" class="h-3.5 w-3.5 animate-spin" />
                  <RefreshCw v-else class="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  class="h-6 px-1.5 text-[11px]"
                  :disabled="loadingConsumerGroups || !selectedConsumerGroupId"
                  @click="refreshSelectedConsumerGroup"
                >
                  {{ t("kafkaBrowser.refreshGroup") }}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  class="h-7 gap-1.5 px-2 text-xs"
                  :disabled="!selectedConsumerGroupId || offsetResetLoading"
                  @click="openOffsetResetDialog"
                >
                  重置 Offset
                </Button>
              </div>
            </div>
            <div class="shrink-0 border-b px-2 py-1.5 flex flex-col gap-1.5">
              <Input
                v-model="consumerGroupFilter"
                class="h-7 text-xs"
                :placeholder="t('kafkaBrowser.filterGroupPlaceholder')"
              />
              <Input
                v-model="minLagFilter"
                class="h-7 text-xs"
                :placeholder="t('kafkaBrowser.filterMinLagPlaceholder')"
              />
            </div>
            <div
              v-if="consumerGroupError"
              class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive"
            >
              {{ consumerGroupError }}
            </div>
            <div class="min-h-0 flex-1 overflow-auto">
              <div
                v-if="!loadingConsumerGroups && filteredConsumerGroupLags.length === 0"
                class="px-3 py-4 text-[11px] text-muted-foreground"
              >
                {{ t("kafkaBrowser.noConsumerGroups") }}
              </div>
              <button
                v-for="group in filteredConsumerGroupLags"
                :key="group.group_id"
                type="button"
                class="w-full border-b px-3 py-2 text-left hover:bg-muted/40"
                :class="selectedConsumerGroupId === group.group_id ? 'bg-muted/60' : ''"
                @click="selectConsumerGroup(group.group_id)"
              >
                <div class="flex items-center justify-between gap-2">
                  <span class="truncate font-mono text-xs">{{ group.group_id }}</span>
                  <Badge variant="outline" class="h-5 shrink-0 px-1.5 text-[10px]"> lag {{ group.total_lag }} </Badge>
                </div>
                <div class="mt-1 flex flex-wrap gap-x-2 gap-y-0.5 text-[10px] text-muted-foreground">
                  <span>{{ group.state }}</span>
                  <span>{{ t("kafkaBrowser.members", { count: group.member_count }) }}</span>
                  <span>{{ t("kafkaBrowser.knownPartitions", { count: group.known_partition_count }) }}</span>
                  <span v-if="group.unknown_partition_count">
                    {{ t("kafkaBrowser.unknownPartitions", { count: group.unknown_partition_count }) }}
                  </span>
                </div>
              </button>
            </div>
            <div v-if="selectedConsumerGroup" class="shrink-0 max-h-40 overflow-auto border-t bg-muted/10">
              <div class="px-3 py-1.5 text-[11px] font-medium text-muted-foreground">
                {{ t("kafkaBrowser.partitionLagDetail") }}
              </div>
              <div
                v-for="partition in selectedConsumerGroup.partitions"
                :key="partition.partition"
                class="flex items-center justify-between gap-2 border-t px-3 py-1 text-[11px] font-mono"
              >
                <span>p{{ partition.partition }}</span>
                <span class="text-muted-foreground">
                  {{ formatLag(partition.committed_offset) }} → {{ partition.high_watermark }}
                </span>
                <span>{{ formatLag(partition.lag) }}</span>
              </div>
            </div>
          </div>
        </div>
      </Pane>
      <Pane :size="kafkaMainSizes[1]" :min-size="35" class="min-h-0">
        <div class="h-full min-h-0 flex flex-col">
          <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center">
            {{ t("mqUi.browsePanelTitle") }}
          </div>
          <div
            class="shrink-0 border-b px-3 py-2 flex flex-wrap items-center gap-2 bg-muted/20 text-[11px] text-muted-foreground"
          >
            <Badge variant="outline" class="h-5 px-1.5">{{ t("kafkaBrowser.selectedTopic") }}: {{ topic }}</Badge>
            <Badge variant="outline" class="h-5 px-1.5">
              {{ t("kafkaBrowser.selectedPartition") }}:
              {{ selectedPartition === "all" ? t("kafkaBrowser.allPartitions") : selectedPartition }}
            </Badge>
            <Badge variant="outline" class="h-5 px-1.5">
              {{ t("kafkaBrowser.selectedStartMode") }}:
              {{
                consumeStartMode === "latest"
                  ? t("kafkaBrowser.startModeLatest")
                  : consumeStartMode === "custom"
                    ? t("kafkaBrowser.startModeCustom")
                    : t("kafkaBrowser.startModeEarliest")
              }}
            </Badge>
            <Badge variant="outline" class="h-5 px-1.5">{{ t("mqUi.currentMessages") }}: {{ messages.length }}</Badge>
          </div>
          <div class="min-h-14 shrink-0 border-b px-3 py-1.5 flex flex-wrap items-end gap-2">
            <div class="flex w-32 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("kafkaBrowser.partitionField") }}</span>
              <Select v-model="selectedPartition">
                <SelectTrigger class="h-7" :aria-label="t('kafkaBrowser.partitionField')">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="all">{{ t("kafkaBrowser.allPartitions") }}</SelectItem>
                  <SelectItem v-for="partition in partitionOptions" :key="partition" :value="String(partition)">
                    {{ partition }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("kafkaBrowser.readPositionField")
              }}</span>
              <div class="flex items-center gap-1 rounded-md border border-input bg-background p-0.5">
                <Button
                  size="sm"
                  class="h-6 px-2 text-xs"
                  :variant="consumeStartMode === 'earliest' ? 'default' : 'ghost'"
                  @click="useStartMode('earliest')"
                >
                  {{ t("kafkaBrowser.startModeEarliest") }}
                </Button>
                <Button
                  size="sm"
                  class="h-6 px-2 text-xs"
                  :variant="consumeStartMode === 'latest' ? 'default' : 'ghost'"
                  @click="useStartMode('latest')"
                >
                  {{ t("kafkaBrowser.startModeLatest") }}
                </Button>
                <Button
                  size="sm"
                  class="h-6 px-2 text-xs"
                  :variant="consumeStartMode === 'custom' ? 'default' : 'ghost'"
                  @click="useStartMode('custom')"
                >
                  {{ t("kafkaBrowser.startModeCustom") }}
                </Button>
              </div>
            </div>
            <div v-if="consumeStartMode === 'custom'" class="flex w-28 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("kafkaBrowser.customOffsetField")
              }}</span>
              <Input v-model="offsetInput" class="h-7" :aria-label="t('kafkaBrowser.customOffsetField')" />
            </div>
            <div class="flex w-24 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("kafkaBrowser.readCountField") }}</span>
              <Input v-model="limitInput" class="h-7" :aria-label="t('kafkaBrowser.readCountField')" />
            </div>
            <div class="flex w-32 flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("kafkaBrowser.refreshIntervalField")
              }}</span>
              <Input
                v-model="messageAutoRefresh.intervalMs.value"
                class="h-7"
                :aria-label="t('kafkaBrowser.refreshIntervalField')"
              />
            </div>
            <Button
              v-if="loadingMessages"
              variant="outline"
              size="sm"
              class="h-7 gap-1.5"
              @click="stopConsume"
            >
              <StopCircle class="h-3.5 w-3.5" />
              {{ t("kafkaBrowser.consumeStop") }}
            </Button>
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
          </div>
          <JobProgressPanel
            v-if="loadingMessages || consumePulled > 0"
            class="px-1"
            compact
            :rows-done="consumePulled"
            :total-rows="consumeLimit"
            :status="loadingMessages ? 'Running' : consumeCancelled ? 'Cancelled' : 'Done'"
            :running-label="t('kafkaBrowser.consumeProgress')"
            :extra-label="t('kafkaBrowser.consumePulled', { count: consumePulled })"
            hide-rows
          />
          <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onKafkaMsgResized">
            <Pane :size="kafkaMsgSizes[0]" :min-size="25" class="min-h-0">
              <MqMessageList
                :title="t('mqUi.messageListTitle')"
                :messages="messageEntries"
                :active-id="selectedMessageId"
                :loading="loadingMessages"
                @select="selectMessage"
              />
            </Pane>
            <Pane :size="kafkaMsgSizes[1]" :min-size="22" class="min-h-0">
              <MqMessageInspector
                class="h-full min-h-0 border-l"
                :message="selectedMessage"
                :title="t('mqUi.messageDetailTitle')"
                :show-publisher-action="canUseSelectedMessageInPublisher"
                @use-in-publisher="useMessageInPublisher"
              />
            </Pane>
          </Splitpanes>
          <div class="shrink-0 border-t bg-muted/10 p-2">
            <div class="mb-2 flex min-w-0 flex-wrap items-center gap-2">
              <span class="text-xs font-medium">{{ t("kafkaBrowser.producePanelTitle") }}</span>
              <Badge variant="outline" class="h-5 max-w-full px-1.5 text-[11px]">
                {{ t("kafkaBrowser.selectedTopic") }}:
                <span class="ml-1 truncate font-mono">{{ topic }}</span>
              </Badge>
            </div>
            <div
              class="grid grid-cols-1 items-end gap-2 lg:grid-cols-[minmax(120px,0.8fr)_120px_minmax(160px,1fr)_auto]"
            >
              <div class="flex min-w-0 flex-col gap-1">
                <span class="text-[11px] font-medium text-muted-foreground">{{
                  t("kafkaBrowser.produceKeyLabel")
                }}</span>
                <Input
                  v-model="produceKey"
                  class="h-8"
                  :aria-label="t('kafkaBrowser.produceKeyLabel')"
                  :placeholder="t('kafkaBrowser.produceKeyPlaceholder')"
                />
              </div>
              <div class="flex flex-col gap-1">
                <span class="text-[11px] font-medium text-muted-foreground">{{
                  t("kafkaBrowser.producePartitionLabel")
                }}</span>
                <Input
                  v-model="producePartition"
                  class="h-8"
                  :aria-label="t('kafkaBrowser.producePartitionLabel')"
                  :placeholder="t('kafkaBrowser.producePartitionPlaceholder')"
                />
              </div>
              <div class="flex min-w-0 flex-col gap-1">
                <span class="text-[11px] font-medium text-muted-foreground">{{
                  t("kafkaBrowser.produceHeadersLabel")
                }}</span>
                <Input
                  v-model="produceHeaders"
                  class="h-8"
                  :aria-label="t('kafkaBrowser.produceHeadersLabel')"
                  :placeholder="t('kafkaBrowser.produceHeadersPlaceholder')"
                />
              </div>
              <Button class="h-8 gap-1.5" :disabled="producing || !producePayload" @click="produceMessage">
                <Loader2 v-if="producing" class="h-4 w-4 animate-spin" />
                <Send v-else class="h-4 w-4" />
                {{ t("mqUi.send") }}
              </Button>
            </div>
            <div class="mt-2 flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("kafkaBrowser.producePayloadLabel")
              }}</span>
              <textarea
                v-model="producePayload"
                class="h-16 w-full resize-y rounded-md border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                :aria-label="t('kafkaBrowser.producePayloadLabel')"
                :placeholder="t('kafkaBrowser.producePayloadPlaceholder')"
              />
            </div>
          </div>
        </div>
      </Pane>
    </Splitpanes>

    <Dialog v-model:open="createTopicOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ t("mqUi.create") }} Kafka {{ t("mqUi.topic") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3">
          <Input v-model="newTopicName" :placeholder="t('mqUi.topic')" />
          <div class="grid grid-cols-2 gap-2">
            <Input v-model="newTopicPartitions" :placeholder="t('mqUi.partitions')" />
            <Input v-model="newTopicReplication" :placeholder="t('mqUi.replication')" />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="createTopicOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="creatingTopic || !newTopicName.trim()" @click="createTopic">
            <Loader2 v-if="creatingTopic" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("mqUi.create") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="replayOpen">
      <DialogContent class="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{{ t("kafkaBrowser.replayTitle") }}</DialogTitle>
        </DialogHeader>
        <div class="space-y-3 text-sm">
          <div class="rounded-md border bg-muted/20 px-3 py-2 text-xs text-muted-foreground space-y-1">
            <div>
              {{ t("kafkaBrowser.replaySource") }}:
              <span class="font-mono text-foreground">{{ topic }}</span>
            </div>
            <div>
              {{ t("kafkaBrowser.replayRange") }}:
              <span class="text-foreground">
                {{
                  consumeStartMode === "latest"
                    ? t("kafkaBrowser.startModeLatest")
                    : consumeStartMode === "custom"
                      ? `${t("kafkaBrowser.startModeCustom")} ${offsetInput || "-"}`
                      : t("kafkaBrowser.startModeEarliest")
                }}
                /
                {{
                  selectedPartition === "all"
                    ? t("kafkaBrowser.allPartitions")
                    : `${t("mqUi.partition")} ${selectedPartition}`
                }}
              </span>
            </div>
            <div>{{ t("kafkaBrowser.replayLimitHint") }}</div>
            <div class="whitespace-pre-wrap text-foreground">{{ replayDangerDetails }}</div>
          </div>
          <div class="flex flex-col gap-1">
            <span class="text-[11px] font-medium text-muted-foreground">{{ t("kafkaBrowser.replayTargetTopic") }}</span>
            <Input v-model="replayTargetTopic" class="h-8" :placeholder="t('mqUi.topic')" />
          </div>
          <div class="grid grid-cols-2 gap-2">
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{ t("kafkaBrowser.replayLimit") }}</span>
              <Input v-model="replayLimit" class="h-8" />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-[11px] font-medium text-muted-foreground">{{
                t("kafkaBrowser.replayTargetPartition")
              }}</span>
              <Input
                v-model="replayTargetPartition"
                class="h-8"
                :disabled="replayPreservePartition"
                :placeholder="t('kafkaBrowser.producePartitionPlaceholder')"
              />
            </div>
          </div>
          <label class="flex items-center gap-2 text-xs">
            <input v-model="replayPreservePartition" type="checkbox" class="h-3.5 w-3.5" />
            {{ t("kafkaBrowser.replayPreservePartition") }}
          </label>
        </div>
        <DialogFooter>
          <Button variant="outline" :disabled="replaying" @click="replayOpen = false">{{ t("mqUi.cancel") }}</Button>
          <Button :disabled="replaying || !replayTargetTopic.trim()" @click="confirmReplay">
            <Loader2 v-if="replaying" class="mr-2 h-4 w-4 animate-spin" />
            {{ t("kafkaBrowser.replayConfirm") }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="offsetResetOpen">
      <DialogContent class="sm:max-w-[480px]">
        <DialogHeader>
          <DialogTitle>重置消费组 Offset</DialogTitle>
        </DialogHeader>
        <div class="space-y-3 text-sm">
          <div class="text-xs text-muted-foreground">
            Topic: {{ topic }} · Group: {{ selectedConsumerGroupId || "-" }} · 环境:
            {{ kafkaConnectionRisk.label }}
          </div>
          <div class="flex flex-wrap gap-2">
            <Button
              size="sm"
              class="h-7"
              :variant="offsetResetMode === 'earliest' ? 'default' : 'outline'"
              @click="offsetResetMode = 'earliest'"
              >Earliest</Button
            >
            <Button
              size="sm"
              class="h-7"
              :variant="offsetResetMode === 'latest' ? 'default' : 'outline'"
              @click="offsetResetMode = 'latest'"
              >Latest</Button
            >
            <Button
              size="sm"
              class="h-7"
              :variant="offsetResetMode === 'offset' ? 'default' : 'outline'"
              @click="offsetResetMode = 'offset'"
              >自定义</Button
            >
          </div>
          <Input
            v-if="offsetResetMode === 'offset'"
            v-model="offsetResetOffset"
            class="h-8"
            placeholder="绝对 Offset，例如 0"
          />
          <div v-if="offsetResetError" class="text-xs text-destructive">{{ offsetResetError }}</div>
          <div class="text-[11px] text-muted-foreground">
            活跃消费组会返回真实错误，不会伪造成功。默认重置当前 Topic 全部分区。
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="offsetResetOpen = false">取消</Button>
          <Button :disabled="offsetResetLoading" @click="resetConsumerOffsets">
            <Loader2 v-if="offsetResetLoading" class="mr-1.5 h-3.5 w-3.5 animate-spin" />
            确认重置
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="clusterHealthOpen">
      <DialogContent class="sm:max-w-[960px]">
        <DialogHeader>
          <DialogTitle class="flex items-center gap-2"><Activity class="h-4 w-4" />Kafka 集群健康</DialogTitle>
        </DialogHeader>
        <div class="space-y-3 max-h-[70vh] overflow-auto pr-1">
          <div class="flex flex-wrap items-center gap-2">
            <Button size="sm" class="h-7 gap-1" :disabled="loadingClusterHealth" @click="refreshClusterHealth">
              <Loader2 v-if="loadingClusterHealth" class="h-3.5 w-3.5 animate-spin" />
              <RefreshCw v-else class="h-3.5 w-3.5" />
              刷新
            </Button>
            <Button
              size="sm"
              variant="outline"
              class="h-7 gap-1"
              :disabled="!clusterHealth"
              @click="copyClusterHealthMarkdown"
            >
              <Copy class="h-3.5 w-3.5" />
              复制摘要
            </Button>
            <label class="flex items-center gap-1.5 text-xs text-muted-foreground">
              <input v-model="includeInternalTopics" type="checkbox" @change="refreshClusterHealth" />
              含内部 Topic
            </label>
          </div>
          <div
            v-if="clusterHealthError"
            class="rounded border border-destructive/30 bg-destructive/10 px-2 py-1.5 text-xs text-destructive"
          >
            {{ clusterHealthError }}
          </div>
          <div v-if="clusterHealth" class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs">
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">Brokers</div>
              <div class="text-lg font-semibold">{{ clusterHealth.brokers.length }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">Topics</div>
              <div class="text-lg font-semibold">{{ clusterHealth.topic_count }}</div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">Under-replicated</div>
              <div class="text-lg font-semibold" :class="clusterHealth.under_replicated_count ? 'text-amber-600' : ''">
                {{ clusterHealth.under_replicated_count }}
              </div>
            </div>
            <div class="rounded border bg-muted/30 p-2">
              <div class="text-muted-foreground">Offline</div>
              <div
                class="text-lg font-semibold"
                :class="clusterHealth.offline_partition_count ? 'text-destructive' : ''"
              >
                {{ clusterHealth.offline_partition_count }}
              </div>
            </div>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div class="rounded border">
              <div class="border-b px-2 py-1.5 text-xs font-medium">Brokers</div>
              <div class="max-h-40 overflow-auto">
                <button
                  v-for="broker in clusterHealth?.brokers || []"
                  :key="broker.id"
                  class="flex w-full items-center justify-between border-b px-2 py-1.5 text-left text-xs hover:bg-muted/40"
                  :class="selectedBrokerId === broker.id ? 'bg-muted/50' : ''"
                  @click="
                    selectedBrokerId = broker.id;
                    refreshBrokerConfigs();
                  "
                >
                  <span class="font-mono">{{ broker.id }} · {{ broker.host }}:{{ broker.port }}</span>
                </button>
              </div>
            </div>
            <div class="rounded border">
              <div class="border-b px-2 py-1.5 text-xs font-medium flex items-center justify-between">
                <span>Broker Configs {{ selectedBrokerId == null ? "" : "#" + selectedBrokerId }}</span>
                <Loader2 v-if="loadingBrokerConfigs" class="h-3.5 w-3.5 animate-spin" />
              </div>
              <div v-if="brokerConfigError" class="px-2 py-1.5 text-xs text-destructive">{{ brokerConfigError }}</div>
              <div class="max-h-40 overflow-auto font-mono text-[11px]">
                <div v-for="entry in brokerConfigs" :key="entry.name" class="border-b px-2 py-1">
                  <div class="font-medium">{{ entry.name }}</div>
                  <div class="text-muted-foreground break-all">
                    {{ entry.is_sensitive ? "***" : (entry.value ?? "-") }}
                  </div>
                </div>
                <div
                  v-if="!loadingBrokerConfigs && !brokerConfigError && brokerConfigs.length === 0"
                  class="px-2 py-3 text-muted-foreground"
                >
                  无配置或未选择 Broker
                </div>
              </div>
            </div>
          </div>

          <div class="rounded border">
            <div class="border-b px-2 py-1.5 text-xs font-medium">Under-replicated / Offline Partitions</div>
            <div class="max-h-40 overflow-auto text-xs">
              <div
                v-for="item in clusterHealth?.under_replicated || []"
                :key="item.topic + ':' + item.partition"
                class="border-b px-2 py-1.5 font-mono"
              >
                <span :class="item.offline ? 'text-destructive' : 'text-amber-700'"
                  >{{ item.topic }}[{{ item.partition }}]</span
                >
                leader={{ item.leader }} replicas={{ item.replicas.join("/") || "-" }} isr={{
                  item.isr.join("/") || "-"
                }}
                <Badge v-if="item.offline" variant="outline" class="ml-1 h-4 text-[10px]">OFFLINE</Badge>
              </div>
              <div
                v-if="clusterHealth && clusterHealth.under_replicated.length === 0"
                class="px-2 py-3 text-muted-foreground"
              >
                无 under-replicated / offline 分区
              </div>
              <div v-if="clusterHealth?.truncated" class="px-2 py-1 text-[11px] text-muted-foreground">
                列表已截断，仅展示部分条目
              </div>
            </div>
          </div>

          <div class="rounded border">
            <div class="border-b px-2 py-1.5 text-xs font-medium flex flex-wrap items-center gap-2">
              <span>ACLs（只读）</span>
              <Select v-model="aclResourceType">
                <SelectTrigger class="h-7 w-36"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="any">any</SelectItem>
                  <SelectItem value="topic">topic</SelectItem>
                  <SelectItem value="group">group</SelectItem>
                  <SelectItem value="broker">broker</SelectItem>
                  <SelectItem value="transactional_id">transactional_id</SelectItem>
                </SelectContent>
              </Select>
              <Input v-model="aclResourceName" class="h-7 w-40 font-mono" placeholder="resource name" />
              <Button size="sm" class="h-7" :disabled="loadingAcls" @click="refreshAcls">查询</Button>
              <Loader2 v-if="loadingAcls" class="h-3.5 w-3.5 animate-spin" />
            </div>
            <div v-if="aclError" class="px-2 py-1.5 text-xs text-destructive whitespace-pre-wrap">{{ aclError }}</div>
            <div class="max-h-40 overflow-auto text-[11px] font-mono">
              <div v-for="(acl, idx) in acls" :key="idx" class="border-b px-2 py-1">
                {{ acl.permission_type }} {{ acl.operation }} {{ acl.resource_type }}:{{ acl.resource_name }} ({{
                  acl.pattern_type
                }}) principal={{ acl.principal }} host={{ acl.host }}
              </div>
              <div v-if="!loadingAcls && !aclError && acls.length === 0" class="px-2 py-3 text-muted-foreground">
                无 ACL 结果
              </div>
            </div>
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" @click="clusterHealthOpen = false">关闭</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />

    <DangerConfirmDialog
      v-model:open="deleteTopicOpen"
      :title="`${t('mqUi.delete')} Kafka ${t('mqUi.topic')}`"
      :details="topic"
      :confirm-label="deletingTopic ? `${t('mqUi.delete')}...` : t('mqUi.delete')"
      @confirm="deleteTopic"
    />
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
