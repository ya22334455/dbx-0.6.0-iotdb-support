import { computed, ref } from "vue";
import { buildOpsDangerDetails } from "@/lib/opsDanger";
import {
  connectionOpsWriteStatus,
  evaluateOpsWriteGate,
  formatOpsWriteGateMessage,
  unlockConnectionsOpsWrite,
  type OpsWriteGateResult,
} from "@/lib/productionOpsLock";
import { useConnectionStore } from "@/stores/connectionStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useToast } from "@/composables/useToast";

export type EnsureOpsWriteAllowedOptions = {
  actionLabel?: string;
  onUnlocked?: () => void;
  extraDetails?: Array<string | null | undefined>;
};

/**
 * 生产/未知环境运维写保护门闩。
 * 在真正执行写操作前调用 ensureOpsWriteAllowed；
 * 若被拦则弹出解锁对话框，解锁仅当前会话有效。
 */
export function useProductionOpsWriteGate() {
  const connectionStore = useConnectionStore();
  const settingsStore = useSettingsStore();
  const { toast } = useToast();

  const unlockOpen = ref(false);
  const unlockDetails = ref("");
  const unlockConnectionIds = ref<string[]>([]);
  const lastGateMessage = ref("");
  let pendingAfterUnlock: (() => void) | null = null;

  const productionProtectionEnabled = computed(() => settingsStore.editorSettings.protectProductionOpsWrites !== false);

  function resolveConnections(connectionIds: string | Array<string | null | undefined>) {
    const ids = (Array.isArray(connectionIds) ? connectionIds : [connectionIds]).filter(
      (id): id is string => typeof id === "string" && id.length > 0,
    );
    return {
      ids,
      connections: ids.map((id) => connectionStore.getConfig(id)),
    };
  }

  function evaluateGate(connectionIds: string | Array<string | null | undefined>): OpsWriteGateResult {
    const { connections } = resolveConnections(connectionIds);
    return evaluateOpsWriteGate(connections, productionProtectionEnabled.value);
  }

  function writeStatus(connectionId: string | null | undefined): string {
    if (!connectionId) return connectionOpsWriteStatus(null, productionProtectionEnabled.value);
    return connectionOpsWriteStatus(connectionStore.getConfig(connectionId), productionProtectionEnabled.value);
  }

  function openUnlockDialog(gate: OpsWriteGateResult, options?: EnsureOpsWriteAllowedOptions) {
    unlockConnectionIds.value = gate.blocked.map((item) => item.connectionId);
    const actionLabel = options?.actionLabel?.trim() || "运维写操作";
    unlockDetails.value = buildOpsDangerDetails([
      `以下连接被判定为生产或环境未知，${actionLabel}默认锁定：`,
      ...gate.blocked.map((item) => `- ${item.name} (${item.label})`),
      "解锁仅对当前会话有效。",
      "解锁后仍需确认原有危险操作。",
      ...(options?.extraDetails || []),
    ]);
    pendingAfterUnlock = options?.onUnlocked ?? null;
    unlockOpen.value = true;
  }

  /**
   * @returns true 表示可继续写；false 表示已弹出解锁对话框，调用方应中止本次写。
   * onUnlocked 在用户确认解锁后回调；回调内再次调用 ensureOpsWriteAllowed 会放行，不会死循环。
   */
  function ensureOpsWriteAllowed(
    connectionIds: string | Array<string | null | undefined>,
    options?: EnsureOpsWriteAllowedOptions,
  ): boolean {
    const gate = evaluateGate(connectionIds);
    if (gate.allowed) {
      lastGateMessage.value = "";
      return true;
    }
    lastGateMessage.value = formatOpsWriteGateMessage(gate);
    openUnlockDialog(gate, options);
    return false;
  }

  function confirmProductionUnlock() {
    unlockConnectionsOpsWrite(unlockConnectionIds.value);
    unlockOpen.value = false;
    toast("已解锁本会话生产写操作", 2500);
    const next = pendingAfterUnlock;
    pendingAfterUnlock = null;
    next?.();
  }

  return {
    unlockOpen,
    unlockDetails,
    unlockConnectionIds,
    lastGateMessage,
    productionProtectionEnabled,
    evaluateGate,
    writeStatus,
    ensureOpsWriteAllowed,
    confirmProductionUnlock,
    formatOpsWriteGateMessage,
  };
}
