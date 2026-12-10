import type { TreeNode, TreeNodeType } from "@/types/database";

export const SIDEBAR_TREE_ROW_HEIGHT = 28;
export const SIDEBAR_TREE_SCROLL_BUFFER = 600;
export const SIDEBAR_TREE_PRERENDER_COUNT = 48;

export interface FlatTreeNode {
  node: TreeNode;
  depth: number;
  id: string;
  type: TreeNodeType;
}

function walk(children: TreeNode[], depth: number, result: FlatTreeNode[]) {
  for (const node of children) {
    result.push({ node, depth, id: node.id, type: node.type });
    if (node.isExpanded && node.children) {
      walk(node.children, depth + 1, result);
    }
  }
}

export function flattenTree(nodes: TreeNode[]): FlatTreeNode[] {
  const result: FlatTreeNode[] = [];
  walk(nodes, 0, result);
  return result;
}

export function shouldVirtualizeFlatTree(count: number): boolean {
  return count > 0;
}

export const SIDEBAR_STICKY_MAX_ANCESTORS = 3;

export type StickySidebarAncestorKind = "root" | "context" | "section";

export function stickySidebarAncestorKind(type: TreeNodeType): StickySidebarAncestorKind | null {
  switch (type) {
    case "connection-group":
    case "connection":
      return "root";
    case "database":
    case "schema":
    case "redis-db":
    case "mongo-db":
    case "ftp-workspace":
    case "s3-workspace":
    case "prometheus-workspace":
    case "etcd-workspace":
    case "iotdb-workspace":
    case "nacos-workspace":
    case "zookeeper-workspace":
    case "mqtt-workspace":
    case "nats-workspace":
      return "context";
    case "group-tables":
    case "group-views":
    case "group-procedures":
    case "group-functions":
    case "group-packages":
    case "group-partitions":
    case "group-columns":
    case "group-indexes":
    case "group-fkeys":
    case "group-triggers":
    case "object-browser":
    case "saved-sql-root":
    case "saved-sql-folder":
    case "pulsar-namespace":
    case "table":
    case "view":
    case "mongo-collection":
      return "section";
    default:
      return null;
  }
}

export function sidebarAncestorChain(
  nodes: FlatTreeNode[],
  index: number,
): Array<{ node: FlatTreeNode; index: number }> {
  if (index <= 0 || index >= nodes.length) return [];
  const chain: Array<{ node: FlatTreeNode; index: number }> = [];
  let neededDepth = nodes[index].depth - 1;
  for (let i = index - 1; i >= 0 && neededDepth >= 0; i--) {
    if (nodes[i].depth === neededDepth) {
      chain.unshift({ node: nodes[i], index: i });
      neededDepth -= 1;
    }
  }
  return chain;
}

export function stickySidebarAncestors(options: {
  nodes: FlatTreeNode[];
  scrollTop: number;
  rowHeight?: number;
  maxAncestors?: number;
}): FlatTreeNode[] {
  const rowHeight = options.rowHeight ?? SIDEBAR_TREE_ROW_HEIGHT;
  const maxAncestors = options.maxAncestors ?? SIDEBAR_STICKY_MAX_ANCESTORS;
  if (options.nodes.length === 0 || rowHeight <= 0 || options.scrollTop <= 0 || maxAncestors <= 0) {
    return [];
  }

  const firstVisible = Math.min(options.nodes.length - 1, Math.floor(options.scrollTop / rowHeight));
  const chain = sidebarAncestorChain(options.nodes, firstVisible);
  const candidates: Array<{ node: FlatTreeNode; index: number; kind: StickySidebarAncestorKind }> = [];

  const consider = (index: number, node: FlatTreeNode) => {
    const kind = stickySidebarAncestorKind(node.type);
    if (!kind) return;
    if (index * rowHeight >= options.scrollTop) return;
    candidates.push({ node, index, kind });
  };

  for (const item of chain) consider(item.index, item.node);
  consider(firstVisible, options.nodes[firstVisible]);

  const byIndex = new Map<number, (typeof candidates)[0]>();
  for (const candidate of candidates) {
    if (candidate.kind === "root" || candidate.kind === "context") {
      byIndex.set(candidate.index, candidate);
    }
  }
  const sections = candidates.filter((candidate) => candidate.kind === "section");
  if (sections.length) {
    const innermost = sections[sections.length - 1];
    byIndex.set(innermost.index, innermost);
  }

  const ordered = [...byIndex.values()].sort((left, right) => left.index - right.index);
  while (ordered.length > maxAncestors) {
    const rootIndex = ordered.findIndex((candidate) => candidate.kind === "root");
    if (rootIndex >= 0) ordered.splice(rootIndex, 1);
    else ordered.shift();
  }
  return ordered.map((candidate) => candidate.node);
}

export function shouldAutoScrollExpandedTreeNode(type: TreeNodeType): boolean {
  return type !== "connection" && type !== "connection-group";
}

export function scrollTopForExpandedTreeNode(options: {
  expandedIndex: number;
  insertedRowCount: number;
  currentScrollTop: number;
  viewportHeight: number;
  rowHeight?: number;
}): number {
  const rowHeight = options.rowHeight ?? SIDEBAR_TREE_ROW_HEIGHT;
  if (options.expandedIndex < 0 || options.insertedRowCount <= 0 || options.viewportHeight <= 0) {
    return options.currentScrollTop;
  }

  const visibleRowCapacity = Math.max(1, Math.floor(options.viewportHeight / rowHeight) - 1);
  const rowsToReveal = Math.min(options.insertedRowCount, visibleRowCapacity);
  const expandedContentBottom = (options.expandedIndex + 1 + rowsToReveal) * rowHeight;
  const viewportBottom = options.currentScrollTop + options.viewportHeight;

  if (expandedContentBottom <= viewportBottom) {
    return options.currentScrollTop;
  }

  return Math.max(0, expandedContentBottom - options.viewportHeight);
}

export function scrollTopForCollapsedTreeNode(options: {
  collapsedIndex: number;
  currentScrollTop: number;
  viewportHeight: number;
  contentRowCount: number;
  rowHeight?: number;
}): number {
  const rowHeight = options.rowHeight ?? SIDEBAR_TREE_ROW_HEIGHT;
  if (options.collapsedIndex < 0 || options.viewportHeight <= 0 || options.contentRowCount <= 0) {
    return options.currentScrollTop;
  }

  const maxScroll = Math.max(0, options.contentRowCount * rowHeight - options.viewportHeight);
  const scrollTop = Math.min(Math.max(0, options.currentScrollTop), maxScroll);
  const rowTop = options.collapsedIndex * rowHeight;
  const rowBottom = rowTop + rowHeight;
  if (rowTop >= scrollTop && rowBottom <= scrollTop + options.viewportHeight) {
    return scrollTop;
  }
  return Math.min(Math.max(0, rowTop), maxScroll);
}
