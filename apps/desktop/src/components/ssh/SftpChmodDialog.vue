<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  chmodBitsFromMode,
  chmodModeFromBits,
  defaultChmodMode,
  emptyChmodBits,
  formatChmodCommand,
  formatChmodOctal,
  parseChmodOctal,
  type ChmodBit,
  type ChmodBits,
  type ChmodClass,
} from "@/lib/sshChmod";

const props = defineProps<{
  paths: string[];
  kind: "file" | "directory" | string;
}>();

const emit = defineEmits<{
  apply: [command: string];
}>();

const open = defineModel<boolean>("open", { default: false });
const bits = ref<ChmodBits>(emptyChmodBits());
const octalInput = ref("644");
const recursive = ref(false);

const classes: { key: ChmodClass; label: string }[] = [
  { key: "owner", label: "所有者" },
  { key: "group", label: "组" },
  { key: "other", label: "其他人" },
];
const flags: { key: ChmodBit; label: string }[] = [
  { key: "r", label: "读" },
  { key: "w", label: "写" },
  { key: "x", label: "执行" },
];

const command = computed(() => formatChmodCommand(props.paths, chmodModeFromBits(bits.value), recursive.value));

watch(open, (next) => {
  if (!next) return;
  const mode = defaultChmodMode(props.kind);
  bits.value = chmodBitsFromMode(mode);
  octalInput.value = formatChmodOctal(mode);
  recursive.value = props.kind === "directory";
});

function setBit(group: ChmodClass, flag: ChmodBit, checked: boolean) {
  bits.value = {
    ...bits.value,
    [group]: { ...bits.value[group], [flag]: checked },
  };
  octalInput.value = formatChmodOctal(chmodModeFromBits(bits.value));
}

function applyOctal() {
  const parsed = parseChmodOctal(octalInput.value);
  if (parsed == null) return;
  bits.value = chmodBitsFromMode(parsed);
  octalInput.value = formatChmodOctal(parsed);
}

function apply() {
  if (!command.value) return;
  emit("apply", command.value);
  open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>修改权限</DialogTitle>
      </DialogHeader>
      <div class="space-y-3 text-sm">
        <div class="rounded border bg-muted/30 px-2 py-1.5 font-mono text-xs break-all">
          {{ paths.join("\n") || "未选择路径" }}
        </div>
        <div class="grid grid-cols-[72px_repeat(3,1fr)] gap-2 text-xs">
          <span />
          <span v-for="flag in flags" :key="flag.key" class="text-center text-muted-foreground">{{ flag.label }}</span>
          <template v-for="group in classes" :key="group.key">
            <span class="flex items-center text-muted-foreground">{{ group.label }}</span>
            <label v-for="flag in flags" :key="`${group.key}-${flag.key}`" class="flex justify-center">
              <input
                type="checkbox"
                class="size-3.5"
                :checked="bits[group.key][flag.key]"
                @change="setBit(group.key, flag.key, ($event.target as HTMLInputElement).checked)"
              />
            </label>
          </template>
        </div>
        <div class="flex items-center gap-2">
          <span class="text-xs text-muted-foreground">八进制</span>
          <Input v-model="octalInput" class="h-7 w-20 font-mono text-xs" maxlength="4" @change="applyOctal" />
          <label class="ml-auto flex items-center gap-1.5 text-xs">
            <input v-model="recursive" type="checkbox" class="size-3.5" />
            递归子目录
          </label>
        </div>
        <div class="rounded border bg-muted/20 px-2 py-1 font-mono text-[11px]">{{ command }}</div>
      </div>
      <DialogFooter>
        <Button variant="outline" size="sm" @click="open = false">取消</Button>
        <Button size="sm" :disabled="!command" @click="apply">发送到终端</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
