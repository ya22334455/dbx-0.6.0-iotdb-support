import type { TreeNode, TreeNodeType } from "@/types/database";
import {
  createSidebarLabelMatcher,
  type SidebarLabelMatcher,
  type SidebarSearchMatch,
} from "@/lib/sidebarSearch";

const preserveMatchedSubtreeTypes = new Set(["database", "schema", "table", "view"]);

function matchNode(node: TreeNode, matchLabel: SidebarLabelMatcher): SidebarSearchMatch | null {
  const labelMatch = matchLabel(node.label.toLowerCase());
  const comment = node.comment?.trim().toLowerCase() ?? "";
  const commentMatch = comment ? matchLabel(comment) : null;
  if (labelMatch && commentMatch) {
    return labelMatch.score >= commentMatch.score
      ? labelMatch
      : { ...commentMatch, score: Math.max(1, commentMatch.score - 5) };
  }
  if (labelMatch) return labelMatch;
  if (!commentMatch) return null;
  return { ...commentMatch, score: Math.max(1, commentMatch.score - 5) };
}

export function filterSidebarTree(
  nodes: TreeNode[],
  query: string,
  collapsedIds: ReadonlySet<string>,
  searchableNodeTypes?: ReadonlySet<TreeNodeType>,
): TreeNode[] {
  return filterSidebarTreeWithMatcher(nodes, createSidebarLabelMatcher(query), collapsedIds, searchableNodeTypes);
}

function filterSidebarTreeWithMatcher(
  nodes: TreeNode[],
  matchLabel: SidebarLabelMatcher,
  collapsedIds: ReadonlySet<string>,
  searchableNodeTypes?: ReadonlySet<TreeNodeType>,
): TreeNode[] {
  const filteredNodes: { node: TreeNode; score: number }[] = [];

  for (const node of nodes) {
    if (node.type === "object-browser" && node.hiddenChildren) {
      const matches = node.hiddenChildren
        .map((child) => ({ node: child, score: matchNode(child, matchLabel)?.score ?? 0 }))
        .filter((match) => match.score > 0);
      filteredNodes.push(...matches);
      continue;
    }

    const canSelfMatch = !searchableNodeTypes || searchableNodeTypes.has(node.type);
    const selfMatch = canSelfMatch ? matchNode(node, matchLabel) : null;
    const preservesSubtree = !!selfMatch && preserveMatchedSubtreeTypes.has(node.type);
    const filteredChildren = preservesSubtree
      ? node.children
      : node.children
        ? filterSidebarTreeWithMatcher(node.children, matchLabel, collapsedIds, searchableNodeTypes)
        : undefined;

    if (selfMatch || (filteredChildren && filteredChildren.length > 0)) {
      if (!node.children) {
        filteredNodes.push({ node, score: selfMatch?.score ?? 0 });
      } else {
        const children = filteredChildren ?? [];
        filteredNodes.push({
          node: {
            ...node,
            children,
            isExpanded: children.length > 0 && !collapsedIds.has(node.id),
          },
          score: selfMatch?.score ?? 0,
        });
      }
    }
  }

  filteredNodes.sort((a, b) => b.score - a.score);
  return filteredNodes.map((match) => match.node);
}

export function filterSidebarSearchRootsByConnectionState(
  nodes: TreeNode[],
  connectedIds: ReadonlySet<string>,
): TreeNode[] {
  return nodes.filter((node) => {
    if (node.type === "connection-group" || node.type === "connection") return true;
    return node.connectionId ? connectedIds.has(node.connectionId) : true;
  });
}
