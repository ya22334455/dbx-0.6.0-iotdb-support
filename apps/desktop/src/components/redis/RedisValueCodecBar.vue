<script setup lang="ts">
import { ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2 } from "@lucide/vue";
import {
  REDIS_CODEC_IDLE,
  REDIS_VALUE_CODECS,
  decodeRedisValue,
  type RedisCodecView,
  type RedisValueCodec,
} from "@/lib/redisValueCodec";

const props = defineProps<{
  sourceText: string;
  binary: boolean;
}>();

const emit = defineEmits<{
  update: [view: RedisCodecView];
}>();

const { t } = useI18n();
const codecLabels: Record<RedisValueCodec, string> = {
  hex: "Hex",
  base64: "Base64",
  gzip: "Gzip",
  zstd: "Zstd",
  msgpack: "MessagePack",
};
const primary = ref<RedisValueCodec | "none">("none");
const secondary = ref<RedisValueCodec | "none">("none");
const decoding = ref(false);
const error = ref("");
let requestId = 0;

watch(
  [primary, secondary, () => props.sourceText, () => props.binary],
  async () => {
    const id = ++requestId;
    const codecs = [primary.value, secondary.value].filter((codec): codec is RedisValueCodec => codec !== "none");
    if (codecs.length === 0) {
      decoding.value = false;
      error.value = "";
      emit("update", REDIS_CODEC_IDLE);
      return;
    }
    decoding.value = true;
    error.value = "";
    try {
      const decoded = await decodeRedisValue(props.sourceText, props.binary, codecs);
      if (id !== requestId) return;
      emit("update", { active: true, text: decoded.text, error: "", binary: decoded.binary });
    } catch (decodeError) {
      if (id !== requestId) return;
      const message = decodeError instanceof Error ? decodeError.message : String(decodeError);
      error.value = message;
      emit("update", { active: true, text: "", error: message, binary: false });
    } finally {
      if (id === requestId) decoding.value = false;
    }
  },
  { immediate: true },
);
</script>

<template>
  <div class="flex min-w-0 flex-wrap items-center gap-1.5 px-4 py-1 text-xs">
    <span class="text-muted-foreground">{{ t("redis.decode") }}</span>
    <select
      v-model="primary"
      class="h-6 rounded-md border bg-background px-1.5 text-xs"
      :aria-label="t('redis.decode')"
    >
      <option value="none">{{ t("redis.decodeNone") }}</option>
      <option v-for="codec in REDIS_VALUE_CODECS" :key="codec" :value="codec">{{ codecLabels[codec] }}</option>
    </select>
    <template v-if="primary !== 'none'">
      <span class="text-muted-foreground">{{ t("redis.decodeThen") }}</span>
      <select
        v-model="secondary"
        class="h-6 rounded-md border bg-background px-1.5 text-xs"
        :aria-label="t('redis.decodeThen')"
      >
        <option value="none">{{ t("redis.decodeOff") }}</option>
        <option v-for="codec in REDIS_VALUE_CODECS" :key="codec" :value="codec">{{ codecLabels[codec] }}</option>
      </select>
    </template>
    <Loader2 v-if="decoding" class="h-3.5 w-3.5 animate-spin text-muted-foreground" />
    <span v-if="error" class="min-w-0 truncate text-destructive">{{
      t("redis.decodeFailed", { message: error })
    }}</span>
  </div>
</template>
