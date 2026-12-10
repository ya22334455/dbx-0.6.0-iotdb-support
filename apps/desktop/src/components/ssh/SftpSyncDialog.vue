<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  buildSftpSyncPlan,
  type SftpSyncAction,
  type SftpSyncDirection,
  type SftpSyncPolicy,
} from "@/lib/sftpSyncPlan";
import { collectLocalSyncNodes, collectRemoteSyncNodes } from "@/lib/sftpSyncWalk";
import * as api from "@/lib/api";

const props = defineProps<{
  connectionId: string;
  remotePath: string;
}>();

const emit = defineEmits<{
  run: [plan: SftpSyncAction[], localRoot: string, remoteRoot: string];
}>();

const open = defineModel<boolean>("open", { default: false });
const localRoot = ref("");
const remoteRoot = ref("");
const direction = ref<SftpSyncDirection>("upload");
const policy = ref<SftpSyncPolicy>("newer");
const scanning = ref(false);
const error = ref("");
const plan = ref<SftpSyncAction[]>([]);

const summary = computed(() => {
  const mkdirRemote = plan.value.filter((item) => item.type === "mkdir-remote").length;
  const mkdirLocal = plan.value.filter((item) => item.type === "mkdir-local").length;
  const uploads = plan.value.filter((item) => item.type === "upload").length;
  const downloads = plan.value.filter((item) => item.type === "download").length;
  return { mkdirRemote, mkdirLocal, uploads, downloads, total: plan.value.length };
});

watch(open, (next) => {
  if (!next) return;
  remoteRoot.value = props.remotePath || "/";
  plan.value = [];
  error.value = "";
});

async function pickLocalRoot() {
  const { open: openDialog } = await import("@tauri-apps/plugin-dialog");
  const directory = await openDialog({ directory: true, multiple: false });
  if (!directory || Array.isArray(directory)) return;
  localRoot.value = directory;
}

async function preview() {
  if (!localRoot.value.trim() || !remoteRoot.value.trim()) {
    error.value = "请选择本地目录和远程目录";
    return;
  }
  scanning.value = true;
  error.value = "";
  try {
    const [local, remote] = await Promise.all([
      collectLocalSyncNodes(localRoot.value.trim()),
      collectRemoteSyncNodes(remoteRoot.value.trim(), (path) => api.sftpList(props.connectionId, { path })),
    ]);
    plan.value = buildSftpSyncPlan(local, remote, direction.value, policy.value);
    if (!plan.value.length) error.value = "没有需要同步的文件";
  } catch (scanError) {
    plan.value = [];
    error.value = scanError instanceof Error ? scanError.message : String(scanError);
  } finally {
    scanning.value = false;
  }
}

function run() {
  if (!plan.value.length) return;
  emit("run", plan.value, localRoot.value.trim(), remoteRoot.value.trim());
  open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>同步目录</DialogTitle>
      </DialogHeader>
      <div class="space-y-3 text-sm">
        <div class="flex items-center gap-2">
          <span class="w-14 shrink-0 text-xs text-muted-foreground">本地</span>
          <Input v-model="localRoot" class="h-7 flex-1 font-mono text-xs" placeholder="选择本地目录" />
          <Button variant="outline" size="sm" class="h-7" @click="pickLocalRoot">浏览</Button>
        </div>
        <div class="flex items-center gap-2">
          <span class="w-14 shrink-0 text-xs text-muted-foreground">远程</span>
          <Input v-model="remoteRoot" class="h-7 flex-1 font-mono text-xs" />
        </div>
        <div class="flex flex-wrap items-center gap-3 text-xs">
          <label class="flex items-center gap-1">
            <input v-model="direction" type="radio" value="upload" />
            上传
          </label>
          <label class="flex items-center gap-1">
            <input v-model="direction" type="radio" value="download" />
            下载
          </label>
          <label class="flex items-center gap-1">
            <input v-model="direction" type="radio" value="both" />
            双向
          </label>
          <span class="text-border">|</span>
          <label class="flex items-center gap-1">
            <input v-model="policy" type="radio" value="newer" />
            较新覆盖
          </label>
          <label class="flex items-center gap-1">
            <input v-model="policy" type="radio" value="missing" />
            只补缺失
          </label>
        </div>
        <div v-if="error" class="text-xs text-destructive">{{ error }}</div>
        <div v-else-if="plan.length" class="rounded border bg-muted/20 px-2 py-1.5 text-xs">
          将创建远程目录 {{ summary.mkdirRemote }}，本地目录 {{ summary.mkdirLocal }}，上传
          {{ summary.uploads }}，下载 {{ summary.downloads }}
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" size="sm" @click="open = false">取消</Button>
        <Button variant="outline" size="sm" :disabled="scanning" @click="preview">
          {{ scanning ? "扫描中…" : "预览" }}
        </Button>
        <Button size="sm" :disabled="!plan.length" @click="run">开始同步</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
