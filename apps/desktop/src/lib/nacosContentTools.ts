import type { NacosConfigType } from "@/lib/nacosConfigType";

export interface TextSpan {
  text: string;
  match: boolean;
}

export interface NacosDiagnostic {
  line: number;
  message: string;
}

export interface NacosReplaceResult {
  content: string;
  count: number;
}

export interface NacosPropertyRow {
  line: number;
  key: string;
  value: string;
}

export function splitHighlight(text: string, query: string): TextSpan[] {
  const needle = query.trim();
  if (!needle) return [{ text, match: false }];
  const lower = text.toLowerCase();
  const target = needle.toLowerCase();
  const parts: TextSpan[] = [];
  let start = 0;
  while (start <= lower.length) {
    const index = lower.indexOf(target, start);
    if (index < 0) break;
    if (index > start) parts.push({ text: text.slice(start, index), match: false });
    parts.push({ text: text.slice(index, index + target.length), match: true });
    start = index + target.length;
    if (target.length === 0) break;
  }
  if (start < text.length) parts.push({ text: text.slice(start), match: false });
  return parts.length ? parts : [{ text, match: false }];
}

export function replaceAllLiteral(
  content: string,
  find: string,
  replacement: string,
  caseSensitive = false,
): NacosReplaceResult {
  if (!find) return { content, count: 0 };
  if (caseSensitive) {
    const count = content.split(find).length - 1;
    return { content: content.split(find).join(replacement), count };
  }
  const pattern = new RegExp(escapeRegExp(find), "gi");
  let count = 0;
  const next = content.replace(pattern, () => {
    count += 1;
    return replacement;
  });
  return { content: next, count };
}

export function matchSnippet(content: string, find: string, maxLength = 160): string {
  const needle = find.trim();
  if (!needle) return "";
  const index = content.toLowerCase().indexOf(needle.toLowerCase());
  if (index < 0) return "";
  const lineStart = content.lastIndexOf("\n", index) + 1;
  const lineEnd = content.indexOf("\n", index);
  const line = content.slice(lineStart, lineEnd < 0 ? content.length : lineEnd).trim();
  return line.length > maxLength ? `${line.slice(0, maxLength)}…` : line;
}

export function diagnoseNacosContent(type: NacosConfigType, content: string): NacosDiagnostic[] {
  const text = content ?? "";
  if (!text.trim()) return [];
  switch (type) {
    case "json":
      return diagnoseJson(text);
    case "yaml":
      return diagnoseYaml(text);
    case "xml":
    case "html":
      return diagnoseXml(text);
    case "properties":
      return diagnoseProperties(text);
    default:
      return [];
  }
}

export function parseProperties(content: string): NacosPropertyRow[] {
  const rows: NacosPropertyRow[] = [];
  const lines = content.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const raw = lines[index];
    const trimmed = raw.trim();
    if (!trimmed || trimmed.startsWith("#") || trimmed.startsWith("!")) continue;
    const separator = firstUnescapedSeparator(trimmed);
    if (separator < 0) continue;
    rows.push({
      line: index + 1,
      key: unescapeProperty(trimmed.slice(0, separator).trim()),
      value: unescapeProperty(trimmed.slice(separator + 1).trim()),
    });
  }
  return rows;
}

function diagnoseJson(content: string): NacosDiagnostic[] {
  try {
    JSON.parse(content);
    return [];
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    const lineMatch = /line\s+(\d+)/i.exec(message);
    if (lineMatch) return [{ line: Number(lineMatch[1]), message }];
    const position = /position\s+(\d+)/i.exec(message);
    const offset = position ? Number(position[1]) : 0;
    const line = offset > 0 ? content.slice(0, offset).split(/\r?\n/).length : 1;
    return [{ line, message }];
  }
}

function diagnoseYaml(content: string): NacosDiagnostic[] {
  const issues: NacosDiagnostic[] = [];
  const seen = new Map<number, Set<string>>();
  const lines = content.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line.includes("\t")) issues.push({ line: index + 1, message: "YAML 不建议使用 Tab 缩进" });
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const indent = line.match(/^ */)?.[0].length ?? 0;
    for (const level of [...seen.keys()]) {
      if (level > indent) seen.delete(level);
    }
    if (trimmed.startsWith("- ")) continue;
    const keyMatch = /^([^:#\s][^:]*?):(?:\s|$)/.exec(trimmed);
    if (!keyMatch) continue;
    const key = keyMatch[1].trim();
    const bucket = seen.get(indent) ?? new Set<string>();
    if (bucket.has(key)) issues.push({ line: index + 1, message: `重复键 ${key}` });
    bucket.add(key);
    seen.set(indent, bucket);
  }
  return issues;
}

function diagnoseXml(content: string): NacosDiagnostic[] {
  const issues: NacosDiagnostic[] = [];
  const stack: string[] = [];
  const pattern = /<!--[\s\S]*?-->|<\/\s*([A-Za-z0-9:_-]+)\s*>|<\s*([A-Za-z0-9:_-]+)([^>]*?)>/g;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(content))) {
    if (match[0].startsWith("<!--")) continue;
    const line = content.slice(0, match.index).split(/\r?\n/).length;
    if (match[1]) {
      const name = match[1];
      const open = stack.pop();
      if (open !== name) issues.push({ line, message: open ? `结束标签 </${name}> 与 <${open}> 不配对` : `多余的结束标签 </${name}>` });
      continue;
    }
    const selfClosing = /\/\s*$/.test(match[3] || "") || match[0].endsWith("/>");
    if (!selfClosing) stack.push(match[2]);
  }
  if (stack.length) issues.push({ line: content.split(/\r?\n/).length, message: `未闭合标签 <${stack[stack.length - 1]}>` });
  return issues.slice(0, 20);
}

function diagnoseProperties(content: string): NacosDiagnostic[] {
  const issues: NacosDiagnostic[] = [];
  const seen = new Set<string>();
  for (const row of parseProperties(content)) {
    if (seen.has(row.key)) issues.push({ line: row.line, message: `重复键 ${row.key}` });
    seen.add(row.key);
  }
  return issues;
}

function firstUnescapedSeparator(value: string): number {
  for (let index = 0; index < value.length; index += 1) {
    if (value[index] === "\\" ) {
      index += 1;
      continue;
    }
    if (value[index] === "=" || value[index] === ":") return index;
  }
  return -1;
}

function unescapeProperty(value: string): string {
  return value.replace(/\\([=:#\\])/g, "$1");
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}
