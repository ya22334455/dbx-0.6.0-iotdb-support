export type SftpSyncKind = "file" | "directory";
export type SftpSyncDirection = "upload" | "download" | "both";
export type SftpSyncPolicy = "newer" | "missing";

export type SftpSyncNode = {
  relativePath: string;
  kind: SftpSyncKind;
  size?: number | null;
  mtimeMs?: number | null;
};

export type SftpSyncAction =
  | { type: "mkdir-remote"; relativePath: string }
  | { type: "mkdir-local"; relativePath: string }
  | { type: "upload"; relativePath: string }
  | { type: "download"; relativePath: string };

const MTIME_EQUAL_MS = 2000;

export function parseSftpMtime(modified?: string | null): number | null {
  if (!modified?.trim()) return null;
  const numeric = Number(modified);
  if (Number.isFinite(numeric) && numeric > 0) {
    return numeric < 1e12 ? numeric * 1000 : numeric;
  }
  const parsed = Date.parse(modified);
  return Number.isFinite(parsed) ? parsed : null;
}

export function relativeRemotePath(root: string, path: string): string {
  const normalizedRoot = normalizeRemote(root);
  const normalizedPath = normalizeRemote(path);
  if (normalizedPath === normalizedRoot) return "";
  if (normalizedRoot === "/") return normalizedPath.slice(1);
  if (normalizedPath.startsWith(`${normalizedRoot}/`)) return normalizedPath.slice(normalizedRoot.length + 1);
  return normalizedPath.replace(/^\//, "");
}

export function joinRemotePath(root: string, relativePath: string): string {
  const normalizedRoot = normalizeRemote(root);
  const relative = relativePath.replace(/\\/g, "/").replace(/^\/+/, "");
  if (!relative) return normalizedRoot;
  return normalizedRoot === "/" ? `/${relative}` : `${normalizedRoot}/${relative}`;
}

export function joinLocalSyncPath(root: string, relativePath: string): string {
  const separator = root.includes("\\") ? "\\" : "/";
  const base = root.replace(/[\\/]+$/, "");
  const relative = relativePath.replace(/\\/g, "/").replace(/^\/+/, "");
  if (!relative) return base || root;
  return `${base}${separator}${relative.split("/").join(separator)}`;
}

export function buildSftpSyncPlan(
  local: SftpSyncNode[],
  remote: SftpSyncNode[],
  direction: SftpSyncDirection,
  policy: SftpSyncPolicy,
): SftpSyncAction[] {
  const localMap = indexNodes(local);
  const remoteMap = indexNodes(remote);
  const actions: SftpSyncAction[] = [];
  const seen = new Set<string>();

  const consider = (relativePath: string) => {
    if (!relativePath || seen.has(relativePath)) return;
    seen.add(relativePath);
    const left = localMap.get(relativePath);
    const right = remoteMap.get(relativePath);
    actions.push(...actionsForPair(relativePath, left, right, direction, policy));
  };

  for (const node of [...local, ...remote]) consider(node.relativePath);

  return sortSyncActions(actions);
}

function actionsForPair(
  relativePath: string,
  local: SftpSyncNode | undefined,
  remote: SftpSyncNode | undefined,
  direction: SftpSyncDirection,
  policy: SftpSyncPolicy,
): SftpSyncAction[] {
  if (local && remote && local.kind !== remote.kind) return [];

  if (local?.kind === "directory" || remote?.kind === "directory") {
    const actions: SftpSyncAction[] = [];
    if ((direction === "upload" || direction === "both") && local && !remote) {
      actions.push({ type: "mkdir-remote", relativePath });
    }
    if ((direction === "download" || direction === "both") && remote && !local) {
      actions.push({ type: "mkdir-local", relativePath });
    }
    return actions;
  }

  if (direction === "upload" || direction === "both") {
    if (shouldCopy(local, remote, policy, "local")) return [{ type: "upload", relativePath }];
  }
  if (direction === "download" || direction === "both") {
    if (shouldCopy(remote, local, policy, "remote")) return [{ type: "download", relativePath }];
  }
  return [];
}

function shouldCopy(
  source: SftpSyncNode | undefined,
  destination: SftpSyncNode | undefined,
  policy: SftpSyncPolicy,
  side: "local" | "remote",
): boolean {
  if (!source || source.kind !== "file") return false;
  if (!destination) return true;
  if (destination.kind !== "file") return false;
  if (policy === "missing") return false;
  const sourceTime = source.mtimeMs ?? null;
  const destTime = destination.mtimeMs ?? null;
  if (sourceTime != null && destTime != null) {
    return sourceTime - destTime > MTIME_EQUAL_MS;
  }
  if (source.size != null && destination.size != null && source.size === destination.size) return false;
  return side === "local";
}

function indexNodes(nodes: SftpSyncNode[]) {
  const map = new Map<string, SftpSyncNode>();
  for (const node of nodes) {
    if (!node.relativePath) continue;
    map.set(node.relativePath, node);
  }
  return map;
}

function sortSyncActions(actions: SftpSyncAction[]) {
  return [...actions].sort((a, b) => {
    const aMkdir = a.type.startsWith("mkdir") ? 0 : 1;
    const bMkdir = b.type.startsWith("mkdir") ? 0 : 1;
    if (aMkdir !== bMkdir) return aMkdir - bMkdir;
    if (aMkdir === 0) {
      const depthDelta = a.relativePath.split("/").length - b.relativePath.split("/").length;
      if (depthDelta !== 0) return depthDelta;
    }
    const pathDelta = a.relativePath.localeCompare(b.relativePath);
    if (pathDelta !== 0) return pathDelta;
    return a.type.localeCompare(b.type);
  });
}

function normalizeRemote(path: string) {
  const parts: string[] = [];
  for (const part of path.replace(/\\/g, "/").split("/")) {
    if (!part || part === ".") continue;
    if (part === "..") parts.pop();
    else parts.push(part);
  }
  return parts.length ? `/${parts.join("/")}` : "/";
}
