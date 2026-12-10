<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { Command, CornerDownLeft, Search, SlidersHorizontal, Star } from "@lucide/vue";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import type { SshFavoriteCommand } from "@/lib/sshFavoriteCommand";

export interface SshPaletteTemplateItem {
  id: string;
  group: string;
  label: string;
  command: string;
  parameterized: boolean;
}

type PaletteEntry =
  | {
      key: string;
      kind: "favorite";
      group: string;
      label: string;
      command: string;
      parameterized: false;
    }
  | {
      key: string;
      kind: "template";
      id: string;
      group: string;
      label: string;
      command: string;
      parameterized: boolean;
    };

const props = defineProps<{
  open: boolean;
  favorites: SshFavoriteCommand[];
  templates: SshPaletteTemplateItem[];
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
  runCommand: [command: string];
  selectTemplate: [id: string];
}>();

const query = ref("");
const activeIndex = ref(0);
const searchInputRef = ref<HTMLInputElement | null>(null);

const allEntries = computed<PaletteEntry[]>(() => {
  const favEntries: PaletteEntry[] = props.favorites.map((fav) => ({
    key: `fav:${fav.raw}`,
    kind: "favorite",
    group: fav.group ? `收藏 / ${fav.group}` : "已收藏命令",
    label: fav.label || fav.command,
    command: fav.command,
    parameterized: false,
  }));
  const tplEntries: PaletteEntry[] = props.templates.map((tpl) => ({
    key: `tpl:${tpl.id}`,
    kind: "template",
    id: tpl.id,
    group: tpl.group,
    label: tpl.label,
    command: tpl.command,
    parameterized: tpl.parameterized,
  }));
  return [...favEntries, ...tplEntries];
});

const filteredEntries = computed<PaletteEntry[]>(() => {
  const tokens = query.value
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
  if (!tokens.length) return allEntries.value;
  return allEntries.value.filter((entry) => {
    const haystack = `${entry.group} ${entry.label} ${entry.command}`.toLowerCase();
    return tokens.every((token) => haystack.includes(token));
  });
});

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return;
    query.value = "";
    activeIndex.value = 0;
    void nextTick(() => {
      searchInputRef.value?.focus();
    });
  },
);

watch(filteredEntries, (items) => {
  if (activeIndex.value >= items.length) {
    activeIndex.value = items.length > 0 ? 0 : -1;
  } else if (activeIndex.value < 0 && items.length > 0) {
    activeIndex.value = 0;
  }
});

function closePalette() {
  emit("update:open", false);
}

function triggerEntry(entry: PaletteEntry) {
  closePalette();
  if (entry.kind === "template" && entry.parameterized) {
    emit("selectTemplate", entry.id);
    return;
  }
  emit("runCommand", entry.command);
}

function onSearchKeydown(event: KeyboardEvent) {
  const items = filteredEntries.value;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    if (!items.length) return;
    activeIndex.value = (activeIndex.value + 1) % items.length;
    return;
  }
  if (event.key === "ArrowUp") {
    event.preventDefault();
    if (!items.length) return;
    activeIndex.value = activeIndex.value <= 0 ? items.length - 1 : activeIndex.value - 1;
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    const selected = items[activeIndex.value];
    if (selected) {
      triggerEntry(selected);
    } else if (query.value.trim()) {
      const directCmd = query.value.trim();
      closePalette();
      emit("runCommand", directCmd);
    }
    return;
  }
  if (event.key === "Escape") {
    event.preventDefault();
    closePalette();
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="max-w-xl gap-0 overflow-hidden p-0">
      <DialogHeader class="sr-only">
        <DialogTitle>快捷运维命令面板</DialogTitle>
      </DialogHeader>
      <div class="flex items-center gap-2 border-b px-3 py-2.5">
        <Search class="size-4 shrink-0 text-muted-foreground" />
        <input
          ref="searchInputRef"
          v-model="query"
          type="text"
          class="h-7 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          placeholder="搜索收藏命令、运维模板，或输入命令直接回车执行..."
          @keydown="onSearchKeydown"
        />
        <span class="rounded border bg-muted/60 px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
          ESC
        </span>
      </div>

      <div class="max-h-[360px] overflow-y-auto p-1.5">
        <div
          v-if="filteredEntries.length === 0"
          class="flex flex-col items-center justify-center gap-1.5 py-8 text-center text-xs text-muted-foreground"
        >
          <Command class="size-5 opacity-60" />
          <p>没有匹配的收藏或模板</p>
          <p v-if="query.trim()" class="text-[11px]">
            按 <kbd class="rounded border bg-muted px-1 py-0.5 font-mono">Enter</kbd> 直接在终端执行
            <code class="rounded bg-muted px-1 py-0.5 font-mono text-foreground">{{ query.trim() }}</code>
          </p>
        </div>

        <button
          v-for="(entry, idx) in filteredEntries"
          :key="entry.key"
          type="button"
          class="flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-xs transition-colors"
          :class="
            idx === activeIndex
              ? 'bg-accent text-accent-foreground'
              : 'text-foreground hover:bg-accent/60'
          "
          @mouseenter="activeIndex = idx"
          @click="triggerEntry(entry)"
        >
          <Star v-if="entry.kind === 'favorite'" class="size-3.5 shrink-0 text-amber-500" />
          <SlidersHorizontal v-else-if="entry.parameterized" class="size-3.5 shrink-0 text-sky-500" />
          <Command v-else class="size-3.5 shrink-0 text-muted-foreground" />

          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="truncate font-medium">{{ entry.label }}</span>
              <span class="shrink-0 rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
                {{ entry.group }}
              </span>
            </div>
            <div class="mt-0.5 truncate font-mono text-[11px] text-muted-foreground">
              {{ entry.command }}
            </div>
          </div>

          <span
            class="shrink-0 rounded border px-1.5 py-0.5 text-[10px]"
            :class="
              entry.parameterized
                ? 'border-sky-500/30 bg-sky-500/10 text-sky-600 dark:text-sky-400'
                : 'border-border bg-background text-muted-foreground'
            "
          >
            {{ entry.parameterized ? "填参数" : "执行" }}
          </span>
        </button>
      </div>

      <div class="flex items-center justify-between border-t bg-muted/20 px-3 py-1.5 text-[11px] text-muted-foreground">
        <div class="flex items-center gap-3">
          <span>↑↓ 选择</span>
          <span class="inline-flex items-center gap-1"><CornerDownLeft class="size-3" /> 执行 / 预填</span>
        </div>
        <span>共 {{ filteredEntries.length }} 项</span>
      </div>
    </DialogContent>
  </Dialog>
</template>
