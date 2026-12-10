import { parseSftpMtime } from "@/lib/sftpSyncPlan";
import type { SftpEntry } from "@/lib/tauri";

export type SftpSortBy = "name" | "size" | "modified";
export type SftpSortDir = "asc" | "desc";

function shellSingleQuote(value: string): string {
  return `'${value.replace(/'/g, `'\\''`)}'`;
}

export function sortSftpEntries(entries: SftpEntry[], sortBy: SftpSortBy, sortDir: SftpSortDir): SftpEntry[] {
  const factor = sortDir === "desc" ? -1 : 1;
  return [...entries].sort((a, b) => {
    if (a.kind !== b.kind) {
      if (a.kind === "directory") return -1;
      if (b.kind === "directory") return 1;
    }
    if (sortBy === "size") {
      const diff = (a.size ?? 0) - (b.size ?? 0);
      if (diff !== 0) return diff * factor;
    } else if (sortBy === "modified") {
      const diff = (parseSftpMtime(a.modified) ?? 0) - (parseSftpMtime(b.modified) ?? 0);
      if (diff !== 0) return diff * factor;
    }
    return a.name.localeCompare(b.name) * factor;
  });
}

export function isExtractableArchive(filename: string): boolean {
  const lower = filename.trim().toLowerCase();
  return (
    lower.endsWith(".tar.gz") ||
    lower.endsWith(".tgz") ||
    lower.endsWith(".tar.bz2") ||
    lower.endsWith(".tbz2") ||
    lower.endsWith(".tar.xz") ||
    lower.endsWith(".txz") ||
    lower.endsWith(".tar") ||
    lower.endsWith(".zip") ||
    lower.endsWith(".gz")
  );
}

export function buildCompressCommand(baseDir: string, entryNames: string[], archiveName: string): string | null {
  const cleanDir = baseDir.trim() || "/";
  const cleanNames = entryNames.map((name) => name.trim()).filter(Boolean);
  if (!cleanNames.length) return null;
  let finalArchive = archiveName.trim();
  if (!finalArchive) return null;
  if (!finalArchive.toLowerCase().endsWith(".tar.gz") && !finalArchive.toLowerCase().endsWith(".tgz")) {
    finalArchive = `${finalArchive}.tar.gz`;
  }
  const args = cleanNames.map(shellSingleQuote).join(" ");
  return `cd ${shellSingleQuote(cleanDir)} && tar -czf ${shellSingleQuote(finalArchive)} -- ${args}`;
}

export function buildExtractCommand(baseDir: string, filename: string): string | null {
  const cleanDir = baseDir.trim() || "/";
  const cleanName = filename.trim();
  if (!cleanName || !isExtractableArchive(cleanName)) return null;
  const lower = cleanName.toLowerCase();
  const quoted = shellSingleQuote(cleanName);
  let extractCmd = "";
  if (lower.endsWith(".tar.gz") || lower.endsWith(".tgz")) {
    extractCmd = `tar -xzf ${quoted}`;
  } else if (lower.endsWith(".tar.bz2") || lower.endsWith(".tbz2")) {
    extractCmd = `tar -xjf ${quoted}`;
  } else if (lower.endsWith(".tar.xz") || lower.endsWith(".txz")) {
    extractCmd = `tar -xJf ${quoted}`;
  } else if (lower.endsWith(".tar")) {
    extractCmd = `tar -xf ${quoted}`;
  } else if (lower.endsWith(".zip")) {
    extractCmd = `unzip -o ${quoted}`;
  } else if (lower.endsWith(".gz")) {
    extractCmd = `gunzip -k ${quoted}`;
  }
  if (!extractCmd) return null;
  return `cd ${shellSingleQuote(cleanDir)} && ${extractCmd}`;
}
