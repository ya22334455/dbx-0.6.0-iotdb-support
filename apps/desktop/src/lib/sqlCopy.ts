export function sqlWithoutComments(sql: string): string {
  let out = "";
  let index = 0;
  let quote: "'" | '"' | "`" | null = null;
  while (index < sql.length) {
    const current = sql[index];
    const next = sql[index + 1];
    if (quote) {
      out += current;
      if (current === quote) {
        if (sql[index + 1] === quote) {
          out += sql[index + 1];
          index += 2;
          continue;
        }
        quote = null;
      }
      index += 1;
      continue;
    }
    if (current === "'" || current === '"' || current === "`") {
      quote = current;
      out += current;
      index += 1;
      continue;
    }
    if (current === "-" && next === "-") {
      const end = sql.indexOf("\n", index);
      if (end < 0) break;
      index = end;
      continue;
    }
    if (current === "/" && next === "*") {
      const end = sql.indexOf("*/", index + 2);
      index = end < 0 ? sql.length : end + 2;
      continue;
    }
    out += current;
    index += 1;
  }
  return out
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

function quoteDatabase(name: string, sample: string): string {
  if (sample.startsWith("`")) return `\`${name.replace(/`/g, "``")}\``;
  if (sample.startsWith('"')) return `"${name.replace(/"/g, '""')}"`;
  if (sample.startsWith("[")) return `[${name.replace(/\]/g, "]]")}]`;
  return name;
}

export function insertWithDatabase(sql: string, database: string): string {
  const name = database.trim();
  if (!name || !sql.trim()) return sql;
  return sql.replace(
    /(insert\s+into\s+)((?:`[^`]+`|"[^"]+"|\[[^\]]+\]|[A-Za-z_][\w$]*))(?!\s*\.)/i,
    (_match, prefix: string, table: string) => `${prefix}${quoteDatabase(name, table)}.${table}`,
  );
}

export function isMysqlFamilyDatabase(databaseType?: string | null): boolean {
  return (
    databaseType === "mysql" ||
    databaseType === "mariadb" ||
    databaseType === "tidb" ||
    databaseType === "oceanbase" ||
    databaseType === "starrocks" ||
    databaseType === "doris"
  );
}

/**
 * Converts statement-leading `INSERT INTO` into `REPLACE INTO` for MySQL-family
 * copy-as-SQL output without touching quoted strings.
 */
export function insertToReplaceInto(sql: string): string {
  if (!sql.trim()) return sql;
  return sql.replace(/(^|\n)([ \t]*)INSERT(\s+INTO\b)/gi, "$1$2REPLACE$3");
}

/**
 * Removes only the table-level `AUTO_INCREMENT = N` counter option from a
 * MySQL-family `CREATE TABLE` DDL while preserving column `AUTO_INCREMENT`
 * attributes and any string literals/comments.
 */
export function mysqlDdlWithoutAutoIncrementValue(sql: string): string | undefined {
  if (!sql.trim()) return undefined;
  let index = 0;
  let depth = 0;
  let bodyStart = -1;
  let bodyEnd = -1;
  let sawCreate = false;
  let sawTable = false;

  const isIdentStart = (ch: string) => /[A-Za-z_]/.test(ch);
  const isIdentChar = (ch: string) => /[A-Za-z0-9_$]/.test(ch);

  while (index < sql.length) {
    const ch = sql[index]!;
    const next = sql[index + 1];

    // Single/double/backtick quotes (MySQL backslash escape)
    if (ch === "'" || ch === '"' || ch === "`") {
      const quote = ch;
      index += 1;
      while (index < sql.length) {
        const cur = sql[index]!;
        if (quote !== "`" && cur === "\\" && index + 1 < sql.length) {
          index += 2;
          continue;
        }
        if (cur === quote) {
          if (sql[index + 1] === quote) {
            index += 2;
            continue;
          }
          index += 1;
          break;
        }
        index += 1;
      }
      continue;
    }

    // Line comments: -- <space> or #
    if ((ch === "-" && next === "-" && /\s/.test(sql[index + 2] ?? " ")) || ch === "#") {
      const end = sql.indexOf("\n", index);
      index = end < 0 ? sql.length : end + 1;
      continue;
    }

    // Block comments: /* ... */
    if (ch === "/" && next === "*") {
      const end = sql.indexOf("*/", index + 2);
      if (end < 0) return undefined;
      index = end + 2;
      continue;
    }

    if (ch === "(") {
      if (sawCreate && sawTable && bodyStart < 0 && depth === 0) {
        bodyStart = index;
      }
      depth += 1;
      index += 1;
      continue;
    }

    if (ch === ")") {
      depth = Math.max(0, depth - 1);
      if (bodyStart >= 0 && bodyEnd < 0 && depth === 0) {
        bodyEnd = index;
      }
      index += 1;
      continue;
    }

    if (depth === 0 && ch === ";" && bodyEnd >= 0) {
      break;
    }

    if (isIdentStart(ch)) {
      const start = index;
      index += 1;
      while (index < sql.length && isIdentChar(sql[index]!)) index += 1;
      const word = sql.slice(start, index).toLowerCase();

      if (bodyStart < 0 && depth === 0) {
        if (word === "create") sawCreate = true;
        else if (sawCreate && word === "table") sawTable = true;
        continue;
      }

      if (bodyEnd >= 0 && depth === 0) {
        if (word === "partition" || word === "as" || word === "select") {
          break;
        }
        if (word === "auto_increment") {
          let cursor = index;
          while (cursor < sql.length && (sql[cursor] === " " || sql[cursor] === "\t")) cursor += 1;
          if (sql[cursor] !== "=") continue;
          cursor += 1;
          while (cursor < sql.length && (sql[cursor] === " " || sql[cursor] === "\t")) cursor += 1;
          const numStart = cursor;
          while (cursor < sql.length && /[0-9]/.test(sql[cursor]!)) cursor += 1;
          if (cursor === numStart) continue;
          if (cursor < sql.length && isIdentChar(sql[cursor]!)) continue;

          let cutStart = start;
          while (cutStart > 0 && (sql[cutStart - 1] === " " || sql[cutStart - 1] === "\t")) {
            cutStart -= 1;
          }
          return sql.slice(0, cutStart) + sql.slice(cursor);
        }
      }
      continue;
    }

    index += 1;
  }

  return undefined;
}
