import type { TreeNode, TreeNodeType } from "@/types/database";

const SEARCH_HIT_PATH_TYPES: ReadonlySet<TreeNodeType> = new Set([
  "table",
  "view",
  "mongo-collection",
  "column",
  "index",
  "fkey",
  "trigger",
  "procedure",
  "function",
  "package",
  "package-body",
]);

export function sidebarSearchHitPath(node: TreeNode): string | null {
  if (!SEARCH_HIT_PATH_TYPES.has(node.type)) return null;
  const database = node.database?.trim();
  if (!database) return null;
  const schema = node.schema?.trim();
  const tableName = node.tableName?.trim();
  if (node.type === "column" || node.type === "index" || node.type === "fkey" || node.type === "trigger") {
    const objectName = tableName || schema;
    if (objectName && objectName !== database) return `${database} / ${objectName}`;
    return database;
  }
  if (schema && schema !== database) return `${database} / ${schema}`;
  return database;
}
