<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Check, Clipboard, Loader2, Network, Play, RotateCcw } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { copyToClipboard } from "@/lib/clipboard";
import {
  networkDiagnose,
  sshTunnelProbe,
  testConnection,
  type NetworkDiagnoseResult,
  type NetworkDiagnoseStep,
} from "@/lib/api";
import { useConnectionStore } from "@/stores/connectionStore";
import { connectionPrimaryTcpTarget } from "@/lib/connectionPresentation";
import type { ConnectionConfig, SshTunnelConfig } from "@/types/database";

const connectionStore = useConnectionStore();

const selectedConnectionId = ref("");
const host = ref("");
const port = ref<number | string>("");
const url = ref("");
const timeoutSecs = ref<number | string>(5);
const includeProtocol = ref(true);
const includeTunnel = ref(true);
const running = ref(false);
const error = ref("");
const copied = ref(false);
const result = ref<NetworkDiagnoseResult | null>(null);

const selectedConnection = computed(() =>
  selectedConnectionId.value ? connectionStore.getConfig(selectedConnectionId.value) : undefined,
);

const canRun = computed(() => host.value.trim().length > 0 && !running.value);
const tcpTarget = computed(() => {
  const parsedPort = Number(port.value);
  if (!host.value.trim() || !Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) return "";
  return `${host.value.trim()}:${parsedPort}`;
});
const httpTarget = computed(() => {
  if (!url.value.trim()) return "";
  try {
    const parsed = new URL(url.value.trim());
    const portText = parsed.port || (parsed.protocol === "https:" ? "443" : parsed.protocol === "http:" ? "80" : "");
    return portText ? `${parsed.hostname}:${portText}` : parsed.hostname;
  } catch {
    return "";
  }
});
const targetMismatch = computed(() => tcpTarget.value && httpTarget.value && tcpTarget.value !== httpTarget.value);

watch(selectedConnectionId, (connectionId) => {
  if (!connectionId) return;
  const config = connectionStore.getConfig(connectionId);
  if (config) applyConnection(config);
});

function reset() {
  selectedConnectionId.value = "";
  host.value = "";
  port.value = "";
  url.value = "";
  timeoutSecs.value = 5;
  includeProtocol.value = true;
  includeTunnel.value = true;
  error.value = "";
  copied.value = false;
  result.value = null;
}

function applyConnection(config: ConnectionConfig) {
  const tcp = connectionPrimaryTcpTarget(config);
  host.value = tcp.host || config.host || "";
  port.value = tcp.port || config.port || "";
  url.value = diagnoseUrlForConnection(config);
  timeoutSecs.value = config.connect_timeout_secs || 5;
  error.value = "";
  copied.value = false;
  result.value = null;
}

function httpHost(hostValue: string): string {
  const trimmed = hostValue.trim();
  if (!trimmed) return "";
  if (trimmed.includes(":") && !trimmed.startsWith("[")) return `[${trimmed}]`;
  return trimmed;
}

function diagnoseUrlForConnection(config: ConnectionConfig): string {
  const hostValue = config.host.trim();
  if (!hostValue) return "";
  if (/^https?:\/\//i.test(hostValue)) return hostValue;
  const explicit =
    firstUrlParam(config.url_params, [
      "base_url",
      "baseUrl",
      "server_url",
      "serverUrl",
      "management_url",
      "managementUrl",
      "management.api",
      "management_api",
      "jolokia_url",
      "jolokiaUrl",
      "admin_url",
      "adminUrl",
      "web_url",
      "webUrl",
      "dashboard_url",
      "dashboardUrl",
    ]) || "";
  if (explicit) return normalizeHttpUrl(explicit);
  const scheme = config.ssl ? "https" : "http";
  switch (config.db_type) {
    case "nacos": {
      const contextPath = firstUrlParam(config.url_params, ["context_path", "contextPath"]) || "/nacos";
      return `${scheme}://${httpHost(hostValue)}:${config.port}${normalizePathSuffix(contextPath)}`;
    }
    case "rabbitmq": {
      const managementPort = Number(firstUrlParam(config.url_params, ["management_port", "managementPort"])) || 15672;
      return `${scheme}://${httpHost(hostValue)}:${managementPort}`;
    }
    case "activemq": {
      const managementPort =
        Number(
          firstUrlParam(config.url_params, ["management_port", "managementPort", "jolokia_port", "jolokiaPort"]),
        ) || 8161;
      return `${scheme}://${httpHost(hostValue)}:${managementPort}/api/jolokia`;
    }
    case "pulsar": {
      const adminPort =
        Number(firstUrlParam(config.url_params, ["admin_port", "adminPort", "web_port", "webPort"])) ||
        (config.ssl ? 8443 : 8080);
      return `${scheme}://${httpHost(hostValue)}:${adminPort}`;
    }
    case "clickhouse":
    case "elasticsearch":
    case "rqlite":
      return `${scheme}://${httpHost(hostValue)}:${config.port}`;
    default:
      return "";
  }
}

function normalizeHttpUrl(value: string) {
  const trimmed = value.trim();
  if (!trimmed) return "";
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  return `http://${trimmed}`;
}

function normalizePathSuffix(value: string) {
  const trimmed = value.trim();
  if (!trimmed || trimmed === "/") return "";
  return `/${trimmed.replace(/^\/+|\/+$/g, "")}`;
}

function firstUrlParam(params: string | undefined, keys: string[]): string | undefined {
  const trimmed = (params || "").trim().replace(/^\?/, "");
  if (!trimmed) return undefined;
  const parsed = new URLSearchParams(trimmed);
  for (const key of keys) {
    const value = parsed.get(key);
    if (value?.trim()) return value.trim();
  }
  return undefined;
}

function enabledSshHop(config: ConnectionConfig): SshTunnelConfig | null {
  if (config.db_type === "ssh") {
    return {
      id: config.id,
      name: config.name,
      enabled: true,
      host: config.host,
      port: config.port,
      user: config.username,
      password: config.password,
      key_path: "",
      key_passphrase: "",
      connect_timeout_secs: config.connect_timeout_secs || 5,
      expose_lan: false,
    };
  }
  for (const layer of config.transport_layers ?? []) {
    if (layer.type === "ssh" && layer.enabled !== false) return layer;
  }
  return null;
}

function step(
  name: string,
  target: string,
  status: NetworkDiagnoseStep["status"],
  elapsedMs: number,
  detail: string,
): NetworkDiagnoseStep {
  return { name, target, status, elapsedMs, detail };
}

async function timedFrontendStep(
  name: string,
  target: string,
  task: () => Promise<string>,
): Promise<NetworkDiagnoseStep> {
  const started = performance.now();
  try {
    const detail = await task();
    return step(name, target, "ok", Math.round(performance.now() - started), detail);
  } catch (err) {
    return step(
      name,
      target,
      "error",
      Math.round(performance.now() - started),
      err instanceof Error ? err.message : String(err),
    );
  }
}

async function protocolStep(config: ConnectionConfig): Promise<NetworkDiagnoseStep> {
  return timedFrontendStep("Protocol", `${config.name} (${config.db_type})`, async () => {
    const message = await testConnection(config);
    return message || "Protocol connection succeeded";
  });
}

async function tunnelStep(config: ConnectionConfig): Promise<NetworkDiagnoseStep> {
  const hop = enabledSshHop(config);
  if (!hop) return step("SSH Tunnel", "", "skipped", 0, "No enabled SSH hop on this connection");
  const remoteHost = config.db_type === "ssh" ? host.value.trim() : config.host.trim();
  const remotePort = Number(port.value || config.port);
  const target = `${hop.user}@${hop.host}:${hop.port} -> ${remoteHost}:${remotePort}`;
  if (!remoteHost || !Number.isInteger(remotePort) || remotePort < 1 || remotePort > 65535) {
    return step("SSH Tunnel", target, "skipped", 0, "Remote target host/port is incomplete");
  }
  return timedFrontendStep("SSH Tunnel", target, async () => {
    const probe = await sshTunnelProbe(config.id, {
      remote_host: remoteHost,
      remote_port: remotePort,
    });
    if (!probe.ssh_connected || !probe.target_reachable) {
      throw new Error(probe.message);
    }
    return probe.message || "SSH connected; target port is reachable";
  });
}

async function run() {
  if (!canRun.value) return;
  running.value = true;
  error.value = "";
  copied.value = false;
  result.value = null;
  const parsedPort = Number(port.value);
  const parsedTimeout = Number(timeoutSecs.value);
  try {
    const base = await networkDiagnose({
      host: host.value.trim(),
      port: Number.isInteger(parsedPort) && parsedPort >= 1 && parsedPort <= 65535 ? parsedPort : undefined,
      url: url.value.trim() || undefined,
      timeoutSecs: Number.isInteger(parsedTimeout) && parsedTimeout >= 1 && parsedTimeout <= 60 ? parsedTimeout : 5,
    });
    const extraSteps: NetworkDiagnoseStep[] = [];
    const config = selectedConnection.value;
    if (config && includeTunnel.value) extraSteps.push(await tunnelStep(config));
    if (config && includeProtocol.value) extraSteps.push(await protocolStep(config));
    result.value = {
      target: selectedConnection.value ? `${base.target} / ${selectedConnection.value.name}` : base.target,
      steps: [...base.steps, ...extraSteps],
    };
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    running.value = false;
  }
}

function buildReport() {
  const lines = [
    "DBX Network Diagnose Report",
    `Time: ${new Date().toLocaleString()}`,
    `Connection: ${selectedConnection.value ? `${selectedConnection.value.name} (${selectedConnection.value.db_type})` : "-"}`,
    `TCP: ${tcpTarget.value || "-"}`,
    `HTTP URL: ${url.value.trim() || "-"}`,
    `Timeout: ${timeoutSecs.value || 5}s`,
    "",
  ];
  if (error.value) {
    lines.push(`Error: ${error.value}`, "");
  }
  if (!result.value) {
    lines.push("No result");
    return lines.join("\n");
  }
  lines.push(`Target: ${result.value.target}`, "");
  for (const item of result.value.steps) {
    lines.push(`[${item.status.toUpperCase()}] ${item.name} ${item.target || "-"}`);
    lines.push(`Elapsed: ${item.elapsedMs} ms`);
    lines.push(item.detail || "-");
    lines.push("");
  }
  return lines.join("\n").trimEnd();
}

async function copyReport() {
  await copyToClipboard(buildReport());
  copied.value = true;
  window.setTimeout(() => {
    copied.value = false;
  }, 1600);
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col bg-background">
    <div class="flex h-10 shrink-0 items-center gap-2 border-b px-3">
      <Network class="h-4 w-4 text-muted-foreground" />
      <span class="text-sm font-medium">Network Diagnose</span>
      <div class="flex-1" />
      <Button
        variant="ghost"
        size="sm"
        class="h-7 gap-1.5 px-2 text-xs"
        :disabled="!result && !error"
        @click="copyReport"
      >
        <Check v-if="copied" class="h-3.5 w-3.5" />
        <Clipboard v-else class="h-3.5 w-3.5" />
        {{ copied ? "Copied" : "Copy" }}
      </Button>
      <Button variant="ghost" size="sm" class="h-7 gap-1.5 px-2 text-xs" @click="reset">
        <RotateCcw class="h-3.5 w-3.5" />
        Reset
      </Button>
      <Button size="sm" class="h-7 gap-1.5 px-2 text-xs" :disabled="!canRun" @click="run">
        <Loader2 v-if="running" class="h-3.5 w-3.5 animate-spin" />
        <Play v-else class="h-3.5 w-3.5" />
        Run
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="grid min-h-0 flex-1 grid-cols-[24rem_minmax(0,1fr)] gap-3 p-3">
      <section class="flex min-h-0 flex-col gap-3 rounded border bg-background p-3">
        <label class="flex flex-col gap-1 text-xs">
          <span class="font-medium">Saved Connection</span>
          <select
            v-model="selectedConnectionId"
            class="h-8 rounded border bg-background px-2 outline-none focus:ring-1 focus:ring-ring"
          >
            <option value="">Manual target</option>
            <option v-for="connection in connectionStore.connections" :key="connection.id" :value="connection.id">
              {{ connection.name }} ({{ connection.driver_label || connection.db_type }})
            </option>
          </select>
        </label>
        <label class="flex flex-col gap-1 text-xs">
          <span class="font-medium">TCP Host</span>
          <input
            v-model="host"
            class="h-8 rounded border bg-background px-2 outline-none focus:ring-1 focus:ring-ring"
            placeholder="192.168.200.80"
            spellcheck="false"
          />
        </label>
        <label class="flex flex-col gap-1 text-xs">
          <span class="font-medium">TCP Port</span>
          <input
            v-model.number="port"
            type="number"
            min="1"
            max="65535"
            class="h-8 rounded border bg-background px-2 outline-none focus:ring-1 focus:ring-ring"
            placeholder="22"
          />
        </label>
        <label class="flex flex-col gap-1 text-xs">
          <span class="font-medium">HTTP URL</span>
          <input
            v-model="url"
            class="h-8 rounded border bg-background px-2 outline-none focus:ring-1 focus:ring-ring"
            placeholder="http://192.168.200.80:8848/nacos"
            spellcheck="false"
          />
        </label>
        <div
          v-if="targetMismatch"
          class="rounded border border-amber-200 bg-amber-50 p-2 text-xs text-amber-800 dark:border-amber-900 dark:bg-amber-950 dark:text-amber-200"
        >
          TCP checks {{ tcpTarget }}. HTTP checks {{ httpTarget }}.
        </div>
        <label class="flex flex-col gap-1 text-xs">
          <span class="font-medium">Timeout</span>
          <input
            v-model.number="timeoutSecs"
            type="number"
            min="1"
            max="60"
            class="h-8 rounded border bg-background px-2 outline-none focus:ring-1 focus:ring-ring"
          />
        </label>
        <label class="flex items-center gap-2 text-xs">
          <input v-model="includeTunnel" type="checkbox" class="h-3.5 w-3.5" :disabled="!selectedConnection" />
          <span>SSH tunnel chain</span>
        </label>
        <label class="flex items-center gap-2 text-xs">
          <input v-model="includeProtocol" type="checkbox" class="h-3.5 w-3.5" :disabled="!selectedConnection" />
          <span>Protocol test</span>
        </label>
      </section>

      <section class="flex min-h-0 flex-col rounded border bg-background">
        <div class="flex h-9 shrink-0 items-center gap-2 border-b px-3 text-xs">
          <span class="font-medium">Result</span>
          <span v-if="result" class="text-muted-foreground">{{ result.target }}</span>
        </div>
        <div class="min-h-0 flex-1 overflow-auto p-3">
          <div v-if="running" class="flex h-full items-center justify-center gap-2 text-sm text-muted-foreground">
            <Loader2 class="h-4 w-4 animate-spin" />
            Running
          </div>
          <div v-else-if="!result" class="flex h-full items-center justify-center text-sm text-muted-foreground">
            No result
          </div>
          <div v-else class="space-y-2">
            <div
              v-for="item in result.steps"
              :key="`${item.name}:${item.target}`"
              class="grid grid-cols-[6rem_minmax(10rem,16rem)_5rem_5rem_minmax(0,1fr)] items-start gap-2 rounded border px-3 py-2 text-xs"
            >
              <div class="font-medium">{{ item.name }}</div>
              <div class="min-w-0 truncate font-mono text-muted-foreground" :title="item.target">
                {{ item.target || "-" }}
              </div>
              <div
                class="w-fit rounded border px-1.5 py-0.5 font-medium"
                :class="
                  item.status === 'ok'
                    ? 'border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900 dark:bg-emerald-950 dark:text-emerald-300'
                    : item.status === 'error'
                      ? 'border-destructive/30 bg-destructive/5 text-destructive'
                      : 'border-border bg-muted/40 text-muted-foreground'
                "
              >
                {{ item.status }}
              </div>
              <div class="tabular-nums text-muted-foreground">{{ item.elapsedMs }} ms</div>
              <div class="min-w-0 whitespace-pre-wrap break-words font-mono">{{ item.detail }}</div>
            </div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
