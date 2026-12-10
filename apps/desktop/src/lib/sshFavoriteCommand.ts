/** SSH command favorites stored as plain strings, with optional structured encoding. */

export type SshFavoriteCommand = {
  /** Original storage token (for replace/remove). */
  raw: string;
  command: string;
  label: string;
  group: string;
};

type EncodedFavorite = {
  c: string;
  l?: string;
  g?: string;
};

const ENCODED_PREFIX = "@j:";

export function decodeSshFavoriteCommand(raw: string): SshFavoriteCommand {
  const text = String(raw ?? "").trim();
  if (!text) {
    return { raw: "", command: "", label: "", group: "" };
  }
  if (text.startsWith(ENCODED_PREFIX)) {
    try {
      const parsed = JSON.parse(text.slice(ENCODED_PREFIX.length)) as EncodedFavorite;
      const command = String(parsed?.c ?? "").trim();
      if (command) {
        const label = String(parsed?.l ?? "").trim();
        const group = String(parsed?.g ?? "").trim();
        return {
          raw: text,
          command,
          label: label || command,
          group,
        };
      }
    } catch {
      // Fall through to plain-string handling for corrupt payloads.
    }
  }
  return { raw: text, command: text, label: text, group: "" };
}

export function encodeSshFavoriteCommand(input: { command: string; label?: string; group?: string }): string {
  const command = String(input.command ?? "").trim();
  if (!command) return "";
  const label = String(input.label ?? "").trim();
  const group = String(input.group ?? "").trim();
  const needsEncoding = (!!label && label !== command) || !!group;
  if (!needsEncoding) return command;
  const payload: EncodedFavorite = { c: command };
  if (label && label !== command) payload.l = label;
  if (group) payload.g = group;
  return `${ENCODED_PREFIX}${JSON.stringify(payload)}`;
}

export function listSshFavoriteCommands(rawFavorites: string[] | undefined | null): SshFavoriteCommand[] {
  if (!Array.isArray(rawFavorites)) return [];
  return rawFavorites.map(decodeSshFavoriteCommand).filter((item) => !!item.command);
}

export type SshFavoriteGroup = {
  group: string;
  items: SshFavoriteCommand[];
};

/** Group favorites; empty group sorts first as "未分组". */
export function groupSshFavoriteCommands(favorites: SshFavoriteCommand[]): SshFavoriteGroup[] {
  const map = new Map<string, SshFavoriteCommand[]>();
  for (const item of favorites) {
    const key = item.group || "";
    const bucket = map.get(key);
    if (bucket) bucket.push(item);
    else map.set(key, [item]);
  }
  const groups = [...map.entries()].map(([group, items]) => ({ group, items }));
  groups.sort((a, b) => {
    if (!a.group && b.group) return -1;
    if (a.group && !b.group) return 1;
    return a.group.localeCompare(b.group, "zh-CN");
  });
  return groups;
}

export function exportSshFavoriteCommands(rawFavorites: string[] | undefined | null): string {
  const items = listSshFavoriteCommands(rawFavorites).map((item) => ({
    command: item.command,
    label: item.label !== item.command ? item.label : undefined,
    group: item.group || undefined,
  }));
  return `${JSON.stringify({ version: 1, favorites: items }, null, 2)}\n`;
}

export function importSshFavoriteCommands(
  existingRaw: string[] | undefined | null,
  payloadText: string,
): { next: string[]; added: number; skipped: number } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(payloadText);
  } catch {
    throw new Error("Invalid favorites JSON");
  }

  const list: unknown[] = Array.isArray(parsed)
    ? parsed
    : Array.isArray((parsed as { favorites?: unknown })?.favorites)
      ? (parsed as { favorites: unknown[] }).favorites
      : [];

  const existing = listSshFavoriteCommands(existingRaw);
  const existingCommands = new Set(existing.map((item) => item.command));
  const next = [...(Array.isArray(existingRaw) ? existingRaw : [])];
  let added = 0;
  let skipped = 0;

  for (const entry of list) {
    let command = "";
    let label = "";
    let group = "";
    if (typeof entry === "string") {
      command = entry.trim();
    } else if (entry && typeof entry === "object") {
      const obj = entry as {
        command?: unknown;
        c?: unknown;
        label?: unknown;
        l?: unknown;
        group?: unknown;
        g?: unknown;
      };
      command = String(obj.command ?? obj.c ?? "").trim();
      label = String(obj.label ?? obj.l ?? "").trim();
      group = String(obj.group ?? obj.g ?? "").trim();
    }
    if (!command) {
      skipped += 1;
      continue;
    }
    if (existingCommands.has(command)) {
      skipped += 1;
      continue;
    }
    const encoded = encodeSshFavoriteCommand({ command, label, group });
    if (!encoded) {
      skipped += 1;
      continue;
    }
    next.push(encoded);
    existingCommands.add(command);
    added += 1;
  }

  return { next, added, skipped };
}
