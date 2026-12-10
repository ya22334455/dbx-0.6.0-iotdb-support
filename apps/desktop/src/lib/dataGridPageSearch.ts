export type DataGridPageSearchMatch =
  | { kind: "column"; col: number }
  | { kind: "cell"; displayRow: number; col: number };

export type DataGridPageSearchScope = "all" | "data" | "columns" | "currentColumn";

export function collectDataGridPageSearchMatches(options: {
  query: string;
  columns: Array<string | undefined | null>;
  columnComments?: Array<string | undefined | null>;
  rows: Array<{ data: ReadonlyArray<unknown> }>;
  formatCell: (value: unknown, col: number) => string;
  scope?: DataGridPageSearchScope;
  currentColumn?: number | null;
}): DataGridPageSearchMatch[] {
  const query = options.query.trim().toLowerCase();
  if (!query) return [];
  const scope = options.scope ?? "all";

  const matches: DataGridPageSearchMatch[] = [];
  if (scope === "all" || scope === "columns") {
    for (let col = 0; col < options.columns.length; col++) {
      const name = options.columns[col]?.toLowerCase() ?? "";
      const comment = options.columnComments?.[col]?.toLowerCase() ?? "";
      if (name.includes(query) || comment.includes(query)) {
        matches.push({ kind: "column", col });
      }
    }
  }
  if (scope === "columns") return matches;

  const onlyColumn = scope === "currentColumn" ? options.currentColumn : null;
  if (scope === "currentColumn" && (onlyColumn == null || onlyColumn < 0)) return matches;

  for (let displayRow = 0; displayRow < options.rows.length; displayRow++) {
    const data = options.rows[displayRow]?.data ?? [];
    for (let col = 0; col < data.length; col++) {
      if (onlyColumn != null && col !== onlyColumn) continue;
      const value = data[col];
      if (value === null || value === undefined) continue;
      if (options.formatCell(value, col).toLowerCase().includes(query)) {
        matches.push({ kind: "cell", displayRow, col });
      }
    }
  }

  return matches;
}
