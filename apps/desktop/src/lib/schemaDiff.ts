import type { ColumnInfo, IndexInfo, ForeignKeyInfo, TriggerInfo, DatabaseType, TableInfo } from "@/types/database";

export interface ColumnDiff {
  type: "added" | "removed" | "modified";
  name: string;
  source?: ColumnInfo;
  target?: ColumnInfo;
  changes?: string[];
}

export interface IndexDiff {
  type: "added" | "removed" | "modified";
  name: string;
  source?: IndexInfo;
  target?: IndexInfo;
  changes?: string[];
}

export interface ForeignKeyDiff {
  type: "added" | "removed" | "modified";
  name: string;
  source?: ForeignKeyInfo;
  target?: ForeignKeyInfo;
  changes?: string[];
}

export interface TriggerDiff {
  type: "added" | "removed" | "modified";
  name: string;
  source?: TriggerInfo;
  target?: TriggerInfo;
  changes?: string[];
}

export interface TableDiff {
  type: "added" | "removed" | "modified";
  objectType?: "table" | "view" | "procedure" | "function";
  name: string;
  columns?: ColumnDiff[];
  indexes?: IndexDiff[];
  foreignKeys?: ForeignKeyDiff[];
  triggers?: TriggerDiff[];
  ddl?: string;
  sourceTableComment?: string | null;
  targetTableComment?: string | null;
}

export interface TableSchemaDetail {
  name: string;
  columns?: ColumnInfo[];
  indexes?: IndexInfo[];
  foreignKeys?: ForeignKeyInfo[];
  triggers?: TriggerInfo[];
  ddl?: string;
}

export interface SchemaTableMapping {
  source: string;
  target: string;
}

export interface SchemaDiffPreparationOptions {
  sourceTables: TableInfo[];
  targetTables: TableInfo[];
  sourceDetails: TableSchemaDetail[];
  targetDetails: TableSchemaDetail[];
  databaseType: DatabaseType;
  targetSchema?: string;
  ignoreComments?: boolean;
  ignoreCase?: boolean;
  tableMappings?: SchemaTableMapping[];
}

export interface SchemaDiffPlan {
  name: string;
  sourceConnectionId: string;
  targetConnectionId: string;
  sourceDatabase: string;
  targetDatabase: string;
  sourceSchema: string;
  targetSchema: string;
  ignoreComments: boolean;
  ignoreCase: boolean;
  tableMappings: SchemaTableMapping[];
}

const SCHEMA_DIFF_PLANS_KEY = "dbx.schemaDiff.plans";

export function pairSchemaTables(
  sourceNames: string[],
  targetNames: string[],
  ignoreCase: boolean,
  mappings: SchemaTableMapping[],
): Array<{ source: string; target: string }> {
  const keyOf = (name: string) => (ignoreCase ? name.toLowerCase() : name);
  const targetByKey = new Map<string, string>();
  for (const name of targetNames) {
    if (!targetByKey.has(keyOf(name))) targetByKey.set(keyOf(name), name);
  }
  const explicit = new Map<string, string>();
  for (const mapping of mappings) {
    const source = mapping.source.trim();
    const target = mapping.target.trim();
    if (source && target) explicit.set(keyOf(source), target);
  }
  const used = new Set<string>();
  const pairs: Array<{ source: string; target: string }> = [];
  for (const sourceName of sourceNames) {
    const wanted = explicit.get(keyOf(sourceName)) ?? targetByKey.get(keyOf(sourceName));
    const targetName = wanted
      ? targetNames.find(
          (candidate) => candidate === wanted || (ignoreCase && candidate.toLowerCase() === wanted.toLowerCase()),
        )
      : undefined;
    if (targetName && !used.has(targetName)) {
      used.add(targetName);
      pairs.push({ source: sourceName, target: targetName });
    }
  }
  return pairs;
}

export function loadSchemaDiffPlans(): SchemaDiffPlan[] {
  try {
    const raw = JSON.parse(localStorage.getItem(SCHEMA_DIFF_PLANS_KEY) || "[]") as unknown;
    if (!Array.isArray(raw)) return [];
    return raw
      .filter((item): item is SchemaDiffPlan => !!item && typeof item === "object" && typeof (item as SchemaDiffPlan).name === "string")
      .slice(0, 20);
  } catch {
    return [];
  }
}

export function saveSchemaDiffPlans(plans: SchemaDiffPlan[]): SchemaDiffPlan[] {
  const next = plans.slice(0, 20);
  localStorage.setItem(SCHEMA_DIFF_PLANS_KEY, JSON.stringify(next));
  return next;
}

export interface SchemaDiffPreparation {
  diffs: TableDiff[];
  syncSql: string;
}

export interface SchemaRoutineSource {
  name: string;
  kind: "procedure" | "function";
  source: string;
}

function normalizeRoutineSql(sql: string): string {
  return sql.replace(/\s+/g, " ").trim().toLowerCase();
}

function routineStatement(sql: string): string {
  const trimmed = sql.trim();
  if (!trimmed) return "";
  return trimmed.endsWith(";") ? trimmed : `${trimmed};`;
}

export function diffSchemaRoutines(source: SchemaRoutineSource[], target: SchemaRoutineSource[]): SchemaDiffPreparation {
  const keyOf = (item: SchemaRoutineSource) => `${item.kind}:${item.name.toLowerCase()}`;
  const targetByKey = new Map(target.map((item) => [keyOf(item), item]));
  const seen = new Set<string>();
  const diffs: TableDiff[] = [];

  for (const item of source) {
    const key = keyOf(item);
    seen.add(key);
    const other = targetByKey.get(key);
    if (!other) {
      diffs.push({ type: "removed", objectType: item.kind, name: item.name, ddl: item.source });
      continue;
    }
    if (normalizeRoutineSql(item.source) !== normalizeRoutineSql(other.source)) {
      diffs.push({ type: "modified", objectType: item.kind, name: item.name, ddl: other.source });
    }
  }

  for (const item of target) {
    if (seen.has(keyOf(item))) continue;
    diffs.push({ type: "added", objectType: item.kind, name: item.name, ddl: item.source });
  }

  return { diffs, syncSql: schemaRoutineSyncSql(diffs) };
}

export function schemaRoutineSyncSql(diffs: TableDiff[]): string {
  const statements: string[] = [];
  for (const diff of diffs) {
    if (diff.objectType !== "procedure" && diff.objectType !== "function") continue;
    if (diff.type === "removed") {
      statements.push(`-- ${diff.objectType} ${diff.name} exists only on the source`);
      continue;
    }
    const statement = routineStatement(diff.ddl || "");
    if (statement) statements.push(statement);
  }
  return statements.join("\n\n");
}
