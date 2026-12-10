import { dialectForSqlFormat, formatSqlText } from "@/lib/sqlFormatter";
import { safeLocalStorageGet, safeLocalStorageSet } from "@/lib/safeStorage";
import type { DatabaseType } from "@/types/database";

export type TextToolAction =
  | "json-format"
  | "json-compact"
  | "yaml-format"
  | "xml-format"
  | "properties-format"
  | "sql-format"
  | "url-decode"
  | "url-encode"
  | "base64-decode"
  | "base64-encode"
  | "base64url-decode"
  | "base64url-encode"
  | "utf8-to-hex"
  | "hex-to-utf8"
  | "utf8-to-bytes"
  | "bytes-to-utf8"
  | "unicode-escape"
  | "unicode-unescape"
  | "html-escape"
  | "html-unescape"
  | "md5"
  | "sha256"
  | "case-upper"
  | "case-lower"
  | "case-title"
  | "lines-sort"
  | "lines-unique"
  | "lines-trim"
  | "escape-json"
  | "unescape-json"
  | "jwt-decode"
  | "timestamp-ms"
  | "timestamp-s"
  | "now-timestamp";

export type TextToolActionMeta = {
  value: TextToolAction;
  labelZh: string;
  labelEn: string;
  group: "format" | "encode" | "hash" | "text" | "time";
};

export const TEXT_TOOL_ACTIONS: TextToolActionMeta[] = [
  { value: "json-format", labelZh: "JSON 美化", labelEn: "JSON format", group: "format" },
  { value: "json-compact", labelZh: "JSON 压缩", labelEn: "JSON compact", group: "format" },
  { value: "yaml-format", labelZh: "YAML 整理", labelEn: "YAML tidy", group: "format" },
  { value: "xml-format", labelZh: "XML 美化", labelEn: "XML format", group: "format" },
  { value: "properties-format", labelZh: "Properties 整理", labelEn: "Properties format", group: "format" },
  { value: "sql-format", labelZh: "SQL 格式化", labelEn: "SQL format", group: "format" },
  { value: "url-decode", labelZh: "URL 解码", labelEn: "URL decode", group: "encode" },
  { value: "url-encode", labelZh: "URL 编码", labelEn: "URL encode", group: "encode" },
  { value: "base64-decode", labelZh: "Base64 解码", labelEn: "Base64 decode", group: "encode" },
  { value: "base64-encode", labelZh: "Base64 编码", labelEn: "Base64 encode", group: "encode" },
  { value: "base64url-decode", labelZh: "Base64URL 解码", labelEn: "Base64URL decode", group: "encode" },
  { value: "base64url-encode", labelZh: "Base64URL 编码", labelEn: "Base64URL encode", group: "encode" },
  { value: "utf8-to-hex", labelZh: "UTF-8 → Hex", labelEn: "UTF-8 to Hex", group: "encode" },
  { value: "hex-to-utf8", labelZh: "Hex → UTF-8", labelEn: "Hex to UTF-8", group: "encode" },
  { value: "utf8-to-bytes", labelZh: "UTF-8 → 字节", labelEn: "UTF-8 to bytes", group: "encode" },
  { value: "bytes-to-utf8", labelZh: "字节 → UTF-8", labelEn: "Bytes to UTF-8", group: "encode" },
  { value: "unicode-escape", labelZh: "Unicode 转义 \\u", labelEn: "Unicode escape", group: "encode" },
  { value: "unicode-unescape", labelZh: "Unicode 反转义", labelEn: "Unicode unescape", group: "encode" },
  { value: "html-escape", labelZh: "HTML 转义", labelEn: "HTML escape", group: "encode" },
  { value: "html-unescape", labelZh: "HTML 反转义", labelEn: "HTML unescape", group: "encode" },
  { value: "escape-json", labelZh: "JSON 字符串转义", labelEn: "Escape JSON string", group: "encode" },
  { value: "unescape-json", labelZh: "JSON 字符串反转义", labelEn: "Unescape JSON string", group: "encode" },
  { value: "jwt-decode", labelZh: "JWT 解析", labelEn: "JWT decode", group: "encode" },
  { value: "md5", labelZh: "MD5", labelEn: "MD5", group: "hash" },
  { value: "sha256", labelZh: "SHA-256", labelEn: "SHA-256", group: "hash" },
  { value: "case-upper", labelZh: "转大写", labelEn: "Upper case", group: "text" },
  { value: "case-lower", labelZh: "转小写", labelEn: "Lower case", group: "text" },
  { value: "case-title", labelZh: "首字母大写", labelEn: "Title case", group: "text" },
  { value: "lines-sort", labelZh: "行排序", labelEn: "Sort lines", group: "text" },
  { value: "lines-unique", labelZh: "去重行", labelEn: "Unique lines", group: "text" },
  { value: "lines-trim", labelZh: "去行首尾空白", labelEn: "Trim lines", group: "text" },
  { value: "timestamp-ms", labelZh: "毫秒时间戳解析", labelEn: "Parse ms timestamp", group: "time" },
  { value: "timestamp-s", labelZh: "秒时间戳解析", labelEn: "Parse s timestamp", group: "time" },
  { value: "now-timestamp", labelZh: "当前时间戳", labelEn: "Now timestamps", group: "time" },
];

const PREFS_KEY = "dbx-text-tool-prefs";
const RECENT_LIMIT = 8;

export type TextToolPrefs = {
  lastAction: TextToolAction;
  autoRun: boolean;
  wordWrap: boolean;
  recentActions: TextToolAction[];
  pinnedActions: TextToolAction[];
};

export const DEFAULT_TEXT_TOOL_PREFS: TextToolPrefs = {
  lastAction: "json-format",
  autoRun: false,
  wordWrap: true,
  recentActions: [],
  pinnedActions: ["json-format", "json-compact", "base64-decode", "url-decode", "jwt-decode", "md5"],
};

function isTextToolAction(value: unknown): value is TextToolAction {
  return typeof value === "string" && TEXT_TOOL_ACTIONS.some((item) => item.value === value);
}

export function loadTextToolPrefs(): TextToolPrefs {
  const raw = safeLocalStorageGet(PREFS_KEY);
  if (!raw) return { ...DEFAULT_TEXT_TOOL_PREFS, pinnedActions: [...DEFAULT_TEXT_TOOL_PREFS.pinnedActions] };
  try {
    const parsed = JSON.parse(raw) as Partial<TextToolPrefs>;
    const lastAction = isTextToolAction(parsed.lastAction) ? parsed.lastAction : DEFAULT_TEXT_TOOL_PREFS.lastAction;
    const recentActions = Array.isArray(parsed.recentActions)
      ? parsed.recentActions.filter(isTextToolAction).slice(0, RECENT_LIMIT)
      : [];
    const pinnedActions = Array.isArray(parsed.pinnedActions)
      ? parsed.pinnedActions.filter(isTextToolAction).slice(0, 12)
      : [...DEFAULT_TEXT_TOOL_PREFS.pinnedActions];
    return {
      lastAction,
      autoRun: !!parsed.autoRun,
      wordWrap: parsed.wordWrap !== false,
      recentActions,
      pinnedActions,
    };
  } catch {
    return { ...DEFAULT_TEXT_TOOL_PREFS, pinnedActions: [...DEFAULT_TEXT_TOOL_PREFS.pinnedActions] };
  }
}

export function saveTextToolPrefs(prefs: TextToolPrefs) {
  safeLocalStorageSet(PREFS_KEY, JSON.stringify(prefs));
}

export function rememberTextToolAction(action: TextToolAction, prefs: TextToolPrefs): TextToolPrefs {
  const recentActions = [action, ...prefs.recentActions.filter((item) => item !== action)].slice(0, RECENT_LIMIT);
  const next = { ...prefs, lastAction: action, recentActions };
  saveTextToolPrefs(next);
  return next;
}

export function togglePinnedTextToolAction(action: TextToolAction, prefs: TextToolPrefs): TextToolPrefs {
  const pinnedActions = prefs.pinnedActions.includes(action)
    ? prefs.pinnedActions.filter((item) => item !== action)
    : [...prefs.pinnedActions, action].slice(0, 12);
  const next = { ...prefs, pinnedActions };
  saveTextToolPrefs(next);
  return next;
}

export function detectTextToolAction(input: string): TextToolAction | null {
  const text = input.trim();
  if (!text) return null;
  if (/^\d{10}$/.test(text)) return "timestamp-s";
  if (/^\d{13}$/.test(text)) return "timestamp-ms";
  if (
    text.split(".").length === 3 &&
    text.length > 20 &&
    /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*$/.test(text)
  ) {
    return "jwt-decode";
  }
  if ((text.startsWith("{") && text.endsWith("}")) || (text.startsWith("[") && text.endsWith("]"))) {
    try {
      JSON.parse(text);
      return text.includes("\n") ? "json-compact" : "json-format";
    } catch {
      // fall through
    }
  }
  if (text.startsWith("<") && text.includes(">")) return "xml-format";
  if (/\\u[0-9a-fA-F]{4}/.test(text)) return "unicode-unescape";
  if (
    /^(?:0x)?[0-9a-fA-F]{2}(?:[\s,:-]*(?:0x)?[0-9a-fA-F]{2})+$/.test(text) &&
    text.replace(/[^0-9a-fA-F]/g, "").length >= 4
  ) {
    return "hex-to-utf8";
  }
  if (/^[A-Za-z0-9+/=\s]+$/.test(text) && text.replace(/\s/g, "").length % 4 === 0 && text.length > 8) {
    try {
      decodeBase64Utf8(text);
      return "base64-decode";
    } catch {
      // fall through
    }
  }
  if (/%[0-9A-Fa-f]{2}/.test(text)) return "url-decode";
  if (/^\s*(SELECT|WITH|INSERT|UPDATE|DELETE|CREATE|ALTER)\b/i.test(text)) return "sql-format";
  return null;
}

function utf8Bytes(value: string): Uint8Array {
  return new TextEncoder().encode(value);
}

function utf8FromBytes(bytes: Uint8Array): string {
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}

function encodeBase64Utf8(value: string): string {
  const bytes = utf8Bytes(value);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary);
}

function decodeBase64Utf8(value: string): string {
  const binary = atob(value.trim().replace(/\s+/g, ""));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return utf8FromBytes(bytes);
}

function encodeBase64UrlUtf8(value: string): string {
  return encodeBase64Utf8(value).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function decodeBase64UrlUtf8(value: string): string {
  const normalized = value.trim().replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4)) % 4);
  return decodeBase64Utf8(padded);
}

function bytesToHex(bytes: Uint8Array): string {
  return [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

function hexToBytes(input: string): Uint8Array {
  const hex = input
    .trim()
    .replace(/^0x/i, "")
    .replace(/[\s,:\-]+/g, "")
    .toLowerCase();
  if (!hex) throw new Error("Hex input is empty");
  if (!/^[0-9a-f]+$/.test(hex) || hex.length % 2 !== 0) {
    throw new Error("Hex must be an even number of hex digits");
  }
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i++) {
    bytes[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return bytes;
}

function utf8ToBytesText(value: string): string {
  return [...utf8Bytes(value)].join(" ");
}

function bytesTextToUtf8(input: string): string {
  const parts = input
    .trim()
    .split(/[\s,]+/)
    .filter(Boolean);
  if (!parts.length) throw new Error("Byte list is empty");
  const bytes = new Uint8Array(parts.length);
  for (let i = 0; i < parts.length; i++) {
    const raw = parts[i].trim();
    let n: number;
    if (/^0x[0-9a-fA-F]+$/i.test(raw)) {
      n = Number.parseInt(raw.slice(2), 16);
    } else if (/^[0-9a-fA-F]{2}$/i.test(raw) && /[a-fA-F]/.test(raw)) {
      n = Number.parseInt(raw, 16);
    } else {
      n = Number.parseInt(raw, 10);
    }
    if (!Number.isInteger(n) || n < 0 || n > 255) {
      throw new Error(`Invalid byte at #${i + 1}: ${parts[i]}`);
    }
    bytes[i] = n;
  }
  return utf8FromBytes(bytes);
}

function unicodeEscape(input: string): string {
  return [...input]
    .map((ch) => {
      const code = ch.codePointAt(0)!;
      if (code <= 0xffff) return `\\u${code.toString(16).padStart(4, "0")}`;
      const offset = code - 0x10000;
      const high = 0xd800 + (offset >> 10);
      const low = 0xdc00 + (offset & 0x3ff);
      return `\\u${high.toString(16).padStart(4, "0")}\\u${low.toString(16).padStart(4, "0")}`;
    })
    .join("");
}

function unicodeUnescape(input: string): string {
  return input
    .replace(/\\u\{([0-9a-fA-F]+)\}/g, (_, hex: string) => String.fromCodePoint(Number.parseInt(hex, 16)))
    .replace(/\\u([0-9a-fA-F]{4})/g, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)))
    .replace(/\\x([0-9a-fA-F]{2})/g, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)));
}

function htmlEscape(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function htmlUnescape(input: string): string {
  return input
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&#x([0-9a-fA-F]+);/g, (_, hex: string) => String.fromCodePoint(Number.parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, dec: string) => String.fromCodePoint(Number.parseInt(dec, 10)))
    .replace(/&amp;/g, "&");
}

/** MD5 of UTF-8 text (utility only — not for password hashing). */
export function md5Hex(input: string): string {
  return md5HexPure(utf8Bytes(input));
}

function md5HexPure(message: Uint8Array): string {
  // Adapted from the public-domain SparkMD5 / Joseph Myers style block algorithm.
  const originalLen = message.length;
  const bitLenLo = (originalLen * 8) >>> 0;
  const bitLenHi = Math.floor(originalLen / 0x20000000); // >> 29 without sign issues for large inputs

  const withOne = new Uint8Array((originalLen + 9 + 63) & ~63);
  withOne.set(message);
  withOne[originalLen] = 0x80;
  const view = new DataView(withOne.buffer);
  view.setUint32(withOne.length - 8, bitLenLo, true);
  view.setUint32(withOne.length - 4, bitLenHi, true);

  let a0 = 0x67452301;
  let b0 = 0xefcdab89;
  let c0 = 0x98badcfe;
  let d0 = 0x10325476;

  const leftRotate = (x: number, c: number) => (x << c) | (x >>> (32 - c));

  for (let offset = 0; offset < withOne.length; offset += 64) {
    const m = new Uint32Array(16);
    for (let i = 0; i < 16; i++) m[i] = view.getUint32(offset + i * 4, true);

    let a = a0;
    let b = b0;
    let c = c0;
    let d = d0;

    const F = (x: number, y: number, z: number) => (x & y) | (~x & z);
    const G = (x: number, y: number, z: number) => (x & z) | (y & ~z);
    const H = (x: number, y: number, z: number) => x ^ y ^ z;
    const I = (x: number, y: number, z: number) => y ^ (x | ~z);

    const op = (
      f: (x: number, y: number, z: number) => number,
      a: number,
      b: number,
      c: number,
      d: number,
      x: number,
      s: number,
      t: number,
    ) => {
      a = (a + f(b, c, d) + x + t) | 0;
      return (b + leftRotate(a, s)) | 0;
    };

    // round 1
    a = op(F, a, b, c, d, m[0], 7, 0xd76aa478);
    d = op(F, d, a, b, c, m[1], 12, 0xe8c7b756);
    c = op(F, c, d, a, b, m[2], 17, 0x242070db);
    b = op(F, b, c, d, a, m[3], 22, 0xc1bdceee);
    a = op(F, a, b, c, d, m[4], 7, 0xf57c0faf);
    d = op(F, d, a, b, c, m[5], 12, 0x4787c62a);
    c = op(F, c, d, a, b, m[6], 17, 0xa8304613);
    b = op(F, b, c, d, a, m[7], 22, 0xfd469501);
    a = op(F, a, b, c, d, m[8], 7, 0x698098d8);
    d = op(F, d, a, b, c, m[9], 12, 0x8b44f7af);
    c = op(F, c, d, a, b, m[10], 17, 0xffff5bb1);
    b = op(F, b, c, d, a, m[11], 22, 0x895cd7be);
    a = op(F, a, b, c, d, m[12], 7, 0x6b901122);
    d = op(F, d, a, b, c, m[13], 12, 0xfd987193);
    c = op(F, c, d, a, b, m[14], 17, 0xa679438e);
    b = op(F, b, c, d, a, m[15], 22, 0x49b40821);

    // round 2
    a = op(G, a, b, c, d, m[1], 5, 0xf61e2562);
    d = op(G, d, a, b, c, m[6], 9, 0xc040b340);
    c = op(G, c, d, a, b, m[11], 14, 0x265e5a51);
    b = op(G, b, c, d, a, m[0], 20, 0xe9b6c7aa);
    a = op(G, a, b, c, d, m[5], 5, 0xd62f105d);
    d = op(G, d, a, b, c, m[10], 9, 0x02441453);
    c = op(G, c, d, a, b, m[15], 14, 0xd8a1e681);
    b = op(G, b, c, d, a, m[4], 20, 0xe7d3fbc8);
    a = op(G, a, b, c, d, m[9], 5, 0x21e1cde6);
    d = op(G, d, a, b, c, m[14], 9, 0xc33707d6);
    c = op(G, c, d, a, b, m[3], 14, 0xf4d50d87);
    b = op(G, b, c, d, a, m[8], 20, 0x455a14ed);
    a = op(G, a, b, c, d, m[13], 5, 0xa9e3e905);
    d = op(G, d, a, b, c, m[2], 9, 0xfcefa3f8);
    c = op(G, c, d, a, b, m[7], 14, 0x676f02d9);
    b = op(G, b, c, d, a, m[12], 20, 0x8d2a4c8a);

    // round 3
    a = op(H, a, b, c, d, m[5], 4, 0xfffa3942);
    d = op(H, d, a, b, c, m[8], 11, 0x8771f681);
    c = op(H, c, d, a, b, m[11], 16, 0x6d9d6122);
    b = op(H, b, c, d, a, m[14], 23, 0xfde5380c);
    a = op(H, a, b, c, d, m[1], 4, 0xa4beea44);
    d = op(H, d, a, b, c, m[4], 11, 0x4bdecfa9);
    c = op(H, c, d, a, b, m[7], 16, 0xf6bb4b60);
    b = op(H, b, c, d, a, m[10], 23, 0xbebfbc70);
    a = op(H, a, b, c, d, m[13], 4, 0x289b7ec6);
    d = op(H, d, a, b, c, m[0], 11, 0xeaa127fa);
    c = op(H, c, d, a, b, m[3], 16, 0xd4ef3085);
    b = op(H, b, c, d, a, m[6], 23, 0x04881d05);
    a = op(H, a, b, c, d, m[9], 4, 0xd9d4d039);
    d = op(H, d, a, b, c, m[12], 11, 0xe6db99e5);
    c = op(H, c, d, a, b, m[15], 16, 0x1fa27cf8);
    b = op(H, b, c, d, a, m[2], 23, 0xc4ac5665);

    // round 4
    a = op(I, a, b, c, d, m[0], 6, 0xf4292244);
    d = op(I, d, a, b, c, m[7], 10, 0x432aff97);
    c = op(I, c, d, a, b, m[14], 15, 0xab9423a7);
    b = op(I, b, c, d, a, m[5], 21, 0xfc93a039);
    a = op(I, a, b, c, d, m[12], 6, 0x655b59c3);
    d = op(I, d, a, b, c, m[3], 10, 0x8f0ccc92);
    c = op(I, c, d, a, b, m[10], 15, 0xffeff47d);
    b = op(I, b, c, d, a, m[1], 21, 0x85845dd1);
    a = op(I, a, b, c, d, m[8], 6, 0x6fa87e4f);
    d = op(I, d, a, b, c, m[15], 10, 0xfe2ce6e0);
    c = op(I, c, d, a, b, m[6], 15, 0xa3014314);
    b = op(I, b, c, d, a, m[13], 21, 0x4e0811a1);
    a = op(I, a, b, c, d, m[4], 6, 0xf7537e82);
    d = op(I, d, a, b, c, m[11], 10, 0xbd3af235);
    c = op(I, c, d, a, b, m[2], 15, 0x2ad7d2bb);
    b = op(I, b, c, d, a, m[9], 21, 0xeb86d391);

    a0 = (a0 + a) | 0;
    b0 = (b0 + b) | 0;
    c0 = (c0 + c) | 0;
    d0 = (d0 + d) | 0;
  }

  const out = new Uint8Array(16);
  const outView = new DataView(out.buffer);
  outView.setUint32(0, a0, true);
  outView.setUint32(4, b0, true);
  outView.setUint32(8, c0, true);
  outView.setUint32(12, d0, true);
  return bytesToHex(out);
}

function formatYamlText(input: string): string {
  return input
    .replace(/\t/g, "  ")
    .split(/\r?\n/)
    .map((line) => {
      const trimmedRight = line.trimEnd();
      const trimmed = trimmedRight.trimStart();
      if (!trimmed || trimmed.startsWith("#")) return trimmedRight;
      const listPrefix = trimmedRight.match(/^(\s*)-\s*(.*)$/);
      if (listPrefix && listPrefix[2]) return `${listPrefix[1]}- ${listPrefix[2]}`;
      const keyValue = trimmedRight.match(/^(\s*[^'"\s][^:#]*):(.*)$/);
      if (!keyValue) return trimmedRight;
      const value = keyValue[2];
      if (!value || value.startsWith(" ")) return trimmedRight;
      return `${keyValue[1]}: ${value}`;
    })
    .join("\n");
}

function formatPropertiesText(input: string): string {
  return input
    .split(/\r?\n/)
    .map((line) => {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith("#") || trimmed.startsWith("!")) return trimmed;
      const match = line.match(/^([^:=]+)([:=])(.*)$/);
      if (!match) return trimmed;
      return `${match[1].trimEnd()} ${match[2]} ${match[3].trimStart()}`;
    })
    .join("\n");
}

function formatXmlText(input: string): string {
  const tokens = input.replace(/>\s*</g, "><").match(/<[^>]+>|[^<]+/g);
  if (!tokens) return input.trim();
  let depth = 0;
  const lines: string[] = [];
  for (const token of tokens) {
    const text = token.trim();
    if (!text) continue;
    if (text.startsWith("</")) depth = Math.max(0, depth - 1);
    lines.push(`${"  ".repeat(depth)}${text}`);
    if (
      text.startsWith("<") &&
      !text.startsWith("</") &&
      !text.startsWith("<?") &&
      !text.startsWith("<!") &&
      !text.endsWith("/>")
    ) {
      depth += 1;
    }
  }
  return lines.join("\n");
}

function titleCase(input: string): string {
  return input
    .toLowerCase()
    .replace(/(^|[\s_\-./\\]+)([^\s_\-./\\])/g, (_, prefix: string, ch: string) => `${prefix}${ch.toUpperCase()}`);
}

function decodeJwtPart(part: string): unknown {
  const normalized = part.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4)) % 4);
  return JSON.parse(decodeBase64Utf8(padded));
}

function formatUnixClaim(value: unknown): string | null {
  if (typeof value !== "number" || !Number.isFinite(value)) return null;
  const date = new Date(value * 1000);
  if (Number.isNaN(date.getTime())) return null;
  return date.toISOString();
}

async function digestHex(algorithm: "SHA-256", input: string): Promise<string> {
  const data = new TextEncoder().encode(input);
  const digest = await crypto.subtle.digest(algorithm, data as BufferSource);
  return bytesToHex(new Uint8Array(digest));
}

function parseTimestamp(input: string, unit: "ms" | "s"): string {
  const raw = input.trim();
  if (!/^-?\d+$/.test(raw)) throw new Error("Timestamp must be an integer");
  const value = Number(raw);
  const ms = unit === "s" ? value * 1000 : value;
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) throw new Error("Invalid timestamp");
  return JSON.stringify(
    {
      input: raw,
      unit,
      iso: date.toISOString(),
      local: date.toLocaleString(),
      utc: date.toUTCString(),
      epoch_ms: date.getTime(),
      epoch_s: Math.floor(date.getTime() / 1000),
    },
    null,
    2,
  );
}

export type TextToolActionOptions = {
  databaseType?: DatabaseType;
};

export async function runTextToolAction(
  action: TextToolAction,
  input: string,
  options?: TextToolActionOptions,
): Promise<string> {
  switch (action) {
    case "json-format":
      return JSON.stringify(JSON.parse(input), null, 2);
    case "json-compact":
      return JSON.stringify(JSON.parse(input));
    case "yaml-format":
      return formatYamlText(input);
    case "xml-format":
      return formatXmlText(input);
    case "properties-format":
      return formatPropertiesText(input);
    case "sql-format": {
      const databaseType = options?.databaseType;
      return formatSqlText(input, dialectForSqlFormat(input, databaseType), databaseType);
    }
    case "url-decode":
      return decodeURIComponent(input);
    case "url-encode":
      return encodeURIComponent(input);
    case "base64-decode":
      return decodeBase64Utf8(input);
    case "base64-encode":
      return encodeBase64Utf8(input);
    case "base64url-decode":
      return decodeBase64UrlUtf8(input);
    case "base64url-encode":
      return encodeBase64UrlUtf8(input);
    case "utf8-to-hex":
      return bytesToHex(utf8Bytes(input));
    case "hex-to-utf8":
      return utf8FromBytes(hexToBytes(input));
    case "utf8-to-bytes":
      return utf8ToBytesText(input);
    case "bytes-to-utf8":
      return bytesTextToUtf8(input);
    case "unicode-escape":
      return unicodeEscape(input);
    case "unicode-unescape":
      return unicodeUnescape(input);
    case "html-escape":
      return htmlEscape(input);
    case "html-unescape":
      return htmlUnescape(input);
    case "escape-json":
      return JSON.stringify(input);
    case "unescape-json": {
      const parsed = JSON.parse(input);
      if (typeof parsed !== "string") throw new Error("Input must be a JSON string literal");
      return parsed;
    }
    case "jwt-decode": {
      const parts = input.trim().split(".");
      if (parts.length < 2) throw new Error("JWT must have at least header.payload");
      const header = decodeJwtPart(parts[0]);
      const payload = decodeJwtPart(parts[1]) as Record<string, unknown>;
      const claims: Record<string, unknown> = {};
      if (payload && typeof payload === "object") {
        if (payload.exp != null) claims.exp_iso = formatUnixClaim(payload.exp);
        if (payload.iat != null) claims.iat_iso = formatUnixClaim(payload.iat);
        if (payload.nbf != null) claims.nbf_iso = formatUnixClaim(payload.nbf);
        if (typeof payload.exp === "number") {
          claims.expired = payload.exp * 1000 < Date.now();
          claims.expires_in_sec = Math.round(payload.exp - Date.now() / 1000);
        }
      }
      return JSON.stringify(
        {
          header,
          payload,
          claims,
          signature: parts[2] || null,
          parts: parts.length,
        },
        null,
        2,
      );
    }
    case "md5":
      return md5Hex(input);
    case "sha256":
      return digestHex("SHA-256", input);
    case "case-upper":
      return input.toUpperCase();
    case "case-lower":
      return input.toLowerCase();
    case "case-title":
      return titleCase(input);
    case "lines-sort":
      return input
        .split(/\r?\n/)
        .sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" }))
        .join("\n");
    case "lines-unique": {
      const seen = new Set<string>();
      const lines: string[] = [];
      for (const line of input.split(/\r?\n/)) {
        if (seen.has(line)) continue;
        seen.add(line);
        lines.push(line);
      }
      return lines.join("\n");
    }
    case "lines-trim":
      return input
        .split(/\r?\n/)
        .map((line) => line.trim())
        .join("\n");
    case "timestamp-ms":
      return parseTimestamp(input, "ms");
    case "timestamp-s":
      return parseTimestamp(input, "s");
    case "now-timestamp": {
      const now = Date.now();
      return JSON.stringify(
        {
          epoch_ms: now,
          epoch_s: Math.floor(now / 1000),
          iso: new Date(now).toISOString(),
          local: new Date(now).toLocaleString(),
        },
        null,
        2,
      );
    }
  }
}

export function textStats(value: string) {
  const lines = value.length ? value.split(/\r?\n/).length : 0;
  return {
    chars: value.length,
    lines,
    words: value.trim() ? value.trim().split(/\s+/).length : 0,
  };
}
