<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2, Search } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import type { MqResourceListItem } from "@/components/mq/mqResourceList";

const props = defineProps<{
  title: string;
  items: MqResourceListItem[];
  activeKey?: string;
  loading?: boolean;
  emptyText?: string;
}>();

const emit = defineEmits<{
  select: [item: MqResourceListItem];
}>();

const { t } = useI18n();
const filter = ref("");

const visibleItems = computed(() => {
  const keyword = filter.value.trim().toLowerCase();
  if (!keyword) return props.items;
  return props.items.filter((item) =>
    [item.label, item.description, ...(item.meta ?? [])].some((value) => value?.toLowerCase().includes(keyword)),
  );
});
</script>

<template>
  <div class="min-h-0 flex flex-col">
    <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center gap-2">
      <span class="min-w-0 flex-1 truncate">{{ title }}</span>
      <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ items.length }}</Badge>
      <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin text-muted-foreground" />
    </div>
    <div class="shrink-0 border-b p-2">
      <div class="relative">
        <Search
          class="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
        />
        <Input v-model="filter" class="h-7 pl-7 text-xs" :placeholder="t('mqUi.filter')" />
      </div>
    </div>
    <div class="min-h-0 flex-1 overflow-auto p-1.5">
      <button
        v-for="item in visibleItems"
        :key="item.key"
        type="button"
        class="mb-1 w-full rounded-md border-l-2 px-2.5 py-2 text-left transition-colors hover:bg-muted/70"
        :class="
          item.key === activeKey
            ? 'border-l-primary bg-primary/10 text-foreground'
            : 'border-l-transparent text-muted-foreground'
        "
        @click="emit('select', item)"
      >
        <div class="flex min-w-0 items-center gap-2">
          <span class="min-w-0 flex-1 truncate text-xs font-medium text-foreground">{{ item.label }}</span>
          <Badge v-if="item.key === activeKey" variant="outline" class="h-5 px-1.5 text-[11px]">
            {{ t("mqUi.selected") }}
          </Badge>
        </div>
        <div v-if="item.description" class="mt-1 truncate text-[11px]">{{ item.description }}</div>
        <div v-if="item.meta?.length" class="mt-1 flex flex-wrap gap-1">
          <Badge v-for="meta in item.meta" :key="meta" variant="outline" class="h-5 max-w-full px-1.5 text-[11px]">
            <span class="truncate">{{ meta }}</span>
          </Badge>
        </div>
      </button>
      <div v-if="!visibleItems.length" class="px-3 py-6 text-center text-xs text-muted-foreground">
        {{ emptyText || t("mqUi.none") }}
      </div>
    </div>
  </div>
</template>
