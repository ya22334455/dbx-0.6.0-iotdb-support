<script setup lang="ts">
import { computed, ref, watch, nextTick, onMounted, onUnmounted } from "vue";
import type { CSSProperties } from "vue";
import { useI18n } from "vue-i18n";
import {
  X,
  Pin,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Table2,
  Code2,
  TableProperties,
  PencilRuler,
  Pencil,
  Package,
  Check,
  RotateCcw,
  Database,
  Unplug,
} from "@lucide/vue";
import CustomContextMenu, { type ContextMenuItem } from "@/components/ui/CustomContextMenu.vue";
import LightDropdown from "@/components/ui/LightDropdown.vue";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import DatabaseIcon from "@/components/icons/DatabaseIcon.vue";
import { useQueryStore } from "@/stores/queryStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTabScroll } from "@/composables/useTabScroll";
import { useTabDrag } from "@/composables/useTabDrag";
import {
  connectionColor,
  shouldShowTabOverflowControls,
  tabDisplayTitle,
  tabTooltipLines,
  buildTabBarClusters,
  areTabsInterleavedByDatabase,
  tabGroupLabel,
  type TabBarCluster,
} from "@/lib/tabPresentation";
import { requestLocateActiveTabInSidebar } from "@/lib/sidebarActiveTabTarget";
import { formatJobDuration } from "@/lib/jobProgress";
import type { QueryTab } from "@/types/database";

const props = defineProps<{
  showDriverStore?: boolean;
  agentDriverUpdateCount?: number;
}>();

const emit = defineEmits<{
  "toggle-driver-store": [];
  "close-driver-store": [];
}>();

const { t } = useI18n();
const queryStore = useQueryStore();
const settingsStore = useSettingsStore();
const nowMs = ref(Date.now());
let tabElapsedTicker: number | undefined;
onMounted(() => {
  tabElapsedTicker = window.setInterval(() => {
    nowMs.value = Date.now();
  }, 250);
});
onUnmounted(() => {
  if (tabElapsedTicker) window.clearInterval(tabElapsedTicker);
});
function tabElapsed(tab: QueryTab): string {
  if (!tab.isExecuting || !tab.executionStartedAt) return "";
  return formatJobDuration(nowMs.value - tab.executionStartedAt);
}
const tabDrag = useTabDrag((draggedId, targetId, position) => {
  queryStore.reorderTab(draggedId, targetId, position);
});
const editingTabId = ref<string | null>(null);
const editingTitle = ref("");
const compactTabTitle = computed({
  get: () => settingsStore.editorSettings.compactTabTitle,
  set: (checked: boolean | "indeterminate") => {
    settingsStore.updateEditorSettings({ compactTabTitle: checked === true });
  },
});

function toggleCompactTabTitle() {
  compactTabTitle.value = !compactTabTitle.value;
}

function canRenameTab(tab: QueryTab) {
  return tab.mode === "query";
}

function startRenameTab(tab: QueryTab) {
  if (!canRenameTab(tab)) return;
  editingTabId.value = tab.id;
  editingTitle.value = tab.title;
  nextTick(() => {
    const input = document.querySelector<HTMLInputElement>(`[data-tab-title-input="${tab.id}"]`);
    input?.focus();
    input?.select();
  });
}

function commitRenameTab(tab: QueryTab) {
  if (editingTabId.value !== tab.id) return;
  const title = editingTitle.value.trim();
  if (title) queryStore.renameTab(tab.id, title);
  editingTabId.value = null;
}

function cancelRenameTab() {
  editingTabId.value = null;
}

function getTabMenuItems(tab: QueryTab): ContextMenuItem[] {
  return [
    {
      label: t("contextMenu.compactTabTitle"),
      action: toggleCompactTabTitle,
      icon: Check,
      iconClass: compactTabTitle.value ? "opacity-100" : "opacity-0",
    },
    {
      label: t("contextMenu.renameTab"),
      action: () => startRenameTab(tab),
      icon: Pencil,
      visible: canRenameTab(tab),
    },
    { label: "", separator: true },
    {
      label: tab.pinned ? t("contextMenu.unpin") : t("contextMenu.pin"),
      action: () => queryStore.togglePinnedTab(tab.id),
      icon: Pin,
      iconClass: tab.pinned ? "fill-current" : "",
    },
    {
      label: t("contextMenu.arrangeTabsByDatabase"),
      action: () => queryStore.arrangeTabsByDatabase(),
      icon: Package,
    },
    { label: "", separator: true },
    {
      label: t("contextMenu.reopenClosedTab"),
      action: () => queryStore.reopenLastClosedTab(),
      icon: RotateCcw,
      disabled: queryStore.closedTabCount === 0,
    },
    { label: t("contextMenu.closeTab"), action: () => queryStore.closeTab(tab.id), icon: X },
    {
      label: t("contextMenu.closeOtherTabs"),
      action: () => queryStore.closeOtherTabs(tab.id),
      disabled: queryStore.tabs.length <= 1,
      icon: X,
    },
    {
      label: t("contextMenu.closeAllTabs"),
      action: () => queryStore.closeAllTabs(),
      variant: "destructive" as const,
      icon: X,
    },
  ];
}

const tabsContainerRef = ref<HTMLElement | null>(null);
const { hasTabOverflow, canScrollLeft, canScrollRight, updateScrollButtons, scrollTabs, onTabsWheel } =
  useTabScroll(tabsContainerRef);
const tabScrollBehavior = ref<ScrollBehavior>("smooth");

watch(
  () => queryStore.tabs.length,
  () => {
    nextTick(updateScrollButtons);
  },
);

watch(
  () => queryStore.activeTabId,
  () => {
    nextTick(() => {
      const container = tabsContainerRef.value;
      if (!container) return;
      const activeEl = container.querySelector('[data-active-tab="true"]');
      if (activeEl) {
        activeEl.scrollIntoView({ behavior: tabScrollBehavior.value, block: "nearest", inline: "center" });
      }
      updateScrollButtons();
      tabScrollBehavior.value = "smooth";
    });
  },
);

watch(
  () => props.showDriverStore,
  (show) => {
    if (!show) return;
    nextTick(() => {
      const container = tabsContainerRef.value;
      if (!container) return;
      const el = container.querySelector("[data-driver-store-tab]");
      if (el) {
        el.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "center" });
      }
      updateScrollButtons();
    });
  },
);

function tabIconClass(tab: QueryTab) {
  if (tab.mode === "data" || tab.mode === "objects" || tab.mode === "structure")
    return "text-emerald-600 dark:text-emerald-400";
  return "text-blue-600 dark:text-blue-400";
}

const tabClusters = computed(() => buildTabBarClusters(queryStore.tabs, t));
const lastActiveByGroup = ref<Record<string, string>>({});

watch(
  () => queryStore.activeTabId,
  (tabId) => {
    if (!tabId) return;
    const cluster = tabClusters.value.find((item) => item.tabs.some((tab) => tab.id === tabId));
    if (cluster) lastActiveByGroup.value = { ...lastActiveByGroup.value, [cluster.key]: tabId };
  },
);

function getGroupMenuItems(cluster: TabBarCluster): ContextMenuItem[] {
  return [
    {
      label: t("contextMenu.arrangeTabsByDatabase"),
      action: () => queryStore.arrangeTabsByDatabase(),
      icon: Package,
    },
    {
      label: t("contextMenu.closeDatabaseTabs"),
      action: () => closeCluster(cluster),
      variant: "destructive",
      icon: X,
    },
  ];
}

function closeCluster(cluster: TabBarCluster) {
  if (cluster.connectionId) {
    queryStore.closeDatabaseTabs(cluster.connectionId, cluster.database);
    return;
  }
  for (const tab of [...cluster.tabs]) queryStore.closeTab(tab.id);
}

function activateCluster(cluster: TabBarCluster) {
  const remembered = lastActiveByGroup.value[cluster.key];
  const tabId =
    (remembered && cluster.tabs.some((tab) => tab.id === remembered) ? remembered : undefined) || cluster.tabs[0]?.id;
  if (tabId) activateTab(tabId, { locateSidebar: true });
}

function clusterHasActive(cluster: TabBarCluster) {
  return cluster.tabs.some((tab) => tab.id === queryStore.activeTabId) && !props.showDriverStore;
}

function clusterAccentStyle(cluster: TabBarCluster) {
  const color = connectionColor(cluster.connectionId);
  if (!color) return undefined;
  return { boxShadow: `inset 2px 0 0 ${color}` };
}

onMounted(() => {
  if (areTabsInterleavedByDatabase(queryStore.tabs)) {
    queryStore.arrangeTabsByDatabase();
  }
});

function tabMenuIcon(tab: QueryTab) {
  if (tab.mode === "data") return Table2;
  if (tab.mode === "objects") return TableProperties;
  if (tab.mode === "structure") return PencilRuler;
  return Code2;
}

const showTabOverflowControls = computed(() =>
  shouldShowTabOverflowControls(
    queryStore.tabs.length,
    hasTabOverflow.value,
    canScrollLeft.value,
    canScrollRight.value,
  ),
);

const openTabMenuItems = computed(() =>
  queryStore.tabs.map((tab) => ({
    value: tab.id,
    label: tabDisplayTitle(tab, t),
    title: tabDisplayTitle(tab, t),
    section: tabGroupLabel(tab, t, queryStore.tabs),
    icon: tabMenuIcon(tab),
    iconClass: tabIconClass(tab),
  })),
);

function handleTabClick(tab: QueryTab) {
  if (tabDrag.state.wasDragged) return;
  activateTab(tab.id, { locateSidebar: true });
}

function handleTabMouseDown(event: MouseEvent, tabId: string) {
  if (event.button === 0) {
    dispatchBeforeTabSwitch(tabId);
    event.preventDefault();
  }
  tabDrag.startDrag(event, tabId);
}

function tabDropStyle(tabId: string) {
  if (!tabDrag.state.active) return {};
  if (tabDrag.state.draggedId === tabId) return { opacity: 0.4 };
  if (tabDrag.state.targetId !== tabId) return {};
  const dropColor = `var(--ring)`;
  if (tabDrag.state.dropPosition === "before") {
    return { boxShadow: `inset 3px 0 0 0 ${dropColor}` };
  }
  return { boxShadow: `inset -3px 0 0 0 ${dropColor}` };
}

const tabsContainerStyle = computed<CSSProperties>(() => ({
  msOverflowStyle: "none",
  scrollbarWidth: "none",
  WebkitOverflowScrolling: "touch",
}));

const tabTailDragRegionClass = computed(() =>
  showTabOverflowControls.value ? "w-0 flex-none self-stretch" : "min-w-8 flex-1 self-stretch",
);

const tabOverflowControlClass = computed(() =>
  settingsStore.editorSettings.appLayout === "classic"
    ? "h-full w-8 border-r border-border/80 dark:border-border/45 bg-muted text-foreground/75 hover:bg-accent hover:text-foreground disabled:cursor-default disabled:opacity-40"
    : "h-full w-8 border-r border-border/60 bg-muted/70 text-foreground/70 hover:bg-accent hover:text-foreground disabled:cursor-default disabled:opacity-40",
);

function dispatchBeforeTabSwitch(tabId: string) {
  if (tabId === queryStore.activeTabId) return;
  window.dispatchEvent(
    new CustomEvent("dbx:before-tab-switch", { detail: { tabId, fromTabId: queryStore.activeTabId } }),
  );
}

function activateTab(tabId: string, options?: { locateSidebar?: boolean }) {
  dispatchBeforeTabSwitch(tabId);
  tabScrollBehavior.value = "auto";
  queryStore.activeTabId = tabId;
  emit("close-driver-store");
  if (options?.locateSidebar) requestLocateActiveTabInSidebar();
}
</script>

<template>
  <div
    v-if="queryStore.tabs.length > 0 || showDriverStore"
    class="relative flex h-12 shrink-0 items-stretch border-b bg-muted"
  >
    <button
      v-if="showTabOverflowControls"
      type="button"
      class="z-30 shrink-0 inline-flex items-center justify-center"
      :class="[tabOverflowControlClass, canScrollLeft ? '' : 'opacity-40']"
      :aria-label="t('tabs.scrollLeft')"
      :title="t('tabs.scrollLeft')"
      :disabled="!canScrollLeft"
      @click="scrollTabs('left')"
    >
      <ChevronLeft class="h-4 w-4 stroke-[2.5]" />
    </button>
    <div
      ref="tabsContainerRef"
      class="flex min-w-0 flex-1 items-stretch overflow-x-auto"
      :style="tabsContainerStyle"
      @scroll="updateScrollButtons"
      @wheel="onTabsWheel"
    >
      <CustomContextMenu
        v-for="cluster in tabClusters"
        :key="cluster.key"
        :items="getGroupMenuItems(cluster)"
        v-slot="{ onContextMenu }"
      >
        <div
          class="inline-flex shrink-0 flex-col border-r border-border/80 dark:border-border/45"
          :style="clusterAccentStyle(cluster)"
          @contextmenu="onContextMenu"
        >
          <div
            class="flex h-5 max-w-full cursor-pointer items-center gap-1 border-b border-border/70 px-1.5 text-[10px] leading-none text-muted-foreground hover:text-foreground"
            :class="clusterHasActive(cluster) ? 'bg-muted' : 'bg-muted/80'"
            :title="t('tabs.databaseGroup', { name: cluster.label })"
            @click="activateCluster(cluster)"
          >
            <span class="inline-flex h-3.5 w-3.5 shrink-0 items-center justify-center overflow-hidden [&_img]:h-full [&_img]:w-full [&_svg]:h-full [&_svg]:w-full">
              <DatabaseIcon v-if="cluster.dbType" :db-type="cluster.dbType" />
              <Unplug v-else class="h-3 w-3" />
            </span>
            <span class="min-w-0 truncate font-medium">{{ cluster.connectionName }}</span>
            <template v-if="cluster.databaseName">
              <Database class="h-3 w-3 shrink-0 opacity-70" />
              <span class="min-w-0 truncate">{{ cluster.databaseName }}</span>
            </template>
            <button
              type="button"
              class="ml-auto inline-flex rounded p-0.5 text-muted-foreground hover:bg-muted-foreground/20 hover:text-foreground"
              :title="t('contextMenu.closeDatabaseTabs')"
              @click.stop="closeCluster(cluster)"
            >
              <X class="h-3 w-3" />
            </button>
          </div>
          <div class="flex min-h-7 flex-1 items-stretch">
            <CustomContextMenu
              v-for="tab in cluster.tabs"
              :key="tab.id"
              :items="getTabMenuItems(tab)"
              v-slot="{ onContextMenu: onTabContextMenu }"
            >
              <div class="flex min-w-24 flex-1" @contextmenu.stop="onTabContextMenu">
                <Tooltip>
                  <TooltipTrigger as-child>
                    <div
                      class="group flex min-w-24 flex-1 cursor-pointer items-center gap-1 whitespace-nowrap select-none border-r border-border/70 px-2 text-xs last:border-r-0"
                      :class="
                        tab.id === queryStore.activeTabId && !showDriverStore
                          ? 'relative z-[1] -mb-px bg-background font-medium text-foreground'
                          : 'bg-muted/30 text-foreground/70 hover:bg-background/70 hover:text-foreground/90'
                      "
                      :style="tabDropStyle(tab.id)"
                      :data-active-tab="tab.id === queryStore.activeTabId && !showDriverStore"
                      @click="handleTabClick(tab)"
                      @dblclick.stop="startRenameTab(tab)"
                      @mousedown.middle.prevent="queryStore.closeTab(tab.id)"
                      @mousedown="handleTabMouseDown($event, tab.id)"
                      @mouseenter="tabDrag.updateTarget($event, tab.id)"
                      @mousemove="tabDrag.updateTarget($event, tab.id)"
                      @mouseleave="tabDrag.clearTarget(tab.id)"
                    >
                      <Pin
                        v-if="tab.pinned"
                        class="h-3 w-3 shrink-0 fill-current text-primary"
                      />
                      <span class="shrink-0" :class="tabIconClass(tab)">
                        <Table2 v-if="tab.mode === 'data'" class="h-3.5 w-3.5" />
                        <TableProperties v-else-if="tab.mode === 'objects'" class="h-3.5 w-3.5" />
                        <PencilRuler v-else-if="tab.mode === 'structure'" class="h-3.5 w-3.5" />
                        <Code2 v-else class="h-3.5 w-3.5" />
                      </span>
                      <input
                        v-if="editingTabId === tab.id"
                        v-model="editingTitle"
                        :data-tab-title-input="tab.id"
                        :aria-label="t('contextMenu.renameTab')"
                        class="h-5 min-w-0 flex-1 rounded border border-ring bg-background px-1.5 text-xs font-normal text-foreground outline-none"
                        @click.stop
                        @mousedown.stop
                        @keydown.enter.prevent="commitRenameTab(tab)"
                        @keydown.escape.prevent="cancelRenameTab"
                        @blur="commitRenameTab(tab)"
                      />
                      <span v-else class="min-w-0 flex-1 truncate">{{ tabDisplayTitle(tab, t, { compact: true }) }}</span>
                      <span
                        v-if="tab.isExecuting && tabElapsed(tab)"
                        class="shrink-0 text-[10px] tabular-nums text-muted-foreground"
                      >
                        {{ tabElapsed(tab) }}
                      </span>
                      <button
                        v-if="!tab.pinned"
                        class="invisible rounded p-0.5 text-muted-foreground hover:bg-muted-foreground/20 hover:text-foreground group-hover:visible"
                        @click.stop="queryStore.togglePinnedTab(tab.id)"
                      >
                        <Pin class="h-3 w-3" />
                      </button>
                      <button
                        class="shrink-0 rounded p-0.5 hover:bg-muted-foreground/20"
                        @click.stop="queryStore.closeTab(tab.id)"
                      >
                        <X class="h-3 w-3" />
                      </button>
                    </div>
                  </TooltipTrigger>
                  <TooltipContent side="bottom" class="text-xs grid grid-cols-[auto_1fr] gap-x-2">
                    <template v-for="line in tabTooltipLines(tab, t)" :key="line.label">
                      <span class="text-muted-foreground">{{ line.label }}</span>
                      <span>{{ line.value }}</span>
                    </template>
                  </TooltipContent>
                </Tooltip>
              </div>
            </CustomContextMenu>
          </div>
        </div>
      </CustomContextMenu>

      <div
        v-if="showDriverStore"
        data-driver-store-tab
        class="inline-flex shrink-0 flex-col border-r border-border/80 dark:border-border/45"
      >
        <div class="flex h-5 items-center gap-1 border-b border-border/70 bg-muted px-1.5 text-[10px] text-muted-foreground">
          <Package class="h-3 w-3" />
          <span class="truncate font-medium">{{ t("toolbar.driverManager") }}</span>
          <button class="ml-auto rounded p-0.5 hover:bg-muted-foreground/20" @click.stop="emit('close-driver-store')">
            <X class="h-3 w-3" />
          </button>
        </div>
        <div
          class="flex min-h-7 min-w-38 flex-1 cursor-pointer items-center gap-1 bg-background px-2 text-xs font-medium"
          @click="emit('toggle-driver-store')"
        >
          <span class="shrink-0 text-amber-600 dark:text-amber-400">
            <Package class="h-3.5 w-3.5" />
          </span>
          <span class="min-w-0 flex-1 truncate">{{ t("toolbar.driverManager") }}</span>
          <span
            v-if="(agentDriverUpdateCount ?? 0) > 0"
            class="inline-flex h-4 min-w-4 shrink-0 items-center justify-center rounded-full bg-red-500 px-1 text-[10px] font-medium leading-none text-white"
            :aria-label="t('toolbar.updatableDriverCount')"
          >
            {{ (agentDriverUpdateCount ?? 0) > 99 ? "99+" : agentDriverUpdateCount }}
          </span>
        </div>
      </div>
      <div :class="tabTailDragRegionClass" data-tauri-drag-region />
    </div>
    <div v-if="showTabOverflowControls" class="relative z-30 flex shrink-0 items-stretch">
      <button
        type="button"
        class="inline-flex shrink-0 items-center justify-center"
        :class="[tabOverflowControlClass, canScrollRight ? '' : 'opacity-40']"
        :aria-label="t('tabs.scrollRight')"
        :title="t('tabs.scrollRight')"
        :disabled="!canScrollRight"
        @click="scrollTabs('right')"
      >
        <ChevronRight class="h-4 w-4 stroke-[2.5]" />
      </button>
      <LightDropdown
        :model-value="queryStore.activeTabId || ''"
        :items="openTabMenuItems"
        :aria-label="t('tabs.openTabs')"
        :trigger-title="t('tabs.openTabs')"
        :trigger-icon="ChevronDown"
        :trigger-class="['inline-flex shrink-0 items-center justify-center', tabOverflowControlClass].join(' ')"
        trigger-icon-class="h-4 w-4"
        item-icon-class="w-3.5 h-3.5 mr-2"
        item-class="max-w-full"
        content-class="w-auto min-w-56 max-w-80"
        :show-trigger-label="false"
        :show-chevron="false"
        :highlight-selected="false"
        :match-trigger-width="false"
        searchable
        :search-placeholder="t('tabs.searchOpenTabs')"
        :empty-text="t('tabs.noMatchingTabs')"
        check-position="none"
        align="end"
        @update:model-value="(tabId) => activateTab(tabId, { locateSidebar: true })"
      />
    </div>
  </div>
</template>
