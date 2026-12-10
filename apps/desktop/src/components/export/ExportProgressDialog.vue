<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { Dialog, DialogContent, DialogHeader, DialogTitle, DialogFooter } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { X } from "@lucide/vue";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";

const { t } = useI18n();
const open = defineModel<boolean>("open", { default: false });

const props = withDefaults(
  defineProps<{
    title: string;
    tableName: string;
    format: string;
    rowsExported: number;
    totalRows: number | null;
    elapsedMs?: number | null;
    status: string;
    errorMessage: string | null;
    disableCancel?: boolean;
    filePath?: string | null;
  }>(),
  {
    elapsedMs: null,
    disableCancel: false,
    filePath: null,
  },
);

const emit = defineEmits<{
  cancel: [];
  minimize: [];
  reveal: [];
  "update:open": [value: boolean];
}>();

const isActive = computed(() => props.status === "Running" || props.status === "Writing");
const isFinished = computed(() => props.status === "Done" || props.status === "Error" || props.status === "Cancelled");
const runningLabel = computed(() =>
  props.status === "Writing" ? t("exportProgress.writing") : t("exportProgress.fetching"),
);
</script>

<template>
  <Dialog
    :open="open"
    @update:open="
      (v: boolean) => {
        if (!isActive) emit('update:open', v);
      }
    "
  >
    <DialogContent class="sm:max-w-md" @interact-outside.prevent>
      <DialogHeader>
        <DialogTitle>{{ title }}</DialogTitle>
      </DialogHeader>

      <div class="py-4 space-y-4">
        <div class="text-sm text-muted-foreground">{{ tableName }} (.{{ format }})</div>
        <p v-if="format === 'xlsx'" class="text-xs text-muted-foreground">{{ t("exportProgress.xlsxLargeHint") }}</p>
        <JobProgressPanel
          :rows-done="rowsExported"
          :total-rows="totalRows"
          :elapsed-ms="elapsedMs"
          :status="status"
          :error-message="errorMessage"
          :running-label="runningLabel"
          :done-label="t('exportProgress.done')"
          :cancelled-label="t('exportProgress.cancelled')"
          :error-label="t('exportProgress.error')"
        />
      </div>

      <DialogFooter>
        <template v-if="isActive">
          <Button variant="outline" size="sm" @click="emit('minimize')">
            {{ t("exportProgress.runInBackground") }}
          </Button>
          <Button variant="outline" size="sm" :disabled="disableCancel" @click="emit('cancel')">
            <X class="h-3.5 w-3.5 mr-1" />
            {{ t("exportProgress.cancel") }}
          </Button>
        </template>
        <template v-else-if="isFinished">
          <Button v-if="status === 'Done' && filePath" variant="outline" size="sm" @click="emit('reveal')">
            {{ t("exportProgress.openFolder") }}
          </Button>
          <Button variant="outline" size="sm" @click="emit('update:open', false)">
            {{ t("exportProgress.close") }}
          </Button>
        </template>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
