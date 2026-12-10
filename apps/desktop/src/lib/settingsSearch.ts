export type SettingsSearchTab =
  | "editor"
  | "appearance"
  | "navigation"
  | "data"
  | "redis"
  | "shortcuts"
  | "snippets"
  | "sync"
  | "ai"
  | "mcp"
  | "security";

export interface SettingsSearchEntry {
  id: string;
  tab: SettingsSearchTab;
  labelKey: string;
  extraKeys?: string[];
}

export const SETTINGS_SEARCH_ENTRIES: SettingsSearchEntry[] = [
  { id: "font-family", tab: "editor", labelKey: "settings.fontFamily" },
  { id: "font-size", tab: "editor", labelKey: "settings.fontSize" },
  { id: "theme", tab: "editor", labelKey: "settings.theme" },
  { id: "word-wrap", tab: "editor", labelKey: "settings.wordWrap", extraKeys: ["settings.wordWrapDescription"] },
  {
    id: "show-whitespace",
    tab: "editor",
    labelKey: "settings.showWhitespace",
    extraKeys: ["settings.showWhitespaceDescription"],
  },
  {
    id: "query-history-limit",
    tab: "data",
    labelKey: "settings.queryHistoryLimit",
    extraKeys: ["settings.queryHistoryLimitDescription"],
  },
  {
    id: "always-on-top",
    tab: "appearance",
    labelKey: "settings.alwaysOnTop",
    extraKeys: ["settings.alwaysOnTopDescription"],
  },
  {
    id: "dangerous-sql",
    tab: "editor",
    labelKey: "settings.confirmDangerousSqlExecution",
    extraKeys: ["settings.confirmDangerousSqlExecutionDescription"],
  },
  {
    id: "production-ops",
    tab: "editor",
    labelKey: "settings.protectProductionOpsWrites",
    extraKeys: ["settings.protectProductionOpsWritesDescription"],
  },
  { id: "execute-mode", tab: "editor", labelKey: "settings.executeMode" },
  { id: "language", tab: "appearance", labelKey: "settings.languageTitle" },
  { id: "ui-scale", tab: "appearance", labelKey: "settings.uiScale", extraKeys: ["settings.uiScaleDescription"] },
  { id: "app-layout", tab: "appearance", labelKey: "settings.appLayout" },
  { id: "icon-theme", tab: "appearance", labelKey: "settings.iconTheme" },
  { id: "tray", tab: "appearance", labelKey: "settings.showTrayIcon", extraKeys: ["settings.showTrayIconDescription"] },
  {
    id: "updates",
    tab: "appearance",
    labelKey: "settings.updateNotificationsEnabled",
    extraKeys: ["settings.updateNotificationsEnabledDescription"],
  },
  { id: "sidebar-activation", tab: "navigation", labelKey: "settings.sidebarActivation" },
  { id: "sidebar-objects", tab: "navigation", labelKey: "settings.sidebarObjectDisplay" },
  { id: "reuse-tab", tab: "navigation", labelKey: "settings.reuseDataTab", extraKeys: ["settings.reuseDataTabDescription"] },
  {
    id: "sidebar-active",
    tab: "navigation",
    labelKey: "settings.autoSelectActiveSidebarNode",
    extraKeys: ["settings.autoSelectActiveSidebarNodeDescription"],
  },
  {
    id: "disconnect-tabs",
    tab: "navigation",
    labelKey: "settings.disconnectTabHandlingMode",
    extraKeys: ["settings.disconnectTabHandlingModeDescription"],
  },
  {
    id: "hidden-prefixes",
    tab: "navigation",
    labelKey: "settings.sidebarHiddenTablePrefixes",
    extraKeys: ["settings.sidebarHiddenTablePrefixesDescription"],
  },
  {
    id: "hide-comments",
    tab: "navigation",
    labelKey: "settings.sidebarHideTableComments",
    extraKeys: ["settings.sidebarHideTableCommentsDescription"],
  },
  { id: "grid-display", tab: "data", labelKey: "settings.dataGridDisplay" },
  {
    id: "column-comments",
    tab: "data",
    labelKey: "settings.showColumnCommentsInHeader",
    extraKeys: ["settings.showColumnCommentsInHeaderDescription"],
  },
  {
    id: "redis-scan",
    tab: "redis",
    labelKey: "settings.redisScanPageSize",
    extraKeys: ["settings.redisScanPageSizeDescription"],
  },
  { id: "shortcut-find", tab: "shortcuts", labelKey: "settings.shortcutFind" },
  { id: "shortcut-execute", tab: "shortcuts", labelKey: "settings.shortcutExecuteSql" },
  { id: "shortcut-replace", tab: "shortcuts", labelKey: "settings.shortcutReplace" },
  { id: "snippets", tab: "snippets", labelKey: "settings.snippetsDescription", extraKeys: ["settings.snippetsAdd"] },
  { id: "sync", tab: "sync", labelKey: "settings.syncWebDavTitle", extraKeys: ["settings.syncWebDavDescription"] },
  { id: "sync-secrets", tab: "sync", labelKey: "settings.syncSecrets", extraKeys: ["settings.syncSecretsDescription"] },
  { id: "ai-provider", tab: "ai", labelKey: "ai.provider" },
  { id: "mcp", tab: "mcp", labelKey: "settings.mcpTitle", extraKeys: ["settings.mcpReadonlyMode", "settings.mcpAllowDangerous"] },
  { id: "security-password", tab: "security", labelKey: "auth.changePassword", extraKeys: ["auth.changePasswordDescription"] },
];

export function filterSettingsSearch(
  entries: SettingsSearchEntry[],
  query: string,
  translate: (key: string) => string,
): SettingsSearchEntry[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [];
  return entries.filter((entry) => settingsSearchHaystack(entry, translate).includes(needle));
}

export function settingsSearchHaystack(entry: SettingsSearchEntry, translate: (key: string) => string): string {
  return [entry.labelKey, ...(entry.extraKeys ?? [])]
    .map((key) => translate(key))
    .join(" ")
    .toLowerCase();
}
