import type { ConnectionConfig, TransportLayerConfig } from "@/types/database";

export type SshCliTarget = {
  user: string;
  host: string;
  port: number;
  keyPath: string;
  jumpSpecs: string[];
};

type SshCliConfig = Pick<ConnectionConfig, "db_type" | "host" | "port" | "username" | "url_params" | "transport_layers">;

function enabledSshLayers(layers: TransportLayerConfig[] | undefined) {
  return (layers ?? []).filter(
    (layer): layer is Extract<TransportLayerConfig, { type: "ssh" }> => layer.type === "ssh" && layer.enabled !== false,
  );
}

function keyPathFromUrlParams(urlParams?: string | null): string {
  const raw = (urlParams || "").trim().replace(/^\?/, "");
  if (!raw) return "";
  for (const pair of raw.split("&")) {
    const eq = pair.indexOf("=");
    if (eq <= 0) continue;
    const key = pair.slice(0, eq).trim().toLowerCase();
    if (key === "key_path" || key === "keypath") {
      try {
        return decodeURIComponent(pair.slice(eq + 1)).trim();
      } catch {
        return pair.slice(eq + 1).trim();
      }
    }
  }
  return "";
}

function formatJumpSpec(layer: Extract<TransportLayerConfig, { type: "ssh" }>): string {
  const host = layer.host?.trim() ?? "";
  if (!host) return "";
  const user = layer.user?.trim() ?? "";
  const port = Number(layer.port) > 0 ? Number(layer.port) : 22;
  const userHost = user ? `${user}@${host}` : host;
  return port !== 22 ? `${userHost}:${port}` : userHost;
}

function shellArg(value: string) {
  if (!value) return value;
  if (/^[A-Za-z0-9_./:@%+=,~-]+$/.test(value)) return value;
  return `'${value.replace(/'/g, `'\\''`)}'`;
}

export function resolveSshCliTarget(config: SshCliConfig | null | undefined): SshCliTarget | null {
  if (!config) return null;
  const sshLayers = enabledSshLayers(config.transport_layers);
  if (config.db_type === "ssh") {
    const host = config.host?.trim() ?? "";
    if (!host) return null;
    return {
      user: config.username?.trim() ?? "",
      host,
      port: Number(config.port) > 0 ? Number(config.port) : 22,
      keyPath: keyPathFromUrlParams(config.url_params),
      jumpSpecs: sshLayers.map(formatJumpSpec).filter(Boolean),
    };
  }
  const targetLayer = sshLayers[sshLayers.length - 1];
  const host = targetLayer?.host?.trim() ?? "";
  if (!targetLayer || !host) return null;
  return {
    user: targetLayer.user?.trim() ?? "",
    host,
    port: Number(targetLayer.port) > 0 ? Number(targetLayer.port) : 22,
    keyPath: targetLayer.key_path?.trim() ?? "",
    jumpSpecs: sshLayers.slice(0, -1).map(formatJumpSpec).filter(Boolean),
  };
}

export function formatSshCliCommand(config: SshCliConfig | null | undefined): string {
  const target = resolveSshCliTarget(config);
  if (!target) return "";
  const parts = ["ssh"];
  if (target.jumpSpecs.length) parts.push("-J", shellArg(target.jumpSpecs.join(",")));
  if (target.keyPath) parts.push("-i", shellArg(target.keyPath));
  if (target.port && target.port !== 22) parts.push("-p", String(target.port));
  const destination = target.user ? `${target.user}@${target.host}` : target.host;
  parts.push(shellArg(destination));
  return parts.join(" ");
}
