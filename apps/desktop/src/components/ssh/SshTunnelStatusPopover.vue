<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Loader2, Network, RefreshCw, Square } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useConnectionStore } from "@/stores/connectionStore";
import { useOperationHistoryStore } from "@/stores/operationHistoryStore";
import * as api from "@/lib/api";
import type { SshLocalForwardInfo } from "@/lib/api";
import type { ConnectionConfig } from "@/types/database";

const connectionStore = useConnectionStore();
const operationHistoryStore = useOperationHistoryStore();

const open = ref(false);
const loading = ref(false);
const error = ref("");
const tunnels = ref<SshLocalForwardInfo[]>([]);
const stoppingId = ref("");
const nowMs = ref(Date.now());
let refreshTimer: number | undefined;

const candidateConnections = computed(() =>
  connectionStore.connections.filter((connection) => connection.db_type === "ssh" || hasEnabledSshLayer(connection)),
);

const connectionNameById = computed(() => new Map(connectionStore.connections.map((item) => [item.id, item.name])));

function hasEnabledSshLayer(connection: ConnectionConfig) {
  return !!connection.transport_layers?.some((layer) => layer.type === "ssh" && layer.enabled !== false);
}

function tunnelEndpoint(tunnel: SshLocalForwardInfo) {
  return `${tunnel.local_host}:${tunnel.local_port}`;
}

function remoteEndpoint(tunnel: SshLocalForwardInfo) {
  return `${tunnel.remote_host}:${tunnel.remote_port}`;
}

function connectionName(tunnel: SshLocalForwardInfo) {
  return connectionNameById.value.get(tunnel.connection_id) || tunnel.connection_id;
}

function formatDuration(startedAtMs: number) {
  const seconds = Math.max(0, Math.floor((nowMs.value - startedAtMs) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${minutes % 60}m`;
}

async function refreshTunnels() {
  nowMs.value = Date.now();
  loading.value = true;
  error.value = "";
  const failures: string[] = [];
  const results = await Promise.all(
    candidateConnections.value.map(async (connection) => {
      try {
        return await api.sshTunnelList(connection.id);
      } catch (err) {
        failures.push(`${connection.name}: ${err instanceof Error ? err.message : String(err)}`);
        return [];
      }
    }),
  );
  tunnels.value = results.flat().sort((a, b) => b.started_at_ms - a.started_at_ms);
  error.value = failures.join("\n");
  loading.value = false;
}

async function stopTunnel(tunnel: SshLocalForwardInfo) {
  const startedAt = performance.now();
  stoppingId.value = tunnel.tunnel_id;
  error.value = "";
  try {
    await api.sshTunnelStop(tunnel.tunnel_id);
    operationHistoryStore.add({
      source: "SSH 隧道",
      connectionId: tunnel.connection_id,
      operation: "断开隧道",
      target: `${tunnelEndpoint(tunnel)} -> ${remoteEndpoint(tunnel)}`,
      durationMs: performance.now() - startedAt,
      status: "success",
    });
    await refreshTunnels();
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    operationHistoryStore.add({
      source: "SSH 隧道",
      connectionId: tunnel.connection_id,
      operation: "断开隧道",
      target: `${tunnelEndpoint(tunnel)} -> ${remoteEndpoint(tunnel)}`,
      durationMs: performance.now() - startedAt,
      status: "error",
      error: message,
    });
    error.value = message;
  } finally {
    stoppingId.value = "";
  }
}

function startPolling() {
  stopPolling();
  void refreshTunnels();
  refreshTimer = window.setInterval(() => void refreshTunnels(), 5000);
}

function stopPolling() {
  if (refreshTimer) window.clearInterval(refreshTimer);
  refreshTimer = undefined;
}

watch(open, (value) => {
  if (value) startPolling();
  else stopPolling();
});

onMounted(() => {
  void refreshTunnels();
});

onBeforeUnmount(stopPolling);
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button
        variant="ghost"
        size="icon"
        class="relative h-5 w-5"
        :class="{ 'bg-accent text-foreground': tunnels.length > 0 }"
        title="SSH 隧道"
        aria-label="SSH 隧道"
      >
        <Network class="h-3 w-3" />
        <span
          v-if="tunnels.length"
          class="absolute -right-1 -top-1 rounded-full bg-primary px-1 text-[9px] leading-3 text-primary-foreground"
        >
          {{ tunnels.length }}
        </span>
      </Button>
    </PopoverTrigger>
    <PopoverContent align="end" class="w-96 max-w-[calc(100vw-2rem)] p-0" @click.stop>
      <div class="flex items-center justify-between gap-2 border-b bg-muted/40 px-3 py-2">
        <div class="min-w-0">
          <div class="text-xs font-semibold">SSH 隧道</div>
          <div class="text-[11px] text-muted-foreground">{{ tunnels.length }} active</div>
        </div>
        <Button variant="ghost" size="icon" class="h-7 w-7" :disabled="loading" @click="refreshTunnels">
          <Loader2 v-if="loading" class="h-3.5 w-3.5 animate-spin" />
          <RefreshCw v-else class="h-3.5 w-3.5" />
        </Button>
      </div>
      <div v-if="error" class="whitespace-pre-wrap border-b px-3 py-2 text-xs text-destructive">{{ error }}</div>
      <div v-if="tunnels.length" class="max-h-80 overflow-auto">
        <div v-for="tunnel in tunnels" :key="tunnel.tunnel_id" class="border-b px-3 py-2 last:border-b-0">
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="truncate text-xs font-medium">{{ connectionName(tunnel) }}</div>
              <div class="truncate font-mono text-[11px] text-muted-foreground">
                {{ tunnel.ssh_user }}@{{ tunnel.ssh_host }}:{{ tunnel.ssh_port }}
              </div>
            </div>
            <Button
              variant="ghost"
              size="icon"
              class="h-7 w-7 shrink-0 text-destructive"
              title="断开"
              :disabled="stoppingId === tunnel.tunnel_id"
              @click="stopTunnel(tunnel)"
            >
              <Loader2 v-if="stoppingId === tunnel.tunnel_id" class="h-3.5 w-3.5 animate-spin" />
              <Square v-else class="h-3.5 w-3.5" />
            </Button>
          </div>
          <div class="mt-2 grid grid-cols-[4rem_minmax(0,1fr)] gap-x-2 gap-y-1 text-[11px]">
            <span class="text-muted-foreground">本地</span>
            <span class="truncate font-mono">{{ tunnelEndpoint(tunnel) }}</span>
            <span class="text-muted-foreground">远端</span>
            <span class="truncate font-mono">{{ remoteEndpoint(tunnel) }}</span>
            <span class="text-muted-foreground">运行</span>
            <span class="tabular-nums">{{ formatDuration(tunnel.started_at_ms) }}</span>
          </div>
        </div>
      </div>
      <div v-else-if="!loading" class="px-3 py-6 text-center text-xs text-muted-foreground">当前没有活动隧道</div>
    </PopoverContent>
  </Popover>
</template>
