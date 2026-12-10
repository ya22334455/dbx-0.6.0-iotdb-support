<script setup lang="ts">
import DangerConfirmDialog from "@/components/editor/DangerConfirmDialog.vue";

const open = defineModel<boolean>("open", { default: false });

withDefaults(
  defineProps<{
    details?: string;
  }>(),
  {
    details: "",
  },
);

const emit = defineEmits<{
  confirm: [];
}>();
</script>

<template>
  <DangerConfirmDialog
    v-model:open="open"
    title="解锁生产写操作"
    message="生产/未知环境连接的运维写操作默认锁定。确认后仅解锁当前会话。"
    :details="details"
    confirm-label="解锁本会话"
    @confirm="emit('confirm')"
  />
</template>
