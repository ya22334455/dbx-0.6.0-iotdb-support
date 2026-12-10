import type { ConnectionConfig, QueryTab } from "@/types/database";

export type CommandPaletteGroup = "recent" | "tab" | "connection" | "favorite" | "action";

export interface CommandPaletteEntry {
  id: string;
  group: CommandPaletteGroup;
  title: string;
  subtitle?: string;
  keywords?: string;
  dbType?: string;
}

export function commandPaletteHaystack(entry: CommandPaletteEntry): string {
  return [entry.title, entry.subtitle, entry.keywords, entry.dbType].filter(Boolean).join(" ").toLowerCase();
}

export function scoreCommandPaletteEntry(query: string, entry: CommandPaletteEntry): number {
  const needle = query.trim().toLowerCase();
  if (!needle) return 1;
  const haystack = commandPaletteHaystack(entry);
  const title = entry.title.toLowerCase();
  if (title === needle) return 120;
  if (title.startsWith(needle)) return 100;
  if (haystack.startsWith(needle)) return 80;
  if (title.includes(needle)) return 60;
  if (haystack.includes(needle)) return 40;
  return 0;
}

export function filterCommandPaletteEntries(
  entries: CommandPaletteEntry[],
  query: string,
  limit = 40,
): CommandPaletteEntry[] {
  const needle = query.trim();
  if (!needle) return entries.slice(0, limit);
  return entries
    .map((entry) => ({ entry, score: scoreCommandPaletteEntry(needle, entry) }))
    .filter((item) => item.score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, limit)
    .map((item) => item.entry);
}

export function formatCurrentLocation(
  tab: Pick<
    QueryTab,
    | "mode"
    | "title"
    | "database"
    | "schema"
    | "sql"
    | "tableMeta"
    | "structureTableName"
    | "redisKeyTarget"
    | "mqttTopicTarget"
    | "sftpPathTarget"
  > | null,
  connection?: Pick<ConnectionConfig, "name" | "host" | "port" | "db_type"> | null,
): string | null {
  if (tab?.sftpPathTarget?.path) return tab.sftpPathTarget.path;
  if (tab?.mode === "ftp" && tab.sql?.trim()) return tab.sql.trim();
  if (tab?.redisKeyTarget?.keyDisplay) return tab.redisKeyTarget.keyDisplay;
  if (tab?.mqttTopicTarget?.topicFilter) return tab.mqttTopicTarget.topicFilter;
  if (tab?.tableMeta?.tableName) {
    return [tab.tableMeta.schema || tab.schema, tab.tableMeta.tableName].filter(Boolean).join(".");
  }
  if (tab?.structureTableName) {
    return [tab.schema, tab.structureTableName].filter(Boolean).join(".");
  }
  if (tab && (tab.mode === "kafka" || tab.mode === "pulsar" || tab.mode === "rocketmq" || tab.mode === "s3")) {
    return tab.sql?.trim() || tab.database || tab.title;
  }
  if (tab) {
    const parts = [connection?.name, tab.database, tab.schema, tab.title].filter(
      (part, index, all) => !!part && all.indexOf(part) === index,
    );
    if (parts.length) return parts.join(" / ");
  }
  if (connection) {
    const host = connection.host ? `${connection.host}:${connection.port}` : "";
    return [connection.name, host].filter(Boolean).join(" ");
  }
  return null;
}
