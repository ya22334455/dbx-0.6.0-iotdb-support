export type LogLevel = "error" | "warn" | "info" | "default";
export type LogLevelFilter = "all" | "warn" | "error";

export interface ClassifiedLogLine {
  text: string;
  level: LogLevel;
}

const ERROR_LINE_RE = /\b(FATAL|CRITICAL|ERROR|ERR|EXCEPTION|PANIC|TRACEBACK|SEGFAULT|OOM|FAILED)\b/i;
const WARN_LINE_RE = /\b(WARNING|WARN|DEPRECATED|TIMEOUT|RETRYING)\b/i;
const INFO_LINE_RE = /\b(INFO|SUCCESS|SUCCEEDED|READY|STARTED|CONNECTED)\b/i;

// Skip terminal chunks that control full-screen TUI apps (vim, top, htop, less, tmux).
const FULLSCREEN_TUI_RE = /\x1b\[\?(?:1049|47|1047)[hl]|\x1b\[2J|\x1b\[\d+;\d+[Hf]/;

// Match CSI sequences, OSC sequences, or 2-char ESC sequences.
const ANSI_TOKEN_RE = /(\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_])/g;

const TERM_KEYWORD_RE =
  /\b(?:FATAL|CRITICAL|ERROR|EXCEPTION|PANIC|FAILED|FAIL|WARNING|WARN|INFO|SUCCESS|SUCCEEDED|CONNECTED|READY)\b|\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)(?::\d{1,5})?\b/g;

export function classifyLogLineLevel(line: string): LogLevel {
  if (ERROR_LINE_RE.test(line)) return "error";
  if (WARN_LINE_RE.test(line)) return "warn";
  if (INFO_LINE_RE.test(line)) return "info";
  return "default";
}

export function filterLogLines(text: string, levelFilter: LogLevelFilter, keyword: string): ClassifiedLogLine[] {
  if (!text) return [];
  const trimmedKeyword = keyword.trim().toLowerCase();
  const lines = text.split("\n");
  const result: ClassifiedLogLine[] = [];
  for (const line of lines) {
    const level = classifyLogLineLevel(line);
    if (levelFilter === "error" && level !== "error") continue;
    if (levelFilter === "warn" && level !== "error" && level !== "warn") continue;
    if (trimmedKeyword && !line.toLowerCase().includes(trimmedKeyword)) continue;
    result.push({ text: line, level });
  }
  return result;
}

function colorizePlainSegment(segment: string): string {
  return segment.replace(TERM_KEYWORD_RE, (match) => {
    if (
      match === "FATAL" ||
      match === "CRITICAL" ||
      match === "ERROR" ||
      match === "EXCEPTION" ||
      match === "PANIC" ||
      match === "FAILED" ||
      match === "FAIL"
    ) {
      return `\x1b[1;31m${match}\x1b[0m`;
    }
    if (match === "WARNING" || match === "WARN") {
      return `\x1b[1;33m${match}\x1b[0m`;
    }
    if (
      match === "INFO" ||
      match === "SUCCESS" ||
      match === "SUCCEEDED" ||
      match === "CONNECTED" ||
      match === "READY"
    ) {
      return `\x1b[32m${match}\x1b[0m`;
    }
    // IPv4 / IPv4:port
    return `\x1b[36m${match}\x1b[0m`;
  });
}

function updateAnsiColorState(seq: string, currentlyColored: boolean): boolean {
  if (!seq.startsWith("\x1b[") || !seq.endsWith("m")) return currentlyColored;
  const params = seq.slice(2, -1);
  if (!params || params === "0") return false;
  const codes = params.split(";").map((item) => Number.parseInt(item || "0", 10));
  let colored = currentlyColored;
  for (const code of codes) {
    if (code === 0 || code === 39 || code === 49) {
      colored = false;
    } else if ((code >= 30 && code <= 38) || (code >= 90 && code <= 97) || (code >= 40 && code <= 48)) {
      colored = true;
    }
  }
  return colored;
}

export function highlightTerminalChunk(chunk: string): string {
  if (!chunk || FULLSCREEN_TUI_RE.test(chunk)) return chunk;
  ANSI_TOKEN_RE.lastIndex = 0;
  let result = "";
  let lastIndex = 0;
  let insideAnsiColor = false;
  let match: RegExpExecArray | null;

  while ((match = ANSI_TOKEN_RE.exec(chunk)) !== null) {
    if (match.index > lastIndex) {
      const plain = chunk.slice(lastIndex, match.index);
      result += insideAnsiColor ? plain : colorizePlainSegment(plain);
    }
    const seq = match[0];
    result += seq;
    insideAnsiColor = updateAnsiColorState(seq, insideAnsiColor);
    lastIndex = match.index + seq.length;
  }

  if (lastIndex < chunk.length) {
    const tail = chunk.slice(lastIndex);
    result += insideAnsiColor ? tail : colorizePlainSegment(tail);
  }
  return result;
}
