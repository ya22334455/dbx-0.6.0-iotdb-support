import { safeLocalStorageGet, safeLocalStorageSet } from "@/lib/safeStorage";

export type SqlParamMode = "auto" | "string" | "raw";

export interface SqlParamInput {
  value: string;
  mode: SqlParamMode;
}

interface ParamSpan {
  start: number;
  end: number;
  name: string;
}

const PARAM_HISTORY_KEY = "dbx-sql-param-history";
const MAX_PARAM_HISTORY = 120;

function isIdentStart(ch: string): boolean {
  return (ch >= "a" && ch <= "z") || (ch >= "A" && ch <= "Z") || ch === "_";
}

function isIdentPart(ch: string): boolean {
  return isIdentStart(ch) || (ch >= "0" && ch <= "9");
}

function isPrevIdentifierOrColon(sql: string, index: number): boolean {
  if (index <= 0) return false;
  const prev = sql[index - 1];
  return prev === ":" || prev === "$" || isIdentPart(prev);
}

function scanSqlParameterSpans(sql: string): ParamSpan[] {
  const spans: ParamSpan[] = [];
  const len = sql.length;
  let i = 0;

  while (i < len) {
    const ch = sql[i];
    const next = i + 1 < len ? sql[i + 1] : "";

    // Single-quoted string literal
    if (ch === "'") {
      i += 1;
      while (i < len) {
        if (sql[i] === "\\" && i + 1 < len) {
          i += 2;
          continue;
        }
        if (sql[i] === "'") {
          if (i + 1 < len && sql[i + 1] === "'") {
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        i += 1;
      }
      continue;
    }

    // Double-quoted identifier
    if (ch === '"') {
      i += 1;
      while (i < len) {
        if (sql[i] === '"') {
          if (i + 1 < len && sql[i + 1] === '"') {
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        i += 1;
      }
      continue;
    }

    // Backtick identifier
    if (ch === "`") {
      i += 1;
      while (i < len) {
        if (sql[i] === "`") {
          if (i + 1 < len && sql[i + 1] === "`") {
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        i += 1;
      }
      continue;
    }

    // Line comment: -- or #
    if ((ch === "-" && next === "-") || ch === "#") {
      i += ch === "#" ? 1 : 2;
      while (i < len && sql[i] !== "\n") i += 1;
      continue;
    }

    // Block comment: /* ... */
    if (ch === "/" && next === "*") {
      i += 2;
      while (i + 1 < len && !(sql[i] === "*" && sql[i + 1] === "/")) i += 1;
      i = Math.min(len, i + 2);
      continue;
    }

    // PostgreSQL dollar-quoted string: $$...$$ or $tag$...$tag$
    if (ch === "$") {
      let tagEnd = i + 1;
      while (tagEnd < len && isIdentPart(sql[tagEnd])) tagEnd += 1;
      if (tagEnd < len && sql[tagEnd] === "$") {
        const delimiter = sql.slice(i, tagEnd + 1);
        const closeIndex = sql.indexOf(delimiter, tagEnd + 1);
        i = closeIndex >= 0 ? closeIndex + delimiter.length : len;
        continue;
      }
    }

    // Mustache-style parameter: {{param_name}}
    if (ch === "{" && next === "{") {
      const closeIndex = sql.indexOf("}}", i + 2);
      if (closeIndex > i + 2) {
        const inner = sql.slice(i + 2, closeIndex).trim();
        if (/^[A-Za-z_][A-Za-z0-9_]*$/.test(inner)) {
          spans.push({ start: i, end: closeIndex + 2, name: inner });
          i = closeIndex + 2;
          continue;
        }
      }
    }

    // Colon-style named parameter: :param_name (skip ::type cast, := assignment, and Oracle/PG trigger :NEW/:OLD)
    if (ch === ":" && next !== ":" && next !== "=" && !isPrevIdentifierOrColon(sql, i) && isIdentStart(next)) {
      let end = i + 2;
      while (end < len && isIdentPart(sql[end])) end += 1;
      const name = sql.slice(i + 1, end);
      const upper = name.toUpperCase();
      if (upper !== "NEW" && upper !== "OLD") {
        spans.push({ start: i, end, name });
      }
      i = end;
      continue;
    }

    i += 1;
  }

  return spans;
}

export function extractSqlParameters(sql: string): string[] {
  const spans = scanSqlParameterSpans(sql);
  const seen = new Set<string>();
  const names: string[] = [];
  for (const span of spans) {
    if (!seen.has(span.name)) {
      seen.add(span.name);
      names.push(span.name);
    }
  }
  return names;
}

export function formatSqlParamLiteral(input: SqlParamInput): string {
  const raw = input.value;
  if (input.mode === "raw") return raw;
  if (input.mode === "string") {
    return `'${raw.replace(/'/g, "''")}'`;
  }
  const trimmed = raw.trim();
  if (!trimmed || trimmed.toUpperCase() === "NULL") return "NULL";
  if (trimmed.toUpperCase() === "TRUE") return "TRUE";
  if (trimmed.toUpperCase() === "FALSE") return "FALSE";
  if (/^-?(?:0|[1-9]\d*)(?:\.\d+)?$/.test(trimmed)) return trimmed;
  return `'${raw.replace(/'/g, "''")}'`;
}

export function substituteSqlParameters(sql: string, values: Record<string, SqlParamInput>): string {
  const spans = scanSqlParameterSpans(sql);
  if (!spans.length) return sql;
  let result = "";
  let cursor = 0;
  for (const span of spans) {
    result += sql.slice(cursor, span.start);
    const paramInput = values[span.name];
    result += paramInput ? formatSqlParamLiteral(paramInput) : sql.slice(span.start, span.end);
    cursor = span.end;
  }
  result += sql.slice(cursor);
  return result;
}

export function loadSavedSqlParamValues(): Record<string, SqlParamInput> {
  const raw = safeLocalStorageGet(PARAM_HISTORY_KEY);
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object") return {};
    const result: Record<string, SqlParamInput> = {};
    for (const [key, entry] of Object.entries(parsed as Record<string, unknown>)) {
      if (!entry || typeof entry !== "object") continue;
      const item = entry as { value?: unknown; mode?: unknown };
      const mode: SqlParamMode =
        item.mode === "string" || item.mode === "raw" || item.mode === "auto" ? item.mode : "auto";
      result[key] = { value: String(item.value ?? ""), mode };
    }
    return result;
  } catch {
    return {};
  }
}

export function saveSqlParamValues(updates: Record<string, SqlParamInput>): void {
  const current = loadSavedSqlParamValues();
  const merged: Record<string, SqlParamInput> = { ...current, ...updates };
  const keys = Object.keys(merged);
  if (keys.length > MAX_PARAM_HISTORY) {
    for (const oldKey of keys.slice(0, keys.length - MAX_PARAM_HISTORY)) {
      delete merged[oldKey];
    }
  }
  safeLocalStorageSet(PARAM_HISTORY_KEY, JSON.stringify(merged));
}
