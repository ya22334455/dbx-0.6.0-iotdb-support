<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Check, ClipboardPaste, Copy } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { copyToClipboard } from "@/lib/clipboard";
import type { MqMessageEntry } from "@/components/mq/mqMessage";
import { displayValue, formatTimestamp } from "@/components/mq/mqMessage";

const props = defineProps<{
  message?: MqMessageEntry | null;
  title?: string;
  showPublisherAction?: boolean;
}>();

const emit = defineEmits<{
  "use-in-publisher": [message: MqMessageEntry];
}>();

const { t } = useI18n();
const copiedKey = ref("");

const payloadText = computed(() => props.message?.payload ?? "");
const formattedPayload = computed(() => formatJsonText(payloadText.value));
const headersText = computed(() => formatUnknown(props.message?.headers));
const propertiesText = computed(() => formatUnknown(props.message?.properties));
const rawText = computed(() => formatUnknown(props.message?.raw));
const visibleMeta = computed(() => props.message?.meta.filter((item) => displayValue(item.value) !== "") ?? []);

function formatJsonText(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  try {
    return JSON.stringify(JSON.parse(trimmed), null, 2);
  } catch {
    return value;
  }
}

function formatUnknown(value: unknown): string {
  if (value === null || value === undefined || value === "") return "";
  if (typeof value === "string") return formatJsonText(value);
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

async function copyText(key: string, value: string) {
  if (!value) return;
  await copyToClipboard(value);
  copiedKey.value = key;
  window.setTimeout(() => {
    if (copiedKey.value === key) copiedKey.value = "";
  }, 1200);
}
</script>

<template>
  <div class="min-h-0 flex flex-col">
    <div class="h-8 shrink-0 border-b px-3 text-xs font-medium flex items-center gap-2">
      <span class="min-w-0 flex-1 truncate">{{ title || t("mqUi.messageDetailTitle") }}</span>
      <Badge v-if="message?.encoding" variant="outline" class="h-5 px-1.5 text-[11px]">
        {{ message.encoding }}
      </Badge>
      <Button
        v-if="message && showPublisherAction"
        variant="ghost"
        size="sm"
        class="h-6 gap-1 px-2 text-xs"
        @click="emit('use-in-publisher', message)"
      >
        <ClipboardPaste class="h-3.5 w-3.5" />
        {{ t("mqUi.useInPublisher") }}
      </Button>
    </div>

    <div
      v-if="!message"
      class="flex min-h-0 flex-1 items-center justify-center px-4 text-center text-xs text-muted-foreground"
    >
      {{ t("mqUi.emptyMessages") }}
    </div>

    <div v-else class="min-h-0 flex-1 overflow-auto">
      <div class="border-b px-3 py-2">
        <div class="truncate text-sm font-medium">{{ message.title }}</div>
        <div v-if="message.subtitle" class="mt-1 truncate text-xs text-muted-foreground">{{ message.subtitle }}</div>
        <div class="mt-2 flex flex-wrap gap-1">
          <Badge v-if="message.timestamp" variant="outline" class="h-5 px-1.5 font-mono text-[11px]">
            {{ formatTimestamp(message.timestamp) }}
          </Badge>
          <Badge
            v-for="meta in visibleMeta.slice(0, 6)"
            :key="meta.label"
            variant="outline"
            class="h-5 max-w-full px-1.5 text-[11px]"
          >
            <span class="truncate">{{ meta.label }}: {{ displayValue(meta.value) }}</span>
          </Badge>
        </div>
      </div>

      <section class="border-b">
        <div class="h-8 px-3 text-xs font-medium flex items-center gap-2">
          <span class="min-w-0 flex-1">{{ t("mqUi.messagePayload") }}</span>
          <Button
            variant="ghost"
            size="sm"
            class="h-6 w-6 p-0"
            :disabled="!formattedPayload"
            @click="copyText('payload', formattedPayload)"
          >
            <Check v-if="copiedKey === 'payload'" class="h-3.5 w-3.5" />
            <Copy v-else class="h-3.5 w-3.5" />
          </Button>
        </div>
        <pre class="max-h-80 overflow-auto whitespace-pre-wrap break-words px-3 pb-3 font-mono text-xs leading-5">{{
          formattedPayload || t("mqUi.none")
        }}</pre>
      </section>

      <section v-if="visibleMeta.length" class="border-b">
        <div class="h-8 px-3 text-xs font-medium flex items-center">{{ t("mqUi.metadata") }}</div>
        <div class="grid grid-cols-1 gap-px bg-border text-xs md:grid-cols-2">
          <div v-for="meta in visibleMeta" :key="meta.label" class="min-w-0 bg-background px-3 py-2">
            <div class="text-[11px] text-muted-foreground">{{ meta.label }}</div>
            <div class="mt-1 break-all" :class="meta.monospace ? 'font-mono' : ''">{{ displayValue(meta.value) }}</div>
          </div>
        </div>
      </section>

      <section v-if="headersText" class="border-b">
        <div class="h-8 px-3 text-xs font-medium flex items-center gap-2">
          <span class="min-w-0 flex-1">{{ t("mqUi.headers") }}</span>
          <Button variant="ghost" size="sm" class="h-6 w-6 p-0" @click="copyText('headers', headersText)">
            <Check v-if="copiedKey === 'headers'" class="h-3.5 w-3.5" />
            <Copy v-else class="h-3.5 w-3.5" />
          </Button>
        </div>
        <pre class="max-h-56 overflow-auto whitespace-pre-wrap break-words px-3 pb-3 font-mono text-xs leading-5">{{
          headersText
        }}</pre>
      </section>

      <section v-if="propertiesText" class="border-b">
        <div class="h-8 px-3 text-xs font-medium flex items-center gap-2">
          <span class="min-w-0 flex-1">{{ t("mqUi.properties") }}</span>
          <Button variant="ghost" size="sm" class="h-6 w-6 p-0" @click="copyText('properties', propertiesText)">
            <Check v-if="copiedKey === 'properties'" class="h-3.5 w-3.5" />
            <Copy v-else class="h-3.5 w-3.5" />
          </Button>
        </div>
        <pre class="max-h-56 overflow-auto whitespace-pre-wrap break-words px-3 pb-3 font-mono text-xs leading-5">{{
          propertiesText
        }}</pre>
      </section>

      <section v-if="rawText">
        <div class="h-8 px-3 text-xs font-medium flex items-center gap-2">
          <span class="min-w-0 flex-1">{{ t("mqUi.rawData") }}</span>
          <Button variant="ghost" size="sm" class="h-6 w-6 p-0" @click="copyText('raw', rawText)">
            <Check v-if="copiedKey === 'raw'" class="h-3.5 w-3.5" />
            <Copy v-else class="h-3.5 w-3.5" />
          </Button>
        </div>
        <pre class="max-h-56 overflow-auto whitespace-pre-wrap break-words px-3 pb-3 font-mono text-xs leading-5">{{
          rawText
        }}</pre>
      </section>
    </div>
  </div>
</template>
