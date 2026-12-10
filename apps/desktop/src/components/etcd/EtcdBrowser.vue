<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { Bell, Loader2, Plus, RefreshCw, Save, Square, Trash2, X } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import * as api from "@/lib/api";
import type { EtcdKeyEntry, EtcdKv, EtcdWatchEvent, EtcdWatchInfo, EtcdWatchMode } from "@/lib/api";
import { useProductionOpsWriteGate } from "@/composables/useProductionOpsWriteGate";
import ProductionOpsUnlockDialog from "@/components/editor/ProductionOpsUnlockDialog.vue";
import { useToast } from "@/composables/useToast";

const props = defineProps<{ connectionId: string }>();
const { toast } = useToast();
const { unlockOpen, unlockDetails, lastGateMessage, ensureOpsWriteAllowed, confirmProductionUnlock } =
  useProductionOpsWriteGate();

const prefix = ref("/");
const entries = ref<EtcdKeyEntry[]>([]);
const selected = ref<EtcdKv | null>(null);
const editValue = ref("");
const loading = ref(false);
const saving = ref(false);
const error = ref("");
const creatingKey = ref(false);
const newKeyPath = ref("/");
const newKeyValue = ref("");
const newKeyEncoding = ref<"utf8" | "base64">("utf8");

const watchMode = ref<EtcdWatchMode>("prefix");
const activeWatch = ref<EtcdWatchInfo | null>(null);
const watchEvents = ref<EtcdWatchEvent[]>([]);
const watchStarting = ref(false);
const watchStopping = ref(false);
const watchError = ref("");
let unlistenWatchEvents: (() => void) | null = null;

const watchTarget = computed(() => {
  if (watchMode.value === "key") {
    return selected.value?.key || prefix.value || "/";
  }
  return prefix.value || "/";
});

async function refreshList() {
  loading.value = true;
  error.value = "";
  try {
    const result = await api.etcdListKeys(props.connectionId, prefix.value || "/");
    entries.value = result.entries;
    prefix.value = result.prefix;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    entries.value = [];
  } finally {
    loading.value = false;
  }
}

async function openKey(key: string) {
  creatingKey.value = false;
  error.value = "";
  try {
    selected.value = await api.etcdGetKey(props.connectionId, key);
    editValue.value = selected.value.value;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    selected.value = null;
  }
}

function openCreateKey() {
  const base = prefix.value || "/";
  newKeyPath.value = base.endsWith("/") ? base : `${base}/`;
  newKeyValue.value = "";
  newKeyEncoding.value = "utf8";
  creatingKey.value = true;
  error.value = "";
}

function cancelCreateKey() {
  creatingKey.value = false;
}

async function createNewKey() {
  const key = newKeyPath.value.trim();
  if (!key) {
    error.value = "Key 不能为空";
    return;
  }
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `etcd create ${key}`,
      onUnlocked: () => {
        void createNewKey();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    await api.etcdPutKey(props.connectionId, {
      key,
      value: newKeyValue.value,
      value_encoding: newKeyEncoding.value,
    });
    creatingKey.value = false;
    toast(`已创建 ${key}`);
    await refreshList();
    await openKey(key);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    saving.value = false;
  }
}

async function openEntry(entry: EtcdKeyEntry) {
  if (entry.is_prefix) {
    prefix.value = entry.key;
    selected.value = null;
    await refreshList();
    return;
  }
  await openKey(entry.key);
}

function goUp() {
  if (prefix.value === "/") return;
  const parts = prefix.value.split("/").filter(Boolean);
  parts.pop();
  prefix.value = parts.length ? `/${parts.join("/")}` : "/";
  void refreshList();
}

async function saveSelected() {
  if (!selected.value) return;
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `etcd put ${selected.value.key}`,
      onUnlocked: () => {
        void saveSelected();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    await api.etcdPutKey(props.connectionId, {
      key: selected.value.key,
      value: editValue.value,
      value_encoding: selected.value.value_encoding === "base64" ? "base64" : "utf8",
    });
    toast(`已保存 ${selected.value.key}`);
    selected.value = await api.etcdGetKey(props.connectionId, selected.value.key);
    editValue.value = selected.value.value;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    saving.value = false;
  }
}

async function deleteSelected() {
  if (!selected.value) return;
  if (
    !ensureOpsWriteAllowed(props.connectionId, {
      actionLabel: `etcd delete ${selected.value.key}`,
      onUnlocked: () => {
        void deleteSelected();
      },
    })
  ) {
    error.value = lastGateMessage.value;
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    const result = await api.etcdDeleteKey(props.connectionId, {
      key: selected.value.key,
      prefix: false,
    });
    toast(`已删除 ${result.deleted} 个 key`);
    selected.value = null;
    editValue.value = "";
    await refreshList();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    saving.value = false;
  }
}

function newWatchId() {
  return `${props.connectionId}-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

function formatWatchTime(ms: number) {
  return new Date(ms).toLocaleTimeString();
}

function watchEventTitle(event: EtcdWatchEvent) {
  if (event.status === "started") return "Watch 已启动";
  if (event.status === "stopped") return "Watch 已停止";
  if (event.status === "error") return "Watch 异常";
  return event.event_type || "Watch 事件";
}

function watchEventTarget(event: EtcdWatchEvent) {
  return event.event_key || event.watched_key;
}

function summarizeValue(value: string | null) {
  if (value == null) return "";
  const singleLine = value.replace(/\s+/g, " ").trim();
  return singleLine.length > 140 ? `${singleLine.slice(0, 140)}…` : singleLine;
}

async function ensureWatchListener() {
  if (unlistenWatchEvents) return;
  unlistenWatchEvents = await api.listenEtcdWatchEvents((event) => {
    if (event.connection_id !== props.connectionId) return;
    if (activeWatch.value && event.watch_id !== activeWatch.value.watch_id) return;
    watchEvents.value = [event, ...watchEvents.value].slice(0, 100);
    if (event.status === "error") {
      watchError.value = event.error || "etcd Watch 失败";
      if (activeWatch.value?.watch_id === event.watch_id) activeWatch.value = null;
    }
    if (event.status === "stopped" && activeWatch.value?.watch_id === event.watch_id) {
      activeWatch.value = null;
    }
  });
}

async function startWatch() {
  if (activeWatch.value) return;
  watchStarting.value = true;
  watchError.value = "";
  try {
    await ensureWatchListener();
    const info = await api.etcdStartWatch(props.connectionId, {
      watch_id: newWatchId(),
      key: watchTarget.value,
      mode: watchMode.value,
    });
    activeWatch.value = info;
    toast(`开始监听 ${info.mode === "prefix" ? "前缀" : "Key"}: ${info.key}`);
  } catch (err) {
    watchError.value = err instanceof Error ? err.message : String(err);
  } finally {
    watchStarting.value = false;
  }
}

async function stopWatch(showToast = true) {
  const watch = activeWatch.value;
  if (!watch) return;
  watchStopping.value = true;
  watchError.value = "";
  try {
    const stopped = await api.etcdStopWatch(watch.watch_id);
    if (!stopped) activeWatch.value = null;
    if (showToast && stopped) toast(`已停止监听 ${watch.key}`);
  } catch (err) {
    watchError.value = err instanceof Error ? err.message : String(err);
  } finally {
    watchStopping.value = false;
  }
}

onMounted(() => {
  void refreshList();
});

onBeforeUnmount(() => {
  if (activeWatch.value) {
    void stopWatch(false);
  }
  unlistenWatchEvents?.();
  unlistenWatchEvents = null;
});
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="min-h-10 shrink-0 border-b flex flex-wrap items-center gap-2 px-3 py-1.5">
      <span class="text-sm font-medium">etcd</span>
      <Input v-model="prefix" class="h-7 w-64 font-mono" @keydown.enter.prevent="refreshList" />
      <Button variant="outline" size="sm" class="h-7" :disabled="prefix === '/'" @click="goUp">上级</Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" :disabled="loading" @click="refreshList">
        <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        刷新
      </Button>
      <Button variant="outline" size="sm" class="h-7 gap-1.5" @click="openCreateKey">
        <Plus class="h-3.5 w-3.5" />
        新建 Key
      </Button>
      <div class="h-4 w-px bg-border mx-1" />
      <select
        v-model="watchMode"
        class="h-7 rounded border bg-background px-2 text-xs"
        :disabled="!!activeWatch || watchStarting"
      >
        <option value="prefix">Watch 前缀</option>
        <option value="key">Watch 单 Key</option>
      </select>
      <Button
        v-if="!activeWatch"
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="watchStarting"
        :title="`监听 ${watchTarget}`"
        @click="startWatch"
      >
        <Loader2 v-if="watchStarting" class="h-3.5 w-3.5 animate-spin" />
        <Bell v-else class="h-3.5 w-3.5" />
        开始 Watch
      </Button>
      <Button
        v-else
        variant="destructive"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="watchStopping"
        @click="stopWatch()"
      >
        <Loader2 v-if="watchStopping" class="h-3.5 w-3.5 animate-spin" />
        <Square v-else class="h-3.5 w-3.5" />
        停止 Watch
      </Button>
      <Badge v-if="activeWatch" variant="secondary" class="h-5 px-1.5 text-[11px] font-mono">
        {{ activeWatch.mode }}: {{ activeWatch.key }}
      </Badge>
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
    <div class="min-h-0 flex-1 grid grid-cols-1 md:grid-cols-2">
      <div class="min-h-0 overflow-auto border-r">
        <table class="w-full text-left text-[11px]">
          <thead class="sticky top-0 bg-muted/60">
            <tr>
              <th class="px-2 py-1 font-medium">Key</th>
              <th class="px-2 py-1 font-medium">Type</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="entry in entries"
              :key="entry.key"
              class="border-t hover:bg-accent/30 cursor-pointer"
              @click="openEntry(entry)"
            >
              <td class="px-2 py-1 font-mono">{{ entry.key }}</td>
              <td class="px-2 py-1">
                <Badge variant="outline" class="h-5 px-1.5 text-[10px]">
                  {{ entry.is_prefix ? `prefix${entry.child_count != null ? ` (${entry.child_count})` : ""}` : "kv" }}
                </Badge>
              </td>
            </tr>
            <tr v-if="!entries.length && !loading">
              <td colspan="2" class="px-2 py-6 text-center text-muted-foreground">无 key</td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="min-h-0 flex flex-col">
        <div class="min-h-0 flex-1 flex flex-col p-3 gap-2">
          <template v-if="creatingKey">
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-medium">新建 Key</span>
              <Button variant="ghost" size="icon" class="size-6" title="取消" @click="cancelCreateKey">
                <X class="h-3.5 w-3.5" />
              </Button>
            </div>
            <div class="flex items-center gap-2">
              <Input
                v-model="newKeyPath"
                class="h-7 flex-1 font-mono text-xs"
                placeholder="/app/config/key"
                @keydown.enter.prevent="createNewKey"
              />
              <select v-model="newKeyEncoding" class="h-7 rounded border bg-background px-2 text-xs">
                <option value="utf8">utf8</option>
                <option value="base64">base64</option>
              </select>
            </div>
            <textarea
              v-model="newKeyValue"
              class="min-h-0 flex-1 resize-none rounded-md border bg-background p-2 font-mono text-xs"
              placeholder="输入 Key 的值..."
            />
            <div class="flex gap-2">
              <Button size="sm" class="h-8 gap-1.5" :disabled="saving || !newKeyPath.trim()" @click="createNewKey">
                <Loader2 v-if="saving" class="h-3.5 w-3.5 animate-spin" />
                <Save v-else class="h-3.5 w-3.5" />
                创建
              </Button>
              <Button variant="outline" size="sm" class="h-8" :disabled="saving" @click="cancelCreateKey">
                取消
              </Button>
            </div>
          </template>
          <div v-else-if="!selected" class="text-xs text-muted-foreground">选择左侧 key 查看/编辑，或点击上方「新建 Key」</div>
          <template v-else>
            <div class="text-xs font-mono">{{ selected.key }}</div>
            <div class="text-[11px] text-muted-foreground">
              rev {{ selected.mod_revision }} · ver {{ selected.version }} · {{ selected.value_encoding }}
            </div>
            <textarea
              v-model="editValue"
              class="min-h-0 flex-1 resize-none rounded-md border bg-background p-2 font-mono text-xs"
            />
            <div class="flex gap-2">
              <Button size="sm" class="h-8 gap-1.5" :disabled="saving" @click="saveSelected">
                <Loader2 v-if="saving" class="h-3.5 w-3.5 animate-spin" />
                <Save v-else class="h-3.5 w-3.5" />
                保存
              </Button>
              <Button variant="destructive" size="sm" class="h-8 gap-1.5" :disabled="saving" @click="deleteSelected">
                <Trash2 class="h-3.5 w-3.5" />
                删除
              </Button>
            </div>
          </template>
        </div>

        <div class="h-56 shrink-0 border-t flex flex-col">
          <div class="h-8 shrink-0 px-3 border-b flex items-center gap-2">
            <Bell class="h-3.5 w-3.5 text-muted-foreground" />
            <span class="text-xs font-medium">Watch 事件</span>
            <Badge v-if="activeWatch" variant="outline" class="h-5 px-1.5 text-[11px] font-mono">
              {{ activeWatch.mode }}: {{ activeWatch.key }}
            </Badge>
            <div class="flex-1" />
            <Button
              v-if="watchEvents.length"
              variant="ghost"
              size="sm"
              class="h-6 px-2 text-[11px]"
              @click="watchEvents = []"
            >
              清空
            </Button>
          </div>
          <div
            v-if="watchError"
            class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive"
          >
            {{ watchError }}
          </div>
          <div class="min-h-0 flex-1 overflow-auto">
            <div v-if="!watchEvents.length" class="px-3 py-5 text-center text-xs text-muted-foreground">
              暂无 Watch 事件
            </div>
            <div
              v-for="event in watchEvents"
              :key="`${event.watch_id}:${event.at_ms}:${event.event_type || event.status}:${event.event_key || ''}:${event.mod_revision ?? ''}`"
              class="border-b px-3 py-2 text-xs"
            >
              <div class="flex items-center gap-2">
                <Badge
                  :variant="event.event_type === 'DELETE' || event.status === 'error' ? 'destructive' : 'outline'"
                  class="h-5 px-1.5 text-[11px]"
                >
                  {{ event.event_type || event.status }}
                </Badge>
                <span class="min-w-0 flex-1 truncate font-medium">{{ watchEventTitle(event) }}</span>
                <span class="shrink-0 text-[11px] text-muted-foreground">{{ formatWatchTime(event.at_ms) }}</span>
              </div>
              <div class="mt-1 flex items-center gap-2 font-mono text-[11px] text-muted-foreground">
                <button
                  v-if="event.event_key && event.event_type !== 'DELETE'"
                  type="button"
                  class="min-w-0 truncate text-left text-primary hover:underline"
                  @click="openKey(event.event_key)"
                >
                  {{ watchEventTarget(event) }}
                </button>
                <span v-else class="min-w-0 truncate">{{ watchEventTarget(event) }}</span>
                <span v-if="event.mod_revision != null" class="shrink-0">· rev {{ event.mod_revision }}</span>
                <span v-if="event.version != null" class="shrink-0">· v{{ event.version }}</span>
              </div>
              <div
                v-if="event.prev_value != null && event.status === 'event'"
                class="mt-1 truncate font-mono text-[11px] text-muted-foreground"
              >
                prev: {{ summarizeValue(event.prev_value) }}
              </div>
              <div
                v-if="event.value != null && event.status === 'event'"
                class="mt-0.5 truncate font-mono text-[11px]"
              >
                val: {{ summarizeValue(event.value) }}
              </div>
              <div v-if="event.error" class="mt-1 break-all text-[11px] text-destructive">
                {{ event.error }}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
    <ProductionOpsUnlockDialog v-model:open="unlockOpen" :details="unlockDetails" @confirm="confirmProductionUnlock" />
  </div>
</template>
