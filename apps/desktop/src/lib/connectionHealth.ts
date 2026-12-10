const CONNECTION_ERROR_PATTERNS = [
  "connection",
  "broken pipe",
  "reset by peer",
  "timed out",
  "closed",
  "eof",
  "i/o error",
];

export type ConnectionTestInfo = {
  /** Full backend message, unchanged. */
  message: string;
  /** Parsed server/runtime version when the backend includes one. */
  version?: string;
  /** Extra reachability detail such as Kafka broker count. */
  detail?: string;
};

export function staleConnectionMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

export function shouldMarkDisconnected(error: unknown): boolean {
  const message = staleConnectionMessage(error).toLowerCase();
  return CONNECTION_ERROR_PATTERNS.some((pattern) => message.includes(pattern)) || hasConnectionOsError(message);
}

function hasConnectionOsError(message: string): boolean {
  const osErrorCodes = new Set(["10053", "10054", "10057", "10058", "10060", "10061"]);
  const match = message.match(/os error\s+(\d+)/);
  return !!match && osErrorCodes.has(match[1]);
}

/**
 * Parse real backend `testConnection` messages.
 * Supports:
 * - `Connection successful · version 8.0.36`
 * - `Connection successful · version unavailable (…)`
 * - `Connection successful · brokers 3`
 * Does not invent fields when the backend did not provide them.
 */
export function parseConnectionTestMessage(message: string | null | undefined): ConnectionTestInfo {
  const text = String(message ?? "").trim();
  if (!text) return { message: "" };

  const versionUnavailable = text.match(/version unavailable\s*\((.+)\)\s*$/i);
  if (versionUnavailable) {
    return {
      message: text,
      version: `unavailable (${versionUnavailable[1].trim()})`,
    };
  }

  const versionMatch = text.match(/(?:^|[·•|])\s*version\s+(.+?)\s*$/i);
  if (versionMatch) {
    return {
      message: text,
      version: versionMatch[1].trim(),
    };
  }

  const brokersMatch = text.match(/(?:^|[·•|])\s*brokers\s+(\d+)\s*$/i);
  if (brokersMatch) {
    return {
      message: text,
      detail: `brokers ${brokersMatch[1]}`,
      version: `brokers ${brokersMatch[1]}`,
    };
  }

  // Agent/legacy suffixes such as "Connection successful (via legacy driver)"
  const viaMatch = text.match(/\(via\s+(.+?)\)\s*$/i);
  if (viaMatch && /^connection successful/i.test(text)) {
    return {
      message: text,
      detail: viaMatch[1].trim(),
    };
  }

  return { message: text };
}

/** Prefer version, then detail, for compact health-table cells. */
export function connectionTestVersionLabel(info: ConnectionTestInfo): string {
  return info.version || info.detail || "";
}
