import { stripAnsi } from "./sshTerminalSearch";

const USER_HOST_COLON_RE = /([\w.-]+)@[\w.-]+:((?:\/[^\s$#%>]*)|(?:~(?:\/[^\s$#%>]*)?))\s*[$#%>]\s*$/;
const BRACKET_PROMPT_RE = /\[([\w.-]+)@[\w.-]+\s+((?:\/[^\s\]$#%>]*)|(?:~(?:\/[^\s\]$#%>]*)?))\]\s*[$#%>]\s*$/;
const STANDALONE_ABS_PATH_RE = /^(\/[^\r\n\t\0]+)$/;

function expandTildePath(path: string, user?: string): string {
  if (path === "~" || path.startsWith("~/")) {
    const suffix = path === "~" ? "" : path.slice(1);
    if (user === "root") return `/root${suffix}`;
    if (user && /^[\w.-]+$/.test(user)) return `/home/${user}${suffix}`;
    return "/";
  }
  return path;
}

/**
 * Best-effort extraction of the active shell's current working directory from
 * recent terminal buffer lines (fallback when the remote shell does not emit OSC 7).
 */
export function extractTerminalCwd(buffer: string, fallbackUser?: string): string | null {
  if (!buffer) return null;
  const plain = stripAnsi(buffer);
  const lines = plain
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  const recent = lines.slice(-12).reverse();

  for (const line of recent) {
    const colonMatch = line.match(USER_HOST_COLON_RE);
    if (colonMatch) {
      return expandTildePath(colonMatch[2]!, colonMatch[1] || fallbackUser);
    }
    const bracketMatch = line.match(BRACKET_PROMPT_RE);
    if (bracketMatch) {
      return expandTildePath(bracketMatch[2]!, bracketMatch[1] || fallbackUser);
    }
  }

  for (const line of recent) {
    if (line.length > 260 || /\s/.test(line)) continue;
    const absMatch = line.match(STANDALONE_ABS_PATH_RE);
    if (absMatch) return absMatch[1]!;
  }

  return null;
}

export function formatHostUptime(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return "-";
  const total = Math.floor(seconds);
  const days = Math.floor(total / 86400);
  const hours = Math.floor((total % 86400) / 3600);
  const mins = Math.floor((total % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${mins}m`;
}
