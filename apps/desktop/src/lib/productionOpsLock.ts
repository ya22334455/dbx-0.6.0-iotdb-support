import type { ConnectionConfig } from "@/types/database";
import { classifyConnectionEnvironment } from "@/lib/aiSqlExecutionPolicy";
import { connectionEnvironmentLabel, describeConnectionRisk } from "@/lib/opsDanger";

const UNLOCK_STORAGE_KEY = "dbx-production-ops-unlocks";

export type OpsWriteGateResult = {
  allowed: boolean;
  protectionEnabled: boolean;
  blocked: Array<{
    connectionId: string;
    name: string;
    environment: ReturnType<typeof classifyConnectionEnvironment>;
    label: string;
  }>;
};

const memoryUnlockMap: Record<string, number> = {};

function storage(): Storage | null {
  try {
    if (typeof sessionStorage === "undefined") return null;
    return sessionStorage;
  } catch {
    return null;
  }
}

function readUnlockMap(): Record<string, number> {
  const store = storage();
  if (!store) return { ...memoryUnlockMap };
  try {
    const raw = store.getItem(UNLOCK_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, number>;
    if (!parsed || typeof parsed !== "object") return {};
    return parsed;
  } catch {
    return {};
  }
}

function writeUnlockMap(map: Record<string, number>) {
  const store = storage();
  if (!store) {
    for (const key of Object.keys(memoryUnlockMap)) delete memoryUnlockMap[key];
    Object.assign(memoryUnlockMap, map);
    return;
  }
  store.setItem(UNLOCK_STORAGE_KEY, JSON.stringify(map));
}

export function isConnectionOpsWriteUnlocked(connectionId: string): boolean {
  if (!connectionId) return false;
  return !!readUnlockMap()[connectionId];
}

export function unlockConnectionOpsWrite(connectionId: string, at = Date.now()) {
  if (!connectionId) return;
  const map = readUnlockMap();
  map[connectionId] = at;
  writeUnlockMap(map);
}

export function unlockConnectionsOpsWrite(connectionIds: string[], at = Date.now()) {
  const map = readUnlockMap();
  for (const connectionId of connectionIds) {
    if (!connectionId) continue;
    map[connectionId] = at;
  }
  writeUnlockMap(map);
}

export function clearOpsWriteUnlocks() {
  const store = storage();
  if (!store) {
    for (const key of Object.keys(memoryUnlockMap)) delete memoryUnlockMap[key];
    return;
  }
  store.removeItem(UNLOCK_STORAGE_KEY);
}

export function evaluateOpsWriteGate(
  connections: Array<ConnectionConfig | null | undefined>,
  protectionEnabled: boolean,
): OpsWriteGateResult {
  if (!protectionEnabled) {
    return { allowed: true, protectionEnabled: false, blocked: [] };
  }

  const blockedMap = new Map<string, OpsWriteGateResult["blocked"][number]>();
  for (const connection of connections) {
    if (!connection?.id) continue;
    const risk = describeConnectionRisk(connection);
    if (!risk.isProductionLike) continue;
    if (isConnectionOpsWriteUnlocked(connection.id)) continue;
    blockedMap.set(connection.id, {
      connectionId: connection.id,
      name: connection.name || connection.id,
      environment: risk.environment,
      label: risk.label,
    });
  }

  const blocked = [...blockedMap.values()];
  return {
    allowed: blocked.length === 0,
    protectionEnabled: true,
    blocked,
  };
}

export function formatOpsWriteGateMessage(gate: OpsWriteGateResult): string {
  if (gate.allowed) return "";
  const names = gate.blocked.map((item) => `${item.name}(${item.label})`).join("、");
  return `生产写保护已开启：${names} 尚未解锁本会话写操作`;
}

export function connectionOpsWriteStatus(
  connection: ConnectionConfig | null | undefined,
  protectionEnabled: boolean,
): string {
  if (!connection) return "未选择连接";
  if (!protectionEnabled) return "生产写保护已关闭";
  const risk = describeConnectionRisk(connection);
  if (!risk.isProductionLike) return risk.label;
  if (isConnectionOpsWriteUnlocked(connection.id)) return `${risk.label} · 本会话已解锁`;
  return `${risk.label} · 写操作已锁定`;
}

export function environmentLabelForConnection(connection?: ConnectionConfig | null) {
  return connectionEnvironmentLabel(classifyConnectionEnvironment(connection || undefined));
}
