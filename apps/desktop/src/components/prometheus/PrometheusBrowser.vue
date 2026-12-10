<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Loader2, RefreshCw, Play } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import * as api from "@/lib/api";
import type { PrometheusBuildInfo, PrometheusQueryResult, PrometheusTarget } from "@/lib/api";
import { useToast } from "@/composables/useToast";

const props = defineProps<{ connectionId: string }>();
const { toast } = useToast();

const buildInfo = ref<PrometheusBuildInfo | null>(null);
const targets = ref<PrometheusTarget[]>([]);
const queryText = ref("up");
const queryTime = ref("");
const queryResult = ref<PrometheusQueryResult | null>(null);
const loadingInfo = ref(false);
const loadingTargets = ref(false);
const loadingQuery = ref(false);
const error = ref("");
const targetFilter = ref("");

async function loadBuildInfo() {
  loadingInfo.value = true;
  error.value = "";
  try {
    buildInfo.value = await api.prometheusBuildInfo(props.connectionId);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    buildInfo.value = null;
  } finally {
    loadingInfo.value = false;
  }
}

async function loadTargets() {
  loadingTargets.value = true;
  error.value = "";
  try {
    targets.value = await api.prometheusListTargets(props.connectionId);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    targets.value = [];
  } finally {
    loadingTargets.value = false;
  }
}

async function runQuery() {
  const query = queryText.value.trim();
  if (!query) {
    toast("请输入 PromQL", 2000);
    return;
  }
  loadingQuery.value = true;
  error.value = "";
  try {
    queryResult.value = await api.prometheusInstantQuery(props.connectionId, {
      query,
      time: queryTime.value.trim() || null,
    });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    queryResult.value = null;
  } finally {
    loadingQuery.value = false;
  }
}

async function refreshAll() {
  await Promise.all([loadBuildInfo(), loadTargets()]);
}

onMounted(() => {
  void refreshAll();
});

function filteredTargets() {
  const q = targetFilter.value.trim().toLowerCase();
  if (!q) return targets.value;
  return targets.value.filter((t) =>
    [t.job, t.instance, t.health, t.scrape_url, t.last_error].join(" ").toLowerCase().includes(q),
  );
}
</script>

<template>
  <div class="h-full min-h-0 flex flex-col bg-background">
    <div class="min-h-10 shrink-0 border-b flex flex-wrap items-center gap-2 px-3 py-1.5">
      <span class="text-sm font-medium">Prometheus</span>
      <Badge v-if="buildInfo" variant="outline" class="h-5 px-1.5 text-[11px] font-mono">
        {{ buildInfo.version || "unknown" }}
      </Badge>
      <div class="flex-1" />
      <Button
        variant="outline"
        size="sm"
        class="h-7 gap-1.5"
        :disabled="loadingInfo || loadingTargets"
        @click="refreshAll"
      >
        <Loader2 v-if="loadingInfo || loadingTargets" class="h-3.5 w-3.5 animate-spin" />
        <RefreshCw v-else class="h-3.5 w-3.5" />
        刷新
      </Button>
    </div>

    <div
      v-if="error"
      class="shrink-0 border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      {{ error }}
    </div>

    <div class="min-h-0 flex-1 overflow-auto p-3 space-y-4">
      <section class="rounded-md border p-3 space-y-2">
        <div class="text-xs font-medium">Build Info</div>
        <div v-if="buildInfo" class="grid grid-cols-2 gap-2 text-[11px] text-muted-foreground md:grid-cols-3">
          <div>
            version: <span class="font-mono text-foreground">{{ buildInfo.version }}</span>
          </div>
          <div>
            go: <span class="font-mono text-foreground">{{ buildInfo.go_version }}</span>
          </div>
          <div>
            branch: <span class="font-mono text-foreground">{{ buildInfo.branch }}</span>
          </div>
          <div>
            revision: <span class="font-mono text-foreground">{{ buildInfo.revision }}</span>
          </div>
          <div>
            buildDate: <span class="font-mono text-foreground">{{ buildInfo.build_date }}</span>
          </div>
          <div>
            buildUser: <span class="font-mono text-foreground">{{ buildInfo.build_user }}</span>
          </div>
        </div>
        <div v-else class="text-[11px] text-muted-foreground">未加载</div>
      </section>

      <section class="rounded-md border p-3 space-y-2">
        <div class="flex flex-wrap items-end gap-2">
          <div class="flex min-w-[240px] flex-1 flex-col gap-1">
            <span class="text-[11px] font-medium text-muted-foreground">PromQL Instant Query</span>
            <Input v-model="queryText" class="h-8 font-mono" placeholder="up" />
          </div>
          <div class="flex w-48 flex-col gap-1">
            <span class="text-[11px] font-medium text-muted-foreground">time (可选 RFC3339/unix)</span>
            <Input v-model="queryTime" class="h-8 font-mono" placeholder="可选" />
          </div>
          <Button size="sm" class="h-8 gap-1.5" :disabled="loadingQuery" @click="runQuery">
            <Loader2 v-if="loadingQuery" class="h-3.5 w-3.5 animate-spin" />
            <Play v-else class="h-3.5 w-3.5" />
            查询
          </Button>
        </div>
        <div v-if="queryResult" class="space-y-1">
          <div class="text-[11px] text-muted-foreground">
            resultType: <span class="font-mono text-foreground">{{ queryResult.result_type }}</span>
          </div>
          <pre
            class="max-h-64 overflow-auto rounded-md border bg-muted/20 p-2 text-[11px] font-mono whitespace-pre-wrap"
            >{{ JSON.stringify(queryResult.result, null, 2) }}</pre
          >
        </div>
      </section>

      <section class="rounded-md border p-3 space-y-2">
        <div class="flex flex-wrap items-center gap-2">
          <div class="text-xs font-medium">Targets ({{ filteredTargets().length }}/{{ targets.length }})</div>
          <Input v-model="targetFilter" class="h-7 w-56" placeholder="过滤 job/instance/health" />
          <Button variant="outline" size="sm" class="h-7" :disabled="loadingTargets" @click="loadTargets"
            >刷新 Targets</Button
          >
        </div>
        <div class="overflow-auto max-h-[420px] rounded border">
          <table class="w-full text-left text-[11px]">
            <thead class="sticky top-0 bg-muted/60">
              <tr>
                <th class="px-2 py-1 font-medium">Health</th>
                <th class="px-2 py-1 font-medium">Job</th>
                <th class="px-2 py-1 font-medium">Instance</th>
                <th class="px-2 py-1 font-medium">Scrape URL</th>
                <th class="px-2 py-1 font-medium">Last Error</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(row, idx) in filteredTargets()" :key="idx" class="border-t">
                <td class="px-2 py-1">
                  <Badge :variant="row.health === 'up' ? 'default' : 'destructive'" class="h-5 px-1.5 text-[10px]">
                    {{ row.health || "-" }}
                  </Badge>
                </td>
                <td class="px-2 py-1 font-mono">{{ row.job }}</td>
                <td class="px-2 py-1 font-mono">{{ row.instance }}</td>
                <td class="px-2 py-1 font-mono max-w-[280px] truncate" :title="row.scrape_url">{{ row.scrape_url }}</td>
                <td class="px-2 py-1 text-destructive max-w-[240px] truncate" :title="row.last_error">
                  {{ row.last_error }}
                </td>
              </tr>
              <tr v-if="!filteredTargets().length">
                <td colspan="5" class="px-2 py-4 text-center text-muted-foreground">无 targets</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </div>
  </div>
</template>
