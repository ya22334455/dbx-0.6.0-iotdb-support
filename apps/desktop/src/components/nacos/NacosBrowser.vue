<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  Bell,
  Braces,
  Copy,
  Download,
  FileText,
  Loader2,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Server,
  Square,
  Trash2,
  Upload,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import * as api from "@/lib/api";
import type {
  NacosConfigHistoryInfo,
  NacosConfigInfo,
  NacosConfigMutation,
  NacosConfigWatchEvent,
  NacosConfigWatchInfo,
  NacosInstanceMutation,
  NacosInstanceInfo,
  NacosNamespaceInfo,
  NacosServiceInfo,
} from "@/lib/api";
import NacosConfigEditor from "@/components/nacos/NacosConfigEditor.vue";
import NacosConfigReplaceDialog from "@/components/nacos/NacosConfigReplaceDialog.vue";
import { NACOS_CONFIG_TYPES, inferNacosConfigType, normalizeNacosConfigType } from "@/lib/nacosConfigType";
import { matchSnippet, splitHighlight } from "@/lib/nacosContentTools";
import { nacosConfigPageHasMore } from "@/lib/nacosConfigPage";
import { runTextToolAction, type TextToolAction } from "@/lib/textFormatters";
import { useI18n } from "vue-i18n";
import { useToast } from "@/composables/useToast";
import { useBatchJob } from "@/composables/useBatchJob";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";

const props = defineProps<{
  connectionId: string;
}>();

const { t } = useI18n();
const { toast } = useToast();
const { unlockOpen, unlockDetails, ensureOpsWriteAllowed, confirmProductionUnlock } = useProductionOpsWriteGate();
const {
  running: batchRunning,
  cancelled: batchCancelled,
  done: batchDone,
  total: batchTotal,
  label: batchLabel,
  begin: beginBatch,
  tick: tickBatch,
  stop: stopBatch,
  finish: finishBatch,
} = useBatchJob();
const { sizes: nacosMainSizes, onResized: onNacosMainResized } = useSplitPaneSizes("dbx-split:nacos-main", [24, 76]);
const { sizes: nacosConfigSizes, onResized: onNacosConfigResized } = useSplitPaneSizes(
  "dbx-split:nacos-config",
  [68, 32],
);
const { sizes: nacosServiceSizes, onResized: onNacosServiceResized } = useSplitPaneSizes(
  "dbx-split:nacos-service",
  [34, 66],
);

const namespaces = ref<NacosNamespaceInfo[]>([]);
const services = ref<NacosServiceInfo[]>([]);
const instances = ref<NacosInstanceInfo[]>([]);
const configs = ref<NacosConfigInfo[]>([]);
const configHistory = ref<NacosConfigHistoryInfo[]>([]);
const selectedHistory = ref<NacosConfigHistoryInfo | null>(null);
const selectedNamespaceId = ref("");
const namespaceFormOpen = ref(false);
const namespaceFormMode = ref<"create" | "edit">("create");
const namespaceFormId = ref("");
const namespaceFormName = ref("");
const namespaceFormDescription = ref("");
const groupName = ref("DEFAULT_GROUP");
const selectedServiceName = ref("");
const selectedServiceGroupName = ref("DEFAULT_GROUP");
const serviceFormOpen = ref(false);
const serviceNameDraft = ref("");
const serviceGroupDraft = ref("DEFAULT_GROUP");
const serviceProtectThreshold = ref(0);
const configDataIdFilter = ref("");
const configGroupFilter = ref("DEFAULT_GROUP");
const configContentFilter = ref("");
const configPageNo = ref(1);
const configPageSize = 100;
const configTotalCount = ref(0);
const configFetchedCount = ref(0);
const namespaceFilter = ref("");
const serviceNameFilter = ref("");
const replaceDialogOpen = ref(false);
const selectedConfig = ref<NacosConfigInfo | null>(null);
const activeWorkspaceTab = ref<"configs" | "services">("configs");
const editDataId = ref("");
const editGroup = ref("DEFAULT_GROUP");
const editType = ref("text");
const editContent = ref("");
const remoteConfigContent = ref<string | null>(null);
const remoteConfigDeleted = ref(false);
const remoteConfigChangedAt = ref<number | null>(null);
const activeConfigWatch = ref<NacosConfigWatchInfo | null>(null);
const configWatchStarting = ref(false);
const configWatchStopping = ref(false);
const configWatchError = ref("");
let unlistenConfigWatchEvents: (() => void) | null = null;
const cloneTargetNamespaceId = ref("");
const originalDataId = ref("");
const originalGroup = ref("DEFAULT_GROUP");
const originalType = ref("text");
const originalContent = ref("");
const loadingNamespaces = ref(false);
const savingNamespace = ref(false);
const deletingNamespace = ref(false);
const loadingServices = ref(false);
const savingService = ref(false);
const deletingServiceName = ref("");
const loadingInstances = ref(false);
const loadingConfigs = ref(false);
const loadingConfigContent = ref(false);
const loadingConfigHistory = ref(false);
const loadingHistoryContent = ref(false);
const exportingConfigs = ref(false);
const exportingConfigList = ref(false);
const importingConfigs = ref(false);
const cloningConfig = ref(false);
const copyingConfigList = ref(false);
const cloningNamespace = ref(false);
const cloneNamespaceFormOpen = ref(false);
const cloneNewNamespaceId = ref("");
const cloneNewNamespaceName = ref("");
const cloneNewNamespaceDescription = ref("");
const cloneAlsoCopyServices = ref(false);
const formattingConfig = ref(false);
const savingConfig = ref(false);
const rollingBackConfig = ref(false);
const deletingConfig = ref(false);
const mutatingInstanceKey = ref("");
const error = ref("");

type NacosConfigExportPayload = {
  version: 1;
  exported_at: string;
  namespace_id: string | null;
  namespace_label: string;
  configs: NacosConfigMutation[];
};

const selectedNamespaceLabel = computed(() => {
  const ns = namespaces.value.find((item) => item.namespace_id === selectedNamespaceId.value);
  return ns?.name || "public";
});

const canMutateSelectedNamespace = computed(() => selectedNamespaceId.value.trim().length > 0);

const cloneNamespaceOptions = computed(() => namespaces.value);

const configDiffPreview = computed(() => buildConfigDiffPreview(originalContent.value, editContent.value));
const remoteConfigDiff = computed(() =>
  remoteConfigContent.value == null ? null : buildConfigDiffPreview(editContent.value, remoteConfigContent.value),
);

const historyDiffPreview = computed(() =>
  buildConfigDiffPreview(editContent.value, selectedHistory.value?.content || ""),
);

const hasConfigChanges = computed(
  () =>
    editDataId.value !== originalDataId.value ||
    editGroup.value !== originalGroup.value ||
    editType.value !== originalType.value ||
    editContent.value !== originalContent.value,
);

const canFormatConfigContent = computed(() => configFormatAction() != null);
const configHasMore = computed(() =>
  nacosConfigPageHasMore({
    configs: configs.value,
    total_count: configTotalCount.value,
    page_no: configPageNo.value,
    page_size: configPageSize,
    fetched_count: configFetchedCount.value,
  }),
);
const filteredNamespaces = computed(() => {
  const query = namespaceFilter.value.trim().toLowerCase();
  const matched = query
    ? namespaces.value.filter((item) => namespaceLabel(item).toLowerCase().includes(query))
    : namespaces.value;
  const selected = namespaces.value.find((item) => item.namespace_id === selectedNamespaceId.value);
  if (selected && !matched.some((item) => item.namespace_id === selected.namespace_id)) return [selected, ...matched];
  return matched;
});
const visibleServices = computed(() => {
  const query = serviceNameFilter.value.trim().toLowerCase();
  if (!query) return services.value;
  return services.value.filter(
    (item) => item.name.toLowerCase().includes(query) || (item.group_name || "").toLowerCase().includes(query),
  );
});

function requestNacosWrite(actionLabel: string, run: () => void) {
  return ensureOpsWriteAllowed(props.connectionId, { actionLabel, onUnlocked: run });
}

function configHighlightQuery() {
  return configDataIdFilter.value.trim() || configContentFilter.value.trim();
}

function configFormatAction(): TextToolAction | null {
  switch (normalizeNacosConfigType(editType.value, editDataId.value)) {
    case "json":
      return "json-format";
    case "yaml":
      return "yaml-format";
    case "xml":
      return "xml-format";
    case "properties":
      return "properties-format";
    default:
      return null;
  }
}

function namespaceLabel(ns: NacosNamespaceInfo) {
  return ns.name || ns.namespace_id || "public";
}

function syncCloneTargetNamespace() {
  if (!cloneNamespaceOptions.value.length) {
    cloneTargetNamespaceId.value = "";
    return;
  }
  if (!cloneNamespaceOptions.value.some((item) => item.namespace_id === cloneTargetNamespaceId.value)) {
    cloneTargetNamespaceId.value = cloneNamespaceOptions.value[0]?.namespace_id || "";
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value);
}

function safeFilenamePart(value: string) {
  return (value || "public").replace(/[\\/:*?"<>|]+/g, "_");
}

function stringField(record: Record<string, unknown>, keys: string[], label: string, index: number) {
  for (const key of keys) {
    const value = record[key];
    if (typeof value === "string" && value.trim()) return value.trim();
  }
  throw new Error(`Import config #${index + 1} missing ${label}`);
}

function optionalStringField(record: Record<string, unknown>, keys: string[]) {
  for (const key of keys) {
    const value = record[key];
    if (typeof value === "string" && value.trim()) return value.trim();
  }
  return null;
}

function normalizeImportedConfigs(payload: unknown): NacosConfigMutation[] {
  const rawConfigs = Array.isArray(payload)
    ? payload
    : isRecord(payload) && Array.isArray(payload.configs)
      ? payload.configs
      : null;
  if (!rawConfigs) {
    throw new Error("Nacos import file must contain a configs array");
  }
  return rawConfigs.map((item, index) => {
    if (!isRecord(item)) throw new Error(`Import config #${index + 1} must be an object`);
    const dataId = stringField(item, ["data_id", "dataId"], "Data ID", index);
    const group = stringField(item, ["group", "group_name", "groupName"], "Group", index);
    const content = item.content;
    if (typeof content !== "string") throw new Error(`Import config #${index + 1} content must be a string`);
    return {
      namespace_id: selectedNamespaceId.value || null,
      data_id: dataId,
      group,
      content,
      config_type: optionalStringField(item, ["config_type", "type"]) || normalizeNacosConfigType(null, dataId),
    };
  });
}

function captureOriginalConfig() {
  originalDataId.value = editDataId.value;
  originalGroup.value = editGroup.value;
  originalType.value = editType.value;
  originalContent.value = editContent.value;
}

function newConfigWatchId() {
  return `${props.connectionId}-nacos-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

function formatWatchTime(ms: number | null) {
  return ms == null ? "" : new Date(ms).toLocaleTimeString();
}

async function ensureConfigWatchListener() {
  if (unlistenConfigWatchEvents) return;
  unlistenConfigWatchEvents = await api.listenNacosConfigWatchEvents((event: NacosConfigWatchEvent) => {
    if (event.connection_id !== props.connectionId) return;
    if (activeConfigWatch.value && event.watch_id !== activeConfigWatch.value.watch_id) return;
    if (event.status === "changed" && event.content != null) {
      remoteConfigDeleted.value = false;
      remoteConfigChangedAt.value = event.at_ms;
      if (event.content === editContent.value && event.content === originalContent.value) {
        remoteConfigContent.value = null;
      } else {
        remoteConfigContent.value = event.content;
        toast(`远端配置已变更: ${event.group} / ${event.data_id}`);
        void loadConfigHistory();
      }
      return;
    }
    if (event.status === "deleted") {
      remoteConfigContent.value = null;
      remoteConfigDeleted.value = true;
      remoteConfigChangedAt.value = event.at_ms;
      toast(`远端配置已被删除: ${event.group} / ${event.data_id}`);
      return;
    }
    if (event.status === "error") {
      configWatchError.value = event.error || "Nacos 配置长轮询监听失败";
      if (activeConfigWatch.value?.watch_id === event.watch_id) {
        activeConfigWatch.value = null;
      }
      return;
    }
    if (event.status === "stopped" && activeConfigWatch.value?.watch_id === event.watch_id) {
      activeConfigWatch.value = null;
    }
  });
}

async function stopRemoteConfigWatch(showToast = false) {
  const watch = activeConfigWatch.value;
  remoteConfigContent.value = null;
  remoteConfigDeleted.value = false;
  remoteConfigChangedAt.value = null;
  configWatchError.value = "";
  if (!watch) return;
  configWatchStopping.value = true;
  try {
    const stopped = await api.nacosStopConfigWatch(watch.watch_id);
    activeConfigWatch.value = null;
    if (showToast && stopped) toast(`已停止监听 ${watch.data_id}`);
  } catch (err) {
    configWatchError.value = err instanceof Error ? err.message : String(err);
    activeConfigWatch.value = null;
  } finally {
    configWatchStopping.value = false;
  }
}

async function startRemoteConfigWatch() {
  if (activeConfigWatch.value) return;
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim();
  if (!dataId || !group) {
    configWatchError.value = "请先选择或填写 Data ID 和 Group";
    return;
  }
  configWatchStarting.value = true;
  configWatchError.value = "";
  remoteConfigDeleted.value = false;
  try {
    await ensureConfigWatchListener();
    const info = await api.nacosStartConfigWatch(props.connectionId, {
      watch_id: newConfigWatchId(),
      namespace_id: selectedNamespaceId.value || null,
      data_id: dataId,
      group,
      initial_content: originalContent.value,
      long_poll_timeout_ms: 30_000,
    });
    activeConfigWatch.value = info;
    toast(`开始长轮询监听 ${info.group} / ${info.data_id}`);
  } catch (err) {
    configWatchError.value = err instanceof Error ? err.message : String(err);
  } finally {
    configWatchStarting.value = false;
  }
}

function applyRemoteConfig() {
  if (remoteConfigContent.value == null) return;
  editContent.value = remoteConfigContent.value;
  remoteConfigContent.value = null;
  remoteConfigDeleted.value = false;
  captureOriginalConfig();
}

function resetConfigEditor() {
  void stopRemoteConfigWatch(false);
  selectedConfig.value = null;
  configHistory.value = [];
  selectedHistory.value = null;
  editDataId.value = "";
  editGroup.value = configGroupFilter.value.trim() || "DEFAULT_GROUP";
  editType.value = "text";
  editContent.value = "";
  captureOriginalConfig();
}

function nextCopyDataId(dataId: string, group: string) {
  const base = `${dataId}.copy`;
  const used = new Set(
    configs.value.filter((config) => config.group === group).map((config) => config.data_id.toLowerCase()),
  );
  if (!used.has(base.toLowerCase())) return base;
  for (let index = 2; ; index += 1) {
    const candidate = `${base}${index}`;
    if (!used.has(candidate.toLowerCase())) return candidate;
  }
}

function targetNamespaceLabel(namespaceId: string) {
  return namespaces.value.find((item) => item.namespace_id === namespaceId)?.name || namespaceId || "public";
}

function copyDataIdForTarget(dataId: string, group: string, targetNamespaceId: string | null) {
  return targetNamespaceId === (selectedNamespaceId.value || null) ? nextCopyDataId(dataId, group) : dataId;
}

function copyConfigDraft() {
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim() || "DEFAULT_GROUP";
  if (!dataId) return;
  selectedConfig.value = null;
  configHistory.value = [];
  selectedHistory.value = null;
  editDataId.value = nextCopyDataId(dataId, group);
  editGroup.value = group;
  editType.value = normalizeNacosConfigType(editType.value, editDataId.value);
  originalDataId.value = "";
  originalGroup.value = group;
  originalType.value = editType.value;
  originalContent.value = editContent.value;
  activeWorkspaceTab.value = "configs";
  toast(`Copied draft ${editDataId.value}`);
}

function configHistoryLabel(history: NacosConfigHistoryInfo) {
  return history.last_modified_time || history.created_time || `#${history.id}`;
}

function clearConfigHistorySelection() {
  selectedHistory.value = null;
}

function openCreateNamespaceForm() {
  namespaceFormMode.value = "create";
  namespaceFormId.value = "";
  namespaceFormName.value = "";
  namespaceFormDescription.value = "";
  namespaceFormOpen.value = true;
}

function openEditNamespaceForm() {
  const namespace = namespaces.value.find((item) => item.namespace_id === selectedNamespaceId.value);
  if (!namespace) return;
  namespaceFormMode.value = "edit";
  namespaceFormId.value = namespace.namespace_id;
  namespaceFormName.value = namespace.name || namespace.namespace_id;
  namespaceFormDescription.value = namespace.description || "";
  namespaceFormOpen.value = true;
}

async function saveNamespace() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "saveNamespace",
      onUnlocked: () => {
        void saveNamespace();
      },
    })
  ) {
    return;
  }
  const name = namespaceFormName.value.trim();
  if (!name) {
    error.value = "Nacos namespace name is required";
    return;
  }
  savingNamespace.value = true;
  error.value = "";
  const namespaceId = namespaceFormId.value.trim();
  try {
    if (namespaceFormMode.value === "create") {
      await api.nacosCreateNamespace(props.connectionId, {
        namespace_id: namespaceId || null,
        name,
        description: namespaceFormDescription.value.trim() || null,
      });
      if (namespaceId) selectedNamespaceId.value = namespaceId;
    } else {
      await api.nacosUpdateNamespace(props.connectionId, {
        namespace_id: namespaceId,
        name,
        description: namespaceFormDescription.value.trim() || null,
      });
    }
    toast(`${namespaceFormMode.value === "create" ? "Created" : "Updated"} namespace ${name}`);
    namespaceFormOpen.value = false;
    await loadNamespaces();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    savingNamespace.value = false;
  }
}

async function deleteNamespace() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "deleteNamespace",
      onUnlocked: () => {
        void deleteNamespace();
      },
    })
  ) {
    return;
  }
  const namespaceId = selectedNamespaceId.value.trim();
  if (!namespaceId) return;
  if (!window.confirm(`Delete namespace ${selectedNamespaceLabel.value}?`)) return;
  deletingNamespace.value = true;
  error.value = "";
  try {
    await api.nacosDeleteNamespace(props.connectionId, namespaceId);
    toast(`Deleted namespace ${selectedNamespaceLabel.value}`);
    selectedNamespaceId.value = "";
    namespaceFormOpen.value = false;
    resetConfigEditor();
    await loadNamespaces();
    await Promise.all([loadServices(), loadConfigs()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deletingNamespace.value = false;
  }
}

function openCreateServiceForm() {
  serviceNameDraft.value = "";
  serviceGroupDraft.value = groupName.value.trim() || "DEFAULT_GROUP";
  serviceProtectThreshold.value = 0;
  serviceFormOpen.value = true;
}

async function saveService() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "saveService",
      onUnlocked: () => {
        void saveService();
      },
    })
  ) {
    return;
  }
  const serviceName = serviceNameDraft.value.trim();
  if (!serviceName) {
    error.value = "Nacos service name is required";
    return;
  }
  savingService.value = true;
  error.value = "";
  try {
    await api.nacosCreateService(props.connectionId, {
      namespace_id: selectedNamespaceId.value || null,
      service_name: serviceName,
      group_name: serviceGroupDraft.value.trim() || "DEFAULT_GROUP",
      protect_threshold: Number(serviceProtectThreshold.value) || 0,
    });
    toast(`Created service ${serviceName}`);
    serviceFormOpen.value = false;
    groupName.value = serviceGroupDraft.value.trim() || "DEFAULT_GROUP";
    await loadServices();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    savingService.value = false;
  }
}

async function deleteService(service: NacosServiceInfo) {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "deleteService",
      onUnlocked: () => {
        void deleteService(service);
      },
    })
  ) {
    return;
  }
  if (!window.confirm(`Delete service ${service.group_name || groupName.value} / ${service.name}?`)) return;
  deletingServiceName.value = service.name;
  error.value = "";
  try {
    await api.nacosDeleteService(
      props.connectionId,
      selectedNamespaceId.value || null,
      service.group_name || groupName.value.trim() || "DEFAULT_GROUP",
      service.name,
    );
    toast(`Deleted service ${service.name}`);
    if (selectedServiceName.value === service.name) {
      selectedServiceName.value = "";
      instances.value = [];
    }
    await loadServices();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deletingServiceName.value = "";
  }
}

function configType(config: NacosConfigInfo) {
  return normalizeNacosConfigType(config.config_type, config.data_id);
}

function buildConfigDiffPreview(before: string, after: string) {
  const beforeLines = before.split(/\r?\n/);
  const afterLines = after.split(/\r?\n/);
  const rows: Array<{ line: number; before: string; after: string; kind: "added" | "removed" | "changed" }> = [];
  let changed = 0;
  const maxLines = Math.max(beforeLines.length, afterLines.length);
  for (let index = 0; index < maxLines; index += 1) {
    const beforeLine = beforeLines[index];
    const afterLine = afterLines[index];
    if (beforeLine === afterLine) continue;
    changed += 1;
    if (rows.length >= 80) continue;
    rows.push({
      line: index + 1,
      before: beforeLine ?? "",
      after: afterLine ?? "",
      kind: beforeLine == null ? "added" : afterLine == null ? "removed" : "changed",
    });
  }
  return { rows, changed, hidden: Math.max(0, changed - rows.length) };
}

function confirmConfigPublish() {
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim();
  if (!dataId) {
    error.value = "Nacos Data ID is required";
    return false;
  }
  if (!group) {
    error.value = "Nacos group is required";
    return false;
  }
  const changes = [];
  if (editDataId.value !== originalDataId.value)
    changes.push(`Data ID: ${originalDataId.value || "(new)"} -> ${dataId}`);
  if (editGroup.value !== originalGroup.value) changes.push(`Group: ${originalGroup.value || "(new)"} -> ${group}`);
  if (editType.value !== originalType.value)
    changes.push(`Type: ${originalType.value || "(empty)"} -> ${editType.value || "(empty)"}`);
  changes.push(`Changed content lines: ${configDiffPreview.value.changed}`);
  if (!hasConfigChanges.value) changes.push("No local content change detected");
  return window.confirm(
    [
      "Publish Nacos config?",
      `Namespace: ${selectedNamespaceLabel.value}`,
      `Target: ${group} / ${dataId}`,
      "",
      ...changes,
    ].join("\n"),
  );
}

async function loadNamespaces() {
  loadingNamespaces.value = true;
  error.value = "";
  try {
    namespaces.value = await api.nacosListNamespaces(props.connectionId);
    if (!namespaces.value.some((item) => item.namespace_id === selectedNamespaceId.value)) {
      selectedNamespaceId.value = namespaces.value[0]?.namespace_id || "";
    }
    syncCloneTargetNamespace();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingNamespaces.value = false;
  }
}

async function loadServices() {
  loadingServices.value = true;
  error.value = "";
  try {
    services.value = await api.nacosListServices(
      props.connectionId,
      selectedNamespaceId.value || null,
      groupName.value.trim() || null,
    );
    if (!services.value.some((item) => item.name === selectedServiceName.value)) {
      selectedServiceName.value = services.value[0]?.name || "";
    }
    const selectedService = services.value.find((item) => item.name === selectedServiceName.value);
    selectedServiceGroupName.value = selectedService?.group_name || groupName.value.trim() || "DEFAULT_GROUP";
    if (selectedServiceName.value) await loadInstances(selectedServiceName.value);
    else instances.value = [];
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingServices.value = false;
  }
}

async function loadInstances(serviceName = selectedServiceName.value) {
  if (!serviceName.trim()) {
    instances.value = [];
    return;
  }
  loadingInstances.value = true;
  error.value = "";
  try {
    selectedServiceName.value = serviceName;
    const service = services.value.find((item) => item.name === serviceName);
    selectedServiceGroupName.value = service?.group_name || groupName.value.trim() || "DEFAULT_GROUP";
    instances.value = await api.nacosListInstances(
      props.connectionId,
      selectedNamespaceId.value || null,
      selectedServiceGroupName.value || null,
      serviceName,
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingInstances.value = false;
  }
}

async function loadConfigs() {
  loadingConfigs.value = true;
  error.value = "";
  try {
    const page = await api.nacosListConfigs(props.connectionId, {
      namespace_id: selectedNamespaceId.value || null,
      data_id: configDataIdFilter.value.trim() || null,
      group: configGroupFilter.value.trim() || null,
      content: configContentFilter.value.trim() || null,
      page_no: configPageNo.value,
      page_size: configPageSize,
    });
    configs.value = page.configs;
    configTotalCount.value = page.total_count;
    configFetchedCount.value = page.fetched_count;
    configPageNo.value = page.page_no || configPageNo.value;
    if (
      selectedConfig.value &&
      !configs.value.some(
        (item) => item.data_id === selectedConfig.value?.data_id && item.group === selectedConfig.value?.group,
      )
    ) {
      resetConfigEditor();
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingConfigs.value = false;
  }
}

async function openConfig(config: NacosConfigInfo) {
  await stopRemoteConfigWatch(false);
  selectedConfig.value = config;
  configHistory.value = [];
  selectedHistory.value = null;
  editDataId.value = config.data_id;
  editGroup.value = config.group;
  editType.value = configType(config);
  editContent.value = config.content || "";
  loadingConfigContent.value = true;
  error.value = "";
  try {
    editContent.value = await api.nacosGetConfig(
      props.connectionId,
      selectedNamespaceId.value || null,
      config.data_id,
      config.group,
    );
    captureOriginalConfig();
    await loadConfigHistory();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingConfigContent.value = false;
  }
}

async function loadConfigHistory() {
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim();
  if (!dataId || !group) {
    configHistory.value = [];
    selectedHistory.value = null;
    return;
  }
  loadingConfigHistory.value = true;
  error.value = "";
  try {
    configHistory.value = await api.nacosListConfigHistory(props.connectionId, {
      namespace_id: selectedNamespaceId.value || null,
      data_id: dataId,
      group,
      page_no: 1,
      page_size: 100,
    });
    if (selectedHistory.value && !configHistory.value.some((item) => item.id === selectedHistory.value?.id)) {
      selectedHistory.value = null;
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingConfigHistory.value = false;
  }
}

async function openConfigHistory(history: NacosConfigHistoryInfo) {
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim();
  if (!dataId || !group) return;
  selectedHistory.value = history;
  loadingHistoryContent.value = true;
  error.value = "";
  try {
    selectedHistory.value = await api.nacosGetConfigHistory(
      props.connectionId,
      selectedNamespaceId.value || null,
      dataId,
      group,
      history.id,
    );
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loadingHistoryContent.value = false;
  }
}

async function rollbackConfigHistory() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "rollbackConfigHistory",
      onUnlocked: () => {
        void rollbackConfigHistory();
      },
    })
  ) {
    return;
  }
  const history = selectedHistory.value;
  if (!history) return;
  let content = history.content;
  if (content == null) {
    await openConfigHistory(history);
    content = selectedHistory.value?.content;
  }
  if (content == null) {
    error.value = "Nacos history content is unavailable";
    return;
  }
  if (!window.confirm(`Rollback ${editGroup.value.trim()} / ${editDataId.value.trim()} to #${history.id}?`)) return;
  rollingBackConfig.value = true;
  error.value = "";
  try {
    await api.nacosPublishConfig(props.connectionId, {
      namespace_id: selectedNamespaceId.value || null,
      data_id: editDataId.value.trim(),
      group: editGroup.value.trim(),
      content,
      config_type: editType.value || null,
    });
    editContent.value = content;
    captureOriginalConfig();
    toast(`Rolled back ${editDataId.value.trim()} to #${history.id}`);
    await Promise.all([loadConfigs(), loadConfigHistory()]);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    rollingBackConfig.value = false;
  }
}

async function saveConfig() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "saveConfig",
      onUnlocked: () => {
        void saveConfig();
      },
    })
  ) {
    return;
  }
  if (!confirmConfigPublish()) return;
  editDataId.value = editDataId.value.trim();
  editGroup.value = editGroup.value.trim();
  editType.value = normalizeNacosConfigType(editType.value, editDataId.value);
  savingConfig.value = true;
  error.value = "";
  try {
    await api.nacosPublishConfig(props.connectionId, {
      namespace_id: selectedNamespaceId.value || null,
      data_id: editDataId.value,
      group: editGroup.value,
      content: editContent.value,
      config_type: editType.value || null,
    });
    toast(`Saved ${editDataId.value.trim()}`);
    await loadConfigs();
    captureOriginalConfig();
    await loadConfigHistory();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    savingConfig.value = false;
  }
}

async function deleteConfig() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "deleteConfig",
      onUnlocked: () => {
        void deleteConfig();
      },
    })
  ) {
    return;
  }
  if (!editDataId.value.trim() || !editGroup.value.trim()) return;
  if (!window.confirm(`Delete ${editGroup.value.trim()} / ${editDataId.value.trim()}?`)) return;
  deletingConfig.value = true;
  error.value = "";
  try {
    await api.nacosDeleteConfig(
      props.connectionId,
      selectedNamespaceId.value || null,
      editDataId.value.trim(),
      editGroup.value.trim(),
    );
    toast(`Deleted ${editDataId.value.trim()}`);
    resetConfigEditor();
    await loadConfigs();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    deletingConfig.value = false;
  }
}

async function formatConfigContent() {
  const action = configFormatAction();
  if (!action) {
    error.value = `No formatter for ${normalizeNacosConfigType(editType.value, editDataId.value)}`;
    return;
  }
  formattingConfig.value = true;
  error.value = "";
  try {
    editContent.value = await runTextToolAction(action, editContent.value);
    editType.value = normalizeNacosConfigType(editType.value, editDataId.value);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    formattingConfig.value = false;
  }
}

function currentConfigMutation(namespaceId = selectedNamespaceId.value || null): NacosConfigMutation {
  const dataId = editDataId.value.trim();
  const group = editGroup.value.trim();
  if (!dataId) throw new Error("Nacos Data ID is required");
  if (!group) throw new Error("Nacos group is required");
  return {
    namespace_id: namespaceId,
    data_id: dataId,
    group,
    content: editContent.value,
    config_type: normalizeNacosConfigType(editType.value, dataId),
  };
}

async function listConfigMutation(config: NacosConfigInfo, namespaceId: string | null): Promise<NacosConfigMutation> {
  const content =
    typeof config.content === "string"
      ? config.content
      : await api.nacosGetConfig(props.connectionId, selectedNamespaceId.value || null, config.data_id, config.group);
  return {
    namespace_id: namespaceId,
    data_id: config.data_id,
    group: config.group,
    content,
    config_type: configType(config),
  };
}

async function currentConfigListMutations(
  namespaceId = selectedNamespaceId.value || null,
): Promise<NacosConfigMutation[]> {
  if (!configs.value.length) throw new Error("No Nacos configs in current list");
  const requests: NacosConfigMutation[] = [];
  for (const config of configs.value) {
    requests.push(await listConfigMutation(config, namespaceId));
  }
  return requests;
}

async function previewCopyConflicts(requests: NacosConfigMutation[], targetNamespaceId: string | null) {
  const existing = await listAllConfigsInNamespace(targetNamespaceId);
  const byKey = new Map(existing.map((item) => [`${item.group}\n${item.data_id}`, item]));
  const conflicts: string[] = [];
  let scanned = 0;
  for (const request of requests) {
    const dataId = copyDataIdForTarget(request.data_id, request.group, targetNamespaceId);
    const current = byKey.get(`${request.group}\n${dataId}`);
    if (!current) continue;
    scanned += 1;
    if (scanned > 30 || conflicts.length >= 8) {
      conflicts.push("...");
      break;
    }
    const targetContent =
      typeof current.content === "string" && current.content
        ? current.content
        : await api.nacosGetConfig(props.connectionId, targetNamespaceId, dataId, request.group);
    if (targetContent === request.content) continue;
    const preview = buildConfigDiffPreview(targetContent, request.content);
    const sample = preview.rows
      .slice(0, 2)
      .map((row) => `L${row.line}: ${row.before} -> ${row.after}`)
      .join("\n");
    conflicts.push(`${request.group} / ${dataId} (${preview.changed})\n${sample}`);
  }
  return conflicts;
}

async function exportCurrentConfig() {
  exportingConfigs.value = true;
  error.value = "";
  try {
    const config = currentConfigMutation();
    const [{ save }, { writeTextFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await save({
      defaultPath: `nacos-${safeFilenamePart(selectedNamespaceLabel.value)}-${safeFilenamePart(config.data_id)}.json`,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path) return;
    const payload: NacosConfigExportPayload = {
      version: 1,
      exported_at: new Date().toISOString(),
      namespace_id: selectedNamespaceId.value || null,
      namespace_label: selectedNamespaceLabel.value,
      configs: [config],
    };
    await writeTextFile(path, JSON.stringify(payload, null, 2));
    toast(`Exported ${config.data_id}`);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    exportingConfigs.value = false;
  }
}

async function exportCurrentConfigList() {
  exportingConfigList.value = true;
  error.value = "";
  try {
    const [{ save }, { writeTextFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await save({
      defaultPath: `nacos-${safeFilenamePart(selectedNamespaceLabel.value)}-configs.json`,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path) return;
    const payload: NacosConfigExportPayload = {
      version: 1,
      exported_at: new Date().toISOString(),
      namespace_id: selectedNamespaceId.value || null,
      namespace_label: selectedNamespaceLabel.value,
      configs: await currentConfigListMutations(),
    };
    await writeTextFile(path, JSON.stringify(payload, null, 2));
    toast(`Exported ${payload.configs.length} config(s)`);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    exportingConfigList.value = false;
  }
}

async function importConfigsFromFile() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "importConfigsFromFile",
      onUnlocked: () => {
        void importConfigsFromFile();
      },
    })
  ) {
    return;
  }
  importingConfigs.value = true;
  error.value = "";
  try {
    const [{ open }, { readTextFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await open({
      multiple: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path || Array.isArray(path)) return;
    let parsed: unknown;
    try {
      parsed = JSON.parse(await readTextFile(path));
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      throw new Error(`Nacos import JSON parse failed: ${message}`);
    }
    const imports = normalizeImportedConfigs(parsed);
    if (!imports.length) throw new Error("Nacos import file contains no configs");
    if (!window.confirm(`Import ${imports.length} config(s) into ${selectedNamespaceLabel.value}?`)) return;
    beginBatch(t("jobProgress.importConfigs"), imports.length);
    let imported = 0;
    for (const request of imports) {
      if (batchCancelled.value) break;
      await api.nacosPublishConfig(props.connectionId, request);
      imported += 1;
      tickBatch(imported);
    }
    finishBatch(batchCancelled.value ? "Cancelled" : "Done");
    if (imported > 0) toast(`Imported ${imported} config(s)`);
    await loadConfigs();
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = message;
    finishBatch("Error", message);
  } finally {
    importingConfigs.value = false;
  }
}

async function cloneCurrentConfigListToNamespace() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "cloneCurrentConfigListToNamespace",
      onUnlocked: () => {
        void cloneCurrentConfigListToNamespace();
      },
    })
  ) {
    return;
  }
  const targetNamespaceId = cloneTargetNamespaceId.value || null;
  if (!configs.value.length) {
    error.value = "No Nacos configs in current list";
    return;
  }
  const targetLabel = targetNamespaceLabel(targetNamespaceId || "");
  if (!window.confirm(`Copy ${configs.value.length} config(s) in current list to ${targetLabel}?`)) return;
  copyingConfigList.value = true;
  error.value = "";
  let copied = 0;
  try {
    const requests = await currentConfigListMutations(targetNamespaceId);
    const conflicts = await previewCopyConflicts(requests, targetNamespaceId);
    if (
      conflicts.length &&
      !window.confirm(
        t("nacosCopy.conflictConfirm", { count: conflicts.length, preview: conflicts.join("\n\n") }),
      )
    ) {
      return;
    }
    beginBatch(t("jobProgress.copyConfigs"), requests.length);
    for (const request of requests) {
      if (batchCancelled.value) break;
      request.data_id = copyDataIdForTarget(request.data_id, request.group, targetNamespaceId);
      await api.nacosPublishConfig(props.connectionId, request);
      copied += 1;
      tickBatch(copied);
    }
    finishBatch(batchCancelled.value ? "Cancelled" : "Done");
    if (copied > 0) toast(`Copied ${copied} config(s) to ${targetLabel}`);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value = `Copied ${copied}/${configs.value.length} config(s). ${message}`;
    finishBatch("Error", message);
  } finally {
    copyingConfigList.value = false;
  }
}

function openCloneNamespaceForm() {
  const source = namespaces.value.find((item) => item.namespace_id === selectedNamespaceId.value);
  const sourceName = source?.name || selectedNamespaceLabel.value || "ns";
  cloneNewNamespaceId.value = "";
  cloneNewNamespaceName.value = `${sourceName}-copy`;
  cloneNewNamespaceDescription.value = source?.description
    ? `Cloned from ${sourceName}: ${source.description}`
    : `Cloned from ${sourceName}`;
  cloneAlsoCopyServices.value = false;
  cloneNamespaceFormOpen.value = true;
}

async function listAllConfigsInNamespace(namespaceId: string | null): Promise<NacosConfigInfo[]> {
  const pageSize = 500;
  const all: NacosConfigInfo[] = [];
  for (let pageNo = 1; pageNo <= 40; pageNo += 1) {
    const page = await api.nacosListConfigs(props.connectionId, {
      namespace_id: namespaceId,
      data_id: null,
      group: null,
      content: null,
      page_no: pageNo,
      page_size: pageSize,
    });
    all.push(...page.configs);
    if (!nacosConfigPageHasMore(page)) break;
  }
  return all;
}

async function cloneSelectedNamespaceToNew() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "cloneSelectedNamespaceToNew",
      onUnlocked: () => {
        void cloneSelectedNamespaceToNew();
      },
    })
  ) {
    return;
  }
  const sourceNamespaceId = selectedNamespaceId.value || null;
  const sourceLabel = selectedNamespaceLabel.value;
  const newId = cloneNewNamespaceId.value.trim();
  const newName = cloneNewNamespaceName.value.trim();
  if (!newName) {
    error.value = "目标 Namespace 名称必填";
    return;
  }
  if (!newId) {
    error.value = "目标 Namespace ID 必填（public 不能作为克隆目标）";
    return;
  }
  if (newId === (sourceNamespaceId || "").trim()) {
    error.value = "目标 Namespace 不能与源相同";
    return;
  }
  if (namespaces.value.some((item) => item.namespace_id === newId)) {
    error.value = `Namespace ID 已存在: ${newId}`;
    return;
  }

  cloningNamespace.value = true;
  error.value = "";
  let copiedConfigs = 0;
  let copiedServices = 0;
  try {
    const sourceConfigs = await listAllConfigsInNamespace(sourceNamespaceId);
    const sourceServices = cloneAlsoCopyServices.value
      ? await api.nacosListServices(props.connectionId, sourceNamespaceId, null)
      : [];
    if (
      !window.confirm(
        `将从「${sourceLabel}」复制到新 Namespace「${newName}」(${newId})：\n` +
          `- 配置 ${sourceConfigs.length} 条\n` +
          `- 服务定义 ${sourceServices.length} 个${cloneAlsoCopyServices.value ? "" : "（未勾选）"}\n` +
          `实例不会复制（运行时数据）。是否继续？`,
      )
    ) {
      return;
    }

    await api.nacosCreateNamespace(props.connectionId, {
      namespace_id: newId,
      name: newName,
      description: cloneNewNamespaceDescription.value.trim() || null,
    });

    const cloneTotal = sourceConfigs.length + (cloneAlsoCopyServices.value ? sourceServices.length : 0);
    beginBatch(t("jobProgress.cloneNamespace"), cloneTotal);
    let cloneDone = 0;
    for (const config of sourceConfigs) {
      if (batchCancelled.value) break;
      const mutation = await listConfigMutation(config, newId);
      await api.nacosPublishConfig(props.connectionId, mutation);
      copiedConfigs += 1;
      cloneDone += 1;
      tickBatch(cloneDone);
    }

    if (cloneAlsoCopyServices.value && !batchCancelled.value) {
      for (const service of sourceServices) {
        if (batchCancelled.value) break;
        await api.nacosCreateService(props.connectionId, {
          namespace_id: newId,
          service_name: service.name,
          group_name: service.group_name || "DEFAULT_GROUP",
          protect_threshold: service.protect_threshold ?? 0,
          metadata: service.metadata ?? null,
        });
        copiedServices += 1;
        cloneDone += 1;
        tickBatch(cloneDone);
      }
    }
    finishBatch(batchCancelled.value ? "Cancelled" : "Done");

    await loadNamespaces();
    selectedNamespaceId.value = newId;
    cloneNamespaceFormOpen.value = false;
    toast(
      `已创建 ${newName}，复制配置 ${copiedConfigs} 条` +
        (cloneAlsoCopyServices.value ? `、服务 ${copiedServices} 个` : ""),
    );
    await Promise.all([loadConfigs(), loadServices()]);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    error.value =
      `Namespace 克隆中断（配置 ${copiedConfigs}` +
      (cloneAlsoCopyServices.value ? ` / 服务 ${copiedServices}` : "") +
      `）。${message}`;
    finishBatch("Error", message);
    await loadNamespaces().catch(() => {});
  } finally {
    cloningNamespace.value = false;
  }
}

async function cloneCurrentConfigToNamespace() {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "cloneCurrentConfigToNamespace",
      onUnlocked: () => {
        void cloneCurrentConfigToNamespace();
      },
    })
  ) {
    return;
  }
  const targetNamespaceId = cloneTargetNamespaceId.value || null;
  cloningConfig.value = true;
  error.value = "";
  try {
    const request = currentConfigMutation(targetNamespaceId);
    request.data_id = copyDataIdForTarget(request.data_id, request.group, targetNamespaceId);
    const targetLabel = targetNamespaceLabel(targetNamespaceId || "");
    if (!window.confirm(`Copy ${request.group} / ${request.data_id} to ${targetLabel}?`)) return;
    await api.nacosPublishConfig(props.connectionId, request);
    toast(`Copied ${request.data_id} to ${targetLabel}`);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    cloningConfig.value = false;
  }
}

function instanceKey(instance: NacosInstanceInfo) {
  return `${instance.service_name || selectedServiceName.value}:${instance.ip}:${instance.port}`;
}

function instanceMutation(
  instance: NacosInstanceInfo,
  changes: Partial<NacosInstanceMutation> = {},
): NacosInstanceMutation {
  const serviceName = instance.service_name || selectedServiceName.value;
  if (!serviceName) throw new Error("Nacos service name is required");
  return {
    namespace_id: selectedNamespaceId.value || null,
    service_name: serviceName,
    group_name: selectedServiceGroupName.value || groupName.value.trim() || "DEFAULT_GROUP",
    ip: instance.ip,
    port: instance.port,
    cluster_name: instance.cluster_name || null,
    ephemeral: instance.ephemeral ?? null,
    ...changes,
  };
}

async function updateInstance(instance: NacosInstanceInfo, changes: Partial<NacosInstanceMutation>) {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "updateInstance",
      onUnlocked: () => {
        void updateInstance(instance, changes);
      },
    })
  ) {
    return;
  }
  const key = instanceKey(instance);
  mutatingInstanceKey.value = key;
  error.value = "";
  try {
    await api.nacosUpdateInstance(props.connectionId, instanceMutation(instance, changes));
    await loadInstances(instance.service_name || selectedServiceName.value);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    mutatingInstanceKey.value = "";
  }
}

async function toggleInstanceEnabled(instance: NacosInstanceInfo) {
  await updateInstance(instance, { enabled: !instance.enabled });
}

async function editInstanceWeight(instance: NacosInstanceInfo) {
  const value = window.prompt("Instance weight", String(instance.weight ?? 1));
  if (value == null) return;
  const weight = Number(value);
  if (!Number.isFinite(weight) || weight < 0) {
    error.value = "Nacos instance weight must be a non-negative number";
    return;
  }
  await updateInstance(instance, { weight });
}

async function deleteInstance(instance: NacosInstanceInfo) {
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: "deleteInstance",
      onUnlocked: () => {
        void deleteInstance(instance);
      },
    })
  ) {
    return;
  }
  if (!window.confirm(`Unregister ${instance.ip}:${instance.port}?`)) return;
  const key = instanceKey(instance);
  mutatingInstanceKey.value = key;
  error.value = "";
  try {
    await api.nacosDeleteInstance(props.connectionId, instanceMutation(instance));
    toast(`Unregistered ${instance.ip}:${instance.port}`);
    await loadInstances(instance.service_name || selectedServiceName.value);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    mutatingInstanceKey.value = "";
  }
}

const reconnecting = ref(false);

async function refreshAll() {
  await loadNamespaces();
  await Promise.all([loadServices(), loadConfigs()]);
}

async function reconnectAndRefresh() {
  if (reconnecting.value) return;
  reconnecting.value = true;
  error.value = "";
  try {
    await api.nacosReconnect(props.connectionId);
    await refreshAll();
    if (!error.value) {
      toast("已重新连接 Nacos");
    }
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    reconnecting.value = false;
  }
}

onMounted(refreshAll);
onUnmounted(() => {
  void stopRemoteConfigWatch(false);
  unlistenConfigWatchEvents?.();
  unlistenConfigWatchEvents = null;
});

watch(selectedNamespaceId, async () => {
  selectedServiceName.value = "";
  selectedServiceGroupName.value = groupName.value.trim() || "DEFAULT_GROUP";
  configPageNo.value = 1;
  resetConfigEditor();
  syncCloneTargetNamespace();
  await Promise.all([loadServices(), loadConfigs()]);
});

let configFilterTimer: ReturnType<typeof setTimeout> | undefined;
watch([configDataIdFilter, configGroupFilter, configContentFilter], () => {
  clearTimeout(configFilterTimer);
  configFilterTimer = setTimeout(() => {
    configPageNo.value = 1;
    void loadConfigs();
  }, 300);
});

function showConfigPage(pageNo: number) {
  configPageNo.value = Math.max(1, pageNo);
  void loadConfigs();
}

const configEditorRef = ref<{ openSearch?: () => boolean }>();

function focusSearch(): boolean {
  return configEditorRef.value?.openSearch?.() ?? false;
}

defineExpose({ focusSearch });

watch(editDataId, (dataId) => {
  if (selectedConfig.value || (editType.value && editType.value !== "text")) return;
  editType.value = inferNacosConfigType(dataId);
});
</script>

<template>
  <div class="relative h-full min-h-0 flex flex-col bg-background">
    <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
      <div class="min-w-0 flex-1 flex items-center gap-2">
        <span class="truncate text-sm font-medium">Nacos</span>
        <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ selectedNamespaceLabel }}</Badge>
      </div>
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="reconnecting"
        title="重建 Nacos 连接、SSH 隧道与鉴权 Token"
        @click="reconnectAndRefresh"
      >
        <Loader2 v-if="reconnecting" class="h-3.5 w-3.5 animate-spin" />
        <RotateCcw v-else class="h-3.5 w-3.5" />
        {{ reconnecting ? "重连中..." : "重连" }}
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="reconnecting" @click="refreshAll">
        <RefreshCw class="h-3.5 w-3.5" />
        Refresh
      </Button>
    </div>

    <div
      v-if="error"
      class="flex max-h-24 shrink-0 items-start justify-between gap-2 overflow-auto border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <span class="min-w-0 flex-1 break-all">{{ error }}</span>
      <div class="flex shrink-0 items-center gap-1">
        <Button
          variant="outline"
          size="sm"
          class="h-6 shrink-0 gap-1 border-destructive/40 bg-background/80 px-2 text-[11px] text-destructive hover:bg-destructive/10"
          :disabled="reconnecting"
          @click="reconnectAndRefresh"
        >
          <Loader2 v-if="reconnecting" class="h-3 w-3 animate-spin" />
          <RotateCcw v-else class="h-3 w-3" />
          重新连接
        </Button>
        <button
          type="button"
          class="shrink-0 rounded px-1.5 py-0.5 text-xs leading-none hover:bg-destructive/15"
          title="关闭报错提示"
          @click="error = ''"
        >
          ×
        </button>
      </div>
    </div>
    <div v-if="batchRunning" class="shrink-0 border-b px-3 py-2 flex items-start gap-2">
      <JobProgressPanel
        class="min-w-0 flex-1"
        compact
        :rows-done="batchDone"
        :total-rows="batchTotal"
        status="Running"
        :running-label="batchLabel"
      />
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="stopBatch">
        <Square class="h-3.5 w-3.5" />
        {{ t("jobProgress.stop") }}
      </Button>
    </div>

    <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onNacosMainResized">
      <Pane :size="nacosMainSizes[0]" :min-size="14" class="min-h-0">
        <aside class="h-full min-h-0 border-r flex flex-col">
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <select v-model="selectedNamespaceId" class="h-7 min-w-0 flex-1 rounded border bg-background px-2 text-xs">
              <option v-for="ns in filteredNamespaces" :key="ns.namespace_id || 'public'" :value="ns.namespace_id">
                {{ namespaceLabel(ns) }}
              </option>
            </select>
            <Input v-model="namespaceFilter" class="h-7 w-24 text-xs" placeholder="筛选" />
            <Button
              variant="outline"
              size="icon"
              class="h-7 w-7"
              title="新建 Namespace"
              @click="openCreateNamespaceForm"
            >
              <Plus class="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="outline"
              size="icon"
              class="h-7 w-7"
              title="复制当前 Namespace 到新命名空间"
              :disabled="cloningNamespace"
              @click="openCloneNamespaceForm"
            >
              <Copy class="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="outline"
              size="icon"
              class="h-7 w-7"
              :disabled="!canMutateSelectedNamespace"
              title="编辑 Namespace"
              @click="openEditNamespaceForm"
            >
              <Pencil class="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="outline"
              size="icon"
              class="h-7 w-7 text-destructive"
              :disabled="!canMutateSelectedNamespace || deletingNamespace"
              title="删除 Namespace"
              @click="deleteNamespace"
            >
              <Loader2 v-if="deletingNamespace" class="h-3.5 w-3.5 animate-spin" />
              <Trash2 v-else class="h-3.5 w-3.5" />
            </Button>
            <Loader2 v-if="loadingNamespaces" class="h-3.5 w-3.5 animate-spin text-muted-foreground" />
          </div>
          <div v-if="namespaceFormOpen" class="shrink-0 border-b bg-muted/20 p-2 grid gap-2">
            <Input
              v-model="namespaceFormId"
              class="h-7 text-xs"
              placeholder="Namespace ID"
              :disabled="namespaceFormMode === 'edit'"
            />
            <Input v-model="namespaceFormName" class="h-7 text-xs" placeholder="Namespace name" />
            <Input v-model="namespaceFormDescription" class="h-7 text-xs" placeholder="Description" />
            <div class="flex justify-end gap-2">
              <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="namespaceFormOpen = false">
                Cancel
              </Button>
              <Button size="sm" class="h-7 gap-1.5 px-2 text-xs" :disabled="savingNamespace" @click="saveNamespace">
                <Loader2 v-if="savingNamespace" class="h-3.5 w-3.5 animate-spin" />
                <Save v-else class="h-3.5 w-3.5" />
                Save
              </Button>
            </div>
          </div>
          <div v-if="cloneNamespaceFormOpen" class="shrink-0 border-b bg-muted/20 p-2 grid gap-2">
            <div class="text-[11px] text-muted-foreground">
              从 <span class="font-medium text-foreground">{{ selectedNamespaceLabel }}</span> 复制到新 Namespace
            </div>
            <Input v-model="cloneNewNamespaceId" class="h-7 text-xs" placeholder="新 Namespace ID（必填）" />
            <Input v-model="cloneNewNamespaceName" class="h-7 text-xs" placeholder="新 Namespace 名称" />
            <Input v-model="cloneNewNamespaceDescription" class="h-7 text-xs" placeholder="描述（可选）" />
            <label class="inline-flex items-center gap-1.5 text-[11px] text-muted-foreground">
              <input v-model="cloneAlsoCopyServices" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
              同时复制服务定义（不含实例）
            </label>
            <div class="flex justify-end gap-2">
              <Button
                variant="ghost"
                size="sm"
                class="h-7 px-2 text-xs"
                :disabled="cloningNamespace"
                @click="cloneNamespaceFormOpen = false"
              >
                取消
              </Button>
              <Button
                size="sm"
                class="h-7 gap-1.5 px-2 text-xs"
                :disabled="cloningNamespace || !cloneNewNamespaceId.trim() || !cloneNewNamespaceName.trim()"
                @click="cloneSelectedNamespaceToNew"
              >
                <Loader2 v-if="cloningNamespace" class="h-3.5 w-3.5 animate-spin" />
                <Copy v-else class="h-3.5 w-3.5" />
                创建并复制
              </Button>
            </div>
          </div>

          <section class="min-h-0 flex-1 flex flex-col">
            <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
              <FileText class="h-3.5 w-3.5 text-muted-foreground" />
              <span class="text-xs font-medium">配置列表</span>
            </div>
            <div class="shrink-0 p-2 border-b grid gap-2">
              <Input
                v-model="configDataIdFilter"
                class="h-7 text-xs"
                placeholder="Data ID filter"
                @keyup.enter="loadConfigs"
              />
              <Input
                v-model="configContentFilter"
                class="h-7 text-xs"
                placeholder="Content keyword"
                @keyup.enter="loadConfigs"
              />
              <div class="flex gap-2">
                <Input v-model="configGroupFilter" class="h-7 text-xs" placeholder="Group" @keyup.enter="loadConfigs" />
                <Button variant="outline" size="icon" class="h-7 w-7" :disabled="loadingConfigs" @click="loadConfigs">
                  <Loader2 v-if="loadingConfigs" class="h-3.5 w-3.5 animate-spin" />
                  <RefreshCw v-else class="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>
            <div class="min-h-0 flex-1 overflow-auto">
              <button
                v-for="config in configs"
                :key="`${config.group}:${config.data_id}`"
                type="button"
                class="w-full px-3 py-2 text-left hover:bg-muted"
                :class="
                  selectedConfig?.data_id === config.data_id && selectedConfig?.group === config.group ? 'bg-muted' : ''
                "
                @click="openConfig(config)"
              >
              <div class="truncate text-xs font-medium">
                <template v-for="(part, index) in splitHighlight(config.data_id, configHighlightQuery())" :key="index">
                  <mark v-if="part.match" class="bg-amber-200/80 text-foreground">{{ part.text }}</mark>
                  <span v-else>{{ part.text }}</span>
                </template>
              </div>
              <div class="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
                <span class="min-w-0 truncate">{{ config.group }}</span>
                <Badge variant="outline" class="h-4 shrink-0 px-1 text-[10px]">{{ configType(config) }}</Badge>
              </div>
              <div v-if="config.content && configContentFilter.trim()" class="truncate font-mono text-[10px] text-muted-foreground">
                {{ matchSnippet(config.content, configContentFilter) }}
              </div>
              </button>
              <div
                v-if="!configs.length && !loadingConfigs"
                class="px-3 py-6 text-center text-xs text-muted-foreground"
              >
                暂无配置
              </div>
            </div>
            <div class="flex h-8 shrink-0 items-center justify-between border-t px-2 text-[11px] text-muted-foreground">
              <span>{{ configs.length }} 条<span v-if="configTotalCount"> / {{ configTotalCount }}</span></span>
              <span class="flex items-center gap-1">
                <button type="button" class="rounded border px-1.5" :disabled="configPageNo <= 1 || loadingConfigs" @click="showConfigPage(configPageNo - 1)">上一页</button>
                <span>{{ configPageNo }}</span>
                <button type="button" class="rounded border px-1.5" :disabled="!configHasMore || loadingConfigs" @click="showConfigPage(configPageNo + 1)">下一页</button>
              </span>
            </div>
          </section>
        </aside>
      </Pane>
      <Pane :size="nacosMainSizes[1]" :min-size="35" class="min-h-0">
        <main class="h-full min-h-0 flex flex-col">
          <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
            <button
              type="button"
              class="h-7 rounded border px-2 text-xs flex items-center gap-1.5"
              :class="activeWorkspaceTab === 'configs' ? 'bg-muted font-medium' : 'bg-background text-muted-foreground'"
              @click="activeWorkspaceTab = 'configs'"
            >
              <FileText class="h-3.5 w-3.5" />
              配置编辑
            </button>
            <button
              type="button"
              class="h-7 rounded border px-2 text-xs flex items-center gap-1.5"
              :class="
                activeWorkspaceTab === 'services' ? 'bg-muted font-medium' : 'bg-background text-muted-foreground'
              "
              @click="activeWorkspaceTab = 'services'"
            >
              <Server class="h-3.5 w-3.5" />
              服务发现
              <Badge variant="outline" class="h-4 px-1 text-[10px]">{{ services.length }}</Badge>
            </button>
          </div>

          <section v-if="activeWorkspaceTab === 'configs'" class="min-h-0 flex-1 flex flex-col">
            <div class="h-10 shrink-0 px-3 border-b flex items-center gap-2">
              <FileText class="h-3.5 w-3.5 text-muted-foreground" />
              <span class="text-xs font-medium">配置编辑</span>
              <div class="flex-1" />
              <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="replaceDialogOpen = true">
                全局替换
              </Button>
              <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="resetConfigEditor">
                <Plus class="h-3.5 w-3.5" />
                新建
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="!editDataId.trim()"
                @click="copyConfigDraft"
              >
                <Copy class="h-3.5 w-3.5" />
                复制
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="formattingConfig || !canFormatConfigContent"
                @click="formatConfigContent"
              >
                <Loader2 v-if="formattingConfig" class="h-3.5 w-3.5 animate-spin" />
                <Braces v-else class="h-3.5 w-3.5" />
                格式化
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="exportingConfigs || !editDataId.trim()"
                @click="exportCurrentConfig"
              >
                <Loader2 v-if="exportingConfigs" class="h-3.5 w-3.5 animate-spin" />
                <Download v-else class="h-3.5 w-3.5" />
                导出
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="importingConfigs"
                @click="importConfigsFromFile"
              >
                <Loader2 v-if="importingConfigs" class="h-3.5 w-3.5 animate-spin" />
                <Upload v-else class="h-3.5 w-3.5" />
                导入
              </Button>
              <Button
                v-if="!activeConfigWatch"
                variant="outline"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="configWatchStarting || !editDataId.trim() || !editGroup.trim()"
                title="通过 Nacos 长轮询监听当前配置变更"
                @click="startRemoteConfigWatch"
              >
                <Loader2 v-if="configWatchStarting" class="h-3.5 w-3.5 animate-spin" />
                <Bell v-else class="h-3.5 w-3.5" />
                监听变更
              </Button>
              <Button
                v-else
                variant="destructive"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="configWatchStopping"
                @click="stopRemoteConfigWatch(true)"
              >
                <Loader2 v-if="configWatchStopping" class="h-3.5 w-3.5 animate-spin" />
                <Square v-else class="h-3.5 w-3.5" />
                停止监听
              </Button>
              <Badge v-if="activeConfigWatch" variant="secondary" class="h-5 px-1.5 text-[11px]">
                长轮询监听中
              </Badge>
              <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="savingConfig" @click="saveConfig">
                <Loader2 v-if="savingConfig" class="h-3.5 w-3.5 animate-spin" />
                <Save v-else class="h-3.5 w-3.5" />
                保存
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5 text-destructive"
                :disabled="deletingConfig || !editDataId.trim()"
                @click="deleteConfig"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </Button>
            </div>
            <div class="h-10 shrink-0 border-b px-3 flex items-center gap-2">
              <span class="shrink-0 text-xs text-muted-foreground">复制到</span>
              <select
                v-model="cloneTargetNamespaceId"
                class="h-7 min-w-0 max-w-64 flex-1 rounded border bg-background px-2 text-xs"
              >
                <option v-for="ns in cloneNamespaceOptions" :key="ns.namespace_id || 'public'" :value="ns.namespace_id">
                  {{ namespaceLabel(ns) }}
                </option>
              </select>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5 px-2 text-xs"
                :disabled="cloningConfig || !editDataId.trim() || !cloneNamespaceOptions.length"
                @click="cloneCurrentConfigToNamespace"
              >
                <Loader2 v-if="cloningConfig" class="h-3.5 w-3.5 animate-spin" />
                <Copy v-else class="h-3.5 w-3.5" />
                复制配置
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5 px-2 text-xs"
                :disabled="copyingConfigList || !configs.length || !cloneNamespaceOptions.length"
                @click="cloneCurrentConfigListToNamespace"
              >
                <Loader2 v-if="copyingConfigList" class="h-3.5 w-3.5 animate-spin" />
                <Copy v-else class="h-3.5 w-3.5" />
                复制列表
              </Button>
              <Button
                variant="outline"
                size="sm"
                class="h-7 gap-1.5 px-2 text-xs"
                :disabled="exportingConfigList || !configs.length"
                @click="exportCurrentConfigList"
              >
                <Loader2 v-if="exportingConfigList" class="h-3.5 w-3.5 animate-spin" />
                <Download v-else class="h-3.5 w-3.5" />
                导出列表
              </Button>
            </div>
            <div class="shrink-0 border-b p-3 grid grid-cols-[minmax(0,1fr)_180px_120px] gap-2">
              <Input v-model="editDataId" class="h-8 text-xs" placeholder="Data ID" />
              <Input v-model="editGroup" class="h-8 text-xs" placeholder="Group" />
              <select v-model="editType" class="h-8 rounded border bg-background px-2 text-xs">
                <option v-for="type in NACOS_CONFIG_TYPES" :key="type" :value="type">{{ type }}</option>
              </select>
            </div>
            <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onNacosConfigResized">
              <Pane :size="nacosConfigSizes[0]" :min-size="35" class="min-h-0">
                <div class="h-full min-h-0 p-3 flex flex-col gap-2">
                  <div
                    v-if="hasConfigChanges"
                    class="shrink-0 max-h-36 overflow-auto rounded border bg-muted/20 text-xs"
                  >
                    <div class="h-8 px-2 border-b flex items-center gap-2">
                      <span class="font-medium">Pending changes</span>
                      <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
                        {{ configDiffPreview.changed }} lines
                      </Badge>
                      <Badge v-if="editDataId !== originalDataId" variant="secondary" class="h-5 px-1.5 text-[11px]">
                        data id
                      </Badge>
                      <Badge v-if="editGroup !== originalGroup" variant="secondary" class="h-5 px-1.5 text-[11px]">
                        group
                      </Badge>
                      <Badge v-if="editType !== originalType" variant="secondary" class="h-5 px-1.5 text-[11px]">
                        type
                      </Badge>
                    </div>
                    <div
                      v-for="row in configDiffPreview.rows"
                      :key="row.line"
                      class="grid grid-cols-[52px_minmax(0,1fr)_minmax(0,1fr)] border-b last:border-b-0 font-mono text-[11px]"
                    >
                      <span class="px-2 py-1 text-muted-foreground">L{{ row.line }}</span>
                      <span class="min-w-0 whitespace-pre-wrap break-all bg-destructive/10 px-2 py-1">
                        {{ row.before || "(empty)" }}
                      </span>
                      <span class="min-w-0 whitespace-pre-wrap break-all bg-emerald-500/10 px-2 py-1">
                        {{ row.after || "(empty)" }}
                      </span>
                    </div>
                    <div v-if="configDiffPreview.hidden" class="px-2 py-1 text-[11px] text-muted-foreground">
                      {{ configDiffPreview.hidden }} more changed lines
                    </div>
                  </div>
                  <div
                    v-if="configWatchError"
                    class="rounded border border-destructive/40 bg-destructive/10 px-2 py-1.5 text-xs text-destructive flex items-center justify-between gap-2"
                  >
                    <span class="min-w-0 break-all">长轮询监听错误：{{ configWatchError }}</span>
                    <Button size="sm" variant="ghost" class="h-6 px-2 shrink-0" @click="configWatchError = ''">
                      关闭
                    </Button>
                  </div>
                  <div
                    v-if="remoteConfigDeleted"
                    class="rounded border border-destructive/40 bg-destructive/10 px-2 py-1.5 text-xs text-destructive flex flex-wrap items-center gap-2"
                  >
                    <span>
                      远端配置已被删除<template v-if="remoteConfigChangedAt">（{{ formatWatchTime(remoteConfigChangedAt) }}）</template>
                    </span>
                    <Button size="sm" variant="ghost" class="h-6 px-2" @click="remoteConfigDeleted = false">忽略</Button>
                  </div>
                  <div v-if="remoteConfigContent != null" class="rounded border border-amber-500/40 bg-amber-500/10 p-2 text-xs">
                    <div class="flex flex-wrap items-center gap-2">
                      <span>
                        远端配置已变化<template v-if="remoteConfigChangedAt">（{{ formatWatchTime(remoteConfigChangedAt) }}）</template>
                      </span>
                      <Button size="sm" class="h-6 px-2" @click="applyRemoteConfig">载入远端</Button>
                      <Button size="sm" variant="ghost" class="h-6 px-2" @click="remoteConfigContent = null">忽略</Button>
                    </div>
                    <div v-if="remoteConfigDiff && remoteConfigDiff.rows.length" class="mt-2 max-h-28 overflow-auto rounded border bg-background">
                      <div
                        v-for="row in remoteConfigDiff.rows"
                        :key="row.line"
                        class="grid grid-cols-[52px_minmax(0,1fr)_minmax(0,1fr)] border-b last:border-b-0 font-mono text-[11px]"
                      >
                        <span class="px-2 py-1 text-muted-foreground">L{{ row.line }}</span>
                        <span class="min-w-0 whitespace-pre-wrap break-all bg-destructive/10 px-2 py-1">{{ row.before || "(empty)" }}</span>
                        <span class="min-w-0 whitespace-pre-wrap break-all bg-emerald-500/10 px-2 py-1">{{ row.after || "(empty)" }}</span>
                      </div>
                    </div>
                  </div>
                  <NacosConfigEditor
                    ref="configEditorRef"
                    v-model="editContent"
                    :config-type="editType"
                    :data-id="editDataId"
                    :loading="loadingConfigContent"
                  />
                </div>
              </Pane>
              <Pane :size="nacosConfigSizes[1]" :min-size="18" class="min-h-0">
                <aside class="h-full min-h-0 border-l flex flex-col">
                  <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
                    <span class="text-xs font-medium">版本历史</span>
                    <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ configHistory.length }}</Badge>
                    <div class="flex-1" />
                    <Button
                      variant="ghost"
                      size="icon"
                      class="h-6 w-6"
                      :disabled="loadingConfigHistory || !editDataId.trim() || !editGroup.trim()"
                      @click="loadConfigHistory"
                    >
                      <Loader2 v-if="loadingConfigHistory" class="h-3.5 w-3.5 animate-spin" />
                      <RefreshCw v-else class="h-3.5 w-3.5" />
                    </Button>
                  </div>
                  <div class="min-h-0 flex-1 overflow-auto">
                    <button
                      v-for="history in configHistory"
                      :key="history.id"
                      type="button"
                      class="w-full px-3 py-2 text-left hover:bg-muted"
                      :class="selectedHistory?.id === history.id ? 'bg-muted' : ''"
                      @click="openConfigHistory(history)"
                    >
                      <div class="flex items-center gap-2 text-xs">
                        <span class="font-medium">#{{ history.id }}</span>
                        <Badge v-if="history.op_type" variant="outline" class="h-4 px-1 text-[10px]">
                          {{ history.op_type }}
                        </Badge>
                      </div>
                      <div class="truncate text-[11px] text-muted-foreground">{{ configHistoryLabel(history) }}</div>
                      <div class="truncate text-[11px] text-muted-foreground">
                        {{ history.src_user || history.src_ip }}
                      </div>
                    </button>
                    <div
                      v-if="!configHistory.length && !loadingConfigHistory"
                      class="px-3 py-6 text-center text-xs text-muted-foreground"
                    >
                      暂无历史
                    </div>
                  </div>
                  <div v-if="selectedHistory" class="max-h-64 shrink-0 border-t bg-muted/10 flex flex-col">
                    <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
                      <span class="text-xs font-medium">#{{ selectedHistory.id }} 对比</span>
                      <Badge variant="outline" class="h-5 px-1.5 text-[11px]">
                        {{ historyDiffPreview.changed }} lines
                      </Badge>
                      <div class="flex-1" />
                      <Button
                        variant="ghost"
                        size="sm"
                        class="h-7 gap-1.5 px-2 text-xs"
                        :disabled="rollingBackConfig || loadingHistoryContent"
                        @click="rollbackConfigHistory"
                      >
                        <Loader2 v-if="rollingBackConfig" class="h-3.5 w-3.5 animate-spin" />
                        <RotateCcw v-else class="h-3.5 w-3.5" />
                        回滚
                      </Button>
                      <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="clearConfigHistorySelection">
                        关闭
                      </Button>
                    </div>
                    <div v-if="loadingHistoryContent" class="px-3 py-4 text-xs text-muted-foreground">加载中...</div>
                    <div v-else class="min-h-0 overflow-auto text-xs">
                      <div
                        v-for="row in historyDiffPreview.rows"
                        :key="row.line"
                        class="grid grid-cols-[48px_minmax(0,1fr)_minmax(0,1fr)] border-b font-mono text-[11px]"
                      >
                        <span class="px-2 py-1 text-muted-foreground">L{{ row.line }}</span>
                        <span class="min-w-0 whitespace-pre-wrap break-all bg-destructive/10 px-2 py-1">
                          {{ row.before || "(empty)" }}
                        </span>
                        <span class="min-w-0 whitespace-pre-wrap break-all bg-emerald-500/10 px-2 py-1">
                          {{ row.after || "(empty)" }}
                        </span>
                      </div>
                      <div
                        v-if="!historyDiffPreview.changed"
                        class="px-3 py-4 text-center text-xs text-muted-foreground"
                      >
                        内容一致
                      </div>
                      <div v-if="historyDiffPreview.hidden" class="px-2 py-1 text-[11px] text-muted-foreground">
                        {{ historyDiffPreview.hidden }} more changed lines
                      </div>
                    </div>
                  </div>
                </aside>
              </Pane>
            </Splitpanes>
          </section>

          <section v-else class="min-h-0 flex-1 flex flex-col">
            <Splitpanes class="dbx-workspace-splitpanes min-h-0 flex-1" @resized="onNacosServiceResized">
              <Pane :size="nacosServiceSizes[0]" :min-size="18" class="min-h-0">
                <div class="h-full min-h-0 border-r flex flex-col">
                  <div class="h-10 shrink-0 px-3 border-b flex items-center gap-2">
                    <Server class="h-3.5 w-3.5 text-muted-foreground" />
                    <span class="text-xs font-medium">服务列表</span>
                    <div class="flex-1" />
                    <Button variant="ghost" size="icon" class="h-6 w-6" @click="openCreateServiceForm">
                      <Plus class="h-3.5 w-3.5" />
                    </Button>
                  </div>
                  <div v-if="serviceFormOpen" class="shrink-0 border-b bg-muted/20 p-2 grid gap-2">
                    <Input v-model="serviceNameDraft" class="h-7 text-xs" placeholder="Service name" />
                    <Input v-model="serviceGroupDraft" class="h-7 text-xs" placeholder="Group" />
                    <label class="grid gap-1 text-[11px] text-muted-foreground">
                      Protect threshold
                      <input
                        v-model.number="serviceProtectThreshold"
                        type="number"
                        min="0"
                        max="1"
                        step="0.01"
                        class="h-7 rounded border bg-background px-2 text-xs text-foreground"
                      />
                    </label>
                    <div class="flex justify-end gap-2">
                      <Button variant="ghost" size="sm" class="h-7 px-2 text-xs" @click="serviceFormOpen = false">
                        取消
                      </Button>
                      <Button size="sm" class="h-7 gap-1.5 px-2 text-xs" :disabled="savingService" @click="saveService">
                        <Loader2 v-if="savingService" class="h-3.5 w-3.5 animate-spin" />
                        <Save v-else class="h-3.5 w-3.5" />
                        保存
                      </Button>
                    </div>
                  </div>
                  <div class="h-9 shrink-0 px-3 border-b flex items-center gap-2">
                    <Input v-model="serviceNameFilter" class="h-7 text-xs" placeholder="筛选服务名" />
                    <Input v-model="groupName" class="h-7 text-xs" placeholder="Group" @keyup.enter="loadServices" />
                    <Button
                      variant="outline"
                      size="icon"
                      class="h-7 w-7"
                      :disabled="loadingServices"
                      @click="loadServices"
                    >
                      <Loader2 v-if="loadingServices" class="h-3.5 w-3.5 animate-spin" />
                      <RefreshCw v-else class="h-3.5 w-3.5" />
                    </Button>
                  </div>
                  <div class="min-h-0 flex-1 overflow-auto">
                    <div
                      v-for="service in visibleServices"
                      :key="service.name"
                      class="group w-full h-8 px-3 text-left text-xs flex items-center gap-2 hover:bg-muted"
                      :class="selectedServiceName === service.name ? 'bg-muted font-medium' : ''"
                    >
                      <button type="button" class="min-w-0 flex-1 text-left" @click="loadInstances(service.name)">
                        <span class="truncate">{{ service.name }}</span>
                      </button>
                      <Button
                        variant="ghost"
                        size="icon"
                        class="ml-auto h-6 w-6 shrink-0 text-destructive opacity-0 group-hover:opacity-100"
                        :disabled="deletingServiceName === service.name"
                        @click.stop="deleteService(service)"
                      >
                        <Loader2 v-if="deletingServiceName === service.name" class="h-3.5 w-3.5 animate-spin" />
                        <Trash2 v-else class="h-3.5 w-3.5" />
                      </Button>
                    </div>
                    <div
                      v-if="!visibleServices.length && !loadingServices"
                      class="px-3 py-6 text-center text-xs text-muted-foreground"
                    >
                      暂无服务
                    </div>
                  </div>
                </div>
              </Pane>
              <Pane :size="nacosServiceSizes[1]" :min-size="30" class="min-h-0">
                <div class="h-full min-h-0 flex flex-col">
                  <div class="h-10 shrink-0 px-3 border-b flex items-center gap-2">
                    <Server class="h-3.5 w-3.5 text-muted-foreground" />
                    <span class="text-xs font-medium">服务实例</span>
                    <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ instances.length }}</Badge>
                  </div>
                  <div class="min-h-0 flex-1 overflow-auto">
                    <table class="w-full text-xs">
                      <thead class="bg-muted/40 text-muted-foreground">
                        <tr>
                          <th class="h-7 px-3 text-left font-medium">Address</th>
                          <th class="h-7 px-3 text-left font-medium">Healthy</th>
                          <th class="h-7 px-3 text-left font-medium">Enabled</th>
                          <th class="h-7 px-3 text-left font-medium">Cluster</th>
                          <th class="h-7 px-3 text-left font-medium">Weight</th>
                          <th class="h-7 px-3 text-right font-medium">Actions</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr v-for="instance in instances" :key="`${instance.ip}:${instance.port}`" class="border-t">
                          <td class="h-8 px-3 font-mono">{{ instance.ip }}:{{ instance.port }}</td>
                          <td class="h-8 px-3">{{ instance.healthy ? "yes" : "no" }}</td>
                          <td class="h-8 px-3">{{ instance.enabled ? "yes" : "no" }}</td>
                          <td class="h-8 px-3">{{ instance.cluster_name || "-" }}</td>
                          <td class="h-8 px-3">{{ instance.weight ?? "-" }}</td>
                          <td class="h-8 px-3">
                            <div class="flex justify-end gap-1">
                              <Button
                                variant="ghost"
                                size="sm"
                                class="h-6 px-2 text-[11px]"
                                :disabled="mutatingInstanceKey === instanceKey(instance)"
                                @click="toggleInstanceEnabled(instance)"
                              >
                                <Loader2
                                  v-if="mutatingInstanceKey === instanceKey(instance)"
                                  class="h-3 w-3 animate-spin"
                                />
                                {{ instance.enabled ? "停用" : "启用" }}
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                class="h-6 px-2 text-[11px]"
                                :disabled="mutatingInstanceKey === instanceKey(instance)"
                                @click="editInstanceWeight(instance)"
                              >
                                权重
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                class="h-6 px-2 text-[11px] text-destructive"
                                :disabled="mutatingInstanceKey === instanceKey(instance)"
                                @click="deleteInstance(instance)"
                              >
                                下线
                              </Button>
                            </div>
                          </td>
                        </tr>
                        <tr v-if="!instances.length">
                          <td colspan="6" class="h-16 px-3 text-center text-muted-foreground">
                            {{ loadingInstances ? "加载中..." : "暂无实例" }}
                          </td>
                        </tr>
                      </tbody>
                    </table>
                  </div>
                </div>
              </Pane>
            </Splitpanes>
          </section>
        </main>
      </Pane>
    </Splitpanes>
  </div>

  <NacosConfigReplaceDialog
    v-model:open="replaceDialogOpen"
    :connection-id="connectionId"
    :namespace-id="selectedNamespaceId || null"
    :group="configGroupFilter"
    :data-id="configDataIdFilter"
    :request-write="requestNacosWrite"
    @applied="loadConfigs"
  />

  <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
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
