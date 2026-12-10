import type { DiagramTable } from "@/lib/erDiagram";

function quoteNote(value: string): string {
  return value.replaceAll("'", "''");
}

function mermaidToken(value: string): string {
  const token = value.trim().replace(/[^\w$]+/g, "_").replace(/^_+|_+$/g, "");
  return token || "col";
}

export function formatDiagramDbml(tables: DiagramTable[]): string {
  return tables
    .map((table) => {
      const columns = table.columns
        .map((column) => {
          const flags = [column.is_primary_key ? "pk" : "", column.comment?.trim() ? `note: '${quoteNote(column.comment.trim())}'` : ""]
            .filter(Boolean)
            .join(", ");
          return `  ${column.name} ${column.data_type || "text"}${flags ? ` [${flags}]` : ""}`;
        })
        .join("\n");
      const tableNote = table.comment?.trim() ? `\n  Note: '${quoteNote(table.comment.trim())}'` : "";
      return `Table ${table.name} {\n${columns}${tableNote}\n}`;
    })
    .join("\n\n");
}

export function formatDiagramMermaid(tables: DiagramTable[]): string {
  const lines = ["erDiagram"];
  for (const table of tables) {
    const tableName = mermaidToken(table.name);
    if (table.comment?.trim()) lines.push(`  %% ${tableName}: ${table.comment.trim().replaceAll("\n", " ")}`);
    lines.push(`  ${tableName} {`);
    for (const column of table.columns) {
      const comment = column.comment?.trim() ? ` "${column.comment.trim().replaceAll('"', "'").replaceAll("\n", " ")}"` : "";
      const key = column.is_primary_key ? " PK" : "";
      lines.push(`    ${mermaidToken(column.data_type || "text")} ${mermaidToken(column.name)}${key}${comment}`);
    }
    lines.push("  }");
  }
  return lines.join("\n");
}
