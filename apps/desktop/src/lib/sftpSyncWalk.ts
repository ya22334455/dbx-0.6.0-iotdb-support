import type { SftpEntry } from "@/lib/tauri";
import { parseSftpMtime, relativeRemotePath, type SftpSyncNode } from "@/lib/sftpSyncPlan";

const MAX_SYNC_NODES = 8000;
const MAX_SYNC_DEPTH = 16;

export async function collectRemoteSyncNodes(
  root: string,
  listEntries: (path: string) => Promise<SftpEntry[]>,
): Promise<SftpSyncNode[]> {
  const nodes: SftpSyncNode[] = [];
  const pending: { path: string; depth: number }[] = [{ path: root, depth: 0 }];
  while (pending.length) {
    const current = pending.shift();
    if (!current) break;
    const entries = await listEntries(current.path);
    for (const entry of entries) {
      if (!entry.name || entry.name === "." || entry.name === "..") continue;
      const fullPath = entry.path.startsWith("/") ? entry.path : `${current.path.replace(/\/$/, "")}/${entry.name}`;
      const relativePath = relativeRemotePath(root, fullPath);
      if (!relativePath) continue;
      const kind = entry.kind === "directory" ? "directory" : "file";
      nodes.push({
        relativePath,
        kind,
        size: kind === "file" ? entry.size ?? null : null,
        mtimeMs: parseSftpMtime(entry.modified),
      });
      if (nodes.length >= MAX_SYNC_NODES) return nodes;
      if (kind === "directory" && current.depth < MAX_SYNC_DEPTH) {
        pending.push({ path: fullPath, depth: current.depth + 1 });
      }
    }
  }
  return nodes;
}

export async function collectLocalSyncNodes(root: string): Promise<SftpSyncNode[]> {
  const { readDir, stat } = await import("@tauri-apps/plugin-fs");
  const nodes: SftpSyncNode[] = [];
  const pending: { path: string; relativePath: string; depth: number }[] = [
    { path: root, relativePath: "", depth: 0 },
  ];
  while (pending.length) {
    const current = pending.shift();
    if (!current) break;
    const entries = await readDir(current.path);
    for (const entry of entries) {
      if (!entry.name || entry.name === "." || entry.name === "..") continue;
      const relativePath = current.relativePath ? `${current.relativePath}/${entry.name}` : entry.name;
      const childPath = joinLocal(current.path, entry.name);
      const isDirectory = !!entry.isDirectory;
      let size: number | null = null;
      let mtimeMs: number | null = null;
      try {
        const info = await stat(childPath);
        size = Number(info.size ?? 0);
        const mtime = info.mtime;
        mtimeMs = mtime instanceof Date ? mtime.getTime() : typeof mtime === "number" ? mtime : null;
      } catch {
        // Some hosts omit stat; keep the entry with name-only metadata.
      }
      nodes.push({
        relativePath,
        kind: isDirectory ? "directory" : "file",
        size: isDirectory ? null : size,
        mtimeMs,
      });
      if (nodes.length >= MAX_SYNC_NODES) return nodes;
      if (isDirectory && current.depth < MAX_SYNC_DEPTH) {
        pending.push({ path: childPath, relativePath, depth: current.depth + 1 });
      }
    }
  }
  return nodes;
}

function joinLocal(base: string, name: string) {
  const separator = base.includes("\\") ? "\\" : "/";
  return `${base.replace(/[\\/]+$/, "")}${separator}${name}`;
}
