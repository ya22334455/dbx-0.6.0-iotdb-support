<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Download, Loader2, Search } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { displayValue, formatTimestamp } from "@/components/mq/mqMessage";
import { exportMqMessages, type MqMessageExportFormat } from "@/components/mq/mqMessageExport";
import { useToast } from "@/composables/useToast";

const props = defineProps<{
  title: string;
  messages: MqMessageEntry[];
  activeId?: string;
  loading?: boolean;
  emptyText?: string;
}>();

const emit = defineEmits<{
  select: [message: MqMessageEntry];
}>();

const { t } = useI18n();
const { toast } = useToast();
const filter = ref("");
const exporting = ref(false);

const visibleMessages = computed(() => {
  const keyword = filter.value.trim().toLowerCase();
  if (!keyword) return props.messages;
  return props.messages.filter((message) => {
    const searchable = [
      message.title,
      message.subtitle,
      message.payload,
      message.encoding,
      formatTimestamp(message.timestamp),
      ...message.meta.flatMap((item) => [item.label, displayValue(item.value)]),
    ];
    return searchable.some((value) => value?.toLowerCase().includes(keyword));
  });
});

async function exportVisibleMessages(format: MqMessageExportFormat) {
  if (!visibleMessages.value.length) return;
  exporting.value = true;
  try {
    const result = await exportMqMessages(visibleMessages.value, format);
    if (result.kind === "saved") {
      toast(t("mqUi.exportedMessagesToPath", { path: result.path }));
    } else if (result.kind === "browser-download") {
      toast(t("mqUi.exportedMessagesToFile", { fileName: result.fileName }));
    }
  } catch (err) {
    toast(t("mqUi.exportMessagesFailed", { message: err instanceof Error ? err.message : String(err) }), 5000);
  } finally {
    exporting.value = false;
  }
}
</script>

<template>
  <div class="min-h-0 flex flex-col">
    <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center gap-2">
      <span class="min-w-0 flex-1 truncate">{{ title }}</span>
      <Badge variant="outline" class="h-5 px-1.5 text-[11px]">{{ messages.length }}</Badge>
      <DropdownMenu>
        <DropdownMenuTrigger as-child>
          <Button
            variant="ghost"
            size="sm"
            class="h-6 w-6 p-0"
            :disabled="exporting || visibleMessages.length === 0"
            :title="t('mqUi.exportVisibleMessages')"
          >
            <Loader2 v-if="exporting" class="h-3.5 w-3.5 animate-spin" />
            <Download v-else class="h-3.5 w-3.5" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-44">
          <DropdownMenuItem @click="exportVisibleMessages('json')">{{ t("mqUi.exportJson") }}</DropdownMenuItem>
          <DropdownMenuItem @click="exportVisibleMessages('jsonl')">{{ t("mqUi.exportJsonl") }}</DropdownMenuItem>
          <DropdownMenuItem @click="exportVisibleMessages('csv')">{{ t("mqUi.exportCsv") }}</DropdownMenuItem>
          <DropdownMenuItem @click="exportVisibleMessages('payload-jsonl')">
            {{ t("mqUi.exportPayloadJsonl") }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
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
        v-for="message in visibleMessages"
        :key="message.id"
        type="button"
        class="mb-1 w-full rounded-md border-l-2 px-2.5 py-2 text-left transition-colors hover:bg-muted/70"
        :class="
          message.id === activeId
            ? 'border-l-primary bg-primary/10 text-foreground'
            : 'border-l-transparent text-muted-foreground'
        "
        @click="emit('select', message)"
      >
        <div class="flex min-w-0 items-center gap-2">
          <span class="min-w-0 flex-1 truncate text-xs font-medium text-foreground">{{ message.title }}</span>
          <Badge v-if="message.id === activeId" variant="outline" class="h-5 px-1.5 text-[11px]">
            {{ t("mqUi.selected") }}
          </Badge>
        </div>
        <div v-if="message.subtitle" class="mt-1 truncate text-[11px]">{{ message.subtitle }}</div>
        <div v-if="message.timestamp" class="mt-1 truncate font-mono text-[11px]">
          {{ formatTimestamp(message.timestamp) }}
        </div>
        <div v-if="message.payload" class="mt-1 line-clamp-2 break-all font-mono text-[11px]">
          {{ message.payload }}
        </div>
        <div v-if="message.meta.length" class="mt-1 flex flex-wrap gap-1">
          <Badge
            v-for="meta in message.meta.slice(0, 4)"
            :key="`${message.id}:${meta.label}`"
            variant="outline"
            class="h-5 max-w-full px-1.5 text-[11px]"
          >
            <span class="truncate">{{ meta.label }}: {{ displayValue(meta.value) || t("mqUi.none") }}</span>
          </Badge>
        </div>
      </button>
      <div v-if="!visibleMessages.length" class="px-3 py-6 text-center text-xs text-muted-foreground">
        {{ emptyText || t("mqUi.emptyMessages") }}
      </div>
    </div>
  </div>
</template>
