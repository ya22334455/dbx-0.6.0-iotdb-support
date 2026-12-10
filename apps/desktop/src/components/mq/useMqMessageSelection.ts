import { computed, ref, watch, type Ref } from "vue";
import type { MqMessageEntry } from "@/components/mq/mqMessage";

export function useMqMessageSelection(messages: Readonly<Ref<MqMessageEntry[]>>) {
  const selectedMessageId = ref("");

  const selectedMessage = computed(
    () => messages.value.find((message) => message.id === selectedMessageId.value) ?? null,
  );

  function selectMessage(message: MqMessageEntry) {
    selectedMessageId.value = message.id;
  }

  watch(
    messages,
    (entries) => {
      if (!entries.length) {
        selectedMessageId.value = "";
        return;
      }
      if (!entries.some((entry) => entry.id === selectedMessageId.value)) {
        selectedMessageId.value = entries[0].id;
      }
    },
    { immediate: true },
  );

  return {
    selectedMessageId,
    selectedMessage,
    selectMessage,
  };
}
