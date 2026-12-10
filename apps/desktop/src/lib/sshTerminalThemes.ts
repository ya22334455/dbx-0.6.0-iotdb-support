import type { ITheme } from "@xterm/xterm";

export type SshTerminalThemeId =
  | "auto"
  | "tokyo-night"
  | "catppuccin-mocha"
  | "dracula"
  | "one-dark"
  | "nord"
  | "github-light";

export type SshCursorStyle = "block" | "bar" | "underline";
export type SshRightClickMode = "menu" | "xshell";

export interface SshTerminalThemePreset {
  id: Exclude<SshTerminalThemeId, "auto">;
  label: string;
  isDark: boolean;
  previewBg: string;
  previewAccent: string;
  theme: ITheme;
}

export const SSH_TERMINAL_THEMES: Record<Exclude<SshTerminalThemeId, "auto">, SshTerminalThemePreset> = {
  "tokyo-night": {
    id: "tokyo-night",
    label: "Tokyo Night",
    isDark: true,
    previewBg: "#1a1b26",
    previewAccent: "#7aa2f7",
    theme: {
      background: "#1a1b26",
      foreground: "#c0caf5",
      cursor: "#c0caf5",
      cursorAccent: "#1a1b26",
      selectionBackground: "#33467c",
      black: "#15161e",
      red: "#f7768e",
      green: "#9ece6a",
      yellow: "#e0af68",
      blue: "#7aa2f7",
      magenta: "#bb9af7",
      cyan: "#7dcfff",
      white: "#a9b1d6",
      brightBlack: "#414868",
      brightRed: "#f7768e",
      brightGreen: "#9ece6a",
      brightYellow: "#e0af68",
      brightBlue: "#7aa2f7",
      brightMagenta: "#bb9af7",
      brightCyan: "#7dcfff",
      brightWhite: "#c0caf5",
    },
  },
  "catppuccin-mocha": {
    id: "catppuccin-mocha",
    label: "Catppuccin Mocha",
    isDark: true,
    previewBg: "#1e1e2e",
    previewAccent: "#cba6f7",
    theme: {
      background: "#1e1e2e",
      foreground: "#cdd6f4",
      cursor: "#f5e0dc",
      cursorAccent: "#1e1e2e",
      selectionBackground: "#45475a",
      black: "#45475a",
      red: "#f38ba8",
      green: "#a6e3a1",
      yellow: "#f9e2af",
      blue: "#89b4fa",
      magenta: "#f5c2e7",
      cyan: "#94e2d5",
      white: "#bac2de",
      brightBlack: "#585b70",
      brightRed: "#f38ba8",
      brightGreen: "#a6e3a1",
      brightYellow: "#f9e2af",
      brightBlue: "#89b4fa",
      brightMagenta: "#f5c2e7",
      brightCyan: "#94e2d5",
      brightWhite: "#a6adc8",
    },
  },
  dracula: {
    id: "dracula",
    label: "Dracula",
    isDark: true,
    previewBg: "#282a36",
    previewAccent: "#bd93f9",
    theme: {
      background: "#282a36",
      foreground: "#f8f8f2",
      cursor: "#f8f8f2",
      cursorAccent: "#282a36",
      selectionBackground: "#44475a",
      black: "#21222c",
      red: "#ff5555",
      green: "#50fa7b",
      yellow: "#f1fa8c",
      blue: "#bd93f9",
      magenta: "#ff79c6",
      cyan: "#8be9fd",
      white: "#f8f8f2",
      brightBlack: "#6272a4",
      brightRed: "#ff6e6e",
      brightGreen: "#69ff94",
      brightYellow: "#ffffa5",
      brightBlue: "#d6acff",
      brightMagenta: "#ff92df",
      brightCyan: "#a4ffff",
      brightWhite: "#ffffff",
    },
  },
  "one-dark": {
    id: "one-dark",
    label: "One Dark",
    isDark: true,
    previewBg: "#21252b",
    previewAccent: "#61afef",
    theme: {
      background: "#21252b",
      foreground: "#abb2bf",
      cursor: "#528bff",
      cursorAccent: "#21252b",
      selectionBackground: "#3e4451",
      black: "#282c34",
      red: "#e06c75",
      green: "#98c379",
      yellow: "#e5c07b",
      blue: "#61afef",
      magenta: "#c678dd",
      cyan: "#56b6c2",
      white: "#abb2bf",
      brightBlack: "#5c6370",
      brightRed: "#e06c75",
      brightGreen: "#98c379",
      brightYellow: "#e5c07b",
      brightBlue: "#61afef",
      brightMagenta: "#c678dd",
      brightCyan: "#56b6c2",
      brightWhite: "#ffffff",
    },
  },
  nord: {
    id: "nord",
    label: "Nord",
    isDark: true,
    previewBg: "#2e3440",
    previewAccent: "#88c0d0",
    theme: {
      background: "#2e3440",
      foreground: "#d8dee9",
      cursor: "#d8dee9",
      cursorAccent: "#2e3440",
      selectionBackground: "#434c5e",
      black: "#3b4252",
      red: "#bf616a",
      green: "#a3be8c",
      yellow: "#ebcb8b",
      blue: "#81a1c1",
      magenta: "#b48ead",
      cyan: "#88c0d0",
      white: "#e5e9f0",
      brightBlack: "#4c566a",
      brightRed: "#bf616a",
      brightGreen: "#a3be8c",
      brightYellow: "#ebcb8b",
      brightBlue: "#81a1c1",
      brightMagenta: "#b48ead",
      brightCyan: "#8fbcbb",
      brightWhite: "#eceff4",
    },
  },
  "github-light": {
    id: "github-light",
    label: "GitHub Light",
    isDark: false,
    previewBg: "#f8fafc",
    previewAccent: "#0969da",
    theme: {
      background: "#f8fafc",
      foreground: "#1f2328",
      cursor: "#0969da",
      cursorAccent: "#f8fafc",
      selectionBackground: "#bfdbfe",
      black: "#24292f",
      red: "#cf222e",
      green: "#116329",
      yellow: "#4d2d00",
      blue: "#0969da",
      magenta: "#8250df",
      cyan: "#1b7c83",
      white: "#6e7781",
      brightBlack: "#57606a",
      brightRed: "#a40e26",
      brightGreen: "#1a7f37",
      brightYellow: "#633c01",
      brightBlue: "#218bff",
      brightMagenta: "#a475f9",
      brightCyan: "#3192aa",
      brightWhite: "#8c959f",
    },
  },
};

export const SSH_TERMINAL_THEME_OPTIONS: Array<{ id: SshTerminalThemeId; label: string; previewBg?: string; previewAccent?: string }> = [
  { id: "auto", label: "跟随系统深浅色" },
  ...Object.values(SSH_TERMINAL_THEMES).map((preset) => ({
    id: preset.id,
    label: preset.label,
    previewBg: preset.previewBg,
    previewAccent: preset.previewAccent,
  })),
];

export function resolveSshTerminalTheme(themeId: SshTerminalThemeId, appIsDark: boolean): SshTerminalThemePreset {
  if (themeId !== "auto" && themeId in SSH_TERMINAL_THEMES) {
    return SSH_TERMINAL_THEMES[themeId];
  }
  return appIsDark ? SSH_TERMINAL_THEMES["tokyo-night"] : SSH_TERMINAL_THEMES["github-light"];
}

export function normalizeSshTerminalThemeId(raw: string | null | undefined): SshTerminalThemeId {
  if (raw === "auto") return "auto";
  if (raw && raw in SSH_TERMINAL_THEMES) return raw as Exclude<SshTerminalThemeId, "auto">;
  return "auto";
}

export function normalizeSshCursorStyle(raw: string | null | undefined): SshCursorStyle {
  if (raw === "block" || raw === "bar" || raw === "underline") return raw;
  return "block";
}

export function normalizeSshRightClickMode(raw: string | null | undefined): SshRightClickMode {
  if (raw === "menu" || raw === "xshell") return raw;
  return "menu";
}

export function isDangerousMultiLinePaste(text: string): { dangerous: boolean; lineCount: number; previewLines: string[] } {
  const normalized = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  const lines = normalized.split("\n");
  // Trailing single newline on a one-line paste (e.g. copied whole line) still executes immediately if non-empty,
  // but most users only want confirmation when >= 2 lines are being pasted.
  const nonEmptyTrailingTrimmed = normalized.endsWith("\n") ? lines.slice(0, -1) : lines;
  const lineCount = nonEmptyTrailingTrimmed.length;
  const dangerous = lineCount >= 2;
  return {
    dangerous,
    lineCount,
    previewLines: nonEmptyTrailingTrimmed.slice(0, 8),
  };
}

export function formatSessionDuration(connectedAtMs: number | null | undefined, nowMs: number): string {
  if (!connectedAtMs || !Number.isFinite(connectedAtMs)) return "--:--";
  const elapsedSecs = Math.max(0, Math.floor((nowMs - connectedAtMs) / 1000));
  const hours = Math.floor(elapsedSecs / 3600);
  const mins = Math.floor((elapsedSecs % 3600) / 60);
  const secs = elapsedSecs % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0 ? `${pad(hours)}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`;
}
