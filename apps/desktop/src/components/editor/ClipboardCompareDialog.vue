<script setup lang="ts">
import { computed, ref } from "vue";
import { Copy, FileDiff } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useToast } from "@/composables/useToast";
import { copyToClipboard } from "@/lib/clipboard";
import { computeSideBySideDiff } from "@/lib/textDiff";

export interface ClipboardCompareSnapshot {
  editorText: string;
  clipboardText: string;
  selectionOnly: boolean;
}

const props = defineProps<{
  snapshot: Readonly<ClipboardCompareSnapshot> | null;
}>();

const open = defineModel<boolean>("open", { default: false });
const onlyChanges = ref(false);
const { toast } = useToast();

const diff = computed(() =>
  computeSideBySideDiff(props.snapshot?.editorText ?? "", props.snapshot?.clipboardText ?? ""),
);

const visibleRows = computed(() =>
  onlyChanges.value ? diff.value.rows.filter((row) => row.kind !== "same") : diff.value.rows,
);

const leftTitle = computed(() => (props.snapshot?.selectionOnly ? "编辑器选区" : "当前 SQL 编辑器"));

async function copySide(side: "left" | "right") {
  if (!props.snapshot) return;
  try {
    await copyToClipboard(side === "left" ? props.snapshot.editorText : props.snapshot.clipboardText);
    toast(side === "left" ? "已复制编辑器文本" : "已复制剪贴板文本", 2000);
  } catch (err) {
    toast(err instanceof Error ? err.message : String(err), 4000);
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent
      v-if="snapshot"
      class="flex h-[min(82vh,760px)] min-w-0 max-w-[min(1180px,calc(100vw-32px))] flex-col gap-0 overflow-hidden p-0 sm:max-w-[min(1180px,calc(100vw-32px))]"
    >
      <DialogHeader class="shrink-0 border-b px-4 py-3 pr-11">
        <DialogTitle class="flex min-w-0 flex-wrap items-center gap-2 text-sm">
          <FileDiff class="h-4 w-4 shrink-0 text-blue-600 dark:text-blue-400" />
          <span class="min-w-0 truncate">与剪贴板对比</span>
          <Badge v-if="diff.identical" variant="secondary" class="h-5 px-1.5 text-[11px]">内容完全一致</Badge>
          <template v-else>
            <Badge v-if="diff.modified" variant="outline" class="h-5 px-1.5 text-[11px] text-amber-600 dark:text-amber-400">
              ~{{ diff.modified }} 修改
            </Badge>
            <Badge v-if="diff.added" variant="outline" class="h-5 px-1.5 text-[11px] text-emerald-600 dark:text-emerald-400">
              +{{ diff.added }} 新增
            </Badge>
            <Badge v-if="diff.removed" variant="outline" class="h-5 px-1.5 text-[11px] text-destructive">
              -{{ diff.removed }} 删除
            </Badge>
          </template>
          <div class="flex-1" />
          <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs font-normal text-muted-foreground">
            <input v-model="onlyChanges" type="checkbox" class="h-3.5 w-3.5 accent-primary" />
            仅看差异行
          </label>
        </DialogTitle>
      </DialogHeader>

      <div class="grid shrink-0 grid-cols-2 border-b bg-muted/40 text-xs">
        <div class="flex items-center justify-between border-r px-3 py-1.5">
          <span class="font-medium">{{ leftTitle }}</span>
          <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-[11px]" @click="copySide('left')">
            <Copy class="h-3 w-3" />
            复制左侧
          </Button>
        </div>
        <div class="flex items-center justify-between px-3 py-1.5">
          <span class="font-medium">剪贴板</span>
          <Button variant="ghost" size="sm" class="h-6 gap-1 px-2 text-[11px]" @click="copySide('right')">
            <Copy class="h-3 w-3" />
            复制右侧
          </Button>
        </div>
      </div>

      <div class="min-h-0 flex-1 overflow-auto font-mono text-xs">
        <div v-if="!visibleRows.length" class="px-4 py-10 text-center text-muted-foreground">
          {{ diff.identical ? "两边文本完全一致，无差异行" : "无匹配内容" }}
        </div>
        <div
          v-for="(row, index) in visibleRows"
          :key="index"
          class="grid grid-cols-2 border-b border-border/50 last:border-b-0"
        >
          <div
            class="grid grid-cols-[44px_minmax(0,1fr)] border-r border-border/50"
            :class="{
              'bg-destructive/10': row.kind === 'removed' || row.kind === 'modified',
              'bg-muted/20': row.kind === 'added',
            }"
          >
            <span class="select-none border-r border-border/40 px-2 py-0.5 text-right text-[11px] text-muted-foreground">
              {{ row.leftLine ?? "" }}
            </span>
            <span class="min-w-0 whitespace-pre-wrap break-all px-2 py-0.5">{{ row.leftText || " " }}</span>
          </div>
          <div
            class="grid grid-cols-[44px_minmax(0,1fr)]"
            :class="{
              'bg-emerald-500/10': row.kind === 'added' || row.kind === 'modified',
              'bg-muted/20': row.kind === 'removed',
            }"
          >
            <span class="select-none border-r border-border/40 px-2 py-0.5 text-right text-[11px] text-muted-foreground">
              {{ row.rightLine ?? "" }}
            </span>
            <span class="min-w-0 whitespace-pre-wrap break-all px-2 py-0.5">{{ row.rightText || " " }}</span>
          </div>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
