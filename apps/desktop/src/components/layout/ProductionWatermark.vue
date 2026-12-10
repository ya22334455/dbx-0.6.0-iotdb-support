<script setup lang="ts">
import { computed } from "vue";
import { useTheme } from "@/composables/useTheme";
import { useSettingsStore } from "@/stores/settingsStore";
import { buildWatermarkSvgDataUrl, resolveWorkspaceWatermark } from "@/lib/connectionWatermark";
import type { ConnectionConfig } from "@/types/database";

const props = defineProps<{
  connection?: ConnectionConfig;
}>();

const { isDark } = useTheme();
const settingsStore = useSettingsStore();

const watermarkStyle = computed(() => {
  const resolved = resolveWorkspaceWatermark(
    props.connection,
    settingsStore.editorSettings.productionWatermark !== false,
  );
  if (!resolved) return null;
  return {
    backgroundImage: buildWatermarkSvgDataUrl(resolved, isDark.value),
    backgroundRepeat: "repeat",
  };
});
</script>

<template>
  <div
    v-if="watermarkStyle"
    class="pointer-events-none absolute inset-0 z-10 select-none"
    aria-hidden="true"
    :style="watermarkStyle"
  />
</template>
