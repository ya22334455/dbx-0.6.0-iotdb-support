import { safeLocalStorageGet, safeLocalStorageRemove, safeLocalStorageSet } from "./safeStorage";
import type { QueryResult } from "@/types/database";

export interface TableDataQueryDefaultsScope {
  connectionId: string;
  database: string;
  schema?: string;
  tableName: string;
}

export interface TableDataQueryDefaults {
  whereInput?: string;
  orderBy?: string;
}

function storageKey(scope: TableDataQueryDefaultsScope): string {
  return `dbx-table-query-defaults:${JSON.stringify([
    scope.connectionId,
    scope.database,
    scope.schema || scope.database,
    scope.tableName,
  ])}`;
}

export function loadTableDataQueryDefaults(scope: TableDataQueryDefaultsScope): TableDataQueryDefaults | undefined {
  const raw = safeLocalStorageGet(storageKey(scope));
  if (!raw) return undefined;
  try {
    const saved = JSON.parse(raw) as Partial<TableDataQueryDefaults> | null;
    const whereInput = typeof saved?.whereInput === "string" ? saved.whereInput.trim() || undefined : undefined;
    const orderBy = typeof saved?.orderBy === "string" ? saved.orderBy.trim() || undefined : undefined;
    return whereInput || orderBy ? { whereInput, orderBy } : undefined;
  } catch {
    return undefined;
  }
}

export function saveTableDataQueryDefaults(
  scope: TableDataQueryDefaultsScope,
  defaults: TableDataQueryDefaults,
): boolean {
  const whereInput = defaults.whereInput?.trim() || undefined;
  const orderBy = defaults.orderBy?.trim() || undefined;
  if (!whereInput && !orderBy) {
    removeTableDataQueryDefaults(scope);
    return true;
  }
  const key = storageKey(scope);
  const serialized = JSON.stringify({ whereInput, orderBy });
  safeLocalStorageSet(key, serialized);
  return safeLocalStorageGet(key) === serialized;
}

export function removeTableDataQueryDefaults(scope: TableDataQueryDefaultsScope) {
  safeLocalStorageRemove(storageKey(scope));
}

export function isTableQueryErrorResult(result: QueryResult | undefined | null): boolean {
  if (!result) return false;
  return result.columns.length === 1 && result.columns[0] === "Error";
}

export function shouldRetryWithoutTableDataQueryDefaults(
  applied: TableDataQueryDefaults | undefined,
  result: QueryResult | undefined | null,
): boolean {
  if (!applied?.whereInput && !applied?.orderBy) return false;
  return isTableQueryErrorResult(result);
}
