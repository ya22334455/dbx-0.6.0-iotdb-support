<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { Play } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  loadSavedSqlParamValues,
  saveSqlParamValues,
  substituteSqlParameters,
  type SqlParamInput,
  type SqlParamMode,
} from "@/lib/sqlParameters";

const props = defineProps<{
  open: boolean;
  sql: string;
  paramNames: string[];
  intent: "execute" | "explain";
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
  confirm: [renderedSql: string];
}>();

const values = ref<Record<string, SqlParamInput>>({});

watch(
  () => [props.open, props.paramNames.join(",")] as const,
  ([isOpen]) => {
    if (!isOpen) return;
    const saved = loadSavedSqlParamValues();
    const next: Record<string, SqlParamInput> = {};
    for (const name of props.paramNames) {
      next[name] = saved[name] ? { ...saved[name] } : { value: "", mode: "auto" };
    }
    values.value = next;
    void nextTick(() => {
      const firstInput = document.querySelector<HTMLInputElement>("[data-sql-param-input='0']");
      firstInput?.focus();
      firstInput?.select();
    });
  },
  { immediate: true },
);

const previewSql = computed(() => substituteSqlParameters(props.sql, values.value));

function updateValue(name: string, nextValue: string) {
  const existing = values.value[name] ?? { value: "", mode: "auto" };
  values.value = { ...values.value, [name]: { ...existing, value: nextValue } };
}

function updateMode(name: string, mode: SqlParamMode) {
  const existing = values.value[name] ?? { value: "", mode: "auto" };
  values.value = { ...values.value, [name]: { ...existing, mode } };
}

function submit() {
  saveSqlParamValues(values.value);
  const rendered = previewSql.value;
  emit("update:open", false);
  emit("confirm", rendered);
}

function onInputKeydown(event: KeyboardEvent, index: number) {
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey || index === props.paramNames.length - 1)) {
    event.preventDefault();
    submit();
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="sm:max-w-lg">
      <DialogHeader>
        <DialogTitle>填写 SQL 模板参数</DialogTitle>
      </DialogHeader>
      <div class="space-y-3">
        <div class="max-h-60 space-y-2 overflow-y-auto pr-1">
          <div
            v-for="(name, idx) in paramNames"
            :key="name"
            class="grid grid-cols-[120px_minmax(0,1fr)_84px] items-center gap-2"
          >
            <label class="truncate font-mono text-xs font-medium text-foreground" :title="name">
              :{{ name }}
            </label>
            <Input
              :data-sql-param-input="String(idx)"
              :model-value="values[name]?.value ?? ''"
              class="h-8 font-mono text-xs"
              placeholder="输入参数值（留空为 NULL）"
              @update:model-value="updateValue(name, String($event))"
              @keydown="onInputKeydown($event, idx)"
            />
            <select
              class="h-8 rounded-md border bg-background px-2 text-xs text-foreground outline-none"
              :value="values[name]?.mode ?? 'auto'"
              title="参数格式：自动(数字/NULL不加引号)、字符串(强制引号)、原文(用于 IN 列表/表名)"
              @change="updateMode(name, ($event.target as HTMLSelectElement).value as SqlParamMode)"
            >
              <option value="auto">自动</option>
              <option value="string">字符串</option>
              <option value="raw">原文</option>
            </select>
          </div>
        </div>

        <div class="space-y-1">
          <div class="text-[11px] font-medium text-muted-foreground">执行预览</div>
          <pre
            class="max-h-32 overflow-auto rounded-md border bg-muted/40 p-2 font-mono text-[11px] leading-relaxed whitespace-pre-wrap break-all"
          >{{ previewSql }}</pre>
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="emit('update:open', false)">取消</Button>
        <Button class="gap-1.5" @click="submit">
          <Play class="size-3.5" />
          {{ intent === "explain" ? "带参执行计划" : "带参执行" }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
