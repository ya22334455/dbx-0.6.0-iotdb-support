<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Button } from "@/components/ui/button";
import { X, FileDown, FolderOpen } from "@lucide/vue";
import {
  canRevealExportFolder,
  isExportTaskActive,
  isExportTaskFinished,
  useExportTracker,
} from "@/composables/useExportTracker";
import JobProgressPanel from "@/components/export/JobProgressPanel.vue";

const { t } = useI18n();
const { tasks, activeCount, hasActive, clearFinished, cancelTask, removeTask, revealTaskFolder } = useExportTracker();
const open = ref(false);
const showAll = ref(false);
const MAX_VISIBLE = 5;

const reversedTasks = computed(() => {
  return [...tasks.value].reverse();
});

const visibleTasks = computed(() => {
  return showAll.value ? reversedTasks.value : reversedTasks.value.slice(0, MAX_VISIBLE);
});

const hasMore = computed(() => tasks.value.length > MAX_VISIBLE);

const finishedCount = computed(() => tasks.value.filter((task) => isExportTaskFinished(task.status)).length);

function taskTitle(task: (typeof tasks.value)[number]) {
  if (task.kind === "import") return task.tableName;
  if (task.kind === "sql-file") return task.tableName;
  if (task.kind === "transfer") return task.tableName;
  if (task.format) return `${task.tableName}.${task.format}`;
  return task.tableName;
}

function toggleShowAll() {
  showAll.value = !showAll.value;
}
</script>

<template>
  <Popover v-if="tasks.length > 0" v-model:open="open">
    <PopoverTrigger as-child>
      <Button
        variant="ghost"
        size="icon"
        class="relative h-8 w-8"
        :title="t('exportProgress.tooltip')"
        :class="{ 'bg-accent text-primary': hasActive }"
      >
        <FileDown class="h-4 w-4" />
        <span
          v-if="hasActive"
          class="absolute -right-0.5 -top-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[10px] font-medium leading-none text-primary-foreground"
        >
          {{ activeCount > 9 ? "9+" : activeCount }}
        </span>
      </Button>
    </PopoverTrigger>

    <PopoverContent align="start" class="w-80 p-0 gap-0 overflow-hidden" :side-offset="8">
      <div class="border-b bg-muted/40 px-3 py-2">
        <div class="text-sm font-semibold">{{ t("exportProgress.popoverTitle") }}</div>
      </div>

      <div class="max-h-80 overflow-y-auto">
        <div
          v-for="task in visibleTasks"
          :key="task.exportId"
          class="flex items-start gap-2 border-b px-3 py-2.5 text-xs last:border-b-0"
        >
          <div class="flex-1 min-w-0">
            <div class="truncate font-medium">{{ taskTitle(task) }}</div>
            <JobProgressPanel
              class="mt-1"
              compact
              :rows-done="task.rowsExported"
              :total-rows="task.totalRows"
              :bytes-read="task.bytesRead"
              :bytes-total="task.bytesTotal"
              :elapsed-ms="task.elapsedMs"
              :status="task.status"
              :error-message="task.errorMessage"
              :hide-rows="task.kind === 'sql-file' || task.bytesTotal != null || ((task.bytesRead ?? 0) > 0 && task.rowsExported === 0)"
              :extra-label="
                task.kind === 'sql-file'
                  ? t('sqlFile.statementProgress', {
                      current: task.rowsExported,
                      total: task.totalRows ?? '—',
                    })
                  : ''
              "
            />
          </div>

          <div class="flex shrink-0 self-start">
            <button
              v-if="isExportTaskFinished(task.status) && canRevealExportFolder(task)"
              class="flex h-6 w-6 items-center justify-center rounded hover:bg-muted"
              :title="t('exportProgress.openFolder')"
              @click="revealTaskFolder(task.exportId)"
            >
              <FolderOpen class="h-3.5 w-3.5 text-muted-foreground hover:text-foreground" />
            </button>
            <button
              v-if="isExportTaskActive(task.status) && task.cancellable !== false"
              class="flex h-6 w-6 items-center justify-center rounded hover:bg-muted"
              :title="t('exportProgress.cancel')"
              @click="cancelTask(task.exportId)"
            >
              <X class="h-3.5 w-3.5 text-muted-foreground hover:text-destructive" />
            </button>
            <button
              v-else
              class="flex h-6 w-6 items-center justify-center rounded hover:bg-muted"
              :title="t('exportProgress.delete')"
              @click="removeTask(task.exportId)"
            >
              <X class="h-3.5 w-3.5 text-muted-foreground hover:text-foreground" />
            </button>
          </div>
        </div>
      </div>

      <div v-if="hasMore" class="border-t bg-muted/30 px-3 py-1.5">
        <button class="w-full text-center text-xs text-muted-foreground hover:text-foreground" @click="toggleShowAll">
          {{
            showAll ? t("exportProgress.showLess") : t("exportProgress.showMore", { count: tasks.length - MAX_VISIBLE })
          }}
        </button>
      </div>

      <div v-if="finishedCount > 0" class="border-t bg-muted/30 px-3 py-1.5">
        <button class="w-full text-center text-xs text-muted-foreground hover:text-foreground" @click="clearFinished">
          {{ t("exportProgress.clearFinished") }}
        </button>
      </div>
    </PopoverContent>
  </Popover>
</template>
