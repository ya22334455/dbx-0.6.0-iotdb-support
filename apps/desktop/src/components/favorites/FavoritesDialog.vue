<script setup lang="ts">
import { computed, ref } from "vue";
import { Bookmark, BookmarkPlus, Database, Download, FolderOpen, LocateFixed, Trash2, Upload } from "@lucide/vue";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import { useConnectionStore } from "@/stores/connectionStore";
import { useFavoriteStore, type FavoriteItem } from "@/stores/favoriteStore";
import { useToast } from "@/composables/useToast";
import { findTreeNodeById } from "@/lib/newQueryContext";
import { openFavoriteItem } from "@/lib/openFavorite";

const open = defineModel<boolean>("open", { default: false });
const connectionStore = useConnectionStore();
const favoriteStore = useFavoriteStore();
const { toast } = useToast();
const favoriteFilter = ref("");
const importInput = ref<HTMLInputElement | null>(null);

const filteredFavorites = computed(() => {
  const q = favoriteFilter.value.trim().toLowerCase();
  if (!q) return favoriteStore.favorites;
  return favoriteStore.favorites.filter((item) => {
    const haystack = [
      item.label,
      item.nodeType,
      item.database,
      item.schema,
      item.path,
      item.topicFilter,
      connectionName(item),
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    return haystack.includes(q);
  });
});

const selectedNode = computed(() => findTreeNodeById(connectionStore.treeNodes, connectionStore.selectedTreeNodeId));
const supportedTreeFavoriteTypes = new Set([
  "database",
  "schema",
  "table",
  "view",
  "redis-db",
  "mongo-db",
  "mongo-collection",
  "kafka-topic",
  "rabbitmq-queue",
  "rabbitmq-exchange",
  "activemq-queue",
  "activemq-topic",
  "nats-stream",
  "pulsar-topic",
  "rocketmq-topic",
  "mqtt-workspace",
  "iotdb-workspace",
  "nacos-workspace",
  "zookeeper-workspace",
  "ftp-workspace",
  "s3-workspace",
  "prometheus-workspace",
]);
const canFavoriteSelected = computed(
  () => !!selectedNode.value && supportedTreeFavoriteTypes.has(selectedNode.value.type),
);
const selectedIsFavorite = computed(() => !!selectedNode.value && favoriteStore.isFavorite(selectedNode.value.id));

function connectionType(item: FavoriteItem) {
  const config = item.connectionId ? connectionStore.getConfig(item.connectionId) : undefined;
  return config?.driver_profile || config?.db_type || item.nodeType;
}

function connectionName(item: FavoriteItem) {
  return item.connectionId ? connectionStore.getConfig(item.connectionId)?.name || item.connectionId : "-";
}

function itemTypeLabel(item: FavoriteItem) {
  if (item.nodeType === "connection") return "连接";
  // Elasticsearch exposes indices as database nodes.
  if (item.nodeType === "database") {
    const config = item.connectionId ? connectionStore.getConfig(item.connectionId) : undefined;
    if (config?.db_type === "elasticsearch") return "Index";
    return "库";
  }
  if (item.nodeType === "mongo-db" || item.nodeType === "redis-db") return "库";
  if (item.nodeType === "schema") return "Schema";
  if (item.nodeType === "table") return "表";
  if (item.nodeType === "view") return "视图";
  if (item.nodeType === "mongo-collection") return "Collection";
  if (item.nodeType === "redis-key") return "Redis Key";
  if (
    item.nodeType === "kafka-topic" ||
    item.nodeType === "mqtt-topic" ||
    item.nodeType === "activemq-topic" ||
    item.nodeType === "pulsar-topic" ||
    item.nodeType === "rocketmq-topic"
  ) {
    return "Topic";
  }
  if (item.nodeType === "rabbitmq-queue" || item.nodeType === "activemq-queue") return "Queue";
  if (item.nodeType === "rabbitmq-exchange") return "Exchange";
  if (item.nodeType === "nats-stream") return "Stream";
  if (item.nodeType === "sftp-path") return "SFTP 路径";
  if (item.nodeType === "s3-path") return "S3 路径";
  if (item.nodeType === "mqtt-workspace") return "MQTT";
  if (item.nodeType === "iotdb-workspace") return "IoTDB";
  if (item.nodeType === "nacos-workspace") return "Nacos";
  if (item.nodeType === "zookeeper-workspace") return "ZooKeeper";
  if (item.nodeType === "ftp-workspace") return "FTP";
  if (item.nodeType === "s3-workspace" || item.nodeType === "prometheus-workspace") return "S3";
  return item.nodeType;
}

function addSelected() {
  const node = selectedNode.value;
  if (!node) return;
  const added = favoriteStore.toggleTreeNode(node);
  toast(added ? "已加入收藏夹" : "已从收藏夹移除", 2000);
}

async function openFavorite(item: FavoriteItem) {
  if (await openFavoriteItem(item)) open.value = false;
}

function contextText(item: FavoriteItem) {
  return [connectionName(item), item.database, item.schema].filter(Boolean).join(" / ");
}

function exportFavorites() {
  const text = favoriteStore.exportFavoritesJson();
  const blob = new Blob([text], { type: "application/json;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
  anchor.href = url;
  anchor.download = `dbx-favorites-${stamp}.json`;
  anchor.click();
  URL.revokeObjectURL(url);
  toast("收藏夹已导出", 2000);
}

function triggerImport() {
  importInput.value?.click();
}

async function onImportFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    const text = await file.text();
    const result = favoriteStore.importFavoritesJson(text);
    toast(
      result.added > 0
        ? `已导入 ${result.added} 条${result.skipped ? `，跳过 ${result.skipped} 条` : ""}`
        : result.skipped
          ? `未新增（跳过 ${result.skipped} 条）`
          : "导入文件为空",
      3000,
    );
  } catch (error: any) {
    toast(error?.message || String(error), 4000);
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-[720px]">
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2"><Bookmark class="h-4 w-4" />收藏夹</DialogTitle>
      </DialogHeader>
      <div class="space-y-3">
        <div class="flex items-center justify-between gap-3 rounded border bg-muted/30 p-3 text-xs">
          <div class="min-w-0">
            <div class="font-medium">当前选中</div>
            <div class="mt-1 truncate text-muted-foreground">
              <template v-if="selectedNode">{{ selectedNode.label }} · {{ selectedNode.type }}</template>
              <template v-else>请先在左侧选择一个连接或对象</template>
            </div>
          </div>
          <Button size="sm" :disabled="!canFavoriteSelected" @click="addSelected">
            <BookmarkPlus class="mr-1.5 h-3.5 w-3.5" />{{ selectedIsFavorite ? "取消收藏" : "加入收藏" }}
          </Button>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <Input v-model="favoriteFilter" class="h-8 min-w-[180px] flex-1 text-xs" placeholder="筛选收藏…" />
          <Button variant="outline" size="sm" class="h-8 gap-1.5 text-xs" @click="exportFavorites">
            <Download class="h-3.5 w-3.5" />导出
          </Button>
          <Button variant="outline" size="sm" class="h-8 gap-1.5 text-xs" @click="triggerImport">
            <Upload class="h-3.5 w-3.5" />导入
          </Button>
          <input ref="importInput" type="file" accept="application/json,.json" class="hidden" @change="onImportFile" />
        </div>
        <div
          v-if="favoriteStore.favorites.length === 0"
          class="rounded border border-dashed p-8 text-center text-sm text-muted-foreground"
        >
          还没有收藏项
        </div>
        <div
          v-else-if="filteredFavorites.length === 0"
          class="rounded border border-dashed p-6 text-center text-sm text-muted-foreground"
        >
          没有匹配的收藏
        </div>
        <div v-else class="max-h-[420px] overflow-auto rounded border">
          <div
            v-for="item in filteredFavorites"
            :key="item.id"
            class="grid grid-cols-[minmax(0,1fr)_110px_120px_88px] items-center gap-3 border-b px-3 py-2 text-xs last:border-b-0"
          >
            <div class="flex min-w-0 items-center gap-2">
              <DatabaseIcon v-if="item.connectionId" :db-type="connectionType(item)" class="h-4 w-4 shrink-0" />
              <Database v-else class="h-4 w-4 shrink-0 text-muted-foreground" />
              <div class="min-w-0">
                <div class="truncate font-medium">{{ item.label }}</div>
                <div class="truncate text-muted-foreground">{{ contextText(item) }}</div>
              </div>
            </div>
            <div class="truncate text-muted-foreground">{{ itemTypeLabel(item) }}</div>
            <Button variant="ghost" size="sm" class="h-7 px-2" @click="openFavorite(item)"
              ><LocateFixed class="mr-1.5 h-3.5 w-3.5" />定位</Button
            >
            <Button variant="ghost" size="sm" class="h-7 px-2 text-destructive" @click="favoriteStore.remove(item.id)"
              ><Trash2 class="mr-1.5 h-3.5 w-3.5" />移除</Button
            >
          </div>
        </div>
      </div>
      <DialogFooter
        ><Button variant="outline" @click="open = false"
          ><FolderOpen class="mr-1.5 h-3.5 w-3.5" />关闭</Button
        ></DialogFooter
      >
    </DialogContent>
  </Dialog>
</template>
