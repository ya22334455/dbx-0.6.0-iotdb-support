import type { ConnectionConfig, ConnectionGroup, SidebarLayout, SidebarOrderEntry, TreeNode } from "@/types/database";
import {
  CONNECTION_CATEGORY_ORDER,
  connectionCategoryId,
  connectionCategoryLabel,
  isSystemCategoryGroupId,
  systemCategoryGroupId,
  type ConnectionCategoryId,
} from "@/lib/connectionCategory";
import { uuid } from "@/lib/utils";

export function emptyLayout(): SidebarLayout {
  return { groups: [], order: [] };
}

export function reconcileLayout(connectionIds: string[], layout: SidebarLayout | null): SidebarLayout {
  if (!layout) {
    return {
      groups: [],
      order: connectionIds.map((id) => ({ type: "connection" as const, id })),
    };
  }

  const validIds = new Set(connectionIds);
  const seen = new Set<string>();

  const order: SidebarOrderEntry[] = [];
  for (const entry of layout.order) {
    if (entry.type === "group") {
      const filtered = entry.connectionIds.filter((id) => {
        if (!validIds.has(id) || seen.has(id)) return false;
        seen.add(id);
        return true;
      });
      order.push({ type: "group", id: entry.id, connectionIds: filtered });
    } else {
      if (validIds.has(entry.id) && !seen.has(entry.id)) {
        seen.add(entry.id);
        order.push(entry);
      }
    }
  }

  for (const id of connectionIds) {
    if (!seen.has(id)) {
      order.push({ type: "connection", id });
    }
  }

  const usedGroupIds = new Set(order.filter((e) => e.type === "group").map((e) => e.id));
  const groups = layout.groups.filter((g) => usedGroupIds.has(g.id));

  return { groups, order };
}

function makeConnectionNode(config: ConnectionConfig, pinned: boolean): TreeNode {
  return {
    id: config.id,
    label: config.name,
    type: "connection",
    connectionId: config.id,
    isExpanded: false,
    children: [],
    pinned,
  };
}

function orderPinnedFirst(nodes: TreeNode[]): TreeNode[] {
  const pinned: TreeNode[] = [];
  const unpinned: TreeNode[] = [];
  for (const node of nodes) {
    if (node.pinned) pinned.push(node);
    else unpinned.push(node);
  }
  return [...pinned, ...unpinned];
}

export function buildTreeNodesFromLayout(
  layout: SidebarLayout,
  connections: ConnectionConfig[],
  pinnedIds: Set<string>,
): TreeNode[] {
  const configMap = new Map(connections.map((c) => [c.id, c]));
  const groupMap = new Map(layout.groups.map((g) => [g.id, g]));

  const nodes: TreeNode[] = [];
  for (const entry of layout.order) {
    if (entry.type === "group") {
      const group = groupMap.get(entry.id);
      if (!group) continue;
      const children: TreeNode[] = [];
      for (const connId of entry.connectionIds) {
        const config = configMap.get(connId);
        if (config) {
          const child = makeConnectionNode(config, pinnedIds.has(connId));
          if (group.color) child.sidebarColor = group.color;
          children.push(child);
        }
      }
      // Hide empty system category folders; keep empty custom groups so users can drop into them.
      if (children.length === 0 && isSystemCategoryGroupId(group.id)) continue;
      nodes.push({
        id: group.id,
        label: group.name,
        type: "connection-group",
        ...(group.color ? { sidebarColor: group.color } : {}),
        isExpanded: !group.collapsed,
        children: orderPinnedFirst(children),
        // Carried for UI badges without polluting rename label.
        tableName: children.length > 0 ? String(children.length) : undefined,
      });
    } else {
      const config = configMap.get(entry.id);
      if (config) nodes.push(makeConnectionNode(config, pinnedIds.has(entry.id)));
    }
  }

  return orderPinnedFirst(nodes);
}

export function findConnectionLocation(
  layout: SidebarLayout,
  connectionId: string,
): { entryIndex: number; groupId?: string; innerIndex?: number } | null {
  for (let i = 0; i < layout.order.length; i++) {
    const entry = layout.order[i];
    if (entry.type === "connection" && entry.id === connectionId) {
      return { entryIndex: i };
    }
    if (entry.type === "group") {
      const innerIndex = entry.connectionIds.indexOf(connectionId);
      if (innerIndex >= 0) {
        return { entryIndex: i, groupId: entry.id, innerIndex };
      }
    }
  }
  return null;
}

function removeConnectionFromLayout(order: SidebarOrderEntry[], connectionId: string): SidebarOrderEntry[] {
  return order
    .map((entry) => {
      if (entry.type === "connection" && entry.id === connectionId) return null;
      if (entry.type === "group") {
        return { ...entry, connectionIds: entry.connectionIds.filter((id) => id !== connectionId) };
      }
      return entry;
    })
    .filter(Boolean) as SidebarOrderEntry[];
}

export function moveConnectionToGroup(
  layout: SidebarLayout,
  connectionId: string,
  targetGroupId: string | null,
): SidebarLayout {
  const order = removeConnectionFromLayout([...layout.order], connectionId);

  if (targetGroupId) {
    const groupEntry = order.find((e) => e.type === "group" && e.id === targetGroupId);
    if (groupEntry && groupEntry.type === "group") {
      groupEntry.connectionIds.push(connectionId);
    }
  } else {
    order.push({ type: "connection", id: connectionId });
  }

  return { ...layout, order };
}

export type DropPosition = "before" | "after" | "inside";

export function reorderEntry(
  layout: SidebarLayout,
  draggedId: string,
  targetId: string,
  position: DropPosition,
): SidebarLayout {
  if (draggedId === targetId) return layout;

  const isDraggedGroup = layout.order.some((e) => e.type === "group" && e.id === draggedId);
  const isTargetGroup = layout.order.some((e) => e.type === "group" && e.id === targetId);

  if (isDraggedGroup) {
    return reorderGroup(layout, draggedId, targetId, position);
  }

  if (position === "inside" && isTargetGroup) {
    return moveConnectionToGroup(layout, draggedId, targetId);
  }

  return reorderConnection(layout, draggedId, targetId, position);
}

function reorderGroup(
  layout: SidebarLayout,
  draggedId: string,
  targetId: string,
  position: DropPosition,
): SidebarLayout {
  const order = [...layout.order];
  const draggedIndex = order.findIndex((e) => e.type === "group" && e.id === draggedId);
  if (draggedIndex < 0) return layout;

  const [dragged] = order.splice(draggedIndex, 1);

  let targetIndex = order.findIndex(
    (e) => (e.type === "group" && e.id === targetId) || (e.type === "connection" && e.id === targetId),
  );
  if (targetIndex < 0) {
    order.push(dragged);
  } else {
    if (position === "after") targetIndex++;
    order.splice(targetIndex, 0, dragged);
  }

  return { ...layout, order };
}

function reorderConnection(
  layout: SidebarLayout,
  draggedId: string,
  targetId: string,
  position: DropPosition,
): SidebarLayout {
  const order = removeConnectionFromLayout([...layout.order], draggedId);

  const targetLoc = findConnectionLocation({ ...layout, order }, targetId);
  if (!targetLoc) {
    order.push({ type: "connection", id: draggedId });
    return { ...layout, order };
  }

  if (targetLoc.groupId) {
    const groupEntry = order[targetLoc.entryIndex];
    if (groupEntry.type === "group") {
      const insertAt = position === "after" ? targetLoc.innerIndex! + 1 : targetLoc.innerIndex!;
      groupEntry.connectionIds.splice(insertAt, 0, draggedId);
    }
  } else {
    const isTargetGroup = order[targetLoc.entryIndex]?.type === "group";
    if (isTargetGroup && position === "inside") {
      const entry = order[targetLoc.entryIndex];
      if (entry.type === "group") entry.connectionIds.push(draggedId);
    } else {
      const insertAt = position === "after" ? targetLoc.entryIndex + 1 : targetLoc.entryIndex;
      order.splice(insertAt, 0, { type: "connection", id: draggedId });
    }
  }

  return { ...layout, order };
}

export function createGroup(layout: SidebarLayout, name: string): { layout: SidebarLayout; groupId: string } {
  const groupId = uuid();
  const group: ConnectionGroup = { id: groupId, name, collapsed: false };
  return {
    groupId,
    layout: {
      groups: [...layout.groups, group],
      order: [...layout.order, { type: "group" as const, id: groupId, connectionIds: [] }],
    },
  };
}

export function renameGroup(layout: SidebarLayout, groupId: string, name: string): SidebarLayout {
  return {
    ...layout,
    groups: layout.groups.map((g) => (g.id === groupId ? { ...g, name } : g)),
  };
}

export function setGroupColor(layout: SidebarLayout, groupId: string, color: string): SidebarLayout {
  const normalized = color.trim() || undefined;
  return {
    ...layout,
    groups: layout.groups.map((g) => (g.id === groupId ? { ...g, color: normalized } : g)),
  };
}

export function deleteGroup(layout: SidebarLayout, groupId: string): SidebarLayout {
  const order: SidebarOrderEntry[] = [];
  for (const entry of layout.order) {
    if (entry.type === "group" && entry.id === groupId) {
      for (const connId of entry.connectionIds) {
        order.push({ type: "connection", id: connId });
      }
    } else {
      order.push(entry);
    }
  }
  return {
    groups: layout.groups.filter((g) => g.id !== groupId),
    order,
  };
}

export function toggleGroupCollapsed(layout: SidebarLayout, groupId: string): SidebarLayout {
  return {
    ...layout,
    groups: layout.groups.map((g) => (g.id === groupId ? { ...g, collapsed: !g.collapsed } : g)),
  };
}

export function removeConnectionFromSidebarLayout(layout: SidebarLayout, connectionId: string): SidebarLayout {
  return { ...layout, order: removeConnectionFromLayout(layout.order, connectionId) };
}

export function appendConnectionToLayout(
  layout: SidebarLayout,
  connectionId: string,
  groupId?: string | null,
): SidebarLayout {
  if (groupId && layout.groups.some((group) => group.id === groupId)) {
    return {
      ...layout,
      groups: layout.groups.map((group) => (group.id === groupId ? { ...group, collapsed: false } : group)),
      order: layout.order.map((entry) =>
        entry.type === "group" && entry.id === groupId
          ? { ...entry, connectionIds: [...entry.connectionIds, connectionId] }
          : entry,
      ),
    };
  }
  return { ...layout, order: [...layout.order, { type: "connection" as const, id: connectionId }] };
}

function listConnectionIdsInLayoutOrder(layout: SidebarLayout, connectionIds: string[]): string[] {
  const valid = new Set(connectionIds);
  const ordered: string[] = [];
  const seen = new Set<string>();
  for (const entry of layout.order) {
    if (entry.type === "connection") {
      if (valid.has(entry.id) && !seen.has(entry.id)) {
        seen.add(entry.id);
        ordered.push(entry.id);
      }
    } else {
      for (const id of entry.connectionIds) {
        if (valid.has(id) && !seen.has(id)) {
          seen.add(id);
          ordered.push(id);
        }
      }
    }
  }
  for (const id of connectionIds) {
    if (!seen.has(id)) ordered.push(id);
  }
  return ordered;
}

/**
 * Rebuild sidebar order into type categories:
 * Databases / Message Middleware / SSH·Files / Config Services.
 * Only non-empty categories are kept. User custom groups without members stay as empty shells
 * only when they are not system category groups.
 */
export function organizeLayoutByConnectionCategory(
  layout: SidebarLayout,
  connections: ConnectionConfig[],
  locale = "zh",
): SidebarLayout {
  const configMap = new Map(connections.map((config) => [config.id, config]));
  const connectionIds = connections.map((config) => config.id);
  const orderedIds = listConnectionIdsInLayoutOrder(layout, connectionIds);

  const buckets = new Map<ConnectionCategoryId, string[]>();
  for (const category of CONNECTION_CATEGORY_ORDER) buckets.set(category, []);
  for (const id of orderedIds) {
    const config = configMap.get(id);
    if (!config) continue;
    const category = connectionCategoryId(config.db_type);
    buckets.get(category)?.push(id);
  }

  const previousCollapsed = new Map(layout.groups.map((group) => [group.id, group.collapsed]));
  const groups: ConnectionGroup[] = [];
  const order: SidebarOrderEntry[] = [];

  for (const category of CONNECTION_CATEGORY_ORDER) {
    const ids = buckets.get(category) ?? [];
    if (ids.length === 0) continue;
    const groupId = systemCategoryGroupId(category);
    groups.push({
      id: groupId,
      name: connectionCategoryLabel(category, locale),
      collapsed: previousCollapsed.get(groupId) ?? false,
    });
    order.push({ type: "group", id: groupId, connectionIds: ids });
  }

  // Keep non-system custom groups (empty) so users do not lose named folders after reorganize.
  for (const group of layout.groups) {
    if (isSystemCategoryGroupId(group.id)) continue;
    if (groups.some((candidate) => candidate.id === group.id)) continue;
    groups.push({ ...group });
    order.push({ type: "group", id: group.id, connectionIds: [] });
  }

  return { groups, order };
}

/** Prefer placing a new connection into an existing system category group when present. */
export function preferredCategoryGroupId(layout: SidebarLayout, dbType: ConnectionConfig["db_type"]): string | null {
  const groupId = systemCategoryGroupId(connectionCategoryId(dbType));
  return layout.groups.some((group) => group.id === groupId) ? groupId : null;
}

/**
 * Ensure the system category group for this db type exists (create if missing),
 * returning the stable group id. Groups are inserted in category order.
 */
export function ensureCategoryGroup(
  layout: SidebarLayout,
  dbType: ConnectionConfig["db_type"],
  locale = "zh",
): { layout: SidebarLayout; groupId: string } {
  const category = connectionCategoryId(dbType);
  const groupId = systemCategoryGroupId(category);
  if (layout.groups.some((group) => group.id === groupId)) {
    return { layout, groupId };
  }

  const group: ConnectionGroup = {
    id: groupId,
    name: connectionCategoryLabel(category, locale),
    collapsed: false,
  };

  const groups = [...layout.groups, group];
  // Keep groups array roughly ordered by category for display helpers.
  groups.sort((a, b) => {
    const ai = CONNECTION_CATEGORY_ORDER.findIndex((id) => systemCategoryGroupId(id) === a.id);
    const bi = CONNECTION_CATEGORY_ORDER.findIndex((id) => systemCategoryGroupId(id) === b.id);
    if (ai < 0 && bi < 0) return 0;
    if (ai < 0) return 1;
    if (bi < 0) return -1;
    return ai - bi;
  });

  const order = [...layout.order];
  const categoryIndex = CONNECTION_CATEGORY_ORDER.indexOf(category);
  let insertAt = order.length;
  for (let i = 0; i < order.length; i++) {
    const entry = order[i];
    if (entry.type !== "group" || !isSystemCategoryGroupId(entry.id)) continue;
    const entryCategory = CONNECTION_CATEGORY_ORDER.find((id) => systemCategoryGroupId(id) === entry.id);
    if (entryCategory == null) continue;
    const entryIndex = CONNECTION_CATEGORY_ORDER.indexOf(entryCategory);
    if (entryIndex > categoryIndex) {
      insertAt = i;
      break;
    }
    insertAt = i + 1;
  }
  order.splice(insertAt, 0, { type: "group", id: groupId, connectionIds: [] });

  return { layout: { groups, order }, groupId };
}

/** Always place a connection into its type category group (creating the group when needed). */
export function appendConnectionToCategory(
  layout: SidebarLayout,
  connectionId: string,
  dbType: ConnectionConfig["db_type"],
  locale = "zh",
): SidebarLayout {
  const ensured = ensureCategoryGroup(layout, dbType, locale);
  return appendConnectionToLayout(ensured.layout, connectionId, ensured.groupId);
}

/** True when the sidebar is a flat list with no grouping yet — safe to auto-organize. */
export function isFlatUngroupedLayout(layout: SidebarLayout): boolean {
  if (layout.order.length === 0) return false;
  return layout.order.every((entry) => entry.type === "connection");
}

export type SidebarConnectionSortMode = "name" | "recent";

export function sortConnectionsInLayout(
  layout: SidebarLayout,
  connections: ConnectionConfig[],
  mode: SidebarConnectionSortMode,
  lastUsedMap: Record<string, number> = {},
): SidebarLayout {
  const nameMap = new Map(connections.map((item) => [item.id, item.name || item.id]));
  const compareIds = (leftId: string, rightId: string) => {
    if (mode === "recent") {
      const leftUsed = lastUsedMap[leftId] ?? 0;
      const rightUsed = lastUsedMap[rightId] ?? 0;
      if (leftUsed !== rightUsed) return rightUsed - leftUsed;
    }
    const leftName = nameMap.get(leftId) || leftId;
    const rightName = nameMap.get(rightId) || rightId;
    return leftName.localeCompare(rightName, undefined, { numeric: true, sensitivity: "base" });
  };

  const topLevelConnections = layout.order
    .filter((entry): entry is Extract<SidebarOrderEntry, { type: "connection" }> => entry.type === "connection")
    .slice()
    .sort((left, right) => compareIds(left.id, right.id));

  let topLevelIndex = 0;
  const order: SidebarOrderEntry[] = layout.order.map((entry) => {
    if (entry.type === "group") {
      return {
        ...entry,
        connectionIds: [...entry.connectionIds].sort(compareIds),
      };
    }
    const next = topLevelConnections[topLevelIndex];
    topLevelIndex += 1;
    return next ?? entry;
  });

  return { ...layout, order };
}
