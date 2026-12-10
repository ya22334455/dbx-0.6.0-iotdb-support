<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Bookmark, FileText, Search, Settings2, Zap } from "@lucide/vue";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import { copyToClipboard } from "@/lib/clipboard";
import { formatConnectionInfo, formatConnectionUrl } from "@/lib/connectionUrl";
import { formatSshCliCommand } from "@/lib/sshCli";
import { filterCommandPaletteEntries, formatCurrentLocation, type CommandPaletteEntry } from "@/lib/commandPalette";
import { getConnectionLastUsedMap } from "@/lib/connectionUsage";
import { openFavoriteItem } from "@/lib/openFavorite";
import { formatShortcut } from "@/lib/shortcutRegistry";
import { useConnectionStore } from "@/stores/connectionStore";
import { useFavoriteStore } from "@/stores/favoriteStore";
import { useQueryStore } from "@/stores/queryStore";
import { useToast } from "@/composables/useToast";

const open = defineModel<boolean>("open", { default: false });
const emit = defineEmits<{
  action: [id: string];
}>();

const { t } = useI18n();
const { toast } = useToast();
const connectionStore = useConnectionStore();
const queryStore = useQueryStore();
const favoriteStore = useFavoriteStore();

const query = ref("");
const activeIndex = ref(0);
const inputRef = ref<HTMLInputElement | null>(null);

const GROUP_ORDER = ["recent", "tab", "connection", "favorite", "action"] as const;
const GROUP_LABEL: Record<(typeof GROUP_ORDER)[number], string> = {
  recent: "commandPalette.groupRecent",
  tab: "commandPalette.groupTabs",
  connection: "commandPalette.groupConnections",
  favorite: "commandPalette.groupFavorites",
  action: "commandPalette.groupActions",
};

type PaletteItem = CommandPaletteEntry & { run: () => void | Promise<void> };

const actionItems = computed<PaletteItem[]>(() => [
  {
    id: "action:new-connection",
    group: "action",
    title: t("toolbar.newConnection"),
    keywords: "new connection",
    run: () => emit("action", "new-connection"),
  },
  {
    id: "action:new-query",
    group: "action",
    title: t("toolbar.newQuery"),
    keywords: "new query sql",
    run: () => emit("action", "new-query"),
  },
  {
    id: "action:copy-location",
    group: "action",
    title: t("commandPalette.copyLocation"),
    subtitle: currentLocation.value || undefined,
    keywords: "copy path location uri",
    run: () => copyCurrentLocation(),
  },
  {
    id: "action:copy-connection-url",
    group: "action",
    title: t("contextMenu.copyConnectionUrl"),
    subtitle: currentConnectionUrl.value || undefined,
    keywords: "copy url dsn connection string",
    run: () => copyCurrentConnectionUrl(),
  },
  {
    id: "action:copy-connection-info",
    group: "action",
    title: t("contextMenu.copyConnectionInfo"),
    keywords: "copy jdbc dsn cli connection info",
    run: () => copyCurrentConnectionInfo(),
  },
  ...(currentSshCommand.value
    ? [
        {
          id: "action:copy-ssh-command",
          group: "action" as const,
          title: t("contextMenu.copySshCommand"),
          subtitle: currentSshCommand.value,
          keywords: "copy ssh command cli user host",
          run: () => copyCurrentSshCommand(),
        },
      ]
    : []),
  {
    id: "action:reopen-tab",
    group: "action",
    title: t("contextMenu.reopenClosedTab"),
    keywords: "reopen closed tab undo",
    run: () => {
      if (!queryStore.reopenLastClosedTab()) toast(t("contextMenu.noClosedTabs"), 2000);
    },
  },
  {
    id: "action:favorites",
    group: "action",
    title: t("commandPalette.openFavorites"),
    keywords: "bookmark favorite",
    run: () => emit("action", "open-favorites"),
  },
  {
    id: "action:settings",
    group: "action",
    title: t("settings.title"),
    keywords: "settings preferences",
    run: () => emit("action", "open-settings"),
  },
  {
    id: "action:health",
    group: "action",
    title: t("connectionHealth.title"),
    keywords: "health ping",
    run: () => emit("action", "open-health"),
  },
  {
    id: "action:transfer",
    group: "action",
    title: t("transfer.dataTransfer"),
    keywords: "transfer migrate",
    run: () => emit("action", "open-transfer"),
  },
  {
    id: "action:sql-file",
    group: "action",
    title: t("sqlFile.title"),
    keywords: "sql file",
    run: () => emit("action", "open-sql-file"),
  },
  {
    id: "action:format-tool",
    group: "action",
    title: t("commandPalette.formatTool"),
    keywords: "json yaml format",
    run: () => emit("action", "open-format-tool"),
  },
  {
    id: "action:network-tool",
    group: "action",
    title: t("commandPalette.networkTool"),
    keywords: "ping diagnose network",
    run: () => emit("action", "open-network-tool"),
  },
]);

const currentLocation = computed(() => {
  const tab = queryStore.tabs.find((item) => item.id === queryStore.activeTabId) ?? null;
  const connection = tab ? connectionStore.getConfig(tab.connectionId) : null;
  return formatCurrentLocation(tab, connection);
});

const currentConnectionInfo = computed(() => {
  const tab = queryStore.tabs.find((item) => item.id === queryStore.activeTabId);
  const connection = tab
    ? connectionStore.getConfig(tab.connectionId)
    : connectionStore.activeConnectionId
      ? connectionStore.getConfig(connectionStore.activeConnectionId)
      : undefined;
  return connection ? formatConnectionInfo(connection) : "";
});

const currentConnectionUrl = computed(() => {
  const tab = queryStore.tabs.find((item) => item.id === queryStore.activeTabId);
  const connection = tab
    ? connectionStore.getConfig(tab.connectionId)
    : connectionStore.activeConnectionId
      ? connectionStore.getConfig(connectionStore.activeConnectionId)
      : undefined;
  return connection ? formatConnectionUrl(connection) : "";
});

const currentSshCommand = computed(() => {
  const tab = queryStore.tabs.find((item) => item.id === queryStore.activeTabId);
  const connection = tab
    ? connectionStore.getConfig(tab.connectionId)
    : connectionStore.activeConnectionId
      ? connectionStore.getConfig(connectionStore.activeConnectionId)
      : undefined;
  return connection ? formatSshCliCommand(connection) : "";
});

const allItems = computed<PaletteItem[]>(() => {
  const lastUsed = getConnectionLastUsedMap();
  const connections = [...connectionStore.connections].sort(
    (a, b) => (lastUsed[b.id] || 0) - (lastUsed[a.id] || 0),
  );
  const recent = connections.slice(0, 6).map((connection) => ({
    id: `recent:${connection.id}`,
    group: "recent" as const,
    title: connection.name,
    subtitle: `${connection.host}:${connection.port}`,
    keywords: `${connection.db_type} ${connection.driver_profile || ""}`,
    dbType: connection.driver_profile || connection.db_type,
    run: () => emit("action", `open-connection:${connection.id}`),
  }));
  const tabs = queryStore.tabs.map((tab) => {
    const connection = connectionStore.getConfig(tab.connectionId);
    return {
      id: `tab:${tab.id}`,
      group: "tab" as const,
      title: tab.title,
      subtitle: [connection?.name, tab.database].filter(Boolean).join(" / "),
      keywords: tab.mode,
      dbType: connection?.driver_profile || connection?.db_type,
      run: () => {
        queryStore.activeTabId = tab.id;
        if (tab.connectionId) connectionStore.activeConnectionId = tab.connectionId;
      },
    };
  });
  const connectionItems = connections.map((connection) => ({
    id: `connection:${connection.id}`,
    group: "connection" as const,
    title: connection.name,
    subtitle: `${connection.host}:${connection.port}`,
    keywords: `${connection.db_type} ${connection.driver_profile || ""} ${connectionStore.connectedIds.has(connection.id) ? "connected" : ""}`,
    dbType: connection.driver_profile || connection.db_type,
    run: () => emit("action", `open-connection:${connection.id}`),
  }));
  const favorites = favoriteStore.favorites.map((item) => {
    const connection = item.connectionId ? connectionStore.getConfig(item.connectionId) : undefined;
    return {
      id: `favorite:${item.id}`,
      group: "favorite" as const,
      title: item.label,
      subtitle: [connection?.name, item.database, item.path, item.topicFilter].filter(Boolean).join(" / "),
      keywords: item.nodeType,
      dbType: connection?.driver_profile || connection?.db_type,
      run: async () => {
        await openFavoriteItem(item);
      },
    };
  });
  return [...recent, ...tabs, ...connectionItems, ...favorites, ...actionItems.value];
});

const visibleItems = computed(() => {
  const source = query.value.trim()
    ? allItems.value.filter((item) => item.group !== "recent")
    : allItems.value;
  const ranked = filterCommandPaletteEntries(source, query.value);
  const byId = new Map(source.map((item) => [item.id, item]));
  return ranked.map((entry) => byId.get(entry.id)).filter((item): item is PaletteItem => !!item);
});

const groupedItems = computed(() =>
  GROUP_ORDER.map((group) => ({
    group,
    label: t(GROUP_LABEL[group]),
    items: visibleItems.value.filter((item) => item.group === group),
  })).filter((section) => section.items.length > 0),
);

const flatItems = computed(() => groupedItems.value.flatMap((section) => section.items));

watch(open, async (value) => {
  if (!value) return;
  query.value = "";
  activeIndex.value = 0;
  await nextTick();
  inputRef.value?.focus();
});

watch(query, () => {
  activeIndex.value = 0;
});

watch(flatItems, (items) => {
  if (activeIndex.value >= items.length) activeIndex.value = Math.max(0, items.length - 1);
});

function groupIcon(group: CommandPaletteEntry["group"]) {
  if (group === "favorite") return Bookmark;
  if (group === "tab") return FileText;
  if (group === "action") return Settings2;
  if (group === "recent") return Zap;
  return Search;
}

function copyCurrentLocation() {
  const text = currentLocation.value;
  if (!text) {
    toast(t("commandPalette.copyLocationEmpty"), 2500);
    return;
  }
  void copyToClipboard(text).then(() => toast(t("commandPalette.copyLocationDone"), 2000));
}

function copyCurrentConnectionInfo() {
  const text = currentConnectionInfo.value;
  if (!text) {
    toast(t("contextMenu.copyConnectionUrlEmpty"), 2500);
    return;
  }
  void copyToClipboard(text).then(() => toast(t("contextMenu.copyConnectionInfoCopied"), 2000));
}

function copyCurrentConnectionUrl() {
  const text = currentConnectionUrl.value;
  if (!text) {
    toast(t("contextMenu.copyConnectionUrlEmpty"), 2500);
    return;
  }
  void copyToClipboard(text).then(() => toast(t("contextMenu.copyConnectionUrlCopied"), 2000));
}

function copyCurrentSshCommand() {
  const text = currentSshCommand.value;
  if (!text) {
    toast(t("contextMenu.copySshCommandEmpty"), 2500);
    return;
  }
  void copyToClipboard(text).then(() => toast(t("contextMenu.copySshCommandCopied"), 2000));
}

async function runItem(item: PaletteItem) {
  open.value = false;
  await item.run();
}

async function runActive() {
  const item = flatItems.value[activeIndex.value];
  if (item) await runItem(item);
}

function onQueryKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown") {
    event.preventDefault();
    activeIndex.value = Math.min(flatItems.value.length - 1, activeIndex.value + 1);
    return;
  }
  if (event.key === "ArrowUp") {
    event.preventDefault();
    activeIndex.value = Math.max(0, activeIndex.value - 1);
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    void runActive();
  }
}

function itemIndex(id: string) {
  return flatItems.value.findIndex((item) => item.id === id);
}
</script>

<template>
  <Dialog :open="open" @update:open="open = $event">
    <DialogContent
      show-close-button
      class="overflow-hidden p-0 sm:max-w-xl"
      @open-auto-focus.prevent
    >
      <DialogTitle class="sr-only">{{ t("commandPalette.title") }}</DialogTitle>
      <div class="flex items-center gap-2 border-b px-3">
        <Search class="h-4 w-4 shrink-0 text-muted-foreground" />
        <input
          ref="inputRef"
          v-model="query"
          class="h-11 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          :placeholder="t('commandPalette.placeholder')"
          @keydown="onQueryKeydown"
        />
        <kbd class="hidden rounded border bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground sm:inline">
          {{ formatShortcut("Esc") }}
        </kbd>
      </div>
      <div class="max-h-[min(420px,60vh)] overflow-auto py-2">
        <div v-if="flatItems.length === 0" class="px-4 py-8 text-center text-sm text-muted-foreground">
          {{ t("commandPalette.empty") }}
        </div>
        <section v-for="section in groupedItems" :key="section.group" class="mb-2 last:mb-0">
          <div class="px-3 pb-1 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
            {{ section.label }}
          </div>
          <button
            v-for="item in section.items"
            :key="item.id"
            type="button"
            class="flex w-full items-center gap-2 px-3 py-1.5 text-left text-sm"
            :class="itemIndex(item.id) === activeIndex ? 'bg-accent text-accent-foreground' : 'hover:bg-muted/60'"
            @mouseenter="activeIndex = itemIndex(item.id)"
            @click="runItem(item)"
          >
            <DatabaseIcon v-if="item.dbType" class="h-4 w-4 shrink-0" :db-type="item.dbType" />
            <component :is="groupIcon(item.group)" v-else class="h-4 w-4 shrink-0 text-muted-foreground" />
            <span class="min-w-0 flex-1 truncate">{{ item.title }}</span>
            <span v-if="item.subtitle" class="max-w-[45%] truncate text-xs text-muted-foreground">{{
              item.subtitle
            }}</span>
          </button>
        </section>
      </div>
    </DialogContent>
  </Dialog>
</template>
